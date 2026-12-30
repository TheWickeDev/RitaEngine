//! GPUI-owned host. A bounded asynchronous CPU-image bridge avoids sharing foreign GPU handles.

use crate::{
    metrics::Metrics,
    renderer::{Frame, RenderReload, Renderer, instance},
    runtime::Runtime,
};
use gpui::{
    App, Application, Bounds, Context, FocusHandle, KeyDownEvent, KeyUpEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, RenderImage, Window, WindowBounds, WindowOptions,
    div, img, prelude::*, px, rgb, size,
};
use rita_demo::runtime::{
    CameraCommand, CameraRig, HostEvent, HostKey, HostMouseButton, MovementMode, Projection,
    Scenario, SimulationCommand,
};
use rita_render::{DebugView, FrameRenderer};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use rita_render::viewport::PreviewMode;
use std::{cell::Cell, rc::Rc};

struct Preview {
    area: Rc<Cell<(u32, u32)>>,
    runtime: Runtime,
    renderer: Renderer,
    mode: PreviewMode,
    pixel_size: (u32, u32),
    mode_switches: u64,
    reload: Option<std::thread::JoinHandle<anyhow::Result<RenderReload>>>,
    reload_status: String,
    revision: u64,
    focus: FocusHandle,
    input_focused: bool,
    image: Option<Arc<RenderImage>>,
    image_size: (u32, u32),
    last_pixels: Option<Frame>,
    last: Instant,
    start: Instant,
    seconds: u64,
    metrics: Metrics,
    drag_position: Option<(f32, f32)>,
    failure: Arc<Mutex<Option<String>>>,
}

