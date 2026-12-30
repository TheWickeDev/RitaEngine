//! Host-owned Bevy runtime; UI code calls update and receives owned camera data.

pub use crate::assets::Scenario;
use crate::assets::{ROOM_GUID, ROOM_KEY, RoomAsset, RoomLoader, SCENE_GUID, SCENE_KEY};
use bevy_app::FixedUpdate;
use bevy_asset::{AssetApp, AssetPath, AssetPlugin, AssetServer, Assets, Handle, LoadState};
use bevy_ecs::prelude::*;
use bevy_input::keyboard::KeyCode;
use bevy_math::{Mat4, Vec2, Vec3, Vec4};
use bevy_time::{Fixed, Time, Virtual};
use bevy_transform::components::{GlobalTransform, Transform};
pub use rita_core::SimulationCommand;
use rita_core::camera::CameraView;
pub use rita_core::camera::{Camera, CameraRig, Projection};
use rita_core::movement::{MovementConstraint, MovementPlane};
use rita_core::{
    CoreRuntime,
    cpu_assets::MeshInstance,
    identity::{AssetCatalog, SceneEntityId},
    input::{Action, ActionInput},
    platform_assets::HostServices,
    scene,
    scene_asset::{PixelProfile, SceneAsset, SceneLoader},
};
use rita_platform::PlatformServices;
pub use rita_platform::{HostEvent, HostKey, HostMouseButton};
use rita_render::{DebugView, RenderFrame, RenderObject};
use std::{
    path::Path,
    sync::{Arc, atomic::AtomicUsize},
    time::Duration,
};

#[derive(Resource)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub paused: bool,
    pub ticks: u64,
    pub speed: f32,
}

/// 上一個固定 tick 的活動鏡位 yaw／pitch。直接拖曳或單步會使兩個呈現端點重合。
#[derive(Resource, Default)]
struct PreviousOrbit(Option<Vec2>);

/// 由各宿主共用的鏡頭操作，與固定 tick 的 C 切換動作分開。
#[derive(Clone, Copy)]
pub enum CameraCommand {
    Select(CameraRig),
    Cycle,
    ToggleProjection,
    ZoomIn,
    ZoomOut,
    ToggleClip,
    Reset,
}

/// Pixel Room 的控制選擇，獨立於鏡位及投影。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MovementMode {
    #[default]
    XZ,
    XY,
    Incline,
    Free3D,
}

impl MovementMode {
    pub const ALL: [Self; 4] = [Self::XZ, Self::XY, Self::Incline, Self::Free3D];

    /// 工具列、主機診斷與測試共用同一組名稱。
    pub fn label(self) -> &'static str {
        match self {
            Self::XZ => "XZ",
            Self::XY => "XY",
            Self::Incline => "Slope",
            Self::Free3D => "Free 3D",
        }
    }

    /// 將示範模式轉為核心約束。斜面沿 +X 與上升的 −Z 方向延伸。
    fn constraint(self) -> MovementConstraint {
        match self {
            Self::XZ => MovementConstraint::XZ,
            Self::XY => MovementConstraint::XY,
            Self::Free3D => MovementConstraint::Free3D,
            Self::Incline => MovementConstraint::Plane(
                MovementPlane::new(Vec3::Y + Vec3::Z, Vec3::X).expect("orthogonal slope axes"),
            ),
        }
    }
}

#[derive(Resource)]
struct RoomActions {
    scenario: Option<Scenario>,
    movement: MovementMode,
    interactions: u64,
    camera: Camera,
    first: Vec2,
    third: Vec2,
}

impl Default for RoomActions {
    /// 等候啟動情境，初始在 XZ 平面移動，環繞橘箱所在的展示空間，第一人稱面向綠箱，第三人稱由後方俯看。
    fn default() -> Self {
        Self {
            scenario: None,
            interactions: 0,
            movement: MovementMode::default(),
            camera: Camera::new(CameraRig::Orbit),
            first: Vec2::new(-1.8, 0.36),
            third: Vec2::new(0.15, 0.46),
        }
    }
}

impl RoomActions {
    /// 依鏡位讀取各自的角度，固定視角不使用旋轉輸入。
    fn angles(&self, orbit: &Orbit) -> Vec2 {
        match self.camera.rig {
            CameraRig::FirstPerson => self.first,
            CameraRig::ThirdPerson => self.third,
            CameraRig::Orbit => Vec2::new(orbit.yaw, orbit.pitch),
            _ => Vec2::ZERO,
        }
    }
}

/// 玩家沿用展示箱，分開保存起點、未升起的高度與互動狀態。
#[derive(Component)]
struct LiftBlock {
    spawn: Vec3,
    rest_height: f32,
    raised: bool,
}

const LIFT_ID: SceneEntityId = SceneEntityId::from_u128(0x10000000000000000000000000000004);

pub struct Runtime {
    pub app: CoreRuntime,
    pub active_loaders: Arc<AtomicUsize>,
    room: Handle<RoomAsset>,
    pending_scene: Option<Handle<SceneAsset>>,
    profiles: [PixelProfile; 3],
    profile_index: usize,
    resolution_override: Option<(u32, u32)>,
    pub debug_view: DebugView,
    pub scene_objects: usize,
    pub scene_diagnostics: Vec<String>,
}

/// 展示房間的場景根節點，提供未來載入場景物件時的父節點。
pub const ROOM_ROOT: SceneEntityId =
    SceneEntityId::from_u128(0x6ddd0ad7_4208_405d_a214_f14b80409ac0);

/// A complete validated generation. No ECS or renderer handles cross the worker boundary.
pub struct RenderAssets {
    scene: SceneAsset,
    diorama: PixelProfile,
    horror: PixelProfile,
}

impl RenderAssets {
    /// Read all render parameters from the host's asset root without mutating the active world.
    pub async fn stage(
        read: impl Fn(&str) -> anyhow::Result<Vec<u8>> + Sync,
        limit: u32,
    ) -> anyhow::Result<Self> {
        let preset = |key: &str| -> anyhow::Result<PixelProfile> {
            let profile: PixelProfile = serde_json::from_slice(&read(key)?)?;
            profile.validate_profile()?;
            Ok(profile)
        };
        Ok(Self {
            diorama: anyhow::Context::context(preset("pixel-diorama.json"), "pixel-diorama.json")?,
            horror: anyhow::Context::context(preset("retro-horror.json"), "retro-horror.json")?,
            scene: anyhow::Context::context(
                SceneAsset::stage_render_assets(&read(SCENE_KEY)?, read, limit).await,
                SCENE_KEY,
            )?,
        })
    }
}

impl Runtime {
    /// Publish a validated asset and pipeline batch between frames, preserving simulation and view.
    pub fn install_render_assets(
        &mut self,
        mut assets: RenderAssets,
        commit: impl FnOnce() -> anyhow::Result<u64>,
    ) -> anyhow::Result<u64> {
        anyhow::ensure!(self.pending_scene.is_none(), "scene still loading");
        let revision =
            assets
                .scene
                .install_materials(self.app.world_mut(), self.scene_objects, commit)?;
        self.profiles = [assets.scene.pixel_profile, assets.diorama, assets.horror];
        self.scene_diagnostics.clear();
        Ok(revision)
    }

    /// Build plugins and loader on the owning thread, finish startup, and queue the room.
    pub fn new() -> Self {
        Self::try_new().expect("failed to start the demo runtime")
    }

    /// 從開發目錄載入房間，供 GPUI 與檔案驗證使用。
    pub fn try_new() -> anyhow::Result<Self> {
        Self::build(None)
    }

    /// 使用主機注入的唯讀來源載入同一個房間，組裝失敗時把錯誤交還 host。
    pub fn with_platform_services(services: Arc<dyn PlatformServices>) -> anyhow::Result<Self> {
        Self::build(Some(services))
    }

