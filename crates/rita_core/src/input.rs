//! 平台輸入只在固定更新的邊界轉換成遊戲 actions。

use bevy_app::{App, FixedFirst};
use bevy_ecs::prelude::{IntoScheduleConfigs, ResMut, Resource, SystemSet};
use serde::{Deserialize, Serialize};

/// 在 FixedFirst 產出真人輸入，重播系統可明確排在此集合之後。
#[derive(SystemSet, Clone, Debug, Hash, Eq, PartialEq)]
pub struct PublishInput;
use bevy_input::keyboard::KeyCode;
use std::{collections::HashSet, mem};

/// 遊戲可見的按鈕動作。方向鍵與拖曳也會產生可觀察的按下／放開。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    WalkForward,
    StrafeLeft,
    WalkBack,
    StrafeRight,
    Ascend,
    Descend,
    ReturnHome,
    Look,
    Interact,
    SwitchView,
}

/// 一次有效的按下或放開，依主機的到達順序交付。
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionEdge {
    pub action: Action,
    pub pressed: bool,
}

/// 每個 FixedUpdate 唯讀的動作狀態，由同一 tick 的 FixedFirst 發布。
#[derive(Clone, Debug, Default, PartialEq, Resource, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionInput {
    /// 持續方向，右、上為正，每軸取 -1、0、1。
    pub movement: [f32; 2],
    /// 玩家平移的右、前、上三軸，與方向鍵控制的鏡位獨立。
    pub travel: [f32; 3],
    /// 自上次 tick 起累積的拖曳像素，右、下為正。
    pub look_delta: [f32; 2],
    /// 自上次 tick 起收到的有序按鍵／按鈕變化。
    pub edges: Vec<ActionEdge>,
}

#[derive(Default, Resource)]
pub(super) struct PendingInput {
    held: HashSet<Action>,
    edges: Vec<ActionEdge>,
    look_delta: [f32; 2],
}

impl PendingInput {
    /// 將 Bevy 與 host 的實體鍵映射到玩家平移、回到起點及原有動作。
    pub(super) fn key(&mut self, code: KeyCode, pressed: bool) {
        let action = match code {
            KeyCode::ArrowLeft => Action::MoveLeft,
            KeyCode::ArrowRight => Action::MoveRight,
            KeyCode::ArrowUp => Action::MoveUp,
            KeyCode::ArrowDown => Action::MoveDown,
            KeyCode::KeyW => Action::WalkForward,
            KeyCode::KeyA => Action::StrafeLeft,
            KeyCode::KeyS => Action::WalkBack,
            KeyCode::KeyD => Action::StrafeRight,
            KeyCode::KeyU => Action::Ascend,
            KeyCode::KeyJ => Action::Descend,
            KeyCode::KeyH => Action::ReturnHome,
            KeyCode::KeyE => Action::Interact,
            KeyCode::KeyC => Action::SwitchView,
            _ => return,
        };
        self.button(action, pressed);
    }

    /// 更新持續按住狀態，並排入真正改變狀態的事件。
    pub(super) fn button(&mut self, action: Action, pressed: bool) {
        let changed = if pressed {
            self.held.insert(action)
        } else {
            self.held.remove(&action)
        };
        if changed {
            self.edges.push(ActionEdge { action, pressed });
        }
    }

    /// 累積按住拖曳鍵期間的有效位移；保留同一 tick 內放開前的移動。
    pub(super) fn motion(&mut self, dx: f32, dy: f32) {
        let next = [self.look_delta[0] + dx, self.look_delta[1] + dy];
        if self.held.contains(&Action::Look) && next[0].is_finite() && next[1].is_finite() {
            self.look_delta = next;
        }
    }
}

/// 安裝與 World 同壽命的待處理輸入，以及供固定系統讀取的 snapshot。
pub(super) fn configure(app: &mut App) {
    app.init_resource::<PendingInput>()
        .init_resource::<ActionInput>()
        .add_systems(FixedFirst, begin_tick.in_set(PublishInput));
}

