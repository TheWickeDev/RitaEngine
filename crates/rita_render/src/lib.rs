//! Owned frame inputs and submission metadata shared by engine render backends.

use std::{convert::Infallible, num::NonZeroU32, sync::Arc};

pub mod cooked;
pub mod passes;
pub mod quality;
pub mod viewport;

/// 後端中立的資產版本。不同類型各有自己的快取空間。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct AssetKey {
    pub id: u128,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderMesh {
    pub key: AssetKey,
    pub vertices: Arc<[Vertex]>,
    pub indices: Arc<[u32]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderTexture {
    /// v1 貼圖由材質庫共用，使用程序內唯一的內容版本。
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    pub rgba8: Arc<[u8]>,
    /// Optional complete sRGB BC1 chain, sharing the same immutable revision.
    pub bc1: Option<Arc<[u8]>>,
}

/// Cutout keeps fragments at or above an 8-bit threshold. Blend is pick-through.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlphaMode {
    #[default]
    Opaque,
    Cutout(u8),
    Blend,
}

/// Material policy. Default preserves point sampling at level zero with lighting.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialOptions {
    pub alpha: AlphaMode,
    pub linear_filter: bool,
    /// Keep nearest magnification but interpolate minified samples and available mip levels.
    /// Full linear_filter already includes this behavior.
    pub smooth_minification: bool,
    pub mipmaps: bool,
    pub unlit: bool,
    pub no_outline: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderMaterial {
    pub key: AssetKey,
    pub options: MaterialOptions,
    /// Linear RGB. Straight alpha multiplies texture alpha.
    pub base_color: [f32; 4],
    pub uv_scale: [f32; 2],
    pub texture: Option<RenderTexture>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderObject {
    pub id: u128,
    pub model: [f32; 16],
    pub mesh: RenderMesh,
    pub material: RenderMaterial,
}

/// 檢視模式隨快照傳送，判別值與 room.wgsl 相機 uniform 一致。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum DebugView {
    #[default]
    Shaded = 0,
    WorldPosition = 1,
    Normals = 2,
    Depth = 3,
}

impl DebugView {
    /// 依工具列順序循環切換，供各宿主的 V 快捷鍵共用。
    pub fn cycle(self) -> Self {
        match self {
            Self::Shaded => Self::WorldPosition,
            Self::WorldPosition => Self::Normals,
            Self::Normals => Self::Depth,
            Self::Depth => Self::Shaded,
        }
    }
}

/// World-space direction toward the light and linear RGB irradiance multipliers.
#[derive(Debug, Clone, PartialEq)]
pub struct Lighting {
    pub direction: [f32; 3],
    pub ambient: [f32; 3],
    pub direct: [f32; 3],
    /// Empty selects continuous Lambert. Otherwise equal-width bands run from dark to bright.
    pub ramp: Vec<f32>,
}

impl Default for Lighting {
    /// Preserve the original room shader when a scene supplies no profile.
    fn default() -> Self {
        Self {
            direction: [-0.35, 0.85, 0.5],
            ambient: [0.52; 3],
            direct: [0.54; 3],
            ramp: Vec::new(),
        }
    }
}

impl Lighting {
    /// Reject invalid directions, unbounded intensities and malformed bands before GPU packing.
    pub fn validate(&self) -> Result<(), &'static str> {
        let length_squared = self.direction.iter().map(|v| v * v).sum::<f32>();
        if !length_squared.is_finite() || length_squared < 1e-12 {
            return Err("invalid light direction");
        }
        if !self
            .ambient
            .iter()
            .chain(&self.direct)
            .all(|v| (0.0..=16.0).contains(v))
        {
            return Err("light RGB must be finite and in 0..=16");
        }
        let levels = &self.ramp;
        if !levels.is_empty()
            && (!(2..=8).contains(&levels.len())
                || levels.first() != Some(&0.)
                || levels.last() != Some(&1.)
                || !levels.windows(2).all(|pair| pair[0] < pair[1]))
        {
            return Err("lighting ramp needs 2..=8 increasing levels from 0 to 1");
        }
        Ok(())
    }
}

/// Fixed world-space coverage for one directional light. Bias is measured in world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSettings {
    pub enabled: bool,
    pub center: [f32; 3],
    pub extent: f32,
    pub bias: f32,
    pub soft: bool,
}

impl Default for ShadowSettings {
    /// Legacy scenes opt out of shadows until their profile defines coverage.
    fn default() -> Self {
        Self {
            enabled: false,
            center: [0.; 3],
            extent: 8.,
            bias: 0.003,
            soft: true,
        }
    }
}

impl ShadowSettings {
    /// Keep the projection finite and bound depth offsets relative to coverage.
    pub fn validate_shadow(&self) -> Result<(), &'static str> {
        if !self.center.iter().all(|x| x.is_finite() && x.abs() <= 1e5)
            || !(0.1..=4096.).contains(&self.extent)
            || !(0.0..=self.extent * 0.01).contains(&self.bias)
        {
            return Err("invalid shadow center, half extent or world bias");
        }
        Ok(())
    }
}