    /// 登記相機及後續的玩家固定更新，以一般光照組裝共用世界，登記根節點並以 GUID 分別排入速度設定及場景載入。
    fn build(services: Option<Arc<dyn PlatformServices>>) -> anyhow::Result<Self> {
        let loader = RoomLoader::default();
        let active_loaders = loader.active.clone();
        let app = CoreRuntime::start(move |app| {
            let plugin = if let Some(services) = services {
                HostServices::install_asset_source(app, services)?;
                AssetPlugin::default()
            } else {
                AssetPlugin {
                    file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
                    ..Default::default()
                }
            };
            app.add_plugins(plugin)
                .init_asset::<RoomAsset>()
                .register_asset_loader(loader)
                .init_asset::<SceneAsset>()
                .register_asset_loader(SceneLoader)
                .init_resource::<PreviousOrbit>()
                .init_resource::<RoomActions>()
                .insert_resource(Orbit {
                    yaw: 0.7,
                    pitch: 0.55,
                    paused: false,
                    ticks: 0,
                    speed: 0.35,
                })
                .add_systems(FixedUpdate, (advance_orbit, move_player).chain());
            let world = app.world_mut();
            world
                .resource_mut::<AssetCatalog>()
                .set_path(ROOM_GUID, ROOM_KEY)?;
            world
                .resource_mut::<AssetCatalog>()
                .set_path(SCENE_GUID, SCENE_KEY)?;
            scene::spawn_entity(world, ROOM_ROOT, Transform::IDENTITY, None)?;
            Ok(())
        })?;
        let world = app.world();
        let catalog = world.resource::<AssetCatalog>();
        let key = catalog
            .path(ROOM_GUID)
            .ok_or_else(|| anyhow::anyhow!("room GUID has no asset key"))?;
        let room = world
            .resource::<AssetServer>()
            .load(AssetPath::from_path(Path::new(key)));
        let scene_key = catalog
            .path(SCENE_GUID)
            .ok_or_else(|| anyhow::anyhow!("scene GUID has no asset key"))?;
        let pending_scene = Some(
            world
                .resource::<AssetServer>()
                .load(AssetPath::from_path(Path::new(scene_key))),
        );
        Ok(Self {
            app,
            active_loaders,
            room,
            pending_scene,
            profiles: {
                let profiles = [
                    PixelProfile::default(),
                    serde_json::from_str(include_str!("../assets/pixel-diorama.json"))?,
                    serde_json::from_str(include_str!("../assets/retro-horror.json"))?,
                ];
                for profile in &profiles {
                    profile.validate_profile()?;
                }
                profiles
            },
            profile_index: 0,
            resolution_override: None,
            debug_view: DebugView::default(),
            scene_objects: 0,
            scene_diagnostics: Vec::new(),
        })
    }

    /// 完成場景建立，記錄玩家起點並套用房間設定，已手動選擇的情境優先。
    pub fn update(&mut self, elapsed: Duration) {
        if let Some(handle) = &self.pending_scene {
            let world = self.app.world_mut();
            let ready = match world.resource::<AssetServer>().load_state(handle.id()) {
                LoadState::Loaded => world.resource::<Assets<SceneAsset>>().get(handle).cloned(),
                LoadState::Failed(error) => {
                    Some(SceneAsset::placeholder(format!("{SCENE_KEY}: {error}")))
                }
                _ => None,
            };
            if let Some(scene) = ready {
                self.pending_scene = None;
                match scene.instantiate(world, ROOM_ROOT) {
                    Ok(count) => {
                        self.profiles[0] = scene.pixel_profile;
                        self.scene_objects = count;
                        if let Some(entity) = scene::find_entity(world, LIFT_ID)
                            && let Some(transform) = world.get::<Transform>(entity)
                        {
                            let spawn = transform.translation;
                            world.entity_mut(entity).insert(LiftBlock {
                                spawn,
                                rest_height: spawn.y,
                                raised: false,
                            });
                        }
                    }
                    Err(error) => self
                        .scene_diagnostics
                        .push(format!("{SCENE_KEY}: {error:#}")),
                }
                self.scene_diagnostics.extend(scene.diagnostics);
                for message in &self.scene_diagnostics {
                    eprintln!("Scene: {message}");
                }
            }
        }
        self.app.advance(elapsed);
        if let Some(asset) = self
            .app
            .world()
            .resource::<Assets<RoomAsset>>()
            .get(&self.room)
        {
            let (speed, scenario) = (asset.speed, asset.scenario);
            self.app.world_mut().resource_mut::<Orbit>().speed = speed;
            if self
                .app
                .world()
                .resource::<RoomActions>()
                .scenario
                .is_none()
            {
                self.select_scenario(scenario);
            }
        }
    }

    /// Translate a host arrow key transition into Bevy keyboard messages.
    pub fn key(&mut self, code: KeyCode, pressed: bool) {
        self.app.key(code, pressed);
    }

    /// Release held and queued input when the host loses focus.
    pub fn clear_input(&mut self) {
        self.app.handle_event(HostEvent::FocusLost);
    }

    /// 立即調整 Orbit，供相機檢查與測試使用。桌面手勢走 HostEvent 的固定更新路徑。
    pub fn drag(&mut self, dx: f32, dy: f32) {
        apply_look(&mut self.app.world_mut().resource_mut::<Orbit>(), dx, dy);
        self.app.world_mut().resource_mut::<PreviousOrbit>().0 = None;
    }

    /// Toggle only automatic orbit; host UI and asset updates continue.
    pub fn toggle_orbit(&mut self) {
        let mut orbit = self.app.world_mut().resource_mut::<Orbit>();
        orbit.paused = !orbit.paused;
    }

    /// 檢查啟動設定是否已進入資產庫，讓主機能分辨載入成功與暫用的預設情境。
    pub fn settings_loaded(&self) -> bool {
        self.app
            .world()
            .resource::<Assets<RoomAsset>>()
            .get(&self.room)
            .is_some()
    }

    /// 取得作用中的情境，設定未就緒時沿用舊房間。
    pub fn scenario(&self) -> Scenario {
        self.app
            .world()
            .resource::<RoomActions>()
            .scenario
            .unwrap_or_default()
    }

    /// 切換情境的鏡頭與可見層，重選可重新取景，不重建玩家、資產或模擬。
    pub fn select_scenario(&mut self, scenario: Scenario) {
        let world = self.app.world_mut();
        let mut camera = Camera::new(CameraRig::Orbit);
        let (yaw, pitch) = match scenario {
            Scenario::Station => {
                camera.projection = Projection::Orthographic;
                camera.zoom_by(0.98);
                (0.84, 0.52)
            }
            Scenario::Ramp => {
                camera.zoom_by(1.55);
                (0.32, 0.44)
            }
            Scenario::Pilot => {
                camera = Camera::new(CameraRig::ThirdPerson);
                camera.zoom_by(1.85);
                (0.48, 0.24)
            }
            Scenario::Classic => (0.7, 0.55),
        };
        {
            let mut orbit = world.resource_mut::<Orbit>();
            orbit.yaw = yaw;
            orbit.pitch = pitch;
            orbit.paused = scenario != Scenario::Classic;
        }
        let mut actions = world.resource_mut::<RoomActions>();
        actions.camera = camera;
        actions.scenario = Some(scenario);
        actions.first = if scenario == Scenario::Classic {
            Vec2::new(-1.8, 0.36)
        } else {
            Vec2::new(-0.26, 0.08)
        };
        actions.third = if scenario == Scenario::Pilot {
            Vec2::new(yaw, pitch)
        } else {
            Vec2::new(0.15, 0.46)
        };
        world.resource_mut::<PreviousOrbit>().0 = None;
    }

    /// 依 B 快捷鍵及工具列的固定順序輪巡情境。
    pub fn cycle_scenario(&mut self) {
        let current = self.scenario();
        let index = Scenario::ALL
            .iter()
            .position(|s| *s == current)
            .expect("known scenario");
        self.select_scenario(Scenario::ALL[(index + 1) % Scenario::ALL.len()]);
    }

    /// 讀取目前的控制模式，不依賴場景是否載入完成。
    pub fn movement_mode(&self) -> MovementMode {
        self.app.world().resource::<RoomActions>().movement
    }

    /// 立即變更下一次固定更新採用的約束，保持世界、玩家、鏡頭和互動不變。
    pub fn set_movement_mode(&mut self, mode: MovementMode) {
        self.app.world_mut().resource_mut::<RoomActions>().movement = mode;
    }

    /// 依工具列順序循環切換移動約束。
    pub fn cycle_movement(&mut self) {
        let modes = MovementMode::ALL;
        let current = modes
            .iter()
            .position(|mode| *mode == self.movement_mode())
            .expect("known movement mode");
        self.set_movement_mode(modes[(current + 1) % modes.len()]);
    }

    /// 回傳玩家當前局部座標，場景未載入或目標已刪除時不提供座標。
    pub fn player_position(&self) -> Option<[f32; 3]> {
        let world = self.app.world();
        let entity = scene::find_entity(world, LIFT_ID)?;
        Some(world.get::<Transform>(entity)?.translation.to_array())
    }

    /// 以值回傳當前鏡頭，供工具列顯示與測試使用。
    pub fn lens(&self) -> Camera {
        self.app.world().resource::<RoomActions>().camera
    }

    /// 立即套用顯示端鏡頭命令。換鏡時清除前一鏡位的插值端點，保留場景狀態。
    pub fn control_camera(&mut self, command: CameraCommand) {
        use CameraRig::*;
        let world = self.app.world_mut();
        let mut actions = world.resource_mut::<RoomActions>();
        let lens = &mut actions.camera;
        let previous = lens.rig;
        match command {
            CameraCommand::Select(rig) if rig != previous => *lens = Camera::new(rig),
            CameraCommand::Select(_) => return,
            CameraCommand::Cycle => {
                *lens = Camera::new(match previous {
                    Orbit => TopDown,
                    TopDown => Side,
                    Side => FirstPerson,
                    FirstPerson => ThirdPerson,
                    ThirdPerson => Orbit,
                });
            }
            CameraCommand::ToggleProjection => {
                lens.projection = match lens.projection {
                    Projection::Perspective => Projection::Orthographic,
                    Projection::Orthographic => Projection::Perspective,
                }
            }
            CameraCommand::ZoomIn => lens.zoom_by(1.25),
            CameraCommand::ZoomOut => lens.zoom_by(0.8),
            CameraCommand::ToggleClip => {
                let [near, far] = if lens.clip() != [0.1, 100.] {
                    [0.1, 100.]
                } else {
                    match previous {
                        FirstPerson => [0.8, 3.],
                        ThirdPerson => [3., 5.],
                        _ => [9., 12.],
                    }
                };
                lens.set_clip(near, far).expect("valid preset planes");
            }
            CameraCommand::Reset => *lens = Camera::new(previous),
        }
        if lens.rig != previous {
            world.resource_mut::<PreviousOrbit>().0 = None;
        }
    }

