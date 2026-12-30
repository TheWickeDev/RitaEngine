//! One GPUI window, one active project and at most one pending open/reload.
mod inspector;
mod panels;
mod play;
mod tree;
use crate::{
    project::{
        Project,
        commands::{Direction, EditorCommand, Transaction},
    },
    viewport::{
        Gesture, Stage, Viewport,
        gizmo::{Options, Tool},
    },
};
use anyhow::{Result, ensure};
use bevy_math::Vec2;
use gpui::{
    App, Application, Bounds, Context, FocusHandle, KeyDownEvent, PathPromptOptions, RenderImage,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui::{MouseButton, MouseMoveEvent};
use rita_render::viewport::PreviewMode;
use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};
use tree::{TreeAction, TreeMode};

#[derive(Clone, Copy, PartialEq)]
enum Selection {
    Node(u128),
    File(usize),
}

#[derive(Default)]
struct Report {
    error: Option<String>,
    latest: Option<serde_json::Value>,
    step: u8,
}

struct Shell {
    game: Option<play::Game>,
    project: Project,
    view: Viewport,
    stage: Rc<Cell<Stage>>,
    image: Option<Arc<RenderImage>>,
    selected: Selection,
    draft: Option<inspector::Draft>,
    expanded: std::collections::HashSet<u128>,
    tree_mode: TreeMode,
    tree_scroll: gpui::ScrollHandle,
    scroll_to_pick: bool,
    settled: bool,
    focus: FocusHandle,
    log: Vec<(bool, String)>,
    busy: bool,
    backend: Option<String>,
    generation: u64,
    report: Arc<Mutex<Report>>,
    smoke: bool,
    step: u8,
}

impl Shell {
    /// Choose the first visible surface, or the first authored node if every layer is hidden.
    fn initial(project: &Project) -> Selection {
        let nodes = project.snapshot().nodes;
        Selection::Node(
            nodes
                .iter()
                .find(|n| n.layers & project.settings.layers != 0)
                .unwrap_or(&nodes[0])
                .object
                .id,
        )
    }

    /// Keep a bounded, newest-last console. Mirror errors to stderr for unattended runs.
    fn message(&mut self, error: bool, text: String) {
        if error {
            eprintln!("{text}")
        }
        if self.log.len() == 64 {
            self.log.remove(0);
        }
        self.log.push((error, text));
    }

    /// 將按鈕繪製時的目標和版本固定在交易內，不在回呼重新解讀目前選取。
    fn nudge(&self, index: usize, axis: usize, delta: f32) -> Transaction {
        let snapshot = self.project.snapshot();
        let node = &snapshot.nodes[index];
        let mut position = node.local.translation.to_array();
        position[axis] += delta;
        Transaction {
            transaction_id: format!("ui-{}-{}", self.generation, snapshot.revision),
            source: snapshot.source.to_owned(),
            expected_revision: snapshot.revision,
            commands: vec![EditorCommand {
                target: format!("{:032x}", node.object.id),
                component: "rita.transform".into(),
                field: "translation".into(),
                value: serde_json::json!(position),
            }],
        }
    }

    /// 用與 CLI 相同的處理器提交，過期事件及驗證錯誤留在 Console。
    fn submit(&mut self, generation: u64, tx: &Transaction, cx: &mut Context<Self>) {
        if self.busy || self.game.is_some() || generation != self.generation {
            self.message(true, "Project changed or loading, try again".into());
        } else {
            match self.project.transact(tx, true) {
                Ok(result) => self.message(
                    false,
                    format!(
                        "{}   ·   revision {}   ·   session only",
                        result.transaction_id, result.revision
                    ),
                ),
                Err(error) => self.message(true, format!("Edit rejected   ·   {error:#}")),
            }
        }
        cx.notify();
    }

    /// 文字草稿和拖曳由各自的輸入流程擁有，先結束它們才接受歷史操作。
    fn history_ready(&self) -> bool {
        self.game.is_none()
            && !self.busy
            && self.draft.is_none()
            && self.view.tools.status().is_none()
            && self.tree_mode == TreeMode::Browse
    }

