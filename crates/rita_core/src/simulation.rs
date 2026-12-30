//! 遊戲時鐘由 host 驅動。固定更新耗用虛擬時間，呈現可在兩個 tick 之間取樣。

use super::{ClockState, CoreRuntime};
use bevy_app::{App, First, FixedPostUpdate};
use bevy_ecs::prelude::{IntoScheduleConfigs, Res, ResMut, Resource};
use bevy_time::{Fixed, Time, TimeSystems, Virtual};
use bevy_transform::{
    TransformSystems,
    systems::{mark_dirty_trees, propagate_parent_transforms, sync_simple_transforms},
};

const MAX_TICKS_PER_FRAME: u32 = 6;

#[derive(Resource, Default)]
pub(super) struct PendingSteps(u32);

/// 兩個桌面 host 共用的遊戲時間操作，以一次按下為單位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimulationCommand {
    TogglePause,
    Step,
    HalfSpeed,
    NormalSpeed,
    DoubleSpeed,
}

/// 安裝 60 Hz 時鐘、倍率換算後的追趕上限，以及每個 tick 的 transform 傳播階段。
pub(super) fn configure(app: &mut App) {
    let fixed = Time::<Fixed>::from_hz(60.0);
    app.insert_resource(Time::<Virtual>::from_max_delta(
        fixed.timestep() * MAX_TICKS_PER_FRAME,
    ))
    .insert_resource(fixed)
    .init_resource::<PendingSteps>()
    .add_systems(First, apply_paused_steps.after(TimeSystems))
    .add_systems(
        FixedPostUpdate,
        (
            mark_dirty_trees,
            propagate_parent_transforms,
            sync_simple_transforms,
        )
            .chain()
            .in_set(TransformSystems::Propagate),
    );
}

impl CoreRuntime {
    /// 套用時間控制。只有遊戲暫停時接受單步，host 掛起時忽略命令。
    pub fn control_time(&mut self, command: SimulationCommand) {
        if self.clock == ClockState::Suspended {
            return;
        }
        let world = self.app.world_mut();
        match command {
            SimulationCommand::TogglePause => {
                world.resource_mut::<Time<Virtual>>().toggle();
                world.resource_mut::<PendingSteps>().0 = 0;
            }
            SimulationCommand::Step => {
                if world.resource::<Time<Virtual>>().is_paused() {
                    let mut queue = world.resource_mut::<PendingSteps>();
                    queue.0 = queue.0.saturating_add(1);
                }
            }
            SimulationCommand::HalfSpeed => world
                .resource_mut::<Time<Virtual>>()
                .set_relative_speed(0.5),
            SimulationCommand::NormalSpeed => world
                .resource_mut::<Time<Virtual>>()
                .set_relative_speed(1.0),
            SimulationCommand::DoubleSpeed => world
                .resource_mut::<Time<Virtual>>()
                .set_relative_speed(2.0),
        }
    }
}

