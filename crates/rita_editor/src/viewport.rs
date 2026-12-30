//! On-demand still frames. The shell holds an image, never a GPU or simulation borrow.
pub mod gizmo;
mod navigation;
#[cfg(test)]
mod tests;
use crate::project::{Project, play::Play};
use anyhow::{Result, ensure};
use bevy_math::{Vec2, Vec4};
use gpui::RenderImage;
use navigation::Orbit;
pub use navigation::{Gesture, Stage};
use rita_core::camera::Projection;
use rita_render::{
    DebugView, OutlineView, PickResult, RenderFrame, RenderOutput,
    viewport::{PreviewMode, ViewportPlan},
};
use rita_render_wgpu::{Renderer, instance};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
struct ImageFrame {
    play: Option<(u64, u64)>,
    plan: ViewportPlan,
    output: RenderOutput,
    revision: u64,
    camera: Orbit,
    overlay: Option<gizmo::Overlay>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Click {
    image: ImageFrame,
    stage: Stage,
    point: (u32, u32),
}

pub struct Viewport {
    pub renderer: Renderer,
    pub tools: gizmo::Tools,
    pub mode: PreviewMode,
    pub resolution: (u32, u32),
    base: Orbit,
    camera: Orbit,
    shown: Option<ImageFrame>,
    pending: Option<ImageFrame>,
    drag: Option<(Gesture, Stage, Vec2)>,
    requested: Option<Click>,
    reading: Option<Click>,
}

/// Build a frame from validated scene data only. Hidden parents still contribute world transforms.
fn snapshot(project: &Project, plan: ViewportPlan, orbit: Orbit) -> RenderFrame {
    snapshot_source(project, plan, orbit, None)
}

/// 從當前來源擷取實體。Play 僅沿用作者的相機與渲染設定。
fn snapshot_source(
    project: &Project,
    plan: ViewportPlan,
    orbit: Orbit,
    play: Option<&Play>,
) -> RenderFrame {
    let settings = &project.settings;
    let source = project.snapshot();
    let profile = play.map_or(source.profile, |game| &game.profile);
    let perspective = orbit.projection == Projection::Perspective;
    let (lens, camera) = orbit.sample();
    let mut view_projection = camera.view_projection.to_cols_array();
    let grid = plan.stabilize(&mut view_projection, !perspective);
    let pixel = plan.mode == PreviewMode::Pixel;
    let mut lighting = profile.lighting.clone();
    if !pixel {
        lighting.ramp.clear()
    }
    let mut objects: Vec<_> = if let Some(play) = play {
        play.objects(play.layers)
    } else {
        source
            .nodes
            .iter()
            .filter(|node| node.layers & settings.layers != 0)
            .map(|node| node.object.clone())
            .collect()
    };
    objects.sort_unstable_by_key(|object| object.id);
    RenderFrame {
        grid,
        view_projection,
        lighting,
        objects,
        outline: (pixel && profile.outline.width > 0).then_some(OutlineView {
            settings: profile.outline,
            clip: lens.clip(),
            perspective,
        }),
        grading: profile.grading.filter(|_| pixel).map(|grade| grade.0),
        shadow: profile.shadow,
        debug_view: DebugView::Shaded,
        depth_intensity: ((Vec4::W * 25. - camera.depth_plane) / 25.).to_array(),
    }
}

impl Viewport {
    /// Create an independent device for a candidate workspace, with Pixel selected initially.
    pub fn new(project: &Project) -> Result<Self> {
        let [w, h] = project.settings.resolution;
        let gpu = instance(&project.backend)?;
        let renderer = pollster::block_on(Renderer::new(&gpu, None, w, h))?;
        let base = Orbit::from(project.snapshot().camera);
        Ok(Self {
            renderer,
            tools: Default::default(),
            mode: PreviewMode::Pixel,
            resolution: (w, h),
            base,
            camera: base,
            shown: None,
            pending: None,
            drag: None,
            requested: None,
            reading: None,
        })
    }

    /// 只有完成影像讀回才發布幀號。
    pub fn frame(&self) -> u64 {
        self.shown.map_or(0, |i| i.output.frame_id)
    }

    /// 取出實際顯示影像所用的尺寸和模式。
    pub fn presented(&self) -> Option<ViewportPlan> {
        self.shown.map(|i| i.plan)
    }

    /// 工具列標明是否正使用暫時視角。
    pub fn moved(&self) -> bool {
        self.base != self.camera
    }

    /// 取消拖曳和選取意圖，已提交的讀回稍後排空。
    pub fn cancel_input(&mut self) {
        self.tools.cancel();
        self.drag = None;
        self.requested = None;
    }

    /// 返回原稿取景，不寫入任何交易。
    pub fn home(&mut self) {
        self.cancel_input();
        self.camera = self.base;
    }