    /// 核對按鈕或按鍵的版本，成功後撤回過期選取意圖，依穩定 ID 重建樹的焦點。
    fn restore_history(
        &mut self,
        direction: Direction,
        generation: u64,
        revision: u64,
        cx: &mut Context<Self>,
    ) {
        if !self.history_ready() || generation != self.generation {
            return;
        }
        let source = self.project.snapshot().source.to_owned();
        match self.project.restore(direction, &source, revision) {
            Ok(receipt) => {
                self.view.cancel_input();
                let desired = match self.selected {
                    Selection::Node(id) => Some(id),
                    Selection::File(_) => None,
                };
                self.reveal(desired);
                self.scroll_to_pick = true;
                self.message(
                    false,
                    format!(
                        "{direction:?} {}   ·   revision {}   ·   session only",
                        receipt.transaction_id, receipt.revision
                    ),
                );
            }
            Err(error) => self.message(true, format!("{direction:?} rejected   ·   {error:#}")),
        }
        cx.notify();
    }

    /// 明確要求時將目前工作階段另存為新檔，保持原本專案入口。
    fn save_copy(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.game.is_some() {
            return;
        }
        let stem = self
            .project
            .settings
            .scene
            .rsplit('/')
            .next()
            .unwrap()
            .trim_end_matches(".scene");
        let name = format!("{stem}-r{}.scene", self.project.snapshot().revision);
        match self.project.save_as(&name) {
            Ok(_) => self.message(false, format!("Saved {name} beside source scene")),
            Err(error) => self.message(true, format!("Save failed   ·   {error:#}")),
        }
        cx.notify();
    }

    /// Prepare a whole project and its renderer off the UI thread before replacing either.
    fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.busy || self.game.is_some() {
            return;
        }
        self.view.cancel_input();
        self.busy = true;
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_executor().spawn(async move {
            let project = Project::open(&path, backend.as_deref())?;
            let view = Viewport::new(&project)?;
            Ok::<_, anyhow::Error>((project, view))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok((project, view)) => {
                        this.expanded.clear();
                        this.tree_scroll = gpui::ScrollHandle::new();
                        this.generation += 1;
                        for warning in project.snapshot().diagnostics.iter().take(60) {
                            this.message(false, warning.clone());
                        }
                        this.project = project;
                        this.reveal(None);
                        this.view = view;
                        this.message(
                            false,
                            format!(
                                "Opened {}   ·   {} nodes",
                                this.project.settings.name,
                                this.project.snapshot().nodes.len()
                            ),
                        );
                    }
                    Err(e) => this.message(true, format!("Open failed   ·   {e:#}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Open a native file chooser. Cancellation leaves the current workspace untouched.
    fn choose(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.game.is_some() {
            return;
        }
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open .rita project".into()),
        });
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            this.load(path, cx)
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => this.message(true, "Project picker unavailable".into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 選取資產根內的模板或模型。模板走場景交易，模型背景解碼後只在原工作區發布。取消不改動專案。
    fn import_model(&mut self, cx: &mut Context<Self>) {
        if !self.history_ready() {
            return;
        }
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Add template .scene or import .gltf / .glb inside assets".into()),
        });
        let generation = self.generation;
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let Ok(job) = this.update(cx, |this, cx| {
                if generation != this.generation || !this.history_ready() {
                    return None;
                }
                let path = match answer {
                    Ok(Ok(Some(paths))) => paths.into_iter().next()?,
                    Ok(Ok(None)) => return None,
                    _ => {
                        this.message(true, "Model picker unavailable".into());
                        cx.notify();
                        return None;
                    }
                };
                let mut start = || -> Result<_> {
                    let root = this
                        .project
                        .path
                        .parent()
                        .unwrap()
                        .join(&this.project.settings.assets)
                        .canonicalize()?;
                    let key = path
                        .canonicalize()?
                        .strip_prefix(root)?
                        .to_str()
                        .ok_or_else(|| anyhow::anyhow!("invalid asset key"))?
                        .replace('\\', "/");
                    if key.ends_with(".scene") {
                        this.use_prefab(&key, None, "instantiate", None, cx);
                        return Ok(None);
                    }
                    this.project.begin_import(&key, None).map(Some)
                };
                let result = start();
                match result {
                    Ok(None) => None,
                    Ok(Some(job)) => {
                        this.busy = true;
                        this.view.cancel_input();
                        cx.notify();
                        Some(job)
                    }
                    Err(e) => {
                        this.message(true, format!("Import failed · {e:#}"));
                        cx.notify();
                        None
                    }
                }
            }) else {
                return;
            };
            let Some(job) = job else { return };
            let result = cx
                .background_executor()
                .spawn(async move { job.run() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                if this.generation == generation {
                    match result.and_then(|candidate| this.project.publish(candidate)) {
                        Ok(()) => {
                            this.generation += 1;
                            this.message(false, "Model catalog saved".into())
                        }
                        Err(e) => this.message(true, format!("Import failed · {e:#}")),
                    }
                }
                cx.notify()
            });
        })
        .detach();
    }

