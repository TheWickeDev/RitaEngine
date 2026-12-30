//! Fixed desktop workspace. Selection belongs to the shell, never to the authored scene.
use super::{Direction, Gesture, Options, Selection, Shell, Stage, Tool, TreeAction, TreeMode};
use bevy_math::Vec2;
use gpui::MouseButton;
use gpui::{Context, Div, FontWeight, Window, div, img, prelude::*, px, rgb};
use rita_render::viewport::PreviewMode;
use std::collections::HashMap;

const PANEL: u32 = 0x1c1e26;
const LINE: u32 = 0x30333e;
const SUB: u32 = 0x989fb3;
const ACCENT: u32 = 0x66e4c2;
const ACTIVE: u32 = 0x254440;

/// Render a Windows system icon without requiring external icon assets.
fn icon(code: char, color: u32) -> Div {
    div()
        .font_family("Segoe MDL2 Assets")
        .text_size(px(14.))
        .text_color(rgb(color))
        .child(code.to_string())
}

/// Standard panel title with a short secondary count or mode.
fn heading(glyph: char, title: &'static str, detail: String) -> Div {
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(40.))
        .px_3()
        .gap_2()
        .border_b_1()
        .border_color(rgb(LINE))
        .child(icon(glyph, SUB))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().flex_1())
        .child(div().text_color(rgb(SUB)).text_size(px(12.)).child(detail))
}

/// A full-width panel with a bounded body, allowing the child list to scroll independently.
fn panel() -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .overflow_hidden()
        .bg(rgb(PANEL))
}

/// Display a single-line value with a contrasting label.
fn property(key: &'static str, value: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(27.))
        .child(
            div()
                .w(px(72.))
                .flex_shrink_0()
                .text_color(rgb(SUB))
                .child(key),
        )
        .child(div().truncate().child(value))
}