impl Preview {
    /// Attach runtime, focus-loss cleanup, a timer-driven repaint and a bounded-duration exit.
    fn new(
        runtime: Runtime,
        renderer: Renderer,
        seconds: u64,
        failure: Arc<Mutex<Option<String>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window);
        cx.observe_window_activation(window, |this, window, _| {
            this.sync_input_focus(window);
        })
        .detach();
        cx.on_focus(&focus, window, |this, window, _| {
            this.sync_input_focus(window)
        })
        .detach();
        cx.on_blur(&focus, window, |this, window, _| {
            this.sync_input_focus(window)
        })
        .detach();
        let mut preview = Self {
            area: Rc::new(Cell::new((0, 0))),
            runtime,
            mode: PreviewMode::Pixel,
            pixel_size: (renderer.width, renderer.height),
            mode_switches: 0,
            reload: None,
            reload_status: "F5  Reload render assets".into(),
            revision: 0,
            renderer,
            focus,
            input_focused: true,
            image: None,
            image_size: (0, 0),
            last_pixels: None,
            last: Instant::now(),
            start: Instant::now(),
            seconds,
            metrics: Metrics::for_host(),
            drag_position: None,
            failure,
        };
        preview.sync_input_focus(window);
        preview
    }

    /// 只有活躍視窗中的 viewport 可輸入，失焦時清除按鍵、單步前的輸入與拖曳。
    fn sync_input_focus(&mut self, window: &Window) {
        let focused = window.is_window_active() && self.focus.is_focused(window);
        if focused != self.input_focused {
            self.input_focused = focused;
            if focused {
                self.runtime.app.handle_event(HostEvent::FocusGained);
            } else {
                self.runtime.clear_input();
                self.drag_position = None;
                println!("FOCUS released");
            }
        }
    }

    /// 依上一幀實際量得的面板大小安排渲染，非阻塞收取 GPU 輸出。
    fn update_frame(&mut self, window: &mut Window) -> anyhow::Result<()> {
        if self.reload.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self
                .reload
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("reload worker failed")))
                .and_then(|batch| batch.apply(&mut self.runtime, &mut self.renderer));
            match result {
                Ok(revision) => {
                    self.revision = revision;
                    self.last_pixels = None;
                    self.reload_status = format!("F5  Render revision {revision} loaded");
                    println!("{}", self.reload_status);
                }
                Err(error) => {
                    eprintln!("Reload failed: {error:#}");
                    let reason: String = format!("{error:#}")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(220)
                        .collect();
                    self.reload_status = format!("F5  Kept revision {} · {reason}", self.revision);
                }
            }
        }
        let started = Instant::now();
        let delta = started.duration_since(self.last);
        let advance = delta >= Duration::from_millis(1);
        if advance && self.area.get().0 > 0 && self.area.get().1 > 0 {
            self.runtime.update(delta);
            self.metrics
                .begin_sample(&mut self.runtime, started - self.start);
        }
        let pixel = self.runtime.pixel_size(self.pixel_size);
        let Some(plan) = self.mode.plan(pixel, self.area.get()) else {
            self.last = started;
            return Ok(());
        };
        let target = plan.display;
        let snapshot = advance.then(|| {
            self.runtime
                .render_viewport(pixel.0 as f32 / pixel.1 as f32, plan)
        });
        let source = snapshot
            .as_ref()
            .map_or((self.renderer.width, self.renderer.height), |frame| {
                frame.grid.map_or(plan.source, |grid| grid.raster_size())
            });
        if self.renderer.resize_targets(source.0, source.1)? {
            self.last_pixels = None;
            self.image_size = (0, 0);
            if let Some(old) = self.image.take() {
                window.on_next_frame(move |window, _| {
                    let _ = window.drop_image(old);
                });
            }
            println!(
                "PREVIEW {} render={}x{} display={}x{}",
                self.mode.label(),
                source.0,
                source.1,
                target.0,
                target.1
            );
        }
        if let Some(frame) = self.renderer.take_frame()? {
            if self.start.elapsed() > Duration::from_secs(1) {
                self.metrics.record("readback_ms", frame.readback_ms);
                self.metrics
                    .record("readback_age_submissions", frame.age as f64);
                if let Some(gpu) = frame.gpu_frame_ms {
                    self.metrics.record("gpu_frame_ms", gpu);
                }
                if let Some(gpu) = frame.gpu_ms {
                    self.metrics.record("gpu_room_ms", gpu);
                }
            }
            self.last_pixels = Some(frame);
            self.image_size = (0, 0);
        }
        if self.image_size != target
            && let Some(frame) = &self.last_pixels
        {
            let image_start = Instant::now();
            let image = make_image(frame, target)?;
            if let Some(old) = self.image.replace(image) {
                window.on_next_frame(move |window, _| {
                    let _ = window.drop_image(old);
                });
            }
            self.image_size = target;
            if self.start.elapsed() > Duration::from_secs(1) {
                self.metrics.record(
                    "cpu_bgra_upscale_ms",
                    image_start.elapsed().as_secs_f64() * 1000.0,
                );
                // Proxy ends before GPUI painting/compositor; deliberately not photon latency.
                self.metrics.record(
                    "bridge_to_image_ms",
                    frame.readback_ms + image_start.elapsed().as_secs_f64() * 1000.0,
                );
            }
        }
        // GPUI already schedules animation frames. A second 16.67 ms threshold skips
        // alternate refreshes when the platform wakes just before that boundary.
        if let Some(snapshot) = snapshot {
            self.renderer.render(&snapshot)?;
            if self.metrics.baseline {
                let stats = self.renderer.cache_stats();
                let (slots, pending) = self.renderer.bridge_slots();
                for (name, n) in [
                    ("slots", slots),
                    ("pending", pending),
                    ("objects", stats.objects),
                    ("meshes", stats.meshes),
                    ("textures", stats.textures),
                    ("materials", stats.materials),
                    ("visible", stats.objects - stats.culled),
                    ("display_width", plan.display.0 as usize),
                    ("display_height", plan.display.1 as usize),
                ] {
                    self.metrics.record(name, n as f64);
                }
            }
            self.last = started;
            if self.start.elapsed() > Duration::from_secs(1) {
                self.metrics
                    .record("host_interval_ms", delta.as_secs_f64() * 1000.0);
            }
        }
        if self.start.elapsed() > Duration::from_secs(1) && advance {
            self.metrics
                .record("cpu_ui_update_ms", started.elapsed().as_secs_f64() * 1000.0);
        }
        Ok(())
    }

    /// Change preview quality while preserving the shared scene/camera and restoring viewport focus.
    fn set_mode(&mut self, mode: PreviewMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode != mode {
            self.mode = mode;
            self.mode_switches += 1;
            self.drag_position = None;
            println!("PREVIEW mode={} | {}", mode.label(), self.runtime.status());
        }
        self.focus.focus(window);
        self.sync_input_focus(window);
        cx.notify();
    }

    /// 預覽取得焦點時處理情境、遊戲平移與模式、時間、相機和檢視快捷鍵，略過連發。
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_input_focus(window);
        if self.input_focused && !event.is_held {
            if let Some(key) = action_key(&event.keystroke.key) {
                self.runtime
                    .app
                    .handle_event(HostEvent::Key { key, pressed: true });
            }
            match event.keystroke.key.as_str() {
                "b" => self.runtime.cycle_scenario(),
                "m" => self.runtime.cycle_movement(),
                "r" => self.runtime.control_camera(CameraCommand::Cycle),
                "o" => self.runtime.control_camera(CameraCommand::ToggleProjection),
                "z" => self.runtime.control_camera(CameraCommand::ZoomOut),
                "x" => self.runtime.control_camera(CameraCommand::ZoomIn),
                "l" => self.runtime.control_camera(CameraCommand::ToggleClip),
                "f" => self.runtime.control_camera(CameraCommand::Reset),
                "v" => self.runtime.debug_view = self.runtime.debug_view.cycle(),
                "space" => self.runtime.toggle_orbit(),
                "k" => self
                    .runtime
                    .app
                    .control_time(SimulationCommand::TogglePause),
                "n" => self.runtime.app.control_time(SimulationCommand::Step),
                "1" => self.runtime.app.control_time(SimulationCommand::HalfSpeed),
                "2" => self
                    .runtime
                    .app
                    .control_time(SimulationCommand::NormalSpeed),
                "3" => self
                    .runtime
                    .app
                    .control_time(SimulationCommand::DoubleSpeed),
                "p" => self.set_mode(self.mode.toggle(), window, cx),
                "g" => self.runtime.toggle_resolution(self.pixel_size),
                "t" => self.runtime.cycle_profile(),
                "f5" if self.reload.is_none() => match RenderReload::start(&self.renderer) {
                    Ok(job) => {
                        self.reload = Some(job);
                        self.reload_status =
                            format!("F5  Checking changes · revision {}", self.revision);
                    }
                    Err(error) => self.reload_status = format!("F5  Reload failed · {error}"),
                },
                "escape" => {
                    window.blur();
                    self.sync_input_focus(window);
                }
                "q" => cx.quit(),
                _ => {}
            }
        }
        cx.notify();
    }

    /// 組裝鏡頭命令按鈕，按下後恢復 viewport 焦點，避免下一次快捷鍵失效。
    fn camera_button(
        id: &'static str,
        label: String,
        command: CameraCommand,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(id)
            .px_2()
            .py_1()
            .bg(rgb(if selected { 0x356778 } else { 0x24333f }))
            .cursor_pointer()
            .hover(|style| style.text_color(rgb(0xffffff)).underline())
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.runtime.control_camera(command);
                this.focus.focus(window);
                this.sync_input_focus(window);
                cx.notify();
            }))
    }

    /// 將遊戲按鍵放開排入共用輸入路徑。
    fn key_up(&mut self, event: &KeyUpEvent, window: &mut Window, _: &mut Context<Self>) {
        self.sync_input_focus(window);
        if self.input_focused
            && let Some(key) = action_key(&event.keystroke.key)
        {
            self.runtime.app.handle_event(HostEvent::Key {
                key,
                pressed: false,
            });
        }
    }

    /// Begin viewport drag and explicitly acquire keyboard focus.
    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, _: &mut Context<Self>) {
        self.focus.focus(window);
        self.sync_input_focus(window);
        if self.input_focused {
            self.drag_position = Some((event.position.x.into(), event.position.y.into()));
            self.runtime.app.handle_event(HostEvent::MouseButton {
                button: HostMouseButton::Left,
                pressed: true,
            });
        }
    }

    /// 左鍵自 viewport 起始後，將視窗內的相對位移送入共用 Look。
    fn mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(previous) = self.drag_position else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.end_drag();
            return;
        }
        let current = (f32::from(event.position.x), f32::from(event.position.y));
        self.drag_position = Some(current);
        self.runtime.app.handle_event(HostEvent::MouseMotion {
            dx: current.0 - previous.0,
            dy: current.1 - previous.1,
        });
        cx.notify();
    }

    /// 將起自 viewport 的左鍵釋放轉為 HostEvent，同時清掉拖曳起點。
    fn end_drag(&mut self) {
        if self.drag_position.take().is_some() {
            self.runtime.app.handle_event(HostEvent::MouseButton {
                button: HostMouseButton::Left,
                pressed: false,
            });
        }
    }

    /// 在 viewport 內外放開左鍵都停止拖曳。
    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.end_drag();
    }
}