    /// 新增、換版或重設實例覆寫。只在同一版本提交成功後切換選取。
    fn use_prefab(
        &mut self,
        path: &str,
        root: Option<&str>,
        action: &str,
        revert: Option<serde_json::Value>,
        cx: &mut Context<Self>,
    ) {
        if !self.history_ready() {
            return;
        }
        match self.project.prefab_transaction(path, root, action) {
            Ok(mut tx) => {
                if let Some(key) = revert {
                    tx.commands[0].value["revert"] = key;
                }
                self.submit(self.generation, &tx, cx);
                if self.project.snapshot().revision > tx.expected_revision {
                    self.view.cancel_input();
                    self.reveal(u128::from_str_radix(&tx.commands[0].target, 16).ok());
                }
            }
            Err(e) => {
                self.message(true, format!("Prefab · {e:#}"));
                cx.notify()
            }
        }
    }

    /// 以目前選取指派子網格，或新增完整模型。成功才將焦點移到交易的首個目標。
    fn use_model(&mut self, guid: &str, assign: bool, cx: &mut Context<Self>) {
        if !self.history_ready() {
            return;
        }
        let target = match (assign, self.selected) {
            (false, _) => None,
            (true, Selection::Node(id)) => Some(id),
            _ => {
                self.message(true, "Select a node to assign a mesh".into());
                cx.notify();
                return;
            }
        };
        match self.project.model_transaction(guid, target) {
            Ok(tx) => {
                self.submit(self.generation, &tx, cx);
                if self.project.snapshot().revision > tx.expected_revision {
                    self.reveal(u128::from_str_radix(&tx.commands[0].target, 16).ok())
                }
            }
            Err(e) => {
                self.message(true, format!("{e:#}"));
                cx.notify()
            }
        }
    }

    /// Change preview settings in memory only, independently of project files.
    fn toggle_size(&mut self) {
        self.view.resolution = if self.view.resolution.0 == 320 {
            (640, 360)
        } else {
            (320, 180)
        };
    }

    /// 切換變換工具或座標時先取消舊把手與拾取。
    fn set_tools(&mut self, options: Options, cx: &mut Context<Self>) {
        self.view.cancel_input();
        self.view.tools.options = options;
        cx.notify();
    }

    /// 畫面內放開左鍵時結束預覽，仍符合原選取、專案與版本才交給交易入口。
    fn release_tool(
        &mut self,
        event: &gpui::MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.view.tools.status().is_none() {
            return;
        }
        let stage = self.current_stage(window);
        self.sync_tools(stage);
        let pos = Vec2::new(event.position.x.into(), event.position.y.into());
        if !window.is_window_active() || self.busy {
            self.view.cancel_input();
        } else {
            match self.view.tools.finish(&self.project, stage, pos) {
                Ok(Some(tx)) => self.submit(self.generation, &tx, cx),
                Ok(None) => {}
                Err(e) => self.message(true, format!("Gizmo cancelled · {e}")),
            }
        }
        cx.notify();
    }

    /// 僅把目前瀏覽的可見節點交給操控器。
    fn sync_tools(&mut self, stage: Stage) {
        let target = match self.selected {
            Selection::Node(id) if self.tree_mode == TreeMode::Browse => Some(id),
            _ => None,
        };
        self.view.tools.bind(&self.project, stage, target);
    }