    /// 展示房間及貼近角色的鏡位各用合適的深度圖例，與裁切距離獨立。
    pub fn depth_range(&self) -> [f32; 2] {
        match self.lens().rig {
            CameraRig::FirstPerson | CameraRig::ThirdPerson => [0., 8.],
            _ => [5., 17.],
        }
    }

    /// 取得當前模擬鏡位的右手矩陣，深度範圍為 [0,1]。
    pub fn camera(&self, aspect: f32) -> Mat4 {
        let world = self.app.world();
        let angles = world
            .resource::<RoomActions>()
            .angles(world.resource::<Orbit>());
        camera_matrix(world, angles, aspect).view_projection
    }

    /// Sample Station at absolute time; each 15-second orbit changes one benchmark combination.
    pub fn sample_baseline(&mut self, seconds: f64) -> usize {
        let t = seconds.rem_euclid(120.);
        let case = (t / 15.) as usize;
        let a = (t % 15. / 15.) as f32 * std::f32::consts::TAU;
        self.select_scenario(Scenario::Station);
        self.profile_index = 1 + case / 4;
        self.resolution_override = Some(if case.is_multiple_of(2) {
            (320, 180)
        } else {
            (640, 360)
        });
        let world = self.app.world_mut();
        let mut camera = Camera::new(CameraRig::Orbit);
        camera.projection = if case & 2 == 0 {
            Projection::Orthographic
        } else {
            Projection::Perspective
        };
        camera.zoom_by(1. + 0.2 * a.cos());
        world.resource_mut::<RoomActions>().camera = camera;
        let mut orbit = world.resource_mut::<Orbit>();
        orbit.yaw = 0.84 + a;
        orbit.pitch = 0.52 + 0.1 * a.sin();
        case
    }

    /// Restore the next profile's authored resolution without changing the camera or world.
    pub fn cycle_profile(&mut self) {
        self.profile_index = (self.profile_index + 1) % self.profiles.len();
        self.resolution_override = None;
    }

    /// Expose the selected style to both host interfaces.
    pub fn profile_label(&self) -> &'static str {
        ["Scene", "Pixel Diorama", "Retro Horror"][self.profile_index]
    }

    /// Resolve an explicit preview override, authored size, then the host startup size.
    pub fn pixel_size(&self, startup: (u32, u32)) -> (u32, u32) {
        self.resolution_override
            .or_else(|| {
                self.profiles[self.profile_index]
                    .resolution
                    .map(|[w, h]| (w, h))
            })
            .unwrap_or(startup)
    }

    /// Flip between the two supported pixel sizes until the next preset switch.
    pub fn toggle_resolution(&mut self, startup: (u32, u32)) {
        self.resolution_override = Some(if self.pixel_size(startup).0 == 320 {
            (640, 360)
        } else {
            (320, 180)
        });
    }

    /// 預設產生套用場景光照階梯的 Pixel 快照。
    pub fn render_frame(&self, aspect: f32) -> RenderFrame {
        self.render_preview(aspect, rita_render::viewport::PreviewMode::Pixel)
    }

    /// Produce a host-sized raster snapshot without modifying the simulation or continuous camera.
    pub fn render_viewport(
        &self,
        aspect: f32,
        plan: rita_render::viewport::ViewportPlan,
    ) -> RenderFrame {
        let mut frame = self.render_preview(aspect, plan.mode);
        frame.grid = plan.stabilize(
            &mut frame.view_projection,
            self.lens().projection == Projection::Orthographic,
        );
        frame
    }

    /// 插值鏡位並抽取場景。原始預覽移除輪廓與明暗階梯，保留光源與材質。
    pub fn render_preview(
        &self,
        aspect: f32,
        mode: rita_render::viewport::PreviewMode,
    ) -> RenderFrame {
        let profile = &self.profiles[self.profile_index];
        let mut lighting = profile.lighting.clone();
        if mode == rita_render::viewport::PreviewMode::Scene {
            lighting.ramp.clear();
        }
        let world = self.app.world();
        let current = world
            .resource::<RoomActions>()
            .angles(world.resource::<Orbit>());
        let previous = world.resource::<PreviousOrbit>().0.unwrap_or(current);
        let alpha = world.resource::<Time<Fixed>>().overstep_fraction();
        let camera = camera_matrix(world, previous.lerp(current, alpha), aspect);
        let [white, black] = self.depth_range();
        let lens = world.resource::<RoomActions>().camera;
        let outline = (mode == rita_render::viewport::PreviewMode::Pixel
            && profile.outline.width > 0)
            .then_some(rita_render::OutlineView {
                settings: profile.outline,
                clip: lens.clip(),
                perspective: lens.projection == Projection::Perspective,
            });
        RenderFrame {
            grading: if mode == rita_render::viewport::PreviewMode::Pixel
                && self.debug_view == DebugView::Shaded
            {
                profile.grading.map(|g| g.0)
            } else {
                None
            },
            grid: None,
            outline,
            lighting,
            shadow: profile.shadow,
            debug_view: self.debug_view,
            depth_intensity: ((Vec4::W * black - camera.depth_plane) / (black - white)).to_array(),
            view_projection: camera.view_projection.to_cols_array(),
            objects: extract_objects(world),
        }
    }

    /// 回報模擬、幾何情境、鏡位、移動模式、場景物件數與載入診斷數，避免借用 World 跨越呼叫。
    pub fn status(&self) -> String {
        let orbit = self.app.world().resource::<Orbit>();
        let time = self.app.world().resource::<Time<Virtual>>();
        let actions = self.app.world().resource::<RoomActions>();
        format!(
            "tick {} | yaw {:.2} | orbit {} | asset {:?} | sim {} {}x | view {} | move {} | set {} | interact {} | scene {} | issues {}",
            orbit.ticks,
            actions.angles(orbit).x,
            if actions.camera.rig != CameraRig::Orbit {
                "inactive"
            } else if orbit.paused {
                "paused"
            } else {
                "running"
            },
            self.app
                .world()
                .resource::<AssetServer>()
                .load_state(self.room.id()),
            if time.is_paused() {
                "paused"
            } else {
                "running"
            },
            time.relative_speed(),
            match actions.camera.rig {
                CameraRig::Orbit => "orbit",
                CameraRig::TopDown => "overhead",
                CameraRig::Side => "side",
                CameraRig::FirstPerson => "first",
                CameraRig::ThirdPerson => "third",
            },
            actions.movement.label(),
            self.scenario().label(),
            actions.interactions,
            self.scene_objects,
            self.scene_diagnostics.len(),
        )
    }
}

/// 依情境抽取可見層。第一人稱隱藏自身零件，維持穩定 ID 排序及完整世界。
fn extract_objects(world: &World) -> Vec<RenderObject> {
    let Some(mut query) = world.try_query::<(Entity, &GlobalTransform, &MeshInstance)>() else {
        return Vec::new();
    };
    let actions = world.resource::<RoomActions>();
    // 1 代表舊房間，2 為站房，4 為玩家外觀。未指定層的舊節點預設全層可見。
    let mask = if actions.scenario.unwrap_or_default() == Scenario::Classic {
        1
    } else if actions.camera.rig == CameraRig::FirstPerson {
        2
    } else {
        2 | 4
    };
    let mut objects = Vec::new();
    for (entity, transform, instance) in query.iter(world) {
        if instance.layers & mask == 0 {
            continue;
        }
        let Some(id) = scene::entity_id(world, entity) else {
            continue;
        };
        objects.push(instance.render_object(id, transform.to_matrix().to_cols_array()));
    }
    objects.sort_unstable_by_key(|object| object.id);
    objects
}

/// 依情境決定環繞中心。跟隨鏡位使用玩家世界座標，目標缺失時改用房間中心。
fn camera_matrix(world: &World, angles: Vec2, aspect: f32) -> CameraView {
    let actions = world.resource::<RoomActions>();
    let lens = actions.camera;
    let scenario = actions.scenario.unwrap_or_default();
    let target = match lens.rig {
        CameraRig::FirstPerson | CameraRig::ThirdPerson => {
            let center = scene::find_entity(world, LIFT_ID)
                .and_then(|id| world.get::<GlobalTransform>(id))
                .map_or(Vec3::Y * 0.6, GlobalTransform::translation);
            center
                + Vec3::Y
                    * if lens.rig == CameraRig::FirstPerson {
                        if scenario == Scenario::Classic {
                            1.85
                        } else {
                            0.71
                        }
                    } else {
                        0.3
                    }
        }
        CameraRig::Orbit if scenario == Scenario::Station => Vec3::new(0., 1.20, -1.65),
        CameraRig::Orbit if scenario == Scenario::Ramp => Vec3::new(0.6, 1.65, -4.55),
        CameraRig::Side => Vec3::Y * 1.1,
        _ => Vec3::Y * 0.7,
    };
    lens.sample(target, angles, aspect)
}

