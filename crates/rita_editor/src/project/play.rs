//! Editor 宿主的獨立試玩。CoreRuntime 只取得驗證過的 CPU 資產與新建實體。
pub mod replay;
use super::{Project, resolve};
use anyhow::{Context, Result, ensure};
use bevy_app::{FixedFirst, FixedLast, FixedUpdate};
use bevy_ecs::prelude::{Entity, IntoScheduleConfigs, Query, Res, ResMut, Resource};
use bevy_math::Vec3;
use bevy_time::{Fixed, Time};
use bevy_transform::components::{GlobalTransform, Transform};
use rita_core::{
    CoreRuntime, SimulationCommand,
    cpu_assets::MeshInstance,
    identity::SceneEntityId,
    input::{Action, ActionInput, PublishInput},
    scene::{find_entity, spawn_entity},
    scene_asset::{PixelProfile, document::SceneDocument},
};
use rita_platform::HostEvent;
use rita_render::RenderObject;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

#[derive(Resource)]
struct Driver {
    target: Entity,
    home: Transform,
    tick: u64,
    interactions: u64,
}

#[derive(Resource)]
struct Members(Vec<(u128, Entity)>);

pub struct Play {
    pub scene: SceneDocument,
    pub revision: u64,
    pub profile: PixelProfile,
    pub layers: u32,
    runtime: CoreRuntime,
    session: u64,
    paused: bool,
    focused: bool,
}

/// 固定更新的最小試玩行為。操作只作用於試玩目標，與作者 Gizmo 分離。
fn simulate(
    time: Res<Time<Fixed>>,
    input: Res<ActionInput>,
    mut driver: ResMut<Driver>,
    mut poses: Query<&mut Transform>,
) {
    driver.tick += 1;
    let Ok(mut pose) = poses.get_mut(driver.target) else {
        return;
    };
    let [right, forward, up] = input.travel;
    let [x, y] = input.movement;
    pose.translation += Vec3::new(right + x, up + y, -forward) * time.delta_secs() * 4.;
    pose.rotate_y(input.look_delta[0] * 0.005);
    pose.rotate_local_x(input.look_delta[1] * 0.005);
    for edge in &input.edges {
        if edge.pressed {
            match edge.action {
                Action::ReturnHome => *pose = driver.home,
                Action::Interact => driver.interactions += 1,
                _ => {}
            }
        }
    }
}