    /// Dispatch shell shortcuts without passing key events to a game world.
    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.draft.is_some() {
            self.draft_key(event, cx);
            return;
        }
        if event.is_held {
            return;
        }
        let key = event.keystroke.key.as_str();
        if key == "f6" && !event.keystroke.modifiers.control {
            return self.start_play(cx);
        }
        let mods = &event.keystroke.modifiers;
        if mods.control && !mods.alt && matches!(key, "z" | "y") {
            let direction = if key == "y" || mods.shift {
                Direction::Redo
            } else {
                Direction::Undo
            };
            return self.restore_history(
                direction,
                self.generation,
                self.project.snapshot().revision,
                cx,
            );
        }
        if !mods.control && !mods.alt {
            let mut options = self.view.tools.options;
            match key {
                "q" => options.tool = Tool::Select,
                "w" => options.tool = Tool::Move,
                "e" => options.tool = Tool::Rotate,
                "r" => options.tool = Tool::Scale,
                "l" => options.local = !options.local,
                "s" => options.snap = !options.snap,
                _ => {}
            }
            if options != self.view.tools.options {
                return self.set_tools(options, cx);
            }
        }
        match key {
            "o" if event.keystroke.modifiers.control => self.choose(cx),
            "escape" => {
                self.view.cancel_input();
                self.tree_mode = TreeMode::Browse;
            }
            "home" => self.view.home(),
            "f5" => self.load(self.project.path.clone(), cx),
            "p" => {
                self.view.cancel_input();
                self.view.mode = self.view.mode.toggle();
            }
            "g" => {
                self.view.cancel_input();
                self.toggle_size();
            }
            _ => return,
        }
        cx.notify();
    }

    /// Exercise the same mode, selection, failed open and reload transitions as the controls.
    fn exercise(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        if self.busy
            || self.view.waiting(self.stage.get().area)
            || self.view.frame() == 0
            || self.step >= 16
        {
            return Ok(());
        }
        if !self.settled {
            self.settled = true;
            window.request_animation_frame();
            return Ok(());
        }
        self.settled = false;
        println!(
            "READY step={} mode={} resolution={:?} display={:?} generation={}",
            self.step,
            self.view.mode.label(),
            self.view.resolution,
            self.view.presented().unwrap().display,
            self.generation
        );
        match self.step {
            0 => {
                ensure!(self.view.mode == PreviewMode::Pixel);
                self.view.mode = PreviewMode::Scene;
                self.selected = Selection::File(0);
            }
            1 => {
                ensure!(
                    self.view.mode == PreviewMode::Scene && self.selected == Selection::File(0)
                );
                self.toggle_size();
                self.view.mode = PreviewMode::Pixel;
                window.resize(size(px(1100.), px(720.)));
            }
            2 => {
                ensure!(self.view.resolution.0 != self.project.settings.resolution[0]);
                self.load(self.project.path.with_extension("invalid"), cx);
            }
            3 => {
                ensure!(self.generation == 1 && self.log.last().is_some_and(|entry| entry.0));
                self.load(self.project.path.clone(), cx);
            }
            4 => {
                ensure!(
                    self.generation == 2
                        && self.view.resolution.0 == self.project.settings.resolution[0]
                );
                self.selected = Selection::Node(self.project.snapshot().nodes[0].object.id);
            }
            5 => {
                ensure!(
                    self.selected == Selection::Node(self.project.snapshot().nodes[0].object.id)
                );
                let tx = self.nudge(0, 0, 0.25);
                self.submit(self.generation, &tx, cx);
                ensure!(self.project.snapshot().revision == 1);
                self.submit(self.generation, &tx, cx);
                ensure!(
                    self.log
                        .last()
                        .is_some_and(|m| m.0 && m.1.contains("stale revision"))
                );
            }
            6 => {
                let mut invalid = self.nudge(0, 1, 0.25);
                let missing = (0u128..)
                    .find(|id| {
                        self.project
                            .snapshot()
                            .nodes
                            .iter()
                            .all(|node| node.object.id != *id)
                    })
                    .unwrap();
                invalid.commands[0].target = format!("{missing:032x}");
                self.submit(self.generation, &invalid, cx);
                ensure!(
                    self.log
                        .last()
                        .is_some_and(|m| m.0 && m.1.contains("unknown target"))
                );
            }
            7 => {
                ensure!(
                    self.project.snapshot().revision == 1
                        && self.project.snapshot().history_depth == 1
                        && self.view.frame() > 1
                );
                self.tree_action(TreeAction::Add { root: false }, cx);
            }
            8 => self.tree_action(TreeAction::Add { root: false }, cx),
            9..=11 => {
                let Selection::Node(selected) = self.selected else {
                    anyhow::bail!("missing tree selection")
                };
                let nodes = self.project.snapshot().nodes;
                let parent = nodes
                    .iter()
                    .find(|n| n.object.id == selected)
                    .and_then(|n| n.parent)
                    .ok_or_else(|| anyhow::anyhow!("missing test parent"))?;
                let parent = u128::from_be_bytes(parent.0);
                if self.step == 9 {
                    self.reveal(Some(parent));
                    self.tree_action(TreeAction::Copy, cx);
                } else if self.step == 10 {
                    let sibling = nodes
                        .iter()
                        .rev()
                        .find(|n| {
                            n.object.id != selected
                                && n.parent.is_some_and(|p| u128::from_be_bytes(p.0) == parent)
                        })
                        .ok_or_else(|| anyhow::anyhow!("missing test sibling"))?
                        .object
                        .id;
                    self.tree_mode = TreeMode::PickParent(true);
                    self.tree_action(TreeAction::Parent(Some(sibling)), cx);
                } else {
                    ensure!(self.project.snapshot().scene.subtree(parent)?.len() == 4);
                    self.reveal(Some(parent));
                    self.tree_mode = TreeMode::ConfirmDelete;
                    self.tree_action(TreeAction::Delete, cx);
                }
                ensure!(self.project.snapshot().revision == u64::from(self.step) - 5);
            }
            12 => ensure!(
                self.project.snapshot().revision == 6
                    && self.project.snapshot().history_depth == 6
                    && self.selected == Selection::Node(self.project.snapshot().nodes[0].object.id)
            ),
            13 | 14 => self.exercise_field(cx)?,
            _ => ensure!(
                self.project.snapshot().revision == 8 && self.project.snapshot().history_depth == 8
            ),
        }
        self.step += 1;
        println!(
            "SMOKE step={} frame={} area={:?}",
            self.step,
            self.view.frame(),
            self.stage.get().area
        );
        window.request_animation_frame();
        Ok(())
    }

    /// 改尺寸或 DPI 至 prepaint 完成前，禁止用舊 stage 幾何處理新事件。
    fn current_stage(&self, window: &Window) -> Stage {
        let stage = self.stage.get();
        let size = window.viewport_size();
        if window.scale_factor() != stage.scale
            || stage.window != Vec2::new(size.width.into(), size.height.into())
        {
            return Stage::default();
        }
        stage
    }

    /// 接續從視口開始的拖曳。游標移到其他面板後放開按鍵仍能中止。
    fn move_view(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let gesture = match event.pressed_button {
            Some(MouseButton::Right) => Some(Gesture::Orbit),
            Some(MouseButton::Middle) => Some(Gesture::Pan),
            _ => None,
        };
        let pos = Vec2::new(event.position.x.into(), event.position.y.into());
        if self.view.tools.status().is_some() {
            if event.pressed_button == Some(MouseButton::Left) {
                self.view.tools.motion(self.current_stage(window), pos);
            } else {
                self.view.cancel_input();
            }
            cx.notify();
            return;
        }
        if self.view.motion(self.current_stage(window), pos, gesture) {
            cx.notify();
        }
    }

    /// Retire old GPUI images after painting, poll only until the selected plan has arrived.
    fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let stage = self.current_stage(window);
        let area = stage.area;
        if !window.is_window_active() || self.busy {
            self.view.cancel_input();
        }
        let next = if let Some(game) = &mut self.game {
            game.advance(window);
            self.view
                .update_source(&self.project, area, Some(&game.play))?
        } else {
            self.sync_tools(stage);
            self.view.update(&self.project, area)?
        };
        if next.is_some() || self.view.presented().is_none() {
            if let Some(old) = self.image.take() {
                window.on_next_frame(move |window, _| {
                    let _ = window.drop_image(old);
                });
            }
            self.image = next;
        }
        if self.game.is_some() {
            if self.view.waiting(area) {
                window.request_animation_frame()
            }
            return Ok(());
        }
        if let Some(hit) = self
            .view
            .poll_pick(stage, self.project.snapshot().revision)?
            && let Some(selected) = tree::pick_selection(
                &self.project,
                &mut self.expanded,
                self.tree_mode,
                hit.object,
            )
        {
            self.draft = None;
            self.selected = selected;
            self.scroll_to_pick = true;
            self.sync_tools(stage);
        }
        if self.smoke {
            self.exercise(window, cx)?
        }
        if self.view.waiting(area) {
            window.request_animation_frame()
        }
        if let Some(plan) = self.view.presented()
            && !self.view.waiting(area)
            && self.image.is_some()
        {
            let mut report = self.report.lock().unwrap();
            report.step = self.step;
            report.latest = Some(
                serde_json::json!({"project":self.project.summary(),"generation":self.generation,
                "frame":self.view.frame(),"mode":self.view.mode.label(),"area":area,"display":plan.display,
                "origin":plan.origin,"scale":window.scale_factor(),"capabilities":self.view.renderer.capability_report()}),
            );
        }
        Ok(())
    }
}