    /// 僅接受可見影像內的操作。以當前畫面的 grid 檢查留邊。
    fn inside(&self, stage: Stage, pos: Vec2) -> Option<(ImageFrame, (u32, u32))> {
        let image = self.shown?;
        if Some(image.plan) != self.mode.plan(self.resolution, stage.area) {
            return None;
        }
        let point = stage.point(pos)?;
        image.output.pick_texel(image.plan, point)?;
        Some((image, point))
    }

    /// 開始中鍵平移或右鍵旋轉，記住這次拖曳所用的 DPI 和矩形。
    pub fn begin(&mut self, stage: Stage, pos: Vec2, gesture: Gesture) -> bool {
        self.cancel_input();
        if self.inside(stage, pos).is_none() {
            return false;
        }
        self.drag = Some((gesture, stage, pos));
        true
    }

    /// 以物理位移除以畫面寬高，放鍵、遺失按鍵或改變版面即中止。
    pub fn motion(&mut self, stage: Stage, pos: Vec2, button: Option<Gesture>) -> bool {
        let Some((gesture, previous, last)) = self.drag.take() else {
            return false;
        };
        let Some(plan) = self.presented() else {
            return false;
        };
        if button != Some(gesture) || stage != previous || !pos.is_finite() {
            return false;
        }
        let size = Vec2::new(plan.display.0 as f32, plan.display.1 as f32);
        self.camera.drag(gesture, (pos - last) * stage.scale / size);
        self.drag = Some((gesture, stage, pos));
        true
    }

    /// 手勢結束只放開拖曳，不吞掉另一筆合法左鍵。
    pub fn end_drag(&mut self) {
        self.drag = None;
    }

    /// 在內容矩形內縮放。留邊事件不改變暫時鏡頭。
    pub fn zoom(&mut self, stage: Stage, pos: Vec2, lines: f32) -> bool {
        if self.inside(stage, pos).is_none() {
            return false;
        }
        self.cancel_input();
        self.camera.wheel(lines);
        true
    }

    /// 凍結使用者點下的幀、位置與版面。新點擊覆蓋尚未完成的意圖。
    pub fn click(&mut self, stage: Stage, pos: Vec2, frame: u64, revision: u64) -> bool {
        self.cancel_input();
        let Some((image, point)) = self.inside(stage, pos) else {
            return false;
        };
        if self.pending.is_some()
            || image.output.frame_id != frame
            || image.revision != revision
            || image.overlay != self.tools.overlay()
            || image.camera != self.camera
        {
            return false;
        }
        self.requested = Some(Click {
            image,
            stage,
            point,
        });
        self.start_pick();
        self.requested.is_some()
    }

    /// GPU 同時只允許一次 4-byte 複製，忙碌時保留最後一次點擊。
    fn start_pick(&mut self) {
        if self.reading.is_none()
            && let Some(c) = self.requested
        {
            if self
                .renderer
                .request_pick(c.image.output, c.image.plan, c.point)
            {
                self.reading = Some(c);
            } else {
                self.requested = None;
            }
        }
    }

    /// 排空舊讀回，只有仍對應目前畫面、版本、滑鼠取樣位置的結果能改變選取。
    pub fn poll_pick(&mut self, stage: Stage, revision: u64) -> Result<Option<PickResult>> {
        if let Some(c) = self.requested
            && (c.stage != stage
                || Some(c.image) != self.shown
                || c.image.revision != revision
                || c.image.camera != self.camera
                || Some(c.image.plan) != self.mode.plan(self.resolution, stage.area))
        {
            self.requested = None;
        }
        if let Some(reading) = self.reading
            && let Some(hit) = self.renderer.take_pick()?
        {
            self.reading = None;
            if self.requested == Some(reading) {
                self.requested = None;
                if hit.output == reading.image.output
                    && Some(hit.texel) == hit.output.pick_texel(reading.image.plan, reading.point)
                {
                    return Ok(Some(hit));
                }
            }
            self.start_pick();
        }
        Ok(None)
    }

    /// 每次只等待一幀，尺寸或原稿變更淘汰舊影像。拖曳期間先顯示已完成的中間幀再送下一幀。
    pub fn update(
        &mut self,
        project: &Project,
        area: (u32, u32),
    ) -> Result<Option<Arc<RenderImage>>> {
        self.update_source(project, area, None)
    }

