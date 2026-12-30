//! 試玩時只顯示遊戲視口和時間控制列，完全移除作者操作面板的輸入路由。
use super::*;
use crate::project::play::Play;
use gpui::{Div, KeyUpEvent, MouseDownEvent, img};
use rita_platform::{HostEvent, HostKey, HostMouseButton};
use std::time::Instant;

pub(super) struct Game {
    pub(super) play: Play,
    last: Instant,
    drag: Option<Vec2>,
}

impl Game {
    /// 離開遊戲焦點時撤銷拖曳狀態與所有待消費裝置事件。
    pub(super) fn release(&mut self) {
        self.drag = None;
        self.play.focus(false);
    }

    /// 由前景牆鐘驅動，背景期間不追趕，暫停中的渲染不改變固定 tick。
    pub(super) fn advance(&mut self, window: &Window) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last);
        self.last = now;
        if window.is_window_active() {
            if !self.play.paused() {
                self.play.advance(elapsed);
                window.request_animation_frame()
            }
        } else {
            self.release()
        }
    }

    /// 只映射引擎支援的遊戲鍵，所有按放再經同一 session 與焦點檢查。
    fn key(&mut self, session: u64, name: &str, pressed: bool) {
        let key = match name {
            "left" => HostKey::ArrowLeft,
            "right" => HostKey::ArrowRight,
            "up" => HostKey::ArrowUp,
            "down" => HostKey::ArrowDown,
            "w" => HostKey::KeyW,
            "a" => HostKey::KeyA,
            "s" => HostKey::KeyS,
            "d" => HostKey::KeyD,
            "u" => HostKey::KeyU,
            "j" => HostKey::KeyJ,
            "h" => HostKey::KeyH,
            "e" => HostKey::KeyE,
            _ => return,
        };
        self.play.event(session, HostEvent::Key { key, pressed })
    }
}

impl Shell {
    /// 以穩定選取 ID 或第一個可見節點開局，失敗時保留原編輯器及歷史。
    pub(super) fn start_play(&mut self, cx: &mut Context<Self>) {
        if !self.history_ready() {
            return;
        }
        let target = match self.selected {
            Selection::Node(id) => id,
            Selection::File(_) => self
                .project
                .snapshot()
                .nodes
                .iter()
                .find(|n| n.layers & self.project.settings.layers != 0)
                .map_or(self.project.snapshot().nodes[0].object.id, |n| n.object.id),
        };
        match Play::start(&self.project, target) {
            Ok(play) => {
                self.generation += 1;
                self.view.cancel_input();
                self.view.tools.bind(&self.project, Stage::default(), None);
                self.message(
                    false,
                    format!("Play {} · target {target:032x}", play.session()),
                );
                self.game = Some(Game {
                    play,
                    last: Instant::now(),
                    drag: None,
                });
            }
            Err(e) => self.message(true, format!("Play rejected · {e:#}")),
        }
        cx.notify()
    }

    /// 控制列和功能鍵共用同一條時間路徑，舊視窗回呼不得影響下一局。
    fn game_control(&mut self, session: u64, action: &str, cx: &mut Context<Self>) {
        let Some(game) = self.game.as_mut().filter(|g| g.play.session() == session) else {
            return;
        };
        match action {
            "Stop" => {
                let game = self.game.take().unwrap();
                let tick = game.play.tick();
                game.play.stop();
                self.generation += 1;
                self.view.cancel_input();
                self.message(
                    false,
                    format!("Stopped · {tick} ticks · edit state restored"),
                );
            }
            "Pause" | "Resume" => {
                if game.play.pause(action == "Pause").is_ok() {
                    game.last = Instant::now()
                }
            }
            "Step" if game.play.paused() => {
                if let Err(e) = game.play.step() {
                    self.message(true, format!("Step failed · {e:#}"))
                }
            }
            _ => return,
        }
        cx.notify();
    }

