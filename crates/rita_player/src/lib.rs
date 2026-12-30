//! winit owns the standalone event loop; the same renderer is used by GPUI.

mod bundle;
mod storage;

use rita_demo::{
    assets::{BUNDLED_MATERIALS, BUNDLED_ROOM, BUNDLED_SCENE, ROOM_KEY, SCENE_KEY},
    metrics::Metrics,
    runtime::{CameraCommand, Runtime, SimulationCommand},
};
use rita_platform::{
    AssetRead, Capabilities, HostEvent, HostKey, HostMouseButton, PlatformServices,
};
use rita_render::quality::{TargetClass, TargetProfile};
use rita_render::viewport::{PreviewMode, SafeArea, ViewportPlan};
use rita_render_wgpu::{Renderer, instance};
use std::{
    io,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

/// 桌面展示版隨執行檔攜帶遊戲資產。
struct DesktopServices(Option<storage::DesktopStorage>, &'static [u8]);

impl PlatformServices for DesktopServices {
    /// 只在 host 有使用者目錄時提供儲存，不回退到工作目錄。
    fn storage(&self) -> io::Result<&dyn rita_platform::Storage> {
        self.0
            .as_ref()
            .map(|s| s as &dyn rita_platform::Storage)
            .ok_or_else(|| io::ErrorKind::Unsupported.into())
    }

    /// 宣告此版本提供區分大小寫的具名讀取。
    fn capabilities(&self) -> Capabilities {
        Capabilities { read_assets: true }
    }

    /// 依精確鍵回傳內建速度設定、場景、材質庫或已烘製的 RTX1，找不到時傳遞缺檔結果。
    fn read_asset<'a>(&'a self, key: &'a str) -> AssetRead<'a> {
        Box::pin(async move {
            match key {
                ROOM_KEY => Ok(BUNDLED_ROOM.to_vec()),
                SCENE_KEY => Ok(BUNDLED_SCENE.to_vec()),
                "pixel.material" => Ok(BUNDLED_MATERIALS.to_vec()),
                "tiles.png" => Ok(self.1.to_vec()),
                _ => Err(io::Error::new(io::ErrorKind::NotFound, key.to_owned())),
            }
        })
    }
}

struct Host {
    assets: bundle::Bundle,
    profile: TargetProfile,
    insets: [f64; 4],
    last_view: Option<(f64, ViewportPlan)>,
    peak_pixel_bytes: u64,
    mode: PreviewMode,
    backend: String,
    width: u32,
    height: u32,
    seconds: u64,
    timed_exit: bool,
    scene_frames: u64,
    window: Option<Arc<Window>>,
    instance: Option<wgpu::Instance>,
    surface: Option<wgpu::Surface<'static>>,
    renderer: Option<Renderer>,
    config: Option<wgpu::SurfaceConfiguration>,
    runtime: Runtime,
    start: Instant,
    last: Instant,
    metrics: Metrics,
    failure: Option<String>,
    recreate_once: bool,
    recreated_after: Option<u64>,
    zero_size: bool,
    suspended: bool,
    focused: bool,
    cursor_position: Option<PhysicalPosition<f64>>,
}

impl Host {
    /// Initialize a native window and a surface-compatible wgpu renderer once resumed.
    fn initialize(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        if let Some(window) = &self.window {
            if self.surface.is_none() {
                let size = window.inner_size();
                self.update_surface(size.width, size.height, false)?;
                self.last = Instant::now();
            }
            return Ok(());
        }
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("RitaEngine Player | wgpu direct surface")
                    .with_inner_size(if self.metrics.baseline {
                        winit::dpi::Size::Physical(winit::dpi::PhysicalSize::new(1280, 720))
                    } else {
                        winit::dpi::Size::Logical(winit::dpi::LogicalSize::new(960.0, 600.0))
                    }),
            )?,
        );
        let instance = instance(&self.backend)?;
        let surface = instance.create_surface(window.clone())?;
        let renderer = pollster::block_on(Renderer::new_with_assets(
            &instance,
            Some(&surface),
            self.width,
            self.height,
            std::env::var("RITA_DISABLE_TIMESTAMPS").as_deref() != Ok("1"),
            self.assets.shaders,
            rita_render::cooked::unpack(self.assets.tiles).is_some_and(|tex| tex.bc1.is_some()),
        ))?;
        let size = window.inner_size();
        println!("Adapter: {}", renderer.info);
        self.window = Some(window);
        self.instance = Some(instance);
        self.surface = Some(surface);
        self.renderer = Some(renderer);
        self.update_surface(size.width, size.height, false)?;
        self.last = Instant::now();
        self.start = self.last;
        Ok(())
    }

    /// Re-negotiate on resize or resume. Drop the old native surface before creating its replacement.
    fn update_surface(&mut self, width: u32, height: u32, replace: bool) -> anyhow::Result<()> {
        self.zero_size = width == 0 || height == 0;
        self.config = None;
        self.last_view = None;
        let renderer = self.renderer.as_mut().unwrap();
        if replace || self.zero_size || self.suspended {
            self.surface = None;
            renderer.release_surface();
        }
        if self.zero_size || self.suspended {
            return Ok(());
        }
        if self.surface.is_none() {
            self.surface = Some(
                self.instance
                    .as_ref()
                    .unwrap()
                    .create_surface(self.window.as_ref().unwrap().clone())?,
            );
        }
        let config = renderer.configure_surface(self.surface.as_ref().unwrap(), width, height)?;
        println!(
            "SURFACE {}x{} {}",
            width,
            height,
            renderer.capability_report()
        );
        self.config = Some(config);
        Ok(())
    }

    /// 略過不可見目標，恢復變更或失效的 surface，只在實際呈現請求後統計有效場景幀。
    fn redraw(&mut self) -> anyhow::Result<()> {
        if self.zero_size || self.suspended {
            self.last = Instant::now();
            return Ok(());
        }
        // Exercise the Lost recovery path once after a genuine present, without simulating device loss.
        if self.recreate_once && self.recreated_after.is_none() && self.scene_frames > 0 {
            let size = self.window.as_ref().unwrap().inner_size();
            self.update_surface(size.width, size.height, true)?;
            if self.config.is_some() {
                self.recreated_after = Some(self.scene_frames);
            }
            return Ok(());
        }
        let start = Instant::now();
        let elapsed = start.duration_since(self.last);
        self.last = start;
        self.runtime.update(elapsed);
        self.metrics
            .begin_sample(&mut self.runtime, start - self.start);
        let updated = Instant::now();
        let renderer = self.renderer.as_mut().unwrap();
        let surface = self.surface.as_ref().unwrap();
        let config = self.config.as_ref().unwrap();
        let pixel = self.runtime.pixel_size((self.width, self.height));
        let scale = self.window.as_ref().unwrap().scale_factor();
        let Some(plan) = SafeArea::from_insets((config.width, config.height), scale, self.insets)
            .and_then(|area| area.plan(self.mode, pixel))
        else {
            self.last_view = None;
            return Ok(());
        };
        let snapshot = self
            .runtime
            .render_viewport(pixel.0 as f32 / pixel.1 as f32, plan);
        let raster = snapshot.grid.map_or(plan.source, |grid| grid.raster_size());
        if renderer.resize_targets(raster.0, raster.1)? {
            println!(
                "PREVIEW {} render={:?} display={:?}",
                self.mode.label(),
                raster,
                plan.display
            );
        }
        let acquire_start = Instant::now();
        let (frame, suboptimal) = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            status
            @ (wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost) => {
                let size = self.window.as_ref().unwrap().inner_size();
                return self.update_surface(
                    size.width,
                    size.height,
                    matches!(status, wgpu::CurrentSurfaceTexture::Lost),
                );
            }
            wgpu::CurrentSurfaceTexture::Validation => anyhow::bail!("surface validation failure"),
        };
        let acquired = Instant::now();
        let view = frame.texture.create_view(&Default::default());
        renderer.submit(
            &snapshot,
            Some((&view, plan)),
            self.mode == PreviewMode::Pixel,
        )?;
        self.window.as_ref().unwrap().pre_present_notify();
        drop(view);
        renderer.queue.present(frame);
        let presented = Instant::now();
        self.last_view = Some((scale, plan));
        if plan.mode == PreviewMode::Pixel {
            self.peak_pixel_bytes = self.peak_pixel_bytes.max(renderer.target_bytes());
        }
        let stats = renderer.cache_stats();
        if stats.objects > stats.culled
            && self.runtime.settings_loaded()
            && self.runtime.scene_diagnostics.is_empty()
            && self.runtime.player_position().is_some()
        {
            self.scene_frames += 1;
        }
        if self.metrics.baseline {
            let stats = renderer.cache_stats();
            let (slots, pending) = renderer.bridge_slots();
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
        if let Some(frame) = renderer.take_frame()? {
            if let Some(gpu) = frame.gpu_frame_ms {
                self.metrics.record("gpu_frame_ms", gpu);
            }
            if let Some(gpu) = frame.gpu_ms {
                self.metrics.record("gpu_room_ms", gpu);
            }
            self.metrics.record("readback_ms", frame.readback_ms);
        }
        if self.start.elapsed() > Duration::from_secs(1) {
            for (name, interval) in [
                ("runtime_update_ms", updated - start),
                ("extract_resize_acquire_ms", acquired - updated),
                ("surface_acquire_ms", acquired - acquire_start),
                ("encode_submit_present_ms", presented - acquired),
                ("post_present_poll_ms", presented.elapsed()),
            ] {
                self.metrics.record(name, interval.as_secs_f64() * 1000.0);
            }
            self.metrics
                .record("host_interval_ms", elapsed.as_secs_f64() * 1000.0);
            self.metrics.record(
                "cpu_update_render_present_ms",
                start.elapsed().as_secs_f64() * 1000.0,
            );
        }
        if suboptimal {
            let size = self.window.as_ref().unwrap().inner_size();
            self.update_surface(size.width, size.height, false)?;
        }
        Ok(())
    }

    /// Store errors and leave the loop so CLI callers receive a nonzero exit code.
    fn fail(&mut self, error: anyhow::Error, event_loop: &ActiveEventLoop) {
        self.failure = Some(format!("{error:#}"));
        event_loop.exit();
    }

    /// 同步視窗焦點並清除舊游標起點，避免恢復焦點時重用位移。
    fn set_input_focus(&mut self, focused: bool) {
        self.focused = focused;
        self.cursor_position = None;
        self.runtime.app.handle_event(if focused {
            HostEvent::FocusGained
        } else {
            HostEvent::FocusLost
        });
    }
}