impl Default for Runtime {
    /// Use the same initialization path for callers requiring Default.
    fn default() -> Self {
        Self::new()
    }
}

/// 先累計固定更新的互動與鏡位動作，更新角度與插值端點供玩家移動及畫面使用。
fn advance_orbit(
    time: Res<Time<Fixed>>,
    game: Res<Time<Virtual>>,
    input: Res<ActionInput>,
    mut orbit: ResMut<Orbit>,
    mut previous: ResMut<PreviousOrbit>,
    mut actions: ResMut<RoomActions>,
) {
    previous.0 = (!game.is_paused()).then(|| actions.angles(&orbit));
    let [horizontal, vertical] = input.movement;
    let [dx, dy] = input.look_delta;
    let dt = time.delta_secs();
    match actions.camera.rig {
        CameraRig::Orbit => {
            let automatic = if orbit.paused { 0.0 } else { orbit.speed };
            orbit.yaw += (automatic + horizontal) * dt;
            orbit.pitch += vertical * dt;
            apply_look(&mut orbit, dx, dy);
        }
        CameraRig::FirstPerson | CameraRig::ThirdPerson => {
            let first = actions.camera.rig == CameraRig::FirstPerson;
            let angle = if first {
                &mut actions.first
            } else {
                &mut actions.third
            };
            angle.x -= horizontal * dt + dx * 0.008;
            angle.y = (angle.y - vertical * dt + dy * 0.008)
                .clamp(if first { -1.45 } else { 0.05 }, 1.45);
        }
        CameraRig::TopDown | CameraRig::Side => {}
    }
    orbit.ticks += 1;
    for edge in input.edges.iter().filter(|edge| edge.pressed) {
        match edge.action {
            Action::Interact => actions.interactions += 1,
            Action::SwitchView => {
                actions.camera = Camera::new(if actions.camera.rig == CameraRig::TopDown {
                    CameraRig::Orbit
                } else {
                    CameraRig::TopDown
                });
                previous.0 = None;
            }
            _ => {}
        }
    }
}

/// 依活動鏡位的水平角更新局部位移，最後疊加 E 的高度。回到起點優先於同 tick 的平移。
fn move_player(
    time: Res<Time<Fixed>>,
    input: Res<ActionInput>,
    orbit: Res<Orbit>,
    actions: Res<RoomActions>,
    mut players: Query<(&mut LiftBlock, &mut Transform)>,
) {
    let home = input
        .edges
        .iter()
        .any(|edge| edge.pressed && edge.action == Action::ReturnHome);
    let raised = !actions.interactions.is_multiple_of(2);
    let direction = actions
        .movement
        .constraint()
        .direction(input.travel, actions.angles(&orbit).x);
    let delta = direction * (2.4 * time.delta_secs());
    for (mut player, mut transform) in &mut players {
        if !home && delta == Vec3::ZERO && player.raised == raised {
            continue;
        }
        if home {
            transform.translation = player.spawn;
            player.rest_height = player.spawn.y;
        } else {
            transform.translation.x += delta.x;
            transform.translation.z += delta.z;
            player.rest_height += delta.y;
        }
        player.raised = raised;
        transform.translation.y = player.rest_height + if raised { 1.25 } else { 0. };
    }
}