/// Pixel-space inner strokes. Zero width disables the pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutlineSettings {
    pub width: u32,
    pub color: [f32; 3],
    pub depth_threshold: f32,
    pub normal_cosine: f32,
}

impl Default for OutlineSettings {
    /// Preserve the unmodified color attachment for legacy profiles.
    fn default() -> Self {
        Self {
            width: 0,
            color: [0.01, 0.015, 0.025],
            depth_threshold: 0.12,
            normal_cosine: 0.65,
        }
    }
}

impl OutlineSettings {
    /// Check the bounded sample radius, linear ink and edge thresholds.
    pub fn validate_outline(&self) -> Result<(), &'static str> {
        if self.width > 4
            || !self.color.iter().all(|v| (0.0..=1.0).contains(v))
            || !self.depth_threshold.is_finite()
            || self.depth_threshold <= 0.
            || !(-1.0..=1.0).contains(&self.normal_cosine)
        {
            return Err("invalid outline width, color, depth threshold or normal cosine");
        }
        Ok(())
    }
}

/// The clipping interval and projection that produced this frame's WebGPU depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutlineView {
    pub settings: OutlineSettings,
    pub clip: [f32; 2],
    pub perspective: bool,
}

impl OutlineView {
    /// Reject inconsistent clipping planes before constructing the depth reconstruction uniform.
    pub fn validate_view(&self) -> Result<(), &'static str> {
        self.settings.validate_outline()?;
        let [near, far] = self.clip;
        if !(near > 0. && far.is_finite() && far > near) {
            return Err("outline requires 0 < near < far");
        }
        Ok(())
    }
}

/// Linear tint and saturation followed by perceptual quantization at internal resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grading {
    pub gain: [f32; 3],
    pub saturation: f32,
    pub levels: u32,
    pub dither: bool,
}

impl Grading {
    /// Reject invalid coefficients before updating any GPU resources.
    pub fn validate_grading(self) -> Result<(), &'static str> {
        if !self.gain.iter().all(|v| (0.0..=4.0).contains(v))
            || !(0.0..=2.0).contains(&self.saturation)
            || !(2..=256).contains(&self.levels)
        {
            return Err("grading requires gain 0..4, saturation 0..2 and 2..256 levels");
        }
        Ok(())
    }
}

/// 相機與物件共用 column-major 矩陣。資產透過不可變切片獨立於 ECS 存活。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderFrame {
    pub grading: Option<Grading>,
    pub grid: Option<viewport::PixelGrid>,
    pub lighting: Lighting,
    pub shadow: ShadowSettings,
    pub outline: Option<OutlineView>,
    pub debug_view: DebugView,
    /// 與齊次世界位置內積得到深度檢視的線性亮度，白近黑遠。
    pub depth_intensity: [f32; 4],
    pub view_projection: [f32; 16],
    pub objects: Vec<RenderObject>,
}

/// Identifies a submitted opaque sRGB image within one renderer's lifetime.
/// A later resize creates a new generation. Submission does not imply CPU or display readiness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOutput {
    pub grid: Option<viewport::PixelGrid>,
    pub frame_id: u64,
    pub target_generation: u64,
    pub width: u32,
    pub height: u32,
}

/// A background hit has no object. Only consume this with the matching renderer output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickResult {
    pub output: RenderOutput,
    pub texel: (u32, u32),
    pub object: Option<u128>,
}

impl RenderOutput {
    /// Convert a host physical pixel through the same crop and nearest mapping as presentation.
    pub fn pick_texel(self, plan: viewport::ViewportPlan, point: (u32, u32)) -> Option<(u32, u32)> {
        let raster = (self.width, self.height);
        let x = point.0.checked_sub(plan.origin.0)?;
        let y = point.1.checked_sub(plan.origin.1)?;
        if x >= plan.display.0
            || y >= plan.display.1
            || plan.source.0 == 0
            || plan.source.1 == 0
            || plan.source != self.grid.map_or(raster, |g| g.visible_size())
            || self.grid.is_some_and(|g| {
                g.raster_size() != raster || plan.mode != viewport::PreviewMode::Pixel
            })
        {
            return None;
        }
        let [u, v] = viewport::sample_axes(raster, plan.display, self.grid);
        Some((u.texel(x), v.texel(y)))
    }
}

/// The host selects the destination before handing it to engine code.
pub trait FrameRenderer {
    type Error;

    /// Submit an owned-data snapshot to the selected destination and identify the output.
    fn render(&mut self, frame: &RenderFrame) -> Result<RenderOutput, Self::Error>;
}

/// Headless backend that retains one snapshot so tests can inspect exactly what was submitted.
pub struct RecordingRenderer {
    width: NonZeroU32,
    height: NonZeroU32,
    submissions: u64,
    last: Option<RenderFrame>,
}