impl ApplicationHandler for Host {
    /// Create platform/GPU resources only after the platform says the app is resumed.
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.suspended = false;
        self.runtime.app.handle_event(HostEvent::Resumed);
        if let Err(error) = self.initialize(event_loop) {
            self.fail(error, event_loop);
        } else if let Some(window) = &self.window {
            self.set_input_focus(window.has_focus());
        }
    }

    /// Stop scheduling redraws and release input until this desktop host resumes.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.suspended = true;
        self.last_view = None;
        self.config = None;
        self.surface = None;
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.release_surface();
        }
        self.set_input_focus(false);
        self.runtime.app.handle_event(HostEvent::Suspended);
    }

    /// 將焦點、鍵盤及滑鼠事件轉為共用主機事件，並處理玩家移動、情境與模式切換、視窗、相機鏡頭、檢視模式及時間快捷鍵。
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // winit 在 exit 後仍可能送出已排隊的 Resized。初始化或重建失敗時不再使用未完成的 surface。
        if self.failure.is_some() || self.window.as_ref().is_none_or(|window| window.id() != id) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Err(error) = self.update_surface(size.width, size.height, false) {
                    self.fail(error, event_loop);
                    return;
                }
                println!("RESIZE {}x{}", size.width, size.height);
            }
            WindowEvent::Focused(focused) => {
                self.set_input_focus(focused && !self.suspended);
                if !focused {
                    println!("FOCUS released");
                }
            }
            WindowEvent::CursorMoved { position, .. } if self.focused => {
                if let Some(previous) = self.cursor_position.replace(position) {
                    let scale = self.window.as_ref().unwrap().scale_factor();
                    self.runtime.app.handle_event(HostEvent::MouseMotion {
                        dx: ((position.x - previous.x) / scale) as f32,
                        dy: ((position.y - previous.y) / scale) as f32,
                    });
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor_position = None;
                self.runtime.app.handle_event(HostEvent::MouseButton {
                    button: HostMouseButton::Left,
                    pressed: false,
                });
            }
            WindowEvent::ScaleFactorChanged { .. } => self.cursor_position = None,
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if self.focused => {
                self.runtime.app.handle_event(HostEvent::MouseButton {
                    button: HostMouseButton::Left,
                    pressed: state == ElementState::Pressed,
                });
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } if self.focused && !is_synthetic && !event.repeat => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let key = match code {
                        KeyCode::ArrowLeft => Some(HostKey::ArrowLeft),
                        KeyCode::ArrowRight => Some(HostKey::ArrowRight),
                        KeyCode::ArrowUp => Some(HostKey::ArrowUp),
                        KeyCode::ArrowDown => Some(HostKey::ArrowDown),
                        KeyCode::KeyW => Some(HostKey::KeyW),
                        KeyCode::KeyA => Some(HostKey::KeyA),
                        KeyCode::KeyS => Some(HostKey::KeyS),
                        KeyCode::KeyD => Some(HostKey::KeyD),
                        KeyCode::KeyU => Some(HostKey::KeyU),
                        KeyCode::KeyJ => Some(HostKey::KeyJ),
                        KeyCode::KeyH => Some(HostKey::KeyH),
                        KeyCode::KeyE => Some(HostKey::KeyE),
                        KeyCode::KeyC => Some(HostKey::KeyC),
                        _ => None,
                    };
                    if let Some(key) = key {
                        self.runtime.app.handle_event(HostEvent::Key {
                            key,
                            pressed: event.state == ElementState::Pressed,
                        });
                    }
                    if event.state == ElementState::Pressed {
                        match code {
                            KeyCode::KeyP => self.mode = self.mode.toggle(),
                            KeyCode::KeyG => {
                                self.runtime.toggle_resolution((self.width, self.height))
                            }
                            KeyCode::KeyT => {
                                self.runtime.cycle_profile();
                                if let Some(window) = &self.window {
                                    window.set_title(&format!(
                                        "RitaEngine Player | {}",
                                        self.runtime.profile_label()
                                    ));
                                }
                            }
                            KeyCode::KeyB => self.runtime.cycle_scenario(),
                            KeyCode::KeyM => self.runtime.cycle_movement(),
                            KeyCode::KeyR => self.runtime.control_camera(CameraCommand::Cycle),
                            KeyCode::KeyO => {
                                self.runtime.control_camera(CameraCommand::ToggleProjection)
                            }
                            KeyCode::KeyZ => self.runtime.control_camera(CameraCommand::ZoomOut),
                            KeyCode::KeyX => self.runtime.control_camera(CameraCommand::ZoomIn),
                            KeyCode::KeyL => self.runtime.control_camera(CameraCommand::ToggleClip),
                            KeyCode::KeyF => self.runtime.control_camera(CameraCommand::Reset),
                            KeyCode::KeyV => {
                                self.runtime.debug_view = self.runtime.debug_view.cycle()
                            }
                            KeyCode::Space => self.runtime.toggle_orbit(),
                            KeyCode::KeyK => self
                                .runtime
                                .app
                                .control_time(SimulationCommand::TogglePause),
                            KeyCode::KeyN => self.runtime.app.control_time(SimulationCommand::Step),
                            KeyCode::Digit1 => {
                                self.runtime.app.control_time(SimulationCommand::HalfSpeed)
                            }
                            KeyCode::Digit2 => self
                                .runtime
                                .app
                                .control_time(SimulationCommand::NormalSpeed),
                            KeyCode::Digit3 => self
                                .runtime
                                .app
                                .control_time(SimulationCommand::DoubleSpeed),
                            KeyCode::Escape => event_loop.exit(),
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.redraw() {
                    self.fail(error, event_loop);
                }
            }
            _ => {}
        }
    }

    /// Pace presentation at the preselected rate without changing fixed simulation ticks.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.seconds > 0 && self.start.elapsed() >= Duration::from_secs(self.seconds) {
            self.timed_exit = true;
            event_loop.exit();
            return;
        }
        if self.suspended {
            let flow = if self.seconds == 0 {
                ControlFlow::Wait
            } else {
                self.start
                    .checked_add(Duration::from_secs(self.seconds))
                    .map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
            };
            event_loop.set_control_flow(flow);
            return;
        }
        let next = self.last + self.profile.frame_interval();
        if Instant::now() >= next
            && let Some(window) = &self.window
        {
            window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            next.max(Instant::now() + Duration::from_millis(1)),
        ));
    }
}

