//! A single host thread owns the Bevy app, supplies time, and delivers platform events.

pub mod camera;
pub mod cpu_assets;
pub mod identity;
pub mod input;
pub mod movement;
pub mod platform_assets;
pub mod portable;
pub mod scene;
pub mod scene_asset;
mod simulation;
pub use simulation::SimulationCommand;

use bevy_app::{App, PluginsState, TaskPoolPlugin};
use bevy_ecs::{
    message::Messages,
    prelude::{Entity, World},
};
use bevy_input::{
    ButtonInput, ButtonState, InputPlugin,
    keyboard::{Key, KeyCode, KeyboardInput, NativeKey},
    mouse::{AccumulatedMouseMotion, MouseButton, MouseButtonInput, MouseMotion},
};
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use bevy_transform::TransformPlugin;
use input::{Action, ActionInput, PendingInput};
use rita_platform::{HostEvent, HostKey, HostMouseButton};
use std::time::Duration;

#[derive(Clone, Copy, Eq, PartialEq)]
enum ClockState {
    Running,
    Suspended,
    JustResumed,
}

/// A ready-to-update runtime with a single synthetic input source per World.
pub struct CoreRuntime {
    app: App,
    input_source: Entity,
    input_focused: bool,
    clock: ClockState,
}

impl CoreRuntime {
    /// Install common plugins and caller-provided game setup before finalizing a ready App.
    pub fn start(configure: impl FnOnce(&mut App) -> anyhow::Result<()>) -> anyhow::Result<Self> {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            InputPlugin,
            TransformPlugin,
        ));
        simulation::configure(&mut app);
        input::configure(&mut app);
        identity::configure(&mut app)?;
        scene::configure(&mut app);
        configure(&mut app)?;
        let state = app.plugins_state();
        anyhow::ensure!(
            state == PluginsState::Ready,
            "core startup requires ready plugins, got {state:?}"
        );
        app.finish();
        app.cleanup();
        let input_source = app.world_mut().spawn_empty().id();
        Ok(Self {
            app,
            input_source,
            input_focused: true,
            clock: ClockState::Running,
        })
    }

    /// Lend the World for asset/simulation queries until the next mutable borrow.
    pub fn world(&self) -> &World {
        self.app.world()
    }

    /// Let game code apply results and mutations on the owning thread.
    pub fn world_mut(&mut self) -> &mut World {
        self.app.world_mut()
    }

    /// Run one host update, skipping suspension and rebasing elapsed time on resume.
    pub fn advance(&mut self, elapsed: Duration) {
        let step = match self.clock {
            ClockState::Suspended => return,
            ClockState::JustResumed => Duration::ZERO,
            ClockState::Running => elapsed.min(Duration::from_millis(100)),
        };
        self.clock = ClockState::Running;
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(step));
        self.app.update();
    }

    /// 將移動及其他遊戲實體鍵投遞給 Bevy，並保留對應的固定更新動作。
    pub fn key(&mut self, code: KeyCode, pressed: bool) {
        if !self.accepts_input() {
            return;
        }
        let logical_key = match code {
            KeyCode::ArrowLeft => Key::ArrowLeft,
            KeyCode::ArrowRight => Key::ArrowRight,
            KeyCode::ArrowUp => Key::ArrowUp,
            KeyCode::ArrowDown => Key::ArrowDown,
            KeyCode::KeyW => Key::Character("w".into()),
            KeyCode::KeyA => Key::Character("a".into()),
            KeyCode::KeyS => Key::Character("s".into()),
            KeyCode::KeyD => Key::Character("d".into()),
            KeyCode::KeyU => Key::Character("u".into()),
            KeyCode::KeyJ => Key::Character("j".into()),
            KeyCode::KeyH => Key::Character("h".into()),
            KeyCode::KeyE => Key::Character("e".into()),
            KeyCode::KeyC => Key::Character("c".into()),
            _ => Key::Unidentified(NativeKey::Unidentified),
        };
        let world = self.app.world_mut();
        world.resource_mut::<PendingInput>().key(code, pressed);
        world.write_message(KeyboardInput {
            key_code: code,
            logical_key,
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            text: None,
            repeat: false,
            window: self.input_source,
        });
    }

    /// 在下一次更新前依序接收玩家及鏡頭鍵盤、滑鼠、焦點與生命週期事件。
    pub fn handle_event(&mut self, event: HostEvent) {
        match event {
            HostEvent::Key { key, pressed } => {
                let code = match key {
                    HostKey::ArrowLeft => KeyCode::ArrowLeft,
                    HostKey::ArrowRight => KeyCode::ArrowRight,
                    HostKey::ArrowUp => KeyCode::ArrowUp,
                    HostKey::ArrowDown => KeyCode::ArrowDown,
                    HostKey::KeyW => KeyCode::KeyW,
                    HostKey::KeyA => KeyCode::KeyA,
                    HostKey::KeyS => KeyCode::KeyS,
                    HostKey::KeyD => KeyCode::KeyD,
                    HostKey::KeyU => KeyCode::KeyU,
                    HostKey::KeyJ => KeyCode::KeyJ,
                    HostKey::KeyH => KeyCode::KeyH,
                    HostKey::KeyE => KeyCode::KeyE,
                    HostKey::KeyC => KeyCode::KeyC,
                };
                self.key(code, pressed);
            }
            HostEvent::MouseButton {
                button: HostMouseButton::Left,
                pressed,
            } if self.accepts_input() => {
                let world = self.app.world_mut();
                world
                    .resource_mut::<PendingInput>()
                    .button(Action::Look, pressed);
                world.write_message(MouseButtonInput {
                    button: MouseButton::Left,
                    state: if pressed {
                        ButtonState::Pressed
                    } else {
                        ButtonState::Released
                    },
                    window: self.input_source,
                });
            }
            HostEvent::MouseMotion { dx, dy }
                if self.accepts_input() && dx.is_finite() && dy.is_finite() =>
            {
                let world = self.app.world_mut();
                world.resource_mut::<PendingInput>().motion(dx, dy);
                world.write_message(MouseMotion {
                    delta: [dx, dy].into(),
                });
            }
            HostEvent::FocusGained => self.input_focused = true,
            HostEvent::FocusLost => {
                self.input_focused = false;
                self.clear_input();
            }
            HostEvent::Suspended => {
                self.clear_input();
                self.app
                    .insert_resource(simulation::PendingSteps::default());
                self.clock = ClockState::Suspended;
            }
            HostEvent::Resumed if self.clock == ClockState::Suspended => {
                self.clock = ClockState::JustResumed;
            }
            HostEvent::Resumed | HostEvent::MouseButton { .. } | HostEvent::MouseMotion { .. } => {}
        }
    }

    /// 由前景焦點及 OS 掛起狀態共同決定是否接受裝置事件。
    fn accepts_input(&self) -> bool {
        self.input_focused && self.clock != ClockState::Suspended
    }

    /// 清除上一個焦點的鍵盤、滑鼠與待消費遊戲動作。
    fn clear_input(&mut self) {
        let world = self.app.world_mut();
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.resource_mut::<ButtonInput<Key>>().reset_all();
        world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        world.resource_mut::<AccumulatedMouseMotion>().delta = Default::default();
        world.resource_mut::<Messages<KeyboardInput>>().clear();
        world.resource_mut::<Messages<MouseButtonInput>>().clear();
        world.resource_mut::<Messages<MouseMotion>>().clear();
        world.insert_resource(PendingInput::default());
        world.insert_resource(ActionInput::default());
    }

    /// Consume the runtime and release its World and plugin-owned resources.
    pub fn stop(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_app::FixedUpdate;
    use bevy_ecs::prelude::{ResMut, Resource};
    use std::sync::Arc;

    #[derive(Resource)]
    struct GameState {
        ticks: usize,
        _lifetime: Arc<()>,
    }

    /// A failed setup releases the partially assembled World and preserves the host's error.
    #[test]
    fn failed_setup_releases_world() {
        let lifetime = Arc::new(());
        let result = CoreRuntime::start(|app| {
            app.insert_resource(GameState {
                ticks: 0,
                _lifetime: lifetime.clone(),
            });
            anyhow::bail!("game configuration failed")
        });
        assert_eq!(
            result.err().unwrap().to_string(),
            "game configuration failed"
        );
        assert_eq!(Arc::strong_count(&lifetime), 1);
    }

    /// Drive a game through input, a background interval and shutdown without a window.
    #[test]
    fn host_events_rebase_time_and_release_state() {
        let lifetime = Arc::new(());
        let mut runtime = CoreRuntime::start(|app| {
            app.insert_resource(GameState {
                ticks: 0,
                _lifetime: lifetime.clone(),
            })
            .add_systems(FixedUpdate, |mut state: ResMut<GameState>| state.ticks += 1);
            Ok(())
        })
        .unwrap();
        let tick = Duration::from_secs_f64(1.0 / 60.0);
        runtime.advance(Duration::ZERO);
        runtime.handle_event(HostEvent::Key {
            key: HostKey::ArrowLeft,
            pressed: true,
        });
        runtime.advance(tick);
        assert_eq!(runtime.world().resource::<GameState>().ticks, 1);
        assert!(
            runtime
                .world()
                .resource::<ButtonInput<KeyCode>>()
                .pressed(KeyCode::ArrowLeft)
        );
        runtime.handle_event(HostEvent::Key {
            key: HostKey::ArrowDown,
            pressed: true,
        });
        runtime.handle_event(HostEvent::Suspended);
        runtime.handle_event(HostEvent::Key {
            key: HostKey::ArrowUp,
            pressed: true,
        });
        runtime.advance(Duration::from_secs(90));
        runtime.handle_event(HostEvent::Resumed);
        runtime.advance(Duration::from_secs(90));
        assert_eq!(runtime.world().resource::<GameState>().ticks, 1);
        assert_eq!(
            runtime
                .world()
                .resource::<ButtonInput<KeyCode>>()
                .get_pressed()
                .count(),
            0
        );
        assert_eq!(
            runtime
                .world()
                .resource::<ButtonInput<Key>>()
                .get_pressed()
                .count(),
            0
        );
        runtime.handle_event(HostEvent::Resumed);
        runtime.advance(tick);
        assert_eq!(runtime.world().resource::<GameState>().ticks, 2);
        runtime.stop();
        assert_eq!(Arc::strong_count(&lifetime), 1);
    }
}