/// 將向右／下為正的游標位移套到軌道角度，限制 pitch 以避免奇異矩陣。
fn apply_look(orbit: &mut Orbit, dx: f32, dy: f32) {
    orbit.yaw -= dx * 0.008;
    orbit.pitch = (orbit.pitch + dy * 0.008).clamp(0.12, 1.4);
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{BUNDLED_MATERIALS, BUNDLED_SCENE};
    use rita_core::cpu_assets::{MeshInstance, TextureAsset};
    use rita_platform::{AssetRead, Capabilities};
    use std::{io, time::Instant};

    struct AlternateRooms;

    struct PartialScene {
        has_library: bool,
    }

    impl PlatformServices for PartialScene {
        /// 提供可讀取場景但刻意缺少依賴的測試來源。
        fn capabilities(&self) -> Capabilities {
            Capabilities { read_assets: true }
        }

        /// 依測例略過材質庫或貼圖，檢查 loader 遵守注入來源。
        fn read_asset<'a>(&'a self, key: &'a str) -> AssetRead<'a> {
            Box::pin(async move {
                match key {
                    SCENE_KEY => Ok(BUNDLED_SCENE.to_vec()),
                    "pixel.material" if self.has_library => Ok(BUNDLED_MATERIALS.to_vec()),
                    ROOM_KEY => Ok(b"0.35".to_vec()),
                    _ => Err(io::ErrorKind::NotFound.into()),
                }
            })
        }
    }

    /// 固定舊房間作為既有回歸的對照，等候所有背景節點安裝。
    fn wait_for_scene(runtime: &mut Runtime) {
        runtime.select_scenario(Scenario::Classic);
        let deadline = Instant::now() + Duration::from_secs(5);
        while runtime.pending_scene.is_some() {
            runtime.update(Duration::ZERO);
            assert!(Instant::now() < deadline, "scene load timed out");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// 同一絕對時間必須重現鏡位，暖機、尾段及一般模式不可混入八組資料。
    #[test]
    fn baseline_path_and_window() {
        let mut rt = Runtime::new();
        wait_for_scene(&mut rt);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !rt.settings_loaded() {
            rt.update(Duration::ZERO);
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut metrics = crate::metrics::Metrics::default();
        metrics.baseline = true;
        for seconds in [5, 34, 35, 50, 65, 80, 95, 110, 125, 140, 154, 155] {
            metrics.begin_sample(&mut rt, Duration::from_secs(seconds));
            metrics.record("sample", seconds as f64);
        }
        assert_eq!(metrics.values["sample"].len(), 9);
        for case in 0..8 {
            let t = case as f64 * 15.;
            assert_eq!(metrics.values[&format!("case{case}_sample")][0], t + 35.);
            assert_eq!(rt.sample_baseline(t), case);
            assert_eq!(rt.scenario(), Scenario::Station);
            assert_eq!(
                rt.profile_label(),
                if case < 4 {
                    "Pixel Diorama"
                } else {
                    "Retro Horror"
                }
            );
            assert_eq!(
                rt.pixel_size((0, 0)),
                if case.is_multiple_of(2) {
                    (320, 180)
                } else {
                    (640, 360)
                }
            );
            assert_eq!(
                rt.lens().projection,
                if case & 2 == 0 {
                    Projection::Orthographic
                } else {
                    Projection::Perspective
                }
            );
            let initial = rt.render_frame(16. / 9.).view_projection;
            rt.sample_baseline(t + 7.5);
            assert_ne!(initial, rt.render_frame(16. / 9.).view_projection);
            rt.sample_baseline(t + 120.);
            assert_eq!(initial, rt.render_frame(16. / 9.).view_projection);
        }
        let mut ordinary = crate::metrics::Metrics::default();
        ordinary.begin_sample(&mut rt, Duration::ZERO);
        ordinary.record("sample", 1.);
        assert_eq!(ordinary.values.len(), 1);
        assert_eq!(rt.profile_label(), "Retro Horror");
    }

    /// 驗證預設全景投影邊界、坡道兩端、等尺寸近遠標記與實體識別。
    #[test]
    fn station_geometry_fits_and_connects() {
        let mut rt = Runtime::new();
        wait_for_scene(&mut rt);
        rt.select_scenario(Scenario::Station);
        let frame = rt.render_frame(16. / 9.);
        assert_eq!(frame.objects.len(), 229);
        let vp = Mat4::from_cols_array(&frame.view_projection);
        for object in &frame.objects {
            let mvp = vp * Mat4::from_cols_array(&object.model);
            for vertex in object.mesh.vertices.iter() {
                let point = mvp.project_point3(vertex.position.into());
                assert!(
                    point.x.abs() < 0.99 && point.y.abs() < 0.99 && (0. ..1.).contains(&point.z),
                    "outside overview {:032x} at {point:?}",
                    object.id
                );
            }
        }
        let model =
            |id| Mat4::from_cols_array(&frame.objects.iter().find(|o| o.id == id).unwrap().model);
        let ramp = model(0x40000000000000000000000000000001);
        for (end, y, z) in [(1., -0.1, -3.3), (-1., 1.1, -4.5)] {
            assert!(
                ramp.transform_point3(Vec3::new(0., 1., end))
                    .abs_diff_eq(Vec3::new(0.6, y, z), 1e-5)
            );
        }
        let near = model(0x60000000000000000000000000000001);
        let far = model(0x60000000000000000000000000000007);
        assert_eq!(near.x_axis, far.x_axis);
        assert!((vp * near.w_axis).z < (vp * far.w_axis).z);
        assert!(
            frame
                .objects
                .iter()
                .any(|o| o.id == 0x50000000000000000000000000000001)
        );
        rt.select_scenario(Scenario::Ramp);
        let ramp_vp = rt.camera(16. / 9.);
        for object in &frame.objects {
            if !matches!(object.id >> 124, 4 | 5) {
                continue;
            }
            let mvp = ramp_vp * Mat4::from_cols_array(&object.model);
            for vertex in object.mesh.vertices.iter() {
                let p = mvp.project_point3(vertex.position.into());
                assert!(
                    p.x.abs() < 0.98 && p.y.abs() < 0.98 && (0. ..1.).contains(&p.z),
                    "cropped ramp or door {:032x} at {p:?}",
                    object.id
                );
            }
        }
    }

    /// 所有角色部件跟隨同一玩家，切鏡及跨層往返保留移動、互動與世界狀態。
    #[test]
    fn pilot_parts_follow_and_survive_scenario_changes() {
        let mut rt = Runtime::new();
        wait_for_scene(&mut rt);
        let player = scene::find_entity(rt.app.world(), LIFT_ID).unwrap();
        rt.cycle_scenario();
        assert_eq!(rt.scenario(), Scenario::Station);
        let before = rt.render_frame(1.5);
        rt.key(KeyCode::KeyE, true);
        rt.update(Duration::from_millis(20));
        let after = rt.render_frame(1.5);
        let mut parts = 0;
        for (a, b) in before.objects.iter().zip(&after.objects) {
            assert_eq!(a.id, b.id);
            if a.id >> 124 == 7 {
                parts += 1;
                assert!((b.model[13] - a.model[13] - 1.25).abs() < 1e-5);
            } else {
                assert_eq!(a, b);
            }
        }
        assert_eq!(parts, 41);
        rt.set_movement_mode(MovementMode::Free3D);
        rt.key(KeyCode::KeyD, true);
        rt.update(Duration::from_millis(20));
        let moved = rt.player_position();
        let full = rt.render_frame(1.5);
        for preset in [
            Scenario::Ramp,
            Scenario::Pilot,
            Scenario::Classic,
            Scenario::Station,
        ] {
            rt.cycle_scenario();
            assert_eq!(rt.scenario(), preset);
            assert_eq!(rt.player_position(), moved);
            assert_eq!(rt.movement_mode(), MovementMode::Free3D);
            assert_eq!(rt.app.world().resource::<RoomActions>().interactions, 1);
            assert_eq!(scene::find_entity(rt.app.world(), LIFT_ID), Some(player));
        }
        assert_eq!(rt.render_frame(1.5), full);
        rt.control_camera(CameraCommand::Select(CameraRig::FirstPerson));
        let eyes = rt.render_frame(1.5);
        assert_eq!(eyes.objects.len(), 188);
        assert!(eyes.objects.iter().all(|object| object.id >> 124 != 7));
    }

    /// 旋轉並平移站房根節點後，核對單步更新的玩家子節點在兩種投影下的座標。
    #[test]
    fn station_hierarchy_projects_after_single_step() {
        let mut rt = Runtime::new();
        wait_for_scene(&mut rt);
        rt.select_scenario(Scenario::Station);
        rt.app.control_time(SimulationCommand::TogglePause);
        let world = rt.app.world_mut();
        let root = scene::find_entity(world, ROOM_ROOT).unwrap();
        let player = scene::find_entity(world, LIFT_ID).unwrap();
        let boot_id = 0x70000000000000000000000000000002;
        let boot = scene::find_entity(world, SceneEntityId::from_u128(boot_id)).unwrap();
        let parent = Transform::from_xyz(0.35, 0.1, -0.25)
            .with_rotation(bevy_math::Quat::from_rotation_y(0.6));
        *world.get_mut::<Transform>(root).unwrap() = parent;
        let local = world.get::<Transform>(boot).unwrap().to_matrix();
        let mut raised = *world.get::<Transform>(player).unwrap();
        raised.translation.y += 1.25;
        let expected = parent.to_matrix() * raised.to_matrix() * local;
        rt.key(KeyCode::KeyE, true);
        rt.key(KeyCode::KeyE, false);
        rt.app.control_time(SimulationCommand::Step);
        rt.update(Duration::ZERO);
        let global = rt
            .app
            .world()
            .get::<GlobalTransform>(boot)
            .unwrap()
            .to_matrix();
        assert!(global.abs_diff_eq(expected, 1e-5));
        let aspect = 16. / 9.;
        for projection in [Projection::Orthographic, Projection::Perspective] {
            assert_eq!(rt.lens().projection, projection);
            let frame = rt.render_frame(aspect);
            let part = frame.objects.iter().find(|o| o.id == boot_id).unwrap();
            let model = Mat4::from_cols_array(&part.model);
            assert!(model.abs_diff_eq(expected, 1e-5));
            let vp = Mat4::from_cols_array(&frame.view_projection);
            let screen = vp.project_point3(model.transform_point3(Vec3::ZERO));
            assert!(screen.x.abs() < 1. && screen.y.abs() < 1. && (0. ..1.).contains(&screen.z));
            let restored = rt.camera(aspect).inverse().project_point3(screen);
            assert!(restored.abs_diff_eq(expected.w_axis.truncate(), 0.001));
            rt.control_camera(CameraCommand::ToggleProjection);
        }
        assert_eq!(rt.app.world().resource::<Orbit>().ticks, 1);
    }

    /// 站房暫停時排入短按和持續移動，單步交付邊緣，失焦後恢復不補送舊輸入。
    #[test]
    fn station_input_pause_step_and_resume() {
        use rita_core::input::ActionEdge;

        let mut rt = Runtime::new();
        wait_for_scene(&mut rt);
        rt.select_scenario(Scenario::Station);
        let step = rt.app.world().resource::<Time<Fixed>>().timestep();
        let before = rt.render_frame(1.5);
        rt.app.control_time(SimulationCommand::TogglePause);
        for (key, pressed) in [
            (HostKey::KeyE, true),
            (HostKey::KeyE, false),
            (HostKey::KeyD, true),
        ] {
            rt.app.handle_event(HostEvent::Key { key, pressed });
            rt.update(step);
        }
        assert_eq!(rt.app.world().resource::<Orbit>().ticks, 0);
        assert_eq!(rt.render_frame(1.5), before);
        rt.app.control_time(SimulationCommand::Step);
        rt.update(Duration::ZERO);
        assert_eq!(rt.app.world().resource::<Orbit>().ticks, 1);
        assert_eq!(
            rt.app.world().resource::<ActionInput>().edges,
            [
                ActionEdge {
                    action: Action::Interact,
                    pressed: true
                },
                ActionEdge {
                    action: Action::Interact,
                    pressed: false
                },
                ActionEdge {
                    action: Action::StrafeRight,
                    pressed: true
                },
            ]
        );
        let stepped = rt.render_frame(1.5);
        assert_ne!(stepped, before);
        rt.key(KeyCode::KeyC, true);
        rt.app.handle_event(HostEvent::FocusLost);
        rt.app.handle_event(HostEvent::FocusGained);
        rt.app.control_time(SimulationCommand::TogglePause);
        rt.update(step * 3);
        let world = rt.app.world();
        assert_eq!(world.resource::<Orbit>().ticks, 4);
        assert_eq!(world.resource::<RoomActions>().interactions, 1);
        assert_eq!(*world.resource::<ActionInput>(), ActionInput::default());
        assert_eq!(rt.render_frame(1.5), stepped);
    }

    /// 場景缺檔時仍能推進與提交替代物件，關閉後新世界可重新載入完整站房。
    #[test]
    fn failed_scene_does_not_poison_next_world() {
        let fallback = {
            let mut broken = Runtime::with_platform_services(Arc::new(AlternateRooms)).unwrap();
            wait_for_scene(&mut broken);
            broken.select_scenario(Scenario::Station);
            assert!(
                broken
                    .scene_diagnostics
                    .iter()
                    .any(|s| s.contains(SCENE_KEY))
            );
            let step = broken.app.world().resource::<Time<Fixed>>().timestep();
            broken.key(KeyCode::KeyW, true);
            broken.update(step * 2);
            assert_eq!(broken.app.world().resource::<Orbit>().ticks, 2);
            assert_eq!(broken.player_position(), None);
            broken.render_frame(1.5)
        };
        let mut fresh = Runtime::new();
        wait_for_scene(&mut fresh);
        fresh.select_scenario(Scenario::Station);
        assert!(fresh.scene_diagnostics.is_empty());
        assert_eq!(fresh.render_frame(1.5).objects.len(), 229);
        let start = fresh.player_position().unwrap();
        let step = fresh.app.world().resource::<Time<Fixed>>().timestep();
        fresh.update(step);
        assert_eq!(fresh.player_position(), Some(start));
        assert_eq!(fresh.app.world().resource::<Orbit>().ticks, 1);
        assert_eq!(fallback.objects.len(), 1);
        assert_eq!(fallback.objects[0].id, 0);
        assert_eq!(
            fallback.objects[0].material.texture.as_ref().unwrap().rgba8,
            TextureAsset::missing().rgba8
        );
    }

    /// 磁碟場景在暫停時建立全層物件，經典模式抽取六個共用幾何的物件，並精確還原貼圖及世界座標。
    #[test]
    fn pixel_scene_loads_while_paused() {
        let mut runtime = Runtime::try_new().unwrap();
        runtime.app.control_time(SimulationCommand::TogglePause);
        wait_for_scene(&mut runtime);
        assert!(
            runtime.scene_diagnostics.is_empty(),
            "{:?}",
            runtime.scene_diagnostics
        );
        assert_eq!(runtime.scene_objects, 235);
        assert_eq!(runtime.render_frame(1.).objects.len(), 6);
        let world = runtime.app.world();
        let floor = scene::find_entity(
            world,
            SceneEntityId::from_u128(0x10000000000000000000000000000001),
        )
        .unwrap();
        let wall = scene::find_entity(
            world,
            SceneEntityId::from_u128(0x10000000000000000000000000000002),
        )
        .unwrap();
        let surface = world.get::<MeshInstance>(floor).unwrap();
        assert!(Arc::ptr_eq(
            &surface.mesh,
            &world.get::<MeshInstance>(wall).unwrap().mesh
        ));
        assert_eq!(surface.material.base_color, [0.21, 0.27, 0.32, 1.]);
        let tiles = surface.material.texture.as_ref().unwrap();
        assert_eq!((tiles.width, tiles.height), (2, 2));
        assert_eq!(
            tiles.rgba8.as_ref(),
            [
                255, 255, 255, 255, 224, 224, 224, 255, 224, 224, 224, 255, 255, 255, 255, 255
            ]
        );
        assert_eq!(
            world
                .get::<bevy_transform::components::GlobalTransform>(floor)
                .unwrap()
                .translation()
                .y,
            -0.3
        );
        assert_eq!(world.resource::<Orbit>().ticks, 0);
    }

    /// 材質或 PNG 缺檔時保留全層節點與六個經典物件，回報具名錯誤並提供棋盤格。
    #[test]
    fn missing_dependencies_use_diagnostic_materials() {
        for has_library in [false, true] {
            let mut runtime =
                Runtime::with_platform_services(Arc::new(PartialScene { has_library })).unwrap();
            wait_for_scene(&mut runtime);
            assert_eq!(runtime.scene_objects, 235);
            assert_eq!(runtime.render_frame(1.).objects.len(), 6);
            let expected = if has_library {
                "tiles.png"
            } else {
                "pixel.material"
            };
            assert!(
                runtime
                    .scene_diagnostics
                    .iter()
                    .any(|message| message.contains(expected))
            );
            let world = runtime.app.world();
            let floor = scene::find_entity(
                world,
                SceneEntityId::from_u128(0x10000000000000000000000000000001),
            )
            .unwrap();
            let material = &world.get::<MeshInstance>(floor).unwrap().material;
            assert_eq!(
                material.texture.as_ref().unwrap().rgba8,
                TextureAsset::missing().rgba8
            );
        }
    }

    impl PlatformServices for AlternateRooms {
        /// 提供可在 headless 環境讀取的測試房間。
        fn capabilities(&self) -> Capabilities {
            Capabilities { read_assets: true }
        }

        /// 回傳與專案 fixture 不同的速度，其他鍵皆回報缺檔。
        fn read_asset<'a>(&'a self, key: &'a str) -> AssetRead<'a> {
            Box::pin(async move {
                if key == ROOM_KEY {
                    Ok(b"1.75".to_vec())
                } else {
                    Err(io::ErrorKind::NotFound.into())
                }
            })
        }
    }

    struct NoAssetService;

    impl PlatformServices for NoAssetService {
        /// 以預設能力宣告此主機缺少具名資產服務。
        fn capabilities(&self) -> Capabilities {
            Capabilities::default()
        }
    }

    /// 驗證展示根節點、房間 GUID、注入來源與暫停中的非同步載入。
    #[test]
    fn injected_room_source_drives_simulation() {
        let mut runtime = Runtime::with_platform_services(Arc::new(AlternateRooms)).unwrap();
        runtime.app.control_time(SimulationCommand::TogglePause);
        let world = runtime.app.world();
        assert_eq!(
            world.resource::<AssetCatalog>().path(ROOM_GUID),
            Some(ROOM_KEY)
        );
        let root = scene::find_entity(world, ROOM_ROOT).unwrap();
        assert_eq!(scene::entity_id(world, root), Some(ROOM_ROOT));
        assert!(
            runtime
                .app
                .world()
                .resource::<HostServices>()
                .0
                .capabilities()
                .read_assets
        );
        let server = runtime.app.world().resource::<AssetServer>();
        let missing = server.load::<RoomAsset>("slow.room");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            runtime.update(Duration::from_millis(10));
            let world = runtime.app.world();
            if world.resource::<Orbit>().speed == 1.75
                && runtime.pending_scene.is_none()
                && matches!(
                    world.resource::<AssetServer>().load_state(missing.id()),
                    bevy_asset::LoadState::Failed(_)
                )
            {
                assert_eq!(world.resource::<Orbit>().ticks, 0);
                assert_eq!(runtime.scene_objects, 1);
                assert!(runtime.scene_diagnostics[0].contains(SCENE_KEY));
                break;
            }
            assert!(
                Instant::now() < deadline,
                "injected room or missing asset did not settle"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// 環繞鏡位的呈現取樣介於兩個固定姿態，暫停保持畫面，單步與直接拖曳立即呈現。
    #[test]
    fn orbit_interpolation_freezes_and_steps_without_rewind() {
        let mut rt = Runtime::try_new().unwrap();
        wait_for_scene(&mut rt);
        let aspect = 16.0 / 9.0;
        let step = rt.app.world().resource::<Time<Fixed>>().timestep();
        rt.update(Duration::ZERO);
        let start = rt.app.world().resource::<Orbit>().yaw;
        rt.update(step);
        let end = rt.app.world().resource::<Orbit>().yaw;
        assert!(end > start);
        rt.update(step / 2);
        let half = rt.render_frame(aspect);
        let expected = camera_matrix(
            rt.app.world(),
            Vec2::new(
                (start + end) * 0.5,
                rt.app.world().resource::<Orbit>().pitch,
            ),
            aspect,
        )
        .view_projection;
        assert!(Mat4::from_cols_array(&half.view_projection).abs_diff_eq(expected, 0.00001));
        assert_eq!(rt.app.world().resource::<Orbit>().yaw, end);
        rt.app.control_time(SimulationCommand::TogglePause);
        rt.update(Duration::from_secs(2));
        assert_eq!(rt.render_frame(aspect), half);
        rt.app.control_time(SimulationCommand::DoubleSpeed);
        rt.app.control_time(SimulationCommand::Step);
        rt.update(Duration::ZERO);
        assert_eq!(rt.app.world().resource::<Orbit>().ticks, 2);
        let stepped = rt.render_frame(aspect);
        assert_eq!(stepped.view_projection, rt.camera(aspect).to_cols_array());
        rt.app.control_time(SimulationCommand::TogglePause);
        rt.update(Duration::ZERO);
        assert_eq!(rt.render_frame(aspect), stepped);
        rt.drag(10.0, 5.0);
        assert_eq!(
            rt.render_frame(aspect).view_projection,
            rt.camera(aspect).to_cols_array()
        );
    }

    /// 沒有唯讀能力時，直接請求與組裝遊戲都應回報 Unsupported。
    #[test]
    fn missing_asset_capability_fails_before_game_start() {
        let host = Arc::new(NoAssetService);
        let error = async_io::block_on(host.read_asset(ROOM_KEY)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        let error = Runtime::with_platform_services(host).err().unwrap();
        assert_eq!(
            error.downcast_ref::<io::Error>().unwrap().kind(),
            io::ErrorKind::Unsupported
        );
    }

    /// 讓同一個玩家依序走四種模式，切鏡、換投影及控制都保留實體與互動。
    #[test]
    fn movement_switches_keep_player_and_world() {
        let mut rt = Runtime::new();
        wait_for_scene(&mut rt);
        let step = rt.app.world().resource::<Time<Fixed>>().timestep();
        let entity = scene::find_entity(rt.app.world(), LIFT_ID).unwrap();
        let origin = Vec3::from(rt.player_position().unwrap());
        rt.control_camera(CameraCommand::Select(CameraRig::TopDown));
        rt.key(KeyCode::KeyW, true);
        rt.key(KeyCode::KeyE, true);
        rt.update(step * 3);
        let ground = Vec3::from(rt.player_position().unwrap());
        assert!(ground.abs_diff_eq(origin + Vec3::new(0., 1.25, -0.12), 1e-5));
        let snapshot = rt.render_frame(1.5);
        rt.control_camera(CameraCommand::Select(CameraRig::Side));
        rt.control_camera(CameraCommand::ToggleProjection);
        rt.cycle_movement();
        assert_eq!(rt.movement_mode(), MovementMode::XY);
        assert_eq!(rt.render_frame(1.5).objects, snapshot.objects);
        rt.update(step * 2);
        let side = Vec3::from(rt.player_position().unwrap());
        assert!(side.abs_diff_eq(ground + Vec3::Y * 0.08, 1e-5));
        rt.cycle_movement();
        rt.update(step);
        let slope = Vec3::from(rt.player_position().unwrap());
        assert!((slope - side).abs_diff_eq((Vec3::Y - Vec3::Z).normalize() * 0.04, 1e-5));
        rt.key(KeyCode::KeyW, false);
        rt.cycle_movement();
        rt.key(KeyCode::KeyU, true);
        rt.update(step);
        rt.key(KeyCode::KeyU, false);
        rt.key(KeyCode::KeyE, false);
        rt.key(KeyCode::KeyE, true);
        rt.update(step);
        let lowered = Vec3::from(rt.player_position().unwrap());
        assert!(lowered.abs_diff_eq(slope + Vec3::Y * (0.04 - 1.25), 1e-5));
        assert_eq!(scene::find_entity(rt.app.world(), LIFT_ID), Some(entity));
        assert_eq!(rt.app.world().resource::<RoomActions>().interactions, 2);
        assert_eq!(rt.lens().projection, Projection::Perspective);
        rt.cycle_movement();
        assert_eq!(rt.movement_mode(), MovementMode::XZ);
        rt.key(KeyCode::KeyH, true);
        rt.update(step);
        assert_eq!(rt.player_position(), Some(origin.to_array()));
    }

    /// 暫停時可更換約束，單步只移動一次，失焦不會殘留玩家方向或重置指令。
    #[test]
    fn travel_waits_for_step_and_stops_on_focus_loss() {
        let mut rt = Runtime::new();
        wait_for_scene(&mut rt);
        let origin = Vec3::from(rt.player_position().unwrap());
        rt.app.control_time(SimulationCommand::TogglePause);
        rt.key(KeyCode::KeyW, true);
        rt.update(Duration::from_millis(40));
        rt.set_movement_mode(MovementMode::XY);
        assert_eq!(rt.player_position(), Some(origin.to_array()));
        rt.app.control_time(SimulationCommand::Step);
        rt.update(Duration::ZERO);
        let moved = Vec3::from(rt.player_position().unwrap());
        assert!(moved.abs_diff_eq(origin + Vec3::Y * 0.04, 1e-5));
        rt.key(KeyCode::KeyH, true);
        rt.clear_input();
        rt.app.handle_event(HostEvent::FocusGained);
        rt.app.control_time(SimulationCommand::TogglePause);
        rt.update(Duration::from_millis(60));
        assert_eq!(rt.player_position(), Some(moved.to_array()));
    }

    /// 不推進模擬巡覽五鏡位，驗證投影切換、裁切、縮放、重置與既有世界資料。
    #[test]
    fn camera_commands_preserve_scene() {
        use CameraRig::*;
        let mut runtime = Runtime::new();
        wait_for_scene(&mut runtime);
        runtime.app.control_time(SimulationCommand::TogglePause);
        let original = runtime.render_frame(1.5);
        let mut views = Vec::new();
        for rig in [Orbit, TopDown, Side, FirstPerson, ThirdPerson] {
            let before = runtime.render_frame(1.5);
            assert_eq!(runtime.lens().rig, rig);
            assert_eq!(before.objects, original.objects);
            assert!(!views.contains(&before.view_projection));
            views.push(before.view_projection);
            runtime.control_camera(CameraCommand::ToggleProjection);
            assert_ne!(
                runtime.render_frame(1.5).view_projection,
                before.view_projection
            );
            runtime.control_camera(CameraCommand::ZoomIn);
            runtime.control_camera(CameraCommand::ToggleClip);
            assert_eq!(runtime.lens().zoom(), 1.25);
            assert_ne!(runtime.lens().clip(), [0.1, 100.]);
            runtime.control_camera(CameraCommand::Reset);
            assert_eq!(runtime.render_frame(1.5), before);
            runtime.control_camera(CameraCommand::Cycle);
        }
        assert_eq!(runtime.render_frame(1.5), original);
    }

    /// 確認各鏡位保留自己的角度，固定鏡位收到方向輸入也不改寫環繞姿態。
    #[test]
    fn rigs_isolate_look_input() {
        let mut runtime = Runtime::new();
        wait_for_scene(&mut runtime);
        runtime.toggle_orbit();
        runtime.update(Duration::ZERO);
        let orbit = runtime.camera(1.);
        for rig in [
            CameraRig::TopDown,
            CameraRig::Side,
            CameraRig::FirstPerson,
            CameraRig::ThirdPerson,
        ] {
            runtime.control_camera(CameraCommand::Select(rig));
            let before = runtime.camera(1.);
            runtime.key(KeyCode::ArrowRight, true);
            runtime.update(Duration::from_millis(20));
            runtime.key(KeyCode::ArrowRight, false);
            let after = runtime.camera(1.);
            assert_eq!(
                before != after,
                matches!(rig, CameraRig::FirstPerson | CameraRig::ThirdPerson)
            );
            runtime.control_camera(CameraCommand::Select(CameraRig::Orbit));
            assert_eq!(runtime.camera(1.), orbit);
            runtime.control_camera(CameraCommand::Select(rig));
            assert_eq!(runtime.camera(1.), after);
        }
    }

    /// 升降和移動父節點後兩個跟隨視角同步平移，目標刪除時不沿用失效識別。
    #[test]
    fn cameras_follow_world_target() {
        for rig in [CameraRig::FirstPerson, CameraRig::ThirdPerson] {
            let mut runtime = Runtime::new();
            wait_for_scene(&mut runtime);
            runtime.control_camera(CameraCommand::Select(rig));
            let before = runtime.camera(1.5);
            runtime.key(KeyCode::KeyE, true);
            runtime.update(Duration::from_millis(18));
            let after = runtime.camera(1.5);
            assert!(before.abs_diff_eq(after * Mat4::from_translation(Vec3::Y * 1.25), 1e-5));
            let world = runtime.app.world_mut();
            let root = scene::find_entity(world, ROOM_ROOT).unwrap();
            world.get_mut::<Transform>(root).unwrap().translation.x = 2.;
            runtime.update(Duration::ZERO);
            assert!(after.abs_diff_eq(
                runtime.camera(1.5) * Mat4::from_translation(Vec3::X * 2.),
                1e-5
            ));
            scene::despawn_subtree(runtime.app.world_mut(), LIFT_ID).unwrap();
            assert!(runtime.camera(1.5).is_finite());
        }
    }

    /// 不推進模擬就能巡覽所有檢視，切換不影響相機及場景資產。
    #[test]
    fn views_cycle_without_simulation() {
        let mut runtime = Runtime::try_new().unwrap();
        wait_for_scene(&mut runtime);
        let first = runtime.render_frame(1.);
        assert_eq!(first.debug_view, DebugView::Shaded);
        for expected in [
            DebugView::WorldPosition,
            DebugView::Normals,
            DebugView::Depth,
            DebugView::Shaded,
        ] {
            runtime.debug_view = runtime.debug_view.cycle();
            let frame = runtime.render_frame(1.);
            assert_eq!(frame.debug_view, expected);
            assert_eq!(frame.view_projection, first.view_projection);
            assert_eq!(frame.objects, first.objects);
        }
    }

    /// Rendering must not write snapped coordinates back into a moving world or its camera.
    #[test]
    fn viewport_snap_is_local() {
        use rita_render::viewport::PreviewMode;
        let mut runtime = Runtime::try_new().unwrap();
        wait_for_scene(&mut runtime);
        let pixel = PreviewMode::Pixel.plan((320, 180), (960, 540)).unwrap();
        let scene = PreviewMode::Scene.plan((320, 180), (960, 540)).unwrap();
        let aspect = 16. / 9.;
        assert_eq!(
            runtime.render_viewport(aspect, pixel),
            runtime.render_frame(aspect)
        );
        runtime.control_camera(CameraCommand::ToggleProjection);
        let before = runtime.render_frame(aspect);
        let camera = runtime.camera(aspect);
        let snapped = runtime.render_viewport(aspect, pixel);
        assert_eq!(snapped.grid.unwrap().raster_size(), (330, 190));
        assert_ne!(snapped.view_projection, before.view_projection);
        assert_eq!(snapped.objects, before.objects);
        assert_eq!(
            runtime.render_viewport(aspect, scene),
            runtime.render_preview(aspect, PreviewMode::Scene)
        );
        assert_eq!(runtime.render_frame(aspect), before);
        assert_eq!(runtime.camera(aspect), camera);
    }

    /// Pixel 和 Scene 只相差 ramp 與輪廓，來回切換時不得改動載入的設定。
    #[test]
    fn preview_lighting_is_local() {
        use rita_render::viewport::PreviewMode;
        let mut runtime = Runtime::try_new().unwrap();
        wait_for_scene(&mut runtime);
        let mut pixel = runtime.render_frame(1.);
        assert!(pixel.shadow.enabled);
        assert_eq!(pixel.lighting.ramp, [0., 0.38, 0.72, 1.]);
        let scene = runtime.render_preview(1., PreviewMode::Scene);
        assert_eq!(runtime.render_frame(1.), pixel);
        pixel.lighting.ramp.clear();
        let outline = pixel.outline.take().unwrap();
        assert_eq!(outline.settings.width, 1);
        assert!(outline.perspective);
        assert_eq!(outline.clip, [0.1, 100.]);
        assert_eq!(pixel, scene);
    }

    /// 驗證快照擁有權、父節點變換、刪除、共用幾何及材質版本。
    #[test]
    fn room_submits_to_recording_backend() {
        use rita_render::{FrameRenderer, RecordingRenderer};
        use std::num::NonZeroU32;

        let mut runtime = Runtime::try_new().unwrap();
        wait_for_scene(&mut runtime);
        let mut renderer =
            RecordingRenderer::new(NonZeroU32::new(320).unwrap(), NonZeroU32::new(180).unwrap());
        let first = runtime.render_frame(16.0 / 9.0);
        assert_eq!(first.objects.len(), 6);
        let floor = &first.objects[0];
        assert_eq!(floor.model[13], -0.3);
        assert_eq!(floor.material.uv_scale, [5., 5.]);
        assert!(floor.material.texture.is_some());
        assert_eq!(
            floor.material.options,
            rita_render::MaterialOptions {
                mipmaps: true,
                ..Default::default()
            }
        );
        assert_eq!(first.objects[1].material.options, Default::default());
        assert!(Arc::ptr_eq(
            &floor.mesh.vertices,
            &first.objects[1].mesh.vertices
        ));
        renderer.render(&first).unwrap();
        let world = runtime.app.world_mut();
        let root = scene::find_entity(world, ROOM_ROOT).unwrap();
        world.get_mut::<Transform>(root).unwrap().translation.y = 2.;
        scene::despawn_subtree(world, SceneEntityId::from_u128(first.objects[1].id)).unwrap();
        runtime.update(Duration::ZERO);
        runtime.drag(25.0, 0.0);
        let second = runtime.render_frame(16.0 / 9.0);
        assert_eq!(second.objects.len(), 5);
        assert_eq!(second.objects[0].model[13], 1.7);
        assert_eq!(second.objects[0].material.key, floor.material.key);
        assert_ne!(first, second);
        assert_eq!(renderer.last_frame(), Some(&first));
        let output = renderer.render(&second).unwrap();
        assert_eq!(
            (
                output.frame_id,
                output.target_generation,
                output.width,
                output.height
            ),
            (2, 1, 320, 180)
        );
        assert_eq!(renderer.last_frame(), Some(&second));
    }

    /// 以 Classic 對照組檢查不同方向的螢幕拖曳，不需 GPU。
    #[test]
    fn horizontal_drag_tracks_cursor_in_screen_space() {
        let mut runtime = Runtime::new();
        runtime.select_scenario(Scenario::Classic);
        let aspect = 16.0 / 9.0;
        for yaw in [0.0, 0.7, std::f32::consts::FRAC_PI_2, std::f32::consts::PI] {
            // A point on the near side of the orbit should follow the horizontal cursor.
            let landmark = Vec3::new(yaw.sin(), 0.0, yaw.cos()) * 2.0 + Vec3::Y * 0.7;
            for dx in [-25.0, 25.0] {
                runtime.app.world_mut().resource_mut::<Orbit>().yaw = yaw;
                let before = runtime.camera(aspect).project_point3(landmark);
                let pitch = runtime.app.world().resource::<Orbit>().pitch;
                runtime.drag(dx, 0.0);
                let after = runtime.camera(aspect).project_point3(landmark);
                assert!(after.is_finite() && (0.0..1.0).contains(&after.z));
                assert!(
                    (after.x - before.x) * dx > 0.001,
                    "landmark must follow cursor: yaw={yaw}, dx={dx}, before={before:?}, after={after:?}"
                );
                assert_eq!(runtime.app.world().resource::<Orbit>().pitch, pitch);
            }
        }
    }

    /// 以 Classic 驗證固定更新及失焦清除按住狀態和待處理動作。
    #[test]
    fn fixed_ticks_and_focus_release() {
        let mut runtime = Runtime::new();
        runtime.select_scenario(Scenario::Classic);
        let step = Duration::from_secs_f64(1.0 / 60.0);
        runtime.toggle_orbit();
        runtime.update(Duration::ZERO);
        let original = runtime.app.world().resource::<Orbit>().yaw;
        runtime.key(KeyCode::ArrowLeft, true);
        runtime.update(step);
        assert_eq!(runtime.app.world().resource::<Orbit>().ticks, 1);
        let moved = runtime.app.world().resource::<Orbit>().yaw;
        assert!(moved < original);
        runtime.key(KeyCode::ArrowRight, true);
        runtime.clear_input();
        runtime.app.handle_event(HostEvent::FocusGained);
        runtime.update(step);
        assert_eq!(runtime.app.world().resource::<Orbit>().yaw, moved);
        runtime.drag(200.0, 100_000.0);
        assert!(runtime.camera(16.0 / 9.0).is_finite());
        let center = runtime.camera(16.0 / 9.0).project_point3(Vec3::Y * 0.7);
        assert!(center.x.abs() < 0.001 && center.y.abs() < 0.001 && (0.0..1.0).contains(&center.z));
    }

    /// 短按跨越零 tick 的更新後，由三個連續 tick 中的第一個觸發互動及切換視角。
    #[test]
    fn room_actions_consume_quick_taps_once() {
        let mut runtime = Runtime::new();
        wait_for_scene(&mut runtime);
        runtime.toggle_orbit();
        let step = runtime.app.world().resource::<Time<Fixed>>().timestep();
        let aspect = 16.0 / 9.0;
        let orbit = runtime.render_frame(aspect);
        let lift = orbit
            .objects
            .iter()
            .position(|object| object.id == u128::from_be_bytes(LIFT_ID.0))
            .unwrap();
        runtime.update(Duration::ZERO);
        for key in [HostKey::KeyE, HostKey::KeyC] {
            for pressed in [true, false] {
                runtime.app.handle_event(HostEvent::Key { key, pressed });
            }
        }
        runtime.update(Duration::ZERO);
        assert_eq!(runtime.render_frame(aspect), orbit);
        runtime.update(step * 3);
        assert_eq!(
            runtime.app.world().resource::<RoomActions>().interactions,
            1
        );
        let overhead = runtime.render_frame(aspect);
        assert_ne!(overhead.view_projection, orbit.view_projection);
        assert_eq!(
            overhead.objects[lift].model[13],
            orbit.objects[lift].model[13] + 1.25
        );
        assert!(runtime.camera(aspect).is_finite());
        runtime.app.handle_event(HostEvent::Key {
            key: HostKey::KeyC,
            pressed: true,
        });
        runtime.update(step);
        assert_eq!(
            runtime.render_frame(aspect).view_projection,
            orbit.view_projection
        );
        runtime.key(KeyCode::KeyE, true);
        runtime.update(step);
        assert_eq!(runtime.render_frame(aspect), orbit);
    }

    /// 以 Classic 驗證左鍵拖曳的相對位移在暫停時等待單步，後續固定 tick 不會重用同一筆。
    #[test]
    fn queued_look_applies_once_on_step() {
        let mut runtime = Runtime::new();
        runtime.select_scenario(Scenario::Classic);
        runtime.toggle_orbit();
        runtime.app.control_time(SimulationCommand::TogglePause);
        runtime.update(Duration::ZERO);
        let original = runtime.app.world().resource::<Orbit>().yaw;
        runtime
            .app
            .handle_event(HostEvent::MouseMotion { dx: 75.0, dy: 0.0 });
        runtime.app.handle_event(HostEvent::MouseButton {
            button: HostMouseButton::Left,
            pressed: true,
        });
        runtime
            .app
            .handle_event(HostEvent::MouseMotion { dx: 25.0, dy: 0.0 });
        runtime.app.handle_event(HostEvent::MouseButton {
            button: HostMouseButton::Left,
            pressed: false,
        });
        runtime.update(Duration::from_millis(30));
        assert_eq!(runtime.app.world().resource::<Orbit>().yaw, original);
        runtime.app.control_time(SimulationCommand::Step);
        runtime.update(Duration::ZERO);
        let dragged = runtime.app.world().resource::<Orbit>().yaw;
        assert!((dragged - (original - 25.0 * 0.008)).abs() < 0.00001);
        runtime.app.control_time(SimulationCommand::Step);
        runtime.update(Duration::ZERO);
        assert_eq!(runtime.app.world().resource::<Orbit>().yaw, dragged);
    }
}