impl Play {
    /// 在獨立 App 建立完整階層，透過穩定 ID 查找，僅與編輯世界共享不可變的 CPU 資產。
    pub fn start(project: &Project, target: u128) -> Result<Self> {
        let root = resolve(project.path.parent().unwrap(), &project.settings.assets)?;
        project.verify_prefabs()?;
        project.verify_inputs(&root, &project.inputs)?;
        // 固定未另存的原稿，包括 EntityRef 及尚未安裝遊戲系統的自訂元件。
        let scene = project.document.flattened()?;
        let mut runtime = CoreRuntime::start(|app| {
            let world = app.world_mut();
            let mut members = Vec::new();
            for n in &project.edit.nodes {
                let id = SceneEntityId::from_u128(n.object.id);
                let edit = project.edit.world();
                let original = find_entity(edit, id).context("missing edit entity")?;
                let mesh = edit
                    .get::<MeshInstance>(original)
                    .context("missing edit mesh")?;
                let entity = spawn_entity(world, id, n.local, n.parent)?;
                world.entity_mut(entity).insert(mesh.clone());
                members.push((n.object.id, entity));
            }
            members.sort_unstable_by_key(|(id, _)| *id);
            world.insert_resource(Members(members));
            let actor = find_entity(world, SceneEntityId::from_u128(target))
                .context("unknown Play target")?;
            let home = *world
                .get::<Transform>(actor)
                .context("missing Play transform")?;
            world.insert_resource(Driver {
                target: actor,
                home,
                tick: 0,
                interactions: 0,
            });
            app.add_systems(FixedFirst, replay::inject.after(PublishInput))
                .add_systems(FixedUpdate, simulate)
                .add_systems(FixedLast, replay::observe);
            Ok(())
        })?;
        runtime.handle_event(HostEvent::FocusLost);
        runtime.advance(Duration::ZERO);
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let session = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| anyhow::anyhow!("Play session exhausted"))?;
        Ok(Self {
            scene,
            revision: project.snapshot().revision,
            profile: project.edit.profile.clone(),
            layers: project.settings.layers,
            runtime,
            session,
            paused: false,
            focused: false,
        })
    }

    /// 本程序內不重用的工作階段識別，供視窗和讀回回呼核對。
    pub fn session(&self) -> u64 {
        self.session
    }

    /// 已完成的固定 tick 數，與畫面編號無關。
    pub fn tick(&self) -> u64 {
        self.runtime.world().resource::<Driver>().tick
    }

    /// 查詢本次試玩的互動按下次數。
    pub fn interactions(&self) -> u64 {
        self.runtime.world().resource::<Driver>().interactions
    }

    /// 只有暫停狀態可以執行 Step。
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// 查詢目前遊戲是否擁有裝置事件。
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// 失焦時交由 Core 清空按住狀態、邊緣和拖曳量。錄製輸入永遠不接收裝置焦點。
    pub fn focus(&mut self, active: bool) {
        let active = active && !self.runtime.world().contains_resource::<replay::Tape>();
        if self.focused != active {
            self.focused = active;
            self.runtime.handle_event(if active {
                HostEvent::FocusGained
            } else {
                HostEvent::FocusLost
            });
        }
    }

    /// 僅轉送同一工作階段的前景遊戲裝置事件，不接受偽裝成輸入的時鐘或焦點命令。
    pub fn event(&mut self, session: u64, event: HostEvent) {
        if self.focused
            && session == self.session
            && matches!(
                event,
                HostEvent::Key { .. }
                    | HostEvent::MouseButton { .. }
                    | HostEvent::MouseMotion { .. }
            )
        {
            self.runtime.handle_event(event);
        }
    }

    /// 切換 Core 虛擬時鐘，拒絕重複控制，暫停期間不累計牆鐘時間。
    pub fn pause(&mut self, paused: bool) -> Result<()> {
        ensure!(paused != self.paused, "invalid pause transition");
        self.runtime.control_time(SimulationCommand::TogglePause);
        self.paused = paused;
        Ok(())
    }

    /// 依序發放單一步長並立即執行，保留既有不足一步的餘額。
    pub fn step(&mut self) -> Result<()> {
        ensure!(self.paused, "Step requires Pause");
        let tick = self.tick();
        self.runtime.control_time(SimulationCommand::Step);
        self.advance(Duration::ZERO);
        ensure!(self.tick() == tick + 1, "Step did not advance one tick");
        Ok(())
    }

    /// 交給 M1 時鐘做零步或多步更新，不以影格數推估遊戲進度。
    pub fn advance(&mut self, elapsed: Duration) {
        self.runtime.advance(elapsed)
    }

    /// 從試玩 World 擷取已傳播的實體矩陣和材質，沿用作者可見層。
    pub fn objects(&self, layers: u32) -> Vec<RenderObject> {
        let world = self.runtime.world();
        world
            .resource::<Members>()
            .0
            .iter()
            .filter_map(|&(id, e)| {
                let mesh = world.get::<MeshInstance>(e)?;
                if mesh.layers & layers == 0 {
                    return None;
                }
                let matrix = world.get::<GlobalTransform>(e)?.to_matrix().to_cols_array();
                Some(mesh.render_object(SceneEntityId::from_u128(id), matrix))
            })
            .collect()
    }

    /// 耗用整份試玩狀態，停止後不會回填任何作者資料。
    pub fn stop(self) {
        self.runtime.stop()
    }
}

#[cfg(test)]
mod tests;