impl Render for Preview {
    /// 繪製預覽輸入焦點提示、情境選擇、玩家移動控制、局部座標、鏡位、投影、縮放、裁切和檢視工具列、圖例、本幀剔除數與場景預覽。
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Err(error) = self.update_frame(window) {
            *self.failure.lock().unwrap() = Some(error.to_string());
            cx.quit();
        }
        if self.seconds > 0 && self.start.elapsed() >= Duration::from_secs(self.seconds) {
            cx.quit();
        }
        window.request_animation_frame();
        let scale = window.scale_factor();
        let area = self.area.clone();
        let (left, top) = self
            .mode
            .plan(self.runtime.pixel_size(self.pixel_size), area.get())
            .map_or((0, 0), |plan| plan.origin);
        let scenario = self.runtime.scenario();
        let movement = self.runtime.movement_mode();
        let lens = self.runtime.lens();
        let visible = if self.mode == PreviewMode::Pixel {
            self.runtime.pixel_size(self.pixel_size)
        } else {
            (self.renderer.width, self.renderer.height)
        };
        let [near, far] = lens.clip();
        let orthographic = lens.projection == Projection::Orthographic;
        div()
            .size_full()
            .on_mouse_move(cx.listener(Self::mouse_move))
            .flex()
            .flex_col()
            .bg(rgb(0x101720))
            .text_color(rgb(0xdce8ee))
            .p_4()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .child(div().text_xl().child(format!("RitaEngine  /  T   {}",self.runtime.profile_label())))
                    .child(
                        div().flex().flex_wrap().items_center().gap_1().text_sm()
                            .child(div().mr_2().text_color(rgb(0x86b8ba)).child("B   Scene"))
                            .children(Scenario::ALL.into_iter().map(|set| {
                                div().id(set.label()).px_2().py_1().cursor_pointer()
                                    .bg(rgb(if scenario == set { 0x22715e } else { 0x24333f }))
                                    .hover(|style| style.text_color(rgb(0xffffff)).underline())
                                    .child(set.label())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.runtime.select_scenario(set);
                                        this.focus.focus(window);
                                        this.sync_input_focus(window);
                                        cx.notify();
                                    }))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .text_sm()
                            .child(div().mr_2().text_color(rgb(0x86b8ba)).child("V   View"))
                            .children([
                                (DebugView::Shaded, "Shaded"),
                                (DebugView::WorldPosition, "World XYZ"),
                                (DebugView::Normals, "Normals"),
                                (DebugView::Depth, "Depth"),
                            ].into_iter().map(|(view, label)| {
                                let selected = self.runtime.debug_view == view;
                                div()
                                    .id(label)
                                    .px_3()
                                    .py_1()
                                    .cursor_pointer()
                                    .bg(rgb(if selected { 0x356778 } else { 0x24333f }))
                                    .hover(|style| style.text_color(rgb(0xffffff)).underline())
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.runtime.debug_view = view;
                                        this.focus.focus(window);
                                        this.sync_input_focus(window);
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x86b8ba))
                    .child({
                        let stats = self.renderer.cache_stats();
                        format!("pixel.scene    /    Drawn  {} of {}    /    Culled  {}    /    Meshes  {}    /    Materials  {}    /    GPU textures  {}",
                            stats.objects - stats.culled, stats.objects, stats.culled, stats.meshes, stats.materials, stats.textures)
                    })
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .child(match self.runtime.debug_view {
                        DebugView::Shaded => "Shaded   ·   Texture + lighting".to_owned(),
                        DebugView::WorldPosition => "World XYZ   ·   RGB = XYZ  (−4 to 4)".to_owned(),
                        DebugView::Normals => "World normals   ·   RGB = XYZ  (−1 to 1)".to_owned(),
                        DebugView::Depth => {
                            let [white, black] = self.runtime.depth_range();
                            format!("Depth   ·   White {white}  →  Black {black}")
                        }
                    }),
            )
            .child(
                div().flex().flex_wrap().items_center().justify_between().gap_1().text_sm()
                    .child(div().flex().flex_wrap().items_center().gap_1()
                        .child(div().mr_2().text_color(rgb(0x86b8ba)).child("R   Camera"))
                        .children([
                            (CameraRig::Orbit, "Orbit"),
                            (CameraRig::TopDown, "Top down"),
                            (CameraRig::Side, "Side"),
                            (CameraRig::FirstPerson, "First person"),
                            (CameraRig::ThirdPerson, "Third person"),
                        ].into_iter().map(|(rig, name)| Self::camera_button(
                            name, name.into(), CameraCommand::Select(rig), lens.rig == rig, cx
                        ))))
                    .child(div().flex().flex_wrap().items_center().gap_1()
                        .child(Self::camera_button("projection", if orthographic { "O   Ortho" } else { "O   Perspective" }.into(), CameraCommand::ToggleProjection, orthographic, cx))
                        .child(Self::camera_button("zoom-out", "Z  −".into(), CameraCommand::ZoomOut, false, cx))
                        .child(div().px_1().child(format!("{:.0}%", lens.zoom() * 100.)))
                        .child(Self::camera_button("zoom-in", "X  +".into(), CameraCommand::ZoomIn, false, cx))
                        .child(Self::camera_button("clip", format!("L   Clip  {near}–{far}"), CameraCommand::ToggleClip, near != 0.1, cx))
                        .child(Self::camera_button("lens-reset", "F   Reset".into(), CameraCommand::Reset, false, cx))),
            )
            .child(
                div().flex().flex_wrap().items_center().justify_between().gap_1().text_sm()
                    .child(div().flex().flex_wrap().items_center().gap_1()
                        .child(div().mr_2().text_color(rgb(0xffaf7b)).child("M   Move"))
                        .children(MovementMode::ALL.into_iter().map(|mode| {
                            let selected = movement == mode;
                            div().id(mode.label()).px_3().py_1().cursor_pointer()
                                .bg(rgb(if selected { 0x8a4830 } else { 0x24333f }))
                                .hover(|style| style.text_color(rgb(0xffffff)).underline())
                                .child(mode.label())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.runtime.set_movement_mode(mode);
                                    this.focus.focus(window);
                                    this.sync_input_focus(window);
                                    cx.notify();
                                }))
                        })))
                    .child(match movement {
                        MovementMode::XZ => "WASD   Ground     ·     H   Home",
                        MovementMode::XY => "WASD   Side plane     ·     H   Home",
                        MovementMode::Incline => "A D   Across     ·     W S   Slope     ·     H   Home",
                        MovementMode::Free3D => "WASD   Move     ·     U J   Up / down     ·     H   Home",
                    })
                    .child(div().text_color(rgb(0xffaf7b)).child(
                        self.runtime.player_position().map_or_else(|| "Player unavailable".to_string(),
                            |[x, y, z]| format!("X  {x:.2}     Y  {y:.2}     Z  {z:.2}"))
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .gap_4()
                    .min_h_0()
                    .child(
                        div()
                            .id("preview-controls")
                            .overflow_y_scroll()
                            .w(px(220.))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_3()
                            .text_sm()
                            .bg(rgb(0x192531))
                            .child("VIEWPORT")
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .text_sm()
                                    .child(
                                        div()
                                            .id("preview-scene")
                                            .flex_1()
                                            .p_2()
                                            .cursor_pointer()
                                            .bg(rgb(if self.mode == PreviewMode::Scene {
                                                0x356778
                                            } else {
                                                0x24333f
                                            }))
                                            .child("3D preview")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.set_mode(PreviewMode::Scene, window, cx)
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("preview-pixel")
                                            .flex_1()
                                            .p_2()
                                            .cursor_pointer()
                                            .bg(rgb(if self.mode == PreviewMode::Pixel {
                                                0x356778
                                            } else {
                                                0x24333f
                                            }))
                                            .child("Pixel")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.set_mode(PreviewMode::Pixel, window, cx)
                                            })),
                                    ),
                            )
                            .child(format!(
                                "{}×{} → {}×{}",
                                visible.0, visible.1, self.image_size.0, self.image_size.1
                            ))
                            .child(div().mt_2().text_color(rgb(0x86b8ba)).child("CAMERA"))
                            .child(match lens.rig {
                                CameraRig::TopDown | CameraRig::Side => "Fixed view   ·   Z / X zoom",
                                CameraRig::Orbit => "Drag or arrows   Orbit",
                                _ => "Drag or arrows   Look",
                            })
                            .child("C   Orbit / top down")
                            .child("P   Pixel / 3D   ·   G   320 / 640")
                            .child(match lens.rig {
                                CameraRig::FirstPerson | CameraRig::ThirdPerson => if scenario == Scenario::Classic { "Follow   ·   Orange box" } else { "Follow   ·   Pilot" },
                                CameraRig::Orbit => "Space   Auto-orbit",
                                _ => "O   Switch projection",
                            })
                            .child(
                                div()
                                    .id("pause-orbit")
                                    .p_2()
                                    .bg(rgb(0x284653))
                                    .cursor_pointer()
                                    .child(if lens.rig != CameraRig::Orbit {
                                        "Return to orbit"
                                    } else if self.runtime.app.world().resource::<crate::runtime::Orbit>().paused {
                                        "Resume orbit"
                                    } else {
                                        "Pause orbit"
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if this.runtime.lens().rig == CameraRig::Orbit {
                                            this.runtime.toggle_orbit();
                                        } else {
                                            this.runtime.control_camera(CameraCommand::Select(CameraRig::Orbit));
                                        }
                                        this.focus.focus(window);
                                        this.sync_input_focus(window);
                                        cx.notify();
                                    })),
                            )
                            .child(div().mt_2().text_color(rgb(0x86b8ba)).child("SIMULATION"))
                            .child(div().text_color(rgb(0xffaf7b)).child(if scenario == Scenario::Classic {
                                "E   Lift / lower orange box"
                            } else {
                                "E   Lift / lower pilot"
                            }))
                            .child("K   Pause / resume")
                            .child("N   Single step")
                            .child("1 / 2 / 3   0.5× / 1× / 2×")
                            .child(div().mt_2().text_color(rgb(0x86b8ba)).child("WINDOW"))
                            .child("Esc   Unfocus    ·    Q   Close"),
                    )
                    .child(
                        div()
                            .id("viewport")
                            .relative()
                            .child(gpui::canvas(move |bounds, window, _| {
                                let scale = window.scale_factor();
                                area.set(((f32::from(bounds.size.width)*scale).floor() as u32,
                                    (f32::from(bounds.size.height)*scale).floor() as u32));
                            }, |_,_,_,_| {}).absolute().size_full())
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .overflow_hidden()
                            .bg(rgb(0x080e16))
                            .track_focus(&self.focus)
                            .on_key_down(cx.listener(Self::key_down))
                            .on_key_up(cx.listener(Self::key_up))
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                            .on_mouse_down_out(cx.listener(|this, _, window, _| {
                                if this.focus.is_focused(window) {
                                    window.blur();
                                    this.sync_input_focus(window);
                                }
                            }))
                            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
                            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
                            .children(self.image.clone().map(|image| {
                                img(image).absolute().left(px(left as f32 / scale)).top(px(top as f32 / scale)).w(px(self.image_size.0 as f32 / scale)).h(px(self
                                    .image_size
                                    .1
                                    as f32
                                    / scale))
                            })),
                    ),
            )
            .child(
                div().flex().flex_wrap().items_center().justify_between().text_sm()
                    .child(div().text_color(rgb(if self.reload_status.contains("Kept") || self.reload_status.contains("failed"){0xffaf7b}else{0x86dabe})).child(self.reload_status.clone()))
                    .child(self.runtime.status())
                    .child(div().text_color(rgb(if self.input_focused { 0x86dabe } else { 0xffaf7b }))
                        .child(if self.input_focused { "Input active" } else { "Click viewport to focus" })),
            )
    }
}