impl Shell {
    /// 從同一快照呈現 Undo／Redo 深度，回呼固定世代和版本，空棧或輸入中停用。
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let button = |label: &'static str, glyph| {
            div()
                .id(label)
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .h(px(31.))
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(0x2a2e38))
                .hover(|s| s.bg(rgb(0x393e4a)))
                .child(icon(glyph, 0xdfe2ec))
                .child(label)
        };
        let snapshot = self.project.snapshot();
        let revision = snapshot.revision;
        let generation = self.generation;
        let history_button = |label: &'static str, depth: usize, direction| {
            let enabled = self.history_ready() && depth > 0;
            div()
                .id(label)
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .h(px(31.))
                .px_2()
                .rounded_md()
                .text_color(rgb(if enabled { 0xdfe2ec } else { 0x858c99 }))
                .bg(rgb(if enabled { 0x2a2e38 } else { 0x1c2029 }))
                .child(label)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(if enabled { ACCENT } else { SUB }))
                        .child(depth.to_string()),
                )
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.bg(rgb(0x393e4a)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.restore_history(direction, generation, revision, cx)
                        }))
                })
        };
        div()
            .h(px(55.))
            .flex_shrink_0()
            .bg(rgb(0x22252e))
            .px_4()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .size(px(29.))
                    .rounded_md()
                    .bg(rgb(ACCENT))
                    .text_color(rgb(0x102a25))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(20.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .child("R"),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(16.))
                    .child("RitaEngine"),
            )
            .child(div().mx_3().w(px(1.)).h(px(21.)).bg(rgb(0x414653)))
            .child(icon('\u{e8b7}', SUB))
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.project.settings.name.clone()),
            )
            .child(icon('\u{e76c}', 0x757e91))
            .child(
                div()
                    .truncate()
                    .text_color(rgb(SUB))
                    .child(self.project.settings.scene.clone()),
            )
            .child(div().flex_1())
            .child(
                button("Play", '\u{e768}')
                    .on_click(cx.listener(|this, _, _, cx| this.start_play(cx))),
            )
            .child(history_button(
                "Undo",
                snapshot.history_depth,
                Direction::Undo,
            ))
            .child(history_button("Redo", snapshot.redo_depth, Direction::Redo))
            .when(revision > 0 && !self.busy, |d| {
                d.child(
                    button("Save copy", '\u{e74e}')
                        .on_click(cx.listener(|this, _, _, cx| this.save_copy(cx))),
                )
            })
            .when(self.busy, |d| {
                d.child(div().text_color(rgb(ACCENT)).child("Loading…"))
            })
            .child(
                button("Open project", '\u{e838}')
                    .on_click(cx.listener(|this, _, _, cx| this.choose(cx))),
            )
            .child(
                button("Reload", '\u{e72c}').on_click(
                    cx.listener(|this, _, _, cx| this.load(this.project.path.clone(), cx)),
                ),
            )
    }

    /// 依樹狀態提供建立、複製、移動和二次確認刪除，按鍵固定繪製時的版本及目標。
    fn tree_controls(&self, cx: &mut Context<Self>) -> Div {
        let base = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .p_2()
            .gap_1()
            .border_b_1()
            .border_color(rgb(LINE));
        let selection = self.selected;
        let Selection::Node(id) = selection else {
            return base.text_color(rgb(SUB)).child("Select a node to edit");
        };
        let generation = self.generation;
        let revision = self.project.snapshot().revision;
        let scene =
            self.project.snapshot().scene.kind() == rita_core::scene_asset::document::Kind::Scene;
        let button = |label: &'static str, action: TreeAction, accent: u32| {
            div()
                .id(label)
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .h(px(27.))
                .rounded_sm()
                .bg(rgb(0x2a2e38))
                .text_size(px(12.))
                .text_color(rgb(accent))
                .hover(|d| d.bg(rgb(0x3b4351)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.generation == generation
                        && this.selected == selection
                        && this.project.snapshot().revision == revision
                    {
                        this.tree_action(action, cx);
                    }
                }))
        };
        let row = || div().flex().gap_1();
        let cancel = || button("Cancel", TreeAction::Mode(TreeMode::Browse), 0xdfe2ec);
        match self.tree_mode {
            TreeMode::Browse => {
                let root = self
                    .project
                    .snapshot()
                    .nodes
                    .iter()
                    .any(|n| n.object.id == id && n.parent.is_none());
                base.child(
                    row()
                        .child(button("+ Child", TreeAction::Add { root: false }, ACCENT))
                        .when(scene, |d| {
                            d.child(button("+ Root", TreeAction::Add { root: true }, ACCENT))
                        })
                        .when(!root || scene, |d| {
                            d.child(button("Copy", TreeAction::Copy, 0xdfe2ec))
                        }),
                )
                .when(!root || scene, |d| {
                    d.child(
                        row()
                            .child(button(
                                "Reparent",
                                TreeAction::Mode(TreeMode::PickParent(true)),
                                0xdfe2ec,
                            ))
                            .child(button(
                                "Delete",
                                TreeAction::Mode(TreeMode::ConfirmDelete),
                                0xff948e,
                            )),
                    )
                })
            }
            TreeMode::ConfirmDelete => {
                let count = self
                    .project
                    .snapshot()
                    .scene
                    .subtree(id)
                    .map_or(0, |ids| ids.len());
                base.child(
                    div()
                        .text_color(rgb(0xff948e))
                        .child(format!("Delete subtree ({count})?")),
                )
                .child(row().child(cancel()).child(button(
                    "Confirm",
                    TreeAction::Delete,
                    0xff948e,
                )))
            }
            TreeMode::PickParent(world) => base
                .child(div().text_color(rgb(ACCENT)).child("Choose a parent below"))
                .child(
                    row()
                        .child(button(
                            "Keep world",
                            TreeAction::Mode(TreeMode::PickParent(true)),
                            if world { ACCENT } else { SUB },
                        ))
                        .child(button(
                            "Keep local",
                            TreeAction::Mode(TreeMode::PickParent(false)),
                            if world { SUB } else { ACCENT },
                        )),
                )
                .child(
                    row()
                        .when(scene, |d| {
                            d.child(button("To root", TreeAction::Parent(None), 0xdfe2ec))
                        })
                        .child(cancel()),
                ),
        }
    }

    /// Traverse all authored roots and descendants in file order, including hidden parents.
    pub(super) fn hierarchy(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let generation = self.generation;
        let revision = self.project.snapshot().revision;
        let mut children = HashMap::<Option<u128>, Vec<usize>>::new();
        for (i, node) in self.project.snapshot().nodes.iter().enumerate() {
            children
                .entry(node.parent.map(|id| u128::from_be_bytes(id.0)))
                .or_default()
                .push(i);
        }
        let mut stack: Vec<_> = children[&None].iter().rev().map(|i| (*i, 0usize)).collect();
        let mut rows = Vec::new();
        while let Some((i, depth)) = stack.pop() {
            let node = &self.project.snapshot().nodes[i];
            let sub = children.get(&Some(node.object.id));
            let id = node.object.id;
            let expanded = self.expanded.contains(&id);
            let branch = sub.is_some();
            if let Some(nodes) = sub
                && expanded
            {
                stack.extend(nodes.iter().rev().map(|j| (*j, depth + 1)))
            }
            let selected = self.selected == Selection::Node(id);
            if selected && self.scroll_to_pick {
                // 捲動容器的第一個子元素是場景檔名。
                self.tree_scroll.scroll_to_item(rows.len() + 1);
                self.scroll_to_pick = false;
            }
            let visible = node.layers & self.project.settings.layers != 0;
            rows.push(
                div()
                    .id(("node", i))
                    .h(px(27.))
                    .px_2()
                    .gap_2()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgb(ACTIVE)).text_color(rgb(ACCENT)))
                    .when(!selected, |d| d.hover(|s| s.bg(rgb(0x2b303b))))
                    .child(div().w(px((depth.min(5) * 13) as f32)).flex_shrink_0())
                    .child(
                        div()
                            .id(("fold", i))
                            .flex_shrink_0()
                            .child(icon(
                                if branch {
                                    if expanded { '\u{e70d}' } else { '\u{e76c}' }
                                } else {
                                    '\u{e809}'
                                },
                                if selected { ACCENT } else { SUB },
                            ))
                            .when(branch, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if generation == this.generation
                                        && revision == this.project.snapshot().revision
                                    {
                                        if !this.expanded.insert(id) {
                                            this.expanded.remove(&id);
                                        }
                                        cx.notify();
                                    }
                                }))
                            }),
                    )
                    .child(div().flex_1().truncate().child(self.project.label(i)))
                    .when(!visible, |d| d.child(icon('\u{ed1a}', 0x747b8b)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if generation != this.generation
                            || revision != this.project.snapshot().revision
                        {
                            return;
                        }
                        if matches!(this.tree_mode, TreeMode::PickParent(_)) {
                            this.tree_action(TreeAction::Parent(Some(id)), cx);
                        } else {
                            this.draft = None;
                            this.selected = Selection::Node(id);
                            this.tree_mode = TreeMode::Browse;
                        }
                        cx.notify()
                    })),
            );
        }
        panel()
            .w(px(width))
            .flex_shrink_0()
            .child(heading(
                '\u{e8fd}',
                "Hierarchy",
                self.project.snapshot().nodes.len().to_string(),
            ))
            .child(self.tree_controls(cx))
            .child(
                div()
                    .id(("tree", self.generation as usize))
                    .track_scroll(&self.tree_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .child(
                        div()
                            .h(px(30.))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon('\u{e81e}', ACCENT))
                            .child(div().truncate().child(self.project.settings.scene.clone())),
                    )
                    .children(rows),
            )
    }

    /// 窄版面保留快捷鍵，較寬時顯示工具名稱及吸附步長。
    fn gizmo_bar(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let current = self.view.tools.options;
        let button = |label: &'static str, active: bool, options: Options| {
            div()
                .id(label)
                .h(px(25.))
                .flex()
                .items_center()
                .justify_center()
                .px_2()
                .rounded_sm()
                .text_size(px(12.))
                .cursor_pointer()
                .bg(rgb(if active { ACTIVE } else { 0x262b35 }))
                .text_color(rgb(if active { ACCENT } else { 0xb3bcd0 }))
                .hover(|d| d.bg(rgb(0x344452)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| this.set_tools(options, cx)))
        };
        let mut bar = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_1()
            .px_2()
            .h(px(35.))
            .bg(rgb(0x191c24));
        for (tool, short, label) in [
            (Tool::Select, "Q", "Q  Select"),
            (Tool::Move, "W", "W  Move"),
            (Tool::Rotate, "E", "E  Rotate"),
            (Tool::Scale, "R", "R  Scale"),
        ] {
            bar = bar.child(button(
                if width >= 484. { label } else { short },
                current.tool == tool,
                Options { tool, ..current },
            ));
        }
        bar.child(div().flex_1())
            .child(button(
                if current.local { "Local" } else { "World" },
                current.local,
                Options {
                    local: !current.local,
                    ..current
                },
            ))
            .child(button(
                if !current.snap {
                    "Snap off"
                } else if width < 340. {
                    "Snap on"
                } else {
                    match current.tool {
                        Tool::Move => "Snap 0.25",
                        Tool::Rotate => "Snap 15°",
                        Tool::Scale => "Snap 10%",
                        Tool::Select => "Snap on",
                    }
                },
                current.snap,
                Options {
                    snap: !current.snap,
                    ..current
                },
            ))
    }

    /// Measure physical size in prepaint. Display only an image belonging to the matching plan.
    pub(super) fn canvas(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let measured = self.stage.clone();
        let layout = self.current_stage(window);
        let generation = self.generation;
        let frame = self.view.frame();
        let revision = self.project.snapshot().revision;
        let scale = window.scale_factor();
        let plan = self.view.mode.plan(self.view.resolution, layout.area);
        let (w, h) = self.view.resolution;
        let mut modes = div()
            .flex()
            .items_center()
            .p(px(3.))
            .bg(rgb(0x12141b))
            .rounded_md();
        for (mode, label) in [(PreviewMode::Pixel, "Pixel"), (PreviewMode::Scene, "3D")] {
            modes = modes.child(
                div()
                    .id(label)
                    .px_3()
                    .py(px(3.))
                    .cursor_pointer()
                    .rounded_sm()
                    .text_size(px(12.))
                    .text_color(rgb(SUB))
                    .when(self.view.mode == mode, |d| {
                        d.bg(rgb(ACTIVE)).text_color(rgb(ACCENT))
                    })
                    .hover(|s| s.text_color(rgb(0xffffff)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.mode = mode;
                        cx.notify()
                    })),
            );
        }
        let title = div()
            .flex()
            .items_center()
            .h(px(40.))
            .px_3()
            .gap_2()
            .flex_shrink_0()
            .child(icon('\u{e7f4}', SUB))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Viewport"))
            .child(div().flex_1())
            .child(
                div()
                    .id("home-view")
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(rgb(if self.view.moved() { ACCENT } else { SUB }))
                    .hover(|s| s.text_color(rgb(0xffffff)))
                    .child("Home")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.view.home();
                        cx.notify();
                    })),
            )
            .child(modes)
            .child(
                div()
                    .id("resolution")
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(0x2a2e38))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(LINE)))
                    .child(format!("{w} × {h}"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_size();
                        cx.notify()
                    })),
            );
        let mut stage = div()
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .bg(rgb(0x13161d))
            .child(
                gpui::canvas(
                    move |bounds, window, _| {
                        let viewport = window.viewport_size();
                        let next = Stage::measure(
                            Vec2::new(bounds.origin.x.into(), bounds.origin.y.into()),
                            Vec2::new(bounds.size.width.into(), bounds.size.height.into()),
                            window.scale_factor(),
                            Vec2::new(viewport.width.into(), viewport.height.into()),
                        );
                        if measured.replace(next) != next {
                            window.request_animation_frame()
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        stage = stage
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.view.cancel_input();
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release_tool))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.view.tools.status().is_some() {
                        this.view.cancel_input();
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    if !this.busy
                        && generation == this.generation
                        && this.tree_mode == TreeMode::Browse
                        && layout == this.current_stage(window)
                        && revision == this.project.snapshot().revision
                    {
                        let pos = Vec2::new(event.position.x.into(), event.position.y.into());
                        if this.view.grab(&this.project, layout, pos, frame) {
                            this.draft = None;
                            cx.notify();
                        } else if this.view.click(layout, pos, frame, revision) {
                            cx.notify();
                        }
                    }
                }),
            )
            .on_scroll_wheel(cx.listener(
                move |this, event: &gpui::ScrollWheelEvent, window, cx| {
                    let pos = Vec2::new(event.position.x.into(), event.position.y.into());
                    let lines = f32::from(event.delta.pixel_delta(px(40.)).y) / 40.;
                    if !this.busy
                        && generation == this.generation
                        && layout == this.current_stage(window)
                        && this.view.zoom(layout, pos, lines)
                    {
                        cx.stop_propagation();
                        cx.notify();
                    }
                },
            ));
        for (button, gesture) in [
            (MouseButton::Right, Gesture::Orbit),
            (MouseButton::Middle, Gesture::Pan),
        ] {
            stage = stage
                .on_mouse_down(
                    button,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, _| {
                        if !this.busy
                            && generation == this.generation
                            && layout == this.current_stage(window)
                        {
                            this.view.begin(
                                layout,
                                Vec2::new(event.position.x.into(), event.position.y.into()),
                                gesture,
                            );
                        }
                    }),
                )
                .on_mouse_up(button, cx.listener(|this, _, _, _| this.view.end_drag()))
                .on_mouse_up_out(button, cx.listener(|this, _, _, _| this.view.end_drag()));
        }
        if let Some(p) = plan
            && self.view.presented() == plan
            && let Some(image) = &self.image
        {
            let offset = layout.offset(p);
            stage = stage.child(
                img(image.clone())
                    .absolute()
                    .left(px(offset.x))
                    .top(px(offset.y))
                    .w(px(p.display.0 as f32 / scale))
                    .h(px(p.display.1 as f32 / scale)),
            );
        }
        panel()
            .flex_1()
            .child(title)
            .child(self.gizmo_bar(layout.area.0 as f32 / scale, cx))
            .child(stage)
            .child(
                div()
                    .h(px(29.))
                    .flex_shrink_0()
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(rgb(SUB))
                    .child(format!(
                        "{:?}",
                        self.project
                            .snapshot()
                            .scene
                            .camera(&self.project.settings.camera)
                            .projection
                    ))
                    .when_some(self.view.tools.status(), |d, status| {
                        d.child(
                            div()
                                .truncate()
                                .text_color(rgb(ACCENT))
                                .child(status.to_owned()),
                        )
                    })
                    .when(
                        self.view.tools.status().is_none() && layout.area.0 as f32 / scale >= 490.,
                        |d| d.child("LMB pick   ·   MMB pan   ·   RMB orbit   ·   Wheel zoom"),
                    )
                    .child(
                        plan.map(|p| {
                            format!(
                                "{} × {}   ·   {:.2}×",
                                p.display.0,
                                p.display.1,
                                p.display.0 as f32 / p.source.0 as f32
                            )
                        })
                        .unwrap_or_default(),
                    ),
            )
    }

    /// 顯示選取節點的反射表單和投影資訊，資產頁維持唯讀。
    pub(super) fn inspector(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let section = |label: &'static str| {
            div()
                .mt_3()
                .border_t_1()
                .border_color(rgb(LINE))
                .pt_3()
                .pb_2()
                .font_weight(FontWeight::SEMIBOLD)
                .child(label)
        };
        let mut body = div()
            .id("inspector")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_4()
            .py_3();
        match self.selected {
            Selection::Node(id) => {
                let Some((i, n)) = self
                    .project
                    .snapshot()
                    .nodes
                    .iter()
                    .enumerate()
                    .find(|(_, n)| n.object.id == id)
                else {
                    return panel().child("Selection unavailable");
                };
                let mat = &n.object.material;
                let [r, g, b, _] = mat
                    .base_color
                    .map(|v| (v.powf(1. / 2.2) * 255.).round() as u32);
                body = body
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon('\u{e809}', ACCENT))
                            .child(div().truncate().child(self.project.label(i))),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_size(px(11.))
                            .text_color(rgb(SUB))
                            .truncate()
                            .child(format!("{:032x}", n.object.id)),
                    )
                    .child(self.form(i, cx))
                    .child(section("Resolved surface"))
                    .child(property(
                        "Visible",
                        if n.layers & self.project.settings.layers != 0 {
                            "Yes"
                        } else {
                            "No"
                        }
                        .into(),
                    ))
                    .child(
                        div()
                            .text_color(rgb(SUB))
                            .text_size(px(11.))
                            .truncate()
                            .child(format!("{:032x}", mat.key.id)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .mt_2()
                            .child(
                                div()
                                    .size(px(23.))
                                    .rounded_sm()
                                    .bg(rgb(r << 16 | g << 8 | b)),
                            )
                            .child(format!("#{r:02X}{g:02X}{b:02X}")),
                    )
                    .child(property(
                        "Texture",
                        mat.texture.as_ref().map_or("None".into(), |t| {
                            format!("{} × {}  sRGB", t.width, t.height)
                        }),
                    ));
            }
            Selection::File(i) => {
                let (key, bytes) = &self.project.files[i];
                body = body
                    .child(div().text_size(px(16.)).child(key.clone()))
                    .child(section("Source asset"))
                    .child(property("Size", format!("{bytes} bytes")))
                    .child(property("Root", self.project.settings.assets.clone()))
                    .child(section("Project settings"))
                    .child(property("Name", self.project.settings.name.clone()))
                    .child(property("Backend", self.project.backend.clone()))
                    .child(property("Layers", self.project.settings.layers.to_string()))
                    .child(property(
                        "Camera",
                        format!(
                            "{}×",
                            self.project
                                .snapshot()
                                .scene
                                .camera(&self.project.settings.camera)
                                .zoom
                        ),
                    ));
            }
        }
        panel()
            .w(px(width))
            .flex_shrink_0()
            .child(heading(
                '\u{e713}',
                "Inspector",
                match self.selected {
                    Selection::Node(_) if self.draft.is_some() => "Enter apply · Esc cancel",
                    Selection::Node(_) => "Click value to edit",
                    Selection::File(_) => "Read only",
                }
                .into(),
            ))
            .child(body)
    }

    /// 以所選成員找到實例。按鈕保留來源鍵和實例 ID，過期畫面不得重設新版本的差異。
    fn prefab_controls(&self, cx: &mut Context<Self>) -> Option<Div> {
        let Selection::Node(id) = self.selected else {
            return None;
        };
        let snapshot = self.project.snapshot();
        let local = format!("{id:032x}");
        let instance = snapshot
            .scene
            .prefabs()
            .iter()
            .find(|p| p.origin(&local).is_some())?;
        let generation = self.generation;
        let revision = snapshot.revision;
        let button =
            |i: usize, title: String, action: &'static str, key: Option<serde_json::Value>| {
                let source = instance.source.clone();
                let root = instance.root.clone();
                div()
                    .id(("prefab-action", i))
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(ACCENT)))
                    .child(title)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.generation == generation
                            && this.project.snapshot().revision == revision
                        {
                            this.use_prefab(&source, Some(&root), action, key.clone(), cx);
                        }
                    }))
            };
        let mut controls = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .bg(rgb(PANEL))
            .child(button(
                0,
                format!("Refresh · {}", instance.source),
                "refresh",
                None,
            ));
        if !instance.overrides.is_empty() {
            controls = controls.child(button(
                1,
                format!("Revert all ({})", instance.overrides.len()),
                "revert_all",
                None,
            ));
        }
        for (i, p) in instance.overrides.iter().enumerate() {
            if Some(p.node.as_str()) == instance.origin(&local) {
                controls = controls.child(button(
                    i + 2,
                    format!("Revert · {}.{}", p.component, p.field),
                    "revert",
                    Some(
                        serde_json::json!({"node":p.node,"component":p.component,"field":p.field}),
                    ),
                ));
            }
        }
        Some(controls)
    }

    /// Show the entry scene and actual dependencies, with stable relative keys and file sizes.
    pub(super) fn assets(&self, width: f32, cx: &mut Context<Self>) -> Div {
        panel()
            .w(px(width))
            .flex_shrink_0()
            .child(heading(
                '\u{e8b7}',
                "Assets",
                (self.project.files.len() + self.project.assets.catalog.models.len()).to_string(),
            ))
            .child(
                div()
                    .id("assets")
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .id("import-gltf")
                            .p_2()
                            .rounded_md()
                            .bg(rgb(ACTIVE))
                            .text_color(rgb(ACCENT))
                            .cursor_pointer()
                            .child("+ Prefab / glTF")
                            .on_click(cx.listener(|this, _, _, cx| this.import_model(cx))),
                    )
                    .children(self.prefab_controls(cx))
                    .children(self.project.assets.catalog.models.iter().enumerate().map(
                        |(i, m)| {
                            let guid = m.guid.clone();
                            let warning = self
                                .project
                                .assets
                                .warnings
                                .iter()
                                .any(|s| s.starts_with(&guid));
                            let generation = self.generation;
                            div()
                                .flex()
                                .flex_col()
                                .p_2()
                                .gap_1()
                                .rounded_md()
                                .bg(rgb(0x252832))
                                .child(
                                    div()
                                        .id(("add-model", i))
                                        .cursor_pointer()
                                        .text_color(rgb(if warning { 0xeeb570 } else { ACCENT }))
                                        .child(format!(
                                            "+ Add · {}{}",
                                            m.path,
                                            if warning { " (!)" } else { "" }
                                        ))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.generation == generation {
                                                this.use_model(&guid, false, cx)
                                            }
                                        })),
                                )
                                .children(m.parts.iter().enumerate().map(|(j, p)| {
                                    let part = p.guid.clone();
                                    div()
                                        .id(("assign-part", i * 64 + j))
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(rgb(ACCENT)))
                                        .child(format!("Assign · {}", p.name))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.generation == generation {
                                                this.use_model(&part, true, cx)
                                            }
                                        }))
                                }))
                        },
                    ))
                    .children(self.project.files.iter().enumerate().map(|(i, (key, _))| {
                        let (glyph, color, kind) = if key == rita_core::scene_asset::models::CATALOG
                        {
                            ('\u{e8b7}', ACCENT, "CATALOG")
                        } else if key.ends_with(".scene") && i != 0 {
                            ('\u{e8b7}', ACCENT, "PREFAB")
                        } else if key.ends_with(".scene") {
                            ('\u{e81e}', ACCENT, "SCENE")
                        } else if key.ends_with(".png") {
                            ('\u{e91b}', 0xeeb570, "TEXTURE")
                        } else {
                            ('\u{e790}', 0xb39aeb, "MATERIAL")
                        };
                        div()
                            .id(("asset", i))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap_1()
                            .cursor_pointer()
                            .w(px(128.))
                            .h(px(92.))
                            .rounded_md()
                            .bg(rgb(0x252832))
                            .border_1()
                            .border_color(rgb(if self.selected == Selection::File(i) {
                                ACCENT
                            } else {
                                LINE
                            }))
                            .hover(|s| s.bg(rgb(0x303440)))
                            .child(icon(glyph, color).text_size(px(24.)))
                            .child(div().max_w(px(116.)).truncate().child(key.clone()))
                            .child(div().text_color(rgb(color)).text_size(px(10.)).child(kind))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.tree_mode = TreeMode::Browse;
                                this.draft = None;
                                this.selected = Selection::File(i);
                                cx.notify()
                            }))
                    })),
            )
    }

    /// Keep the latest message first, with scrollable full diagnostics for rejected opens.
    pub(super) fn console(&self) -> Div {
        panel()
            .flex_1()
            .child(heading(
                '\u{e756}',
                "Console",
                format!("{} messages", self.log.len()),
            ))
            .child(
                div()
                    .id(("console", self.log.len()))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_3()
                    .py_2()
                    .children(self.log.iter().rev().map(|(err, text)| {
                        let color = if *err { 0xff948e } else { ACCENT };
                        div()
                            .flex()
                            .gap_3()
                            .py_1()
                            .items_start()
                            .child(
                                div()
                                    .w(px(44.))
                                    .text_color(rgb(color))
                                    .text_size(px(12.))
                                    .child(if *err { "ERROR" } else { "INFO" }),
                            )
                            .child(div().flex_1().min_w_0().child(text.clone()))
                    })),
            )
    }

    /// Summarize the actual session backend, workspace generation and keyboard commands.
    pub(super) fn status(&self) -> Div {
        div()
            .flex()
            .items_center()
            .px_4()
            .h(px(29.))
            .gap_2()
            .flex_shrink_0()
            .text_size(px(12.))
            .text_color(rgb(0xadb5c7))
            .bg(rgb(0x252832))
            .child(div().size(px(7.)).rounded_full().bg(rgb(ACCENT)))
            .child(format!(
                "{}   ·   Project {}   ·   Revision {}   ·   Session only",
                self.project.backend.to_uppercase(),
                self.generation,
                self.project.snapshot().revision
            ))
            .child(div().flex_1())
            .child("Ctrl+O   Open       F5   Reload       P   Pixel / 3D       G   Resolution")
    }
}