/// 執行獨立視窗，輸出啟停、固定更新、載入、有效場景幀與玩家量測，並傳遞渲染錯誤。
pub fn run(backend: &str, width: u32, height: u32, seconds: u64) -> anyhow::Result<()> {
    let native = if cfg!(any(target_os = "ios", target_os = "android")) {
        TargetClass::Mobile
    } else if cfg!(target_arch = "x86") {
        TargetClass::X86
    } else {
        TargetClass::Desktop
    };
    let requested = std::env::var("RITA_TARGET_PROFILE").ok();
    let profile = TargetProfile::select(native, requested.as_deref())
        .ok_or_else(|| anyhow::anyhow!("unknown RITA_TARGET_PROFILE {requested:?}"))?;
    let insets: [f64; 4] = match std::env::var("RITA_SAFE_INSETS") {
        Ok(value) => serde_json::from_str(&value).map_err(|e| {
            anyhow::anyhow!("invalid RITA_SAFE_INSETS [left,top,right,bottom]: {e}")
        })?,
        Err(std::env::VarError::NotPresent) => [0.; 4],
        Err(error) => return Err(error.into()),
    };
    anyhow::ensure!(
        insets.iter().all(|x| x.is_finite() && *x >= 0.),
        "invalid RITA_SAFE_INSETS"
    );
    let assets = bundle::bundle(backend)?;
    let tiles = assets.tiles;
    let mut host = Host {
        assets,
        profile,
        insets,
        last_view: None,
        peak_pixel_bytes: 0,
        mode: PreviewMode::Pixel,
        backend: backend.into(),
        width,
        height,
        seconds,
        timed_exit: false,
        scene_frames: 0,
        window: None,
        instance: None,
        surface: None,
        renderer: None,
        config: None,
        runtime: Runtime::with_platform_services(Arc::new(DesktopServices(
            storage::DesktopStorage::for_user(),
            tiles,
        )))?,
        start: Instant::now(),
        last: Instant::now(),
        metrics: Metrics::for_host(),
        failure: None,
        recreate_once: std::env::var("RITA_RECREATE_SURFACE").as_deref() == Ok("1"),
        recreated_after: None,
        zero_size: false,
        suspended: false,
        focused: false,
        cursor_position: None,
    };
    EventLoop::new()?.run_app(&mut host)?;
    println!(
        "{}",
        serde_json::json!({"mode":"window","baseline":host.metrics.baseline, "backend":backend,"resolution":[host.width,host.height], "preview_mode":host.mode.label(),"render_size":host.renderer.as_ref().map(|r| [r.width,r.height]),
            "target_profile":{"version":1,"name":profile.name,"native_class":profile.class==native,
                "render_fps":profile.render_fps,"p95_ms":profile.p95_ms,"p99_ms":profile.p99_ms,
                "process_mib":profile.process_mib,"thermal_minutes":profile.thermal_minutes,
                "pixel_bytes":profile.pixel_bytes,"peak_pixel_bytes":host.peak_pixel_bytes},
            "viewport":host.last_view.map(|(scale,plan)|serde_json::json!({
                "scale":scale,"logical_insets":insets,"origin":plan.origin,"display":plan.display,
                "surface":host.config.as_ref().map(|c|[c.width,c.height])
            })),
            "capabilities":host.renderer.as_ref().map(Renderer::capability_report),
            "render_package":{"key":host.assets.key,"manifest":serde_json::from_str::<serde_json::Value>(host.assets.manifest)?},
            "scene_frames_after_recreation":host.recreated_after.map(|before|host.scene_frames-before),
            "timed_exit":host.timed_exit, "scene_frames":host.scene_frames,
            "fixed_ticks":host.runtime.app.world().resource::<rita_demo::runtime::Orbit>().ticks,
            "scene_nodes":host.runtime.scene_objects, "scene_issues":host.runtime.scene_diagnostics.len(),
            "scenario":host.runtime.scenario().label(), "settings_loaded":host.runtime.settings_loaded(),
            "submitted_frames":host.renderer.as_ref().map(|r| r.frame_id),"runtime_status":host.runtime.status(),"player_position":host.runtime.player_position(),"metrics":host.metrics.report()})
    );
    if let Some(error) = host.failure {
        anyhow::bail!("{error}");
    }
    if let Some(renderer) = &host.renderer {
        renderer.check_errors()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 桌面展示服務只發佈正式房間，大小寫錯誤與實驗用檔案應回報缺檔。
    #[test]
    fn desktop_bundle_resolves_only_exact_game_keys() {
        let tiles = bundle::bundle(rita_render_wgpu::BACKENDS[0].0)
            .unwrap()
            .tiles;
        let host: &dyn PlatformServices = &DesktopServices(None, tiles);
        assert!(matches!(host.storage(), Err(e) if e.kind() == io::ErrorKind::Unsupported));
        assert!(host.capabilities().read_assets);
        assert_eq!(
            pollster::block_on(host.read_asset(ROOM_KEY)).unwrap(),
            BUNDLED_ROOM
        );
        for (key, expected) in [
            (SCENE_KEY, BUNDLED_SCENE),
            ("pixel.material", BUNDLED_MATERIALS),
            ("tiles.png", tiles),
        ] {
            assert_eq!(pollster::block_on(host.read_asset(key)).unwrap(), expected);
        }
        for missing in [
            "Valid.room",
            "invalid.room",
            "../valid.room",
            "Tiles.png",
            "../pixel.scene",
        ] {
            assert_eq!(
                pollster::block_on(host.read_asset(missing))
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::NotFound
            );
        }
    }
}