    /// 影像跨 session 一律丟棄。同一場試玩可先呈現上一個已完成的 tick，並補送最新狀態。
    pub fn update_source(
        &mut self,
        project: &Project,
        area: (u32, u32),
        play: Option<&Play>,
    ) -> Result<Option<Arc<RenderImage>>> {
        let stamp = play.map(|p| (p.session(), p.tick()));
        let edit = project.snapshot();
        let revision = play.map_or(edit.revision, |game| game.revision);
        let base = Orbit::from(play.map_or(edit.camera, |game| {
            game.scene.camera(&project.settings.camera)
        }));
        if base != self.base {
            self.base = base;
            self.home();
        }
        let plan = self.mode.plan(self.resolution, area);
        let valid = |i: ImageFrame| {
            Some(i.plan) == plan
                && i.revision == revision
                && i.play.map(|(id, _)| id) == stamp.map(|(id, _)| id)
        };
        if self.shown.is_some_and(|image| !valid(image)) {
            self.shown = None;
            self.cancel_input();
        }
        let overlay = if play.is_some() {
            None
        } else {
            self.tools.overlay()
        };
        let mut next = None;
        if let Some(image) = self.pending {
            let Some(frame) = self.renderer.take_frame()? else {
                return Ok(None);
            };
            self.pending = None;
            let out = image.output;
            ensure!(
                frame.id == out.frame_id
                    && frame.target_generation == out.target_generation
                    && frame.grid == out.grid
                    && (frame.width, frame.height) == (out.width, out.height),
                "unexpected readback frame"
            );
            if valid(image)
                && (image.overlay == overlay
                    || image
                        .overlay
                        .zip(overlay)
                        .is_some_and(|(a, b)| a.continuous(b)))
            {
                let (w, h) = image.plan.display;
                let mut bytes = frame.bgra(image.plan.display)?;
                if let Some(overlay) = image.overlay {
                    overlay.paint(project, image, &mut bytes);
                }
                let rgba = image::RgbaImage::from_raw(w, h, bytes)
                    .ok_or_else(|| anyhow::anyhow!("invalid viewport image"))?;
                self.shown = Some(image);
                next = Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])));
            } else {
                // 已提交的幀取代 GPU ID，丟棄預覽時同步重送原稿，避免舊圖無法拾取。
                self.shown = None;
            }
        }
        if let Some(plan) = plan
            && self.shown.is_none_or(|image| {
                image.camera != self.camera || image.overlay != overlay || image.play != stamp
            })
        {
            let mut scene = if play.is_some() {
                snapshot_source(project, plan, self.camera, play)
            } else {
                snapshot(project, plan, self.camera)
            };
            if let Some(overlay) = overlay {
                overlay.preview(project, &mut scene)?;
            }
            let (w, h) = scene.grid.map_or(plan.source, |g| g.raster_size());
            self.renderer.resize_targets(w, h)?;
            let output = self.renderer.submit(&scene, None, true)?;
            // submit 使 renderer 的上筆 ID 複製失效，清除對應的 Editor 狀態。
            self.requested = None;
            self.reading = None;
            self.pending = Some(ImageFrame {
                play: stamp,
                plan,
                output,
                revision,
                camera: self.camera,
                overlay,
            });
        }
        Ok(next)
    }

    /// 有影像、ID 讀回或新顯示計畫時才要求下一幀。
    pub fn waiting(&self, area: (u32, u32)) -> bool {
        self.pending.is_some()
            || self.reading.is_some()
            || self.presented() != self.mode.plan(self.resolution, area)
            || self
                .shown
                .is_some_and(|i| i.camera != self.camera || i.overlay != self.tools.overlay())
    }
}

/// Pixel and 3D share an immutable scene while only the former enables pixel passes.
#[test]
fn snapshot_modes() -> Result<()> {
    let p = Project::open(&crate::project::example(), None)?;
    let render = |mode: PreviewMode| {
        snapshot(
            &p,
            mode.plan((320, 180), (960, 540)).unwrap(),
            p.snapshot().camera.into(),
        )
    };
    let pixel = render(PreviewMode::Pixel);
    let scene = render(PreviewMode::Scene);
    assert_eq!(pixel.objects.len(), 229);
    assert_eq!(scene.objects, pixel.objects);
    assert!(pixel.grid.is_some() && pixel.outline.is_some() && !pixel.lighting.ramp.is_empty());
    assert!(scene.grid.is_none() && scene.outline.is_none() && scene.lighting.ramp.is_empty());
    assert_eq!(render(PreviewMode::Pixel), pixel);
    let mut p = p;
    use crate::project::commands::{EditorCommand, Transaction};
    let tx = Transaction {
        transaction_id: "lens".into(),
        source: p.snapshot().source.into(),
        expected_revision: 0,
        commands: vec![EditorCommand {
            target: "scene".into(),
            component: "rita.camera".into(),
            field: "projection".into(),
            value: "Perspective".into(),
        }],
    };
    p.transact(&tx, true)?;
    let perspective = snapshot(
        &p,
        PreviewMode::Pixel.plan((320, 180), (960, 540)).unwrap(),
        p.snapshot().camera.into(),
    );
    assert!(perspective.grid.is_none() && perspective.outline.unwrap().perspective);
    assert_ne!(perspective.view_projection, pixel.view_projection);
    Ok(())
}