    /// 開關視窗時固定時鐘邊界，不把重新取得前景視為使用者已點入遊戲。
    pub(super) fn activation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(game) = &mut self.game {
            game.last = Instant::now();
            if !window.is_window_active() {
                game.release()
            }
            cx.notify();
        }
    }

    /// 建立獨立遊戲畫面和控制列。所有回呼綁定當前工作階段。
    pub(super) fn game_screen(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let play = &self.game.as_ref().unwrap().play;
        let session = play.session();
        let paused = play.paused();
        let pause = if paused { "Resume" } else { "Pause" };
        let button = |label: &'static str| {
            div()
                .id(label)
                .px_3()
                .py_1()
                .rounded_md()
                .bg(rgb(0x254440))
                .text_color(rgb(0x66e4c2))
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| this.game_control(session, label, cx)))
        };
        let bar = div()
            .flex()
            .items_center()
            .px_3()
            .gap_2()
            .h(px(48.))
            .flex_shrink_0()
            .bg(rgb(0x22252e))
            .child(button("Stop"))
            .child(button(pause))
            .when(paused, |d| d.child(button("Step")))
            .child(format!(
                "Play {session}  ·  Tick {}  ·  E × {}",
                play.tick(),
                play.interactions()
            ))
            .child(div().flex_1())
            .child(if play.focused() {
                "WASD / UJ · Drag · H reset · Esc release"
            } else {
                "Click viewport to focus"
            })
            .child("F6 pause · F7 step · F8 stop");
        let layout = self.current_stage(window);
        let measured = self.stage.clone();
        let mut stage = div().flex_1().relative().overflow_hidden().child(
            gpui::canvas(
                move |bounds, window, _| {
                    let size = window.viewport_size();
                    let next = Stage::measure(
                        Vec2::new(bounds.origin.x.into(), bounds.origin.y.into()),
                        Vec2::new(bounds.size.width.into(), bounds.size.height.into()),
                        window.scale_factor(),
                        Vec2::new(size.width.into(), size.height.into()),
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
        if let Some(plan) = self.view.presented()
            && let Some(image) = &self.image
            && layout.scale > 0.
        {
            let offset = layout.offset(plan);
            stage = stage.child(
                img(image.clone())
                    .absolute()
                    .left(px(offset.x))
                    .top(px(offset.y))
                    .w(px(plan.display.0 as f32 / layout.scale))
                    .h(px(plan.display.1 as f32 / layout.scale)),
            );
        }
        let stage = stage
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    if let Some(game) = this.game.as_mut().filter(|g| g.play.session() == session)
                        && window.is_window_active()
                    {
                        game.play.focus(true);
                        game.drag =
                            Some(Vec2::new(event.position.x.into(), event.position.y.into()));
                        game.play.event(
                            session,
                            HostEvent::MouseButton {
                                button: HostMouseButton::Left,
                                pressed: true,
                            },
                        );
                        cx.notify()
                    }
                }),
            )
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                if let Some(game) = this.game.as_mut().filter(|g| g.play.session() == session) {
                    game.release();
                    cx.notify()
                }
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x101116))
            .text_color(rgb(0xdfe2ec))
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if event.is_held || !window.is_window_active() {
                    return;
                }
                let key = event.keystroke.key.as_str();
                match key {
                    "f6" => this.game_control(session, pause, cx),
                    "f7" => this.game_control(session, "Step", cx),
                    "f8" => this.game_control(session, "Stop", cx),
                    _ => {
                        if let Some(game) =
                            this.game.as_mut().filter(|g| g.play.session() == session)
                        {
                            if key == "escape" {
                                game.release();
                                cx.notify()
                            } else if !event.keystroke.modifiers.control
                                && !event.keystroke.modifiers.alt
                            {
                                game.key(session, key, true)
                            }
                        }
                    }
                }
            }))
            .on_key_up(cx.listener(move |this, event: &KeyUpEvent, _, _| {
                if let Some(game) = &mut this.game {
                    game.key(session, &event.keystroke.key, false)
                }
            }))
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, _| {
                if let Some(game) = this.game.as_mut().filter(|g| g.play.session() == session)
                    && let Some(last) = &mut game.drag
                {
                    let pos = Vec2::new(event.position.x.into(), event.position.y.into());
                    let delta = pos - *last;
                    *last = pos;
                    game.play.event(
                        session,
                        HostEvent::MouseMotion {
                            dx: delta.x,
                            dy: delta.y,
                        },
                    );
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, _, _| {
                    if let Some(game) = this.game.as_mut().filter(|g| g.play.session() == session) {
                        game.drag = None;
                        game.play.event(
                            session,
                            HostEvent::MouseButton {
                                button: HostMouseButton::Left,
                                pressed: false,
                            },
                        );
                    }
                }),
            )
            .child(bar)
            .child(stage)
    }
}