impl Drop for Preview {
    /// GPUI 釋放預覽時輸出玩家位置與量測，不等待 GPU 或背景工作。
    fn drop(&mut self) {
        println!(
            "{}",
            serde_json::json!({"mode":"editor","baseline":self.metrics.baseline, "adapter":self.renderer.info,
                "capabilities":self.renderer.capability_report(),
                "resolution":[self.renderer.width,self.renderer.height],"submitted_frames":self.renderer.frame_id,
                "pixel_resolution":self.runtime.pixel_size(self.pixel_size),"profile":self.runtime.profile_label(),"preview_mode":self.mode.label(),"mode_switches":self.mode_switches,
                "last_displayed_frame":self.last_pixels.as_ref().map(|frame| frame.id),
                "render_revision":self.revision,"runtime_status":self.runtime.status(),"player_position":self.runtime.player_position(),"metrics":self.metrics.report()})
        );
    }
}

/// Convert RGBA to GPUI's BGRA image and nearest-expand to physical display pixels.
fn make_image(frame: &Frame, target: (u32, u32)) -> anyhow::Result<Arc<RenderImage>> {
    let bytes = frame.bgra(target)?;
    let pixels = image::RgbaImage::from_raw(target.0, target.1, bytes).unwrap();
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

/// 映射 GPUI 鏡頭、移動、回到起點及互動按鍵，按放共用同一路徑。
fn action_key(key: &str) -> Option<HostKey> {
    match key {
        "left" => Some(HostKey::ArrowLeft),
        "right" => Some(HostKey::ArrowRight),
        "up" => Some(HostKey::ArrowUp),
        "down" => Some(HostKey::ArrowDown),
        "w" => Some(HostKey::KeyW),
        "a" => Some(HostKey::KeyA),
        "s" => Some(HostKey::KeyS),
        "d" => Some(HostKey::KeyD),
        "u" => Some(HostKey::KeyU),
        "j" => Some(HostKey::KeyJ),
        "h" => Some(HostKey::KeyH),
        "e" => Some(HostKey::KeyE),
        "c" => Some(HostKey::KeyC),
        _ => None,
    }
}

/// Create the GPU before opening GPUI, run the native event loop, and return any host failure.
pub fn run(backend: &str, width: u32, height: u32, seconds: u64) -> anyhow::Result<()> {
    let runtime = Runtime::try_new()?;
    let instance = instance(backend)?;
    let renderer = pollster::block_on(Renderer::new(&instance, None, width, height))?;
    println!("Adapter: {}", renderer.info);
    let failure = Arc::new(Mutex::new(None));
    let callback_failure = failure.clone();
    Application::new().run(move |cx: &mut App| {
        if seconds > 0 {
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(seconds))
                    .await;
                let _ = cx.update(|cx| cx.quit());
            })
            .detach();
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(
            None,
            if Metrics::for_host().baseline {
                size(px(1570.), px(1010.))
            } else {
                size(px(1100.), px(740.))
            },
            cx,
        );
        let startup_failure = callback_failure.clone();
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(420.), px(300.))),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("RitaEngine | Pixel Room");
                cx.new(|cx| Preview::new(runtime, renderer, seconds, callback_failure, window, cx))
            },
        );
        if let Err(error) = result {
            *startup_failure.lock().unwrap() = Some(format!("GPUI open failed: {error}"));
            cx.quit();
        }
        cx.activate(true);
    });
    if let Some(error) = failure.lock().unwrap().take() {
        anyhow::bail!("{error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::PreviewMode;

    /// 兩種 profile 共用顯示矩形，Scene 按實體尺寸重畫，無面積時不送幀。
    #[test]
    fn preview_resolution_policy() {
        for pixel in [(320, 180), (640, 360)] {
            for area in [(640, 360), (960, 540), (2560, 1440), (319, 179)] {
                let scene = PreviewMode::Scene.plan(pixel, area).unwrap();
                let low = PreviewMode::Pixel.plan(pixel, area).unwrap();
                assert_eq!(scene.source, low.display);
                assert_eq!(low.source, pixel);
                assert_eq!(scene.origin, low.origin);
            }
            assert!(PreviewMode::Scene.plan(pixel, (0, 0)).is_none());
        }
    }
}