/// 在 Bevy 更新虛擬時鐘後發放完整步長，讓正常 fixed loop 消耗它並保留原有餘數。
fn apply_paused_steps(
    mut queue: ResMut<PendingSteps>,
    fixed: Res<Time<Fixed>>,
    mut game: ResMut<Time<Virtual>>,
    mut time: ResMut<Time>,
) {
    if queue.0 > 0 && game.is_paused() {
        let steps = queue.0.min(MAX_TICKS_PER_FRAME);
        queue.0 -= steps;
        game.advance_by(fixed.timestep() * steps);
        *time = game.as_generic();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_app::{FixedLast, FixedUpdate};
    use bevy_ecs::prelude::{ChildOf, Commands, World};
    use bevy_transform::components::{GlobalTransform, Transform};
    use rita_platform::HostEvent;
    use std::time::Duration;

    /// 用相同的總時間驅動三種呈現頻率，檢查固定 tick 的累積量與步長。
    #[test]
    fn fixed_time_is_independent_of_render_frequency() {
        for hz in [30, 60, 144] {
            let mut runtime = CoreRuntime::start(|_| Ok(())).unwrap();
            runtime.advance(Duration::ZERO);
            let step = runtime.world().resource::<Time<Fixed>>().timestep();
            assert_eq!(step, Duration::from_secs_f64(1.0 / 60.0));
            let total = step * 60;
            let mut previous = Duration::ZERO;
            for frame in 1..=hz {
                let now = total * frame / hz;
                runtime.advance(now - previous);
                previous = now;
            }
            let fixed = runtime.world().resource::<Time<Fixed>>();
            assert_eq!(fixed.elapsed(), total);
            assert_eq!(fixed.overstep(), Duration::ZERO);
        }
    }

    /// 檢查倍率、長幀上限、暫停中的多次單步及掛起／恢復時的佇列清理。
    #[test]
    fn scaled_time_and_steps_share_a_bounded_fixed_loop() {
        let mut rt = CoreRuntime::start(|_| Ok(())).unwrap();
        rt.advance(Duration::ZERO);
        let step = rt.world().resource::<Time<Fixed>>().timestep();
        rt.control_time(SimulationCommand::HalfSpeed);
        rt.advance(step * 2);
        assert_eq!(rt.world().resource::<Time<Fixed>>().elapsed(), step);
        rt.control_time(SimulationCommand::DoubleSpeed);
        rt.advance(step);
        assert_eq!(rt.world().resource::<Time<Fixed>>().elapsed(), step * 3);
        rt.advance(Duration::from_secs(2));
        assert_eq!(rt.world().resource::<Time<Fixed>>().elapsed(), step * 9);
        rt.control_time(SimulationCommand::NormalSpeed);
        rt.advance(step / 2);
        rt.control_time(SimulationCommand::TogglePause);
        rt.advance(Duration::from_secs(1));
        let frozen = rt.world().resource::<Time<Virtual>>().elapsed();
        for _ in 0..8 {
            rt.control_time(SimulationCommand::Step);
        }
        rt.advance(Duration::ZERO);
        assert_eq!(rt.world().resource::<Time<Fixed>>().elapsed(), step * 15);
        rt.advance(Duration::ZERO);
        assert_eq!(
            rt.world().resource::<Time<Virtual>>().elapsed(),
            frozen + step * 8
        );
        assert_eq!(rt.world().resource::<Time<Fixed>>().overstep(), step / 2);
        rt.control_time(SimulationCommand::Step);
        rt.handle_event(HostEvent::Suspended);
        rt.control_time(SimulationCommand::Step);
        rt.handle_event(HostEvent::Resumed);
        rt.advance(Duration::from_secs(90));
        assert_eq!(rt.world().resource::<Time<Fixed>>().elapsed(), step * 17);
        rt.control_time(SimulationCommand::TogglePause);
        rt.control_time(SimulationCommand::Step);
        rt.advance(step);
        assert_eq!(rt.world().resource::<Time<Fixed>>().elapsed(), step * 18);
    }

    /// 驗證同幀的每個 tick 都能在 FixedLast 讀到 deferred 父位移套用後的子世界座標。
    #[test]
    fn each_fixed_tick_propagates_deferred_parent_transforms() {
        #[derive(Resource, Default)]
        struct Observations(Vec<f32>);

        let mut rt = CoreRuntime::start(|app| {
            let parent = app.world_mut().spawn(Transform::default()).id();
            let child = app
                .world_mut()
                .spawn((Transform::from_xyz(2.0, 0.0, 0.0), ChildOf(parent)))
                .id();
            app.init_resource::<Observations>()
                .add_systems(
                    FixedUpdate,
                    move |mut commands: Commands, time: Res<Time<Fixed>>| {
                        let tick = time.elapsed().as_nanos() / time.timestep().as_nanos();
                        commands
                            .entity(parent)
                            .insert(Transform::from_xyz(tick as f32, 0.0, 0.0));
                    },
                )
                .add_systems(FixedLast, move |world: &mut World| {
                    let x = world.get::<GlobalTransform>(child).unwrap().translation().x;
                    world.resource_mut::<Observations>().0.push(x);
                });
            Ok(())
        })
        .unwrap();
        rt.advance(Duration::ZERO);
        let step = rt.world().resource::<Time<Fixed>>().timestep();
        rt.advance(step * 3);
        assert_eq!(rt.world().resource::<Observations>().0, [3.0, 4.0, 5.0]);
    }
}