impl RecordingRenderer {
    /// Create a fixed-size virtual destination with generation one and no recorded submissions.
    pub fn new(width: NonZeroU32, height: NonZeroU32) -> Self {
        Self {
            width,
            height,
            submissions: 0,
            last: None,
        }
    }

    /// Borrow the most recent snapshot, if a frame has been submitted.
    pub fn last_frame(&self) -> Option<&RenderFrame> {
        self.last.as_ref()
    }
}

impl FrameRenderer for RecordingRenderer {
    type Error = Infallible;

    /// 保留矩陣和物件快照，共享資產資料並回傳提交 ID。
    fn render(&mut self, frame: &RenderFrame) -> Result<RenderOutput, Self::Error> {
        self.submissions += 1;
        self.last = Some(frame.clone());
        Ok(RenderOutput {
            grid: frame.grid,
            frame_id: self.submissions,
            target_generation: 1,
            width: self.width.get(),
            height: self.height.get(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 提交含深度參數的相機快照，驗證所有權及輸出 ID。
    #[test]
    fn records_owned_camera_and_output_metadata() {
        let mut backend =
            RecordingRenderer::new(NonZeroU32::new(320).unwrap(), NonZeroU32::new(180).unwrap());
        let mut frame = RenderFrame {
            grading: None,
            grid: None,
            lighting: Lighting::default(),
            shadow: ShadowSettings::default(),
            outline: None,
            debug_view: DebugView::default(),
            depth_intensity: [0.; 4],
            view_projection: [0.0; 16],
            objects: Vec::new(),
        };
        let first = backend.render(&frame).unwrap();
        frame.view_projection[12] = 3.0;
        assert_eq!(backend.last_frame().unwrap().view_projection[12], 0.0);
        let second = backend.render(&frame).unwrap();
        assert_eq!(backend.last_frame(), Some(&frame));
        assert_eq!((first.frame_id, second.frame_id), (1, 2));
        assert_eq!(first.target_generation, second.target_generation);
        assert_eq!((second.width, second.height), (320, 180));
    }
}

/// Guard both the eight-slot uniform and the dark/bright endpoint contract.
#[test]
fn lighting_limits() {
    let mut light = Lighting::default();
    light.validate().unwrap();
    for ramp in [vec![0., 1.], vec![0., 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 1.]] {
        light.ramp = ramp;
        light.validate().unwrap();
    }
    for ramp in [
        vec![0.],
        vec![0.1, 1.],
        vec![0., 0.9],
        vec![0., 0.6, 0.4, 1.],
        vec![0., 0., 1.],
        vec![0., f32::NAN, 1.],
        (0..=8).map(|v| v as f32 / 8.).collect(),
    ] {
        light.ramp = ramp;
        assert!(light.validate().is_err());
    }
    light = Lighting::default();
    for direction in [[0.; 3], [f32::INFINITY; 3], [f32::NAN; 3]] {
        light.direction = direction;
        assert!(light.validate().is_err());
    }
    light.direction = [0., 1., 0.];
    light.direct[1] = -1.;
    assert!(light.validate().is_err());
    light.direct = [16.; 3];
    light.ambient[2] = 16.1;
    assert!(light.validate().is_err());
}

/// Reject projections that would yield invalid depths or excessive offsets.
#[test]
fn shadow_limits() {
    let mut settings = ShadowSettings::default();
    assert!(!settings.enabled);
    settings.validate_shadow().unwrap();
    for bias in [-0.01, 0.09, f32::NAN] {
        settings.bias = bias;
        assert!(settings.validate_shadow().is_err());
    }
    settings.bias = 0.;
    settings.extent = 0.;
    assert!(settings.validate_shadow().is_err());
    settings.extent = 8.;
    settings.center[1] = f32::INFINITY;
    assert!(settings.validate_shadow().is_err());
}

/// Exercise disabled defaults, maximum stroke width, malformed color, thresholds and clip planes.
#[test]
fn outline_limits() {
    let mut view = OutlineView {
        settings: OutlineSettings::default(),
        clip: [0.1, 100.],
        perspective: true,
    };
    assert_eq!(view.settings.width, 0);
    view.settings.width = 4;
    view.validate_view().unwrap();
    for clip in [[0., 10.], [2., 1.], [1., 1.], [1., f32::INFINITY]] {
        assert!(OutlineView { clip, ..view }.validate_view().is_err());
    }
    for settings in [
        OutlineSettings {
            width: 5,
            ..view.settings
        },
        OutlineSettings {
            color: [f32::NAN; 3],
            ..view.settings
        },
        OutlineSettings {
            depth_threshold: 0.,
            ..view.settings
        },
        OutlineSettings {
            normal_cosine: 1.1,
            ..view.settings
        },
    ] {
        assert!(settings.validate_outline().is_err());
    }
}