impl Render for Shell {
    /// Compose the fixed five-panel workspace, adapting panel widths to the native window.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Err(e) = self.advance(window, cx) {
            self.report.lock().unwrap().error = Some(format!("{e:#}"));
            cx.quit();
        }
        if self.game.is_some() {
            return self.game_screen(window, cx);
        }
        let w = f32::from(window.viewport_size().width);
        let h = f32::from(window.viewport_size().height);
        let left = (w * 0.18).clamp(186., 285.);
        let right = (w * 0.24).clamp(288., 360.);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x101116))
            .text_color(rgb(0xdfe2ec))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::move_view))
            .child(self.toolbar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(2.))
                    .my(px(2.))
                    .child(self.hierarchy(left, cx))
                    .child(self.canvas(window, cx))
                    .child(self.inspector(right, cx)),
            )
            .child(
                div()
                    .flex()
                    .h(px((h * 0.22).clamp(152., 216.)))
                    .flex_shrink_0()
                    .gap(px(2.))
                    .child(self.assets((w * 0.46).max(442.), cx))
                    .child(self.console()),
            )
            .child(self.status())
    }
}

/// Start one native window and require a current viewport for timed acceptance.
pub fn run(project: Project, backend: Option<String>, seconds: u64, smoke: bool) -> Result<()> {
    let view = Viewport::new(&project)?;
    let report = Arc::new(Mutex::new(Report::default()));
    let shared = report.clone();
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
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1400.), px(880.)), cx);
        let state = shared.clone();
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(960.), px(640.))),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("RitaEngine Editor");
                cx.new(|cx| {
                    cx.observe_window_activation(window, Shell::activation)
                        .detach();
                    let focus = cx.focus_handle();
                    focus.focus(window);
                    let mut log = vec![
                        (
                            false,
                            format!(
                                "Opened {}   ·   {}",
                                project.settings.name, project.settings.scene
                            ),
                        ),
                        (
                            false,
                            format!(
                                "Loaded {} nodes and {} assets",
                                project.snapshot().nodes.len(),
                                project.files.len()
                            ),
                        ),
                        (
                            false,
                            format!("{} renderer ready", project.backend.to_uppercase()),
                        ),
                    ];
                    for warning in project.snapshot().diagnostics.iter().take(60) {
                        log.push((false, warning.clone()));
                    }
                    Shell {
                        game: None,
                        draft: None,
                        selected: Shell::initial(&project),
                        expanded: Default::default(),
                        tree_mode: TreeMode::Browse,
                        tree_scroll: gpui::ScrollHandle::new(),
                        scroll_to_pick: false,
                        settled: false,
                        project,
                        view,
                        stage: Rc::new(Cell::new(Stage::default())),
                        image: None,
                        focus,
                        log,
                        busy: false,
                        backend,
                        generation: 1,
                        report: state,
                        smoke,
                        step: 0,
                    }
                })
            },
        );
        if let Err(e) = result {
            shared.lock().unwrap().error = Some(format!("opening window: {e}"));
            cx.quit();
        }
        cx.activate(true);
    });
    let report = report.lock().unwrap();
    if let Some(error) = &report.error {
        anyhow::bail!("{error}")
    }
    if seconds > 0 {
        ensure!(
            report.latest.is_some() && (!smoke || report.step == 16),
            "incomplete editor acceptance at step {}",
            report.step
        );
    }
    println!(
        "EDITOR {}",
        serde_json::json!({"smoke_steps":report.step,"viewport":report.latest})
    );
    Ok(())
}