/// 發布持續狀態和只存活一個 tick 的平移短按，再移交有序邊緣與拖曳量。
fn begin_tick(mut pending: ResMut<PendingInput>, mut input: ResMut<ActionInput>) {
    let held = |action| i8::from(pending.held.contains(&action));
    input.movement = [
        f32::from(held(Action::MoveRight) - held(Action::MoveLeft)),
        f32::from(held(Action::MoveUp) - held(Action::MoveDown)),
    ];
    // 同一個 tick 前按下又放開的平移鍵也會前進一步，不延續至補跑的 tick。
    let active = |action| {
        i8::from(
            pending.held.contains(&action)
                || pending
                    .edges
                    .iter()
                    .any(|edge| edge.action == action && edge.pressed),
        )
    };
    input.travel = [
        f32::from(active(Action::StrafeRight) - active(Action::StrafeLeft)),
        f32::from(active(Action::WalkForward) - active(Action::WalkBack)),
        f32::from(active(Action::Ascend) - active(Action::Descend)),
    ];
    input.look_delta = mem::take(&mut pending.look_delta);
    input.edges.clear();
    mem::swap(&mut input.edges, &mut pending.edges);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreRuntime;
    use bevy_app::FixedUpdate;
    use bevy_ecs::prelude::Res;
    use rita_platform::{HostEvent, HostKey, HostMouseButton};
    use std::time::Duration;

    const STEP: Duration = Duration::from_nanos(16_666_667);

    #[derive(Resource, Default)]
    struct ObservedTicks(Vec<ActionInput>);

    /// 啟動 headless runtime，讓一個 FixedUpdate 消費者記下每次收到的狀態。
    fn observe_ticks() -> CoreRuntime {
        let mut runtime = CoreRuntime::start(|app| {
            app.init_resource::<ObservedTicks>().add_systems(
                FixedUpdate,
                |actions: Res<ActionInput>, mut observed: ResMut<ObservedTicks>| {
                    observed.0.push(actions.clone());
                },
            );
            Ok(())
        })
        .unwrap();
        runtime.advance(Duration::ZERO);
        runtime
    }

    /// 短按只走一步，持續按鍵跨 tick，反向抵消且失焦會清掉所有平移輸入。
    #[test]
    fn travel_survives_no_tick_and_clears_on_blur() {
        let mut runtime = observe_ticks();
        for key in [HostKey::KeyW, HostKey::KeyD, HostKey::KeyU, HostKey::KeyJ] {
            runtime.handle_event(HostEvent::Key { key, pressed: true });
        }
        runtime.advance(Duration::ZERO);
        runtime.handle_event(HostEvent::Key {
            key: HostKey::KeyD,
            pressed: false,
        });
        runtime.advance(STEP * 2);
        runtime.handle_event(HostEvent::Key {
            key: HostKey::KeyA,
            pressed: true,
        });
        runtime.handle_event(HostEvent::FocusLost);
        runtime.handle_event(HostEvent::FocusGained);
        runtime.advance(STEP);
        let ticks = &runtime.world().resource::<ObservedTicks>().0;
        assert_eq!(ticks[0].travel, [1., 1., 0.]);
        assert_eq!(ticks[1].travel, [0., 1., 0.]);
        assert_eq!(ticks[2], ActionInput::default());
    }

    /// 短按橫跨兩個無 tick 的畫面，下一個 tick 依序收到按下及放開。
    #[test]
    fn edges_wait_for_a_tick_and_keep_order() {
        let mut runtime = observe_ticks();
        for pressed in [true, false] {
            runtime.handle_event(HostEvent::Key {
                key: HostKey::KeyE,
                pressed,
            });
            runtime.advance(STEP / 4);
        }
        assert!(runtime.world().resource::<ObservedTicks>().0.is_empty());
        runtime.advance(STEP - (STEP / 4) * 2);
        assert_eq!(
            runtime.world().resource::<ObservedTicks>().0[0].edges,
            [
                ActionEdge {
                    action: Action::Interact,
                    pressed: true,
                },
                ActionEdge {
                    action: Action::Interact,
                    pressed: false,
                },
            ]
        );
    }

    /// 同一畫面跑三次 tick 時，只在第一個交付 Interact，重複按下亦去重。
    #[test]
    fn interact_is_delivered_once_across_multiple_ticks() {
        let mut runtime = observe_ticks();
        for _ in 0..2 {
            runtime.handle_event(HostEvent::Key {
                key: HostKey::KeyE,
                pressed: true,
            });
        }
        runtime.advance(STEP * 3);
        let observed = &runtime.world().resource::<ObservedTicks>().0;
        assert_eq!(observed.len(), 3);
        assert_eq!(
            observed[0].edges,
            [ActionEdge {
                action: Action::Interact,
                pressed: true,
            }]
        );
        assert!(observed[1..].iter().all(|tick| tick.edges.is_empty()));
    }

    /// 失焦清除方向、待處理邊緣與位移。重獲焦點需有新的按下才會移動。
    #[test]
    fn focus_loss_discards_held_and_pending_input() {
        let mut runtime = observe_ticks();
        let direction = HostEvent::Key {
            key: HostKey::ArrowRight,
            pressed: true,
        };
        runtime.handle_event(direction);
        runtime.advance(STEP);
        runtime.handle_event(HostEvent::Key {
            key: HostKey::KeyC,
            pressed: true,
        });
        runtime.handle_event(HostEvent::MouseButton {
            button: HostMouseButton::Left,
            pressed: true,
        });
        runtime.handle_event(HostEvent::MouseMotion { dx: 4.0, dy: 7.0 });
        runtime.handle_event(HostEvent::FocusLost);
        runtime.handle_event(direction);
        runtime.handle_event(HostEvent::FocusGained);
        runtime.advance(STEP);
        runtime.handle_event(direction);
        runtime.advance(STEP);

        let observed = &runtime.world().resource::<ObservedTicks>().0;
        assert_eq!(observed[0].movement, [1.0, 0.0]);
        assert_eq!(observed[1], ActionInput::default());
        assert_eq!(observed[2].movement, [1.0, 0.0]);
    }

    /// 拖曳位移只累積於按住區間，跨零 tick 保留並在多 tick 中只送一次。
    #[test]
    fn relative_motion_is_single_tick_input() {
        let mut runtime = observe_ticks();
        runtime.handle_event(HostEvent::MouseMotion { dx: 1.0, dy: 1.0 });
        runtime.handle_event(HostEvent::MouseButton {
            button: HostMouseButton::Left,
            pressed: true,
        });
        runtime.handle_event(HostEvent::MouseMotion { dx: 4.0, dy: -2.0 });
        runtime.advance(Duration::ZERO);
        runtime.handle_event(HostEvent::MouseMotion { dx: 3.0, dy: 6.0 });
        runtime.handle_event(HostEvent::MouseMotion {
            dx: f32::NAN,
            dy: 8.0,
        });
        runtime.handle_event(HostEvent::MouseButton {
            button: HostMouseButton::Left,
            pressed: false,
        });
        runtime.handle_event(HostEvent::MouseMotion { dx: 1.0, dy: 1.0 });
        runtime.advance(STEP * 2);
        let observed = &runtime.world().resource::<ObservedTicks>().0;
        assert_eq!(observed[0].look_delta, [7.0, 4.0]);
        assert_eq!(observed[1], ActionInput::default());
    }
}
