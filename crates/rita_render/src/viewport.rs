//! 以實體像素描述畫面，供原生 surface 和 CPU bridge 共用。
pub const MAX_SOURCE: (u32, u32) = (3840, 2160);

/// Physical content rectangle for the current surface orientation, excluding platform UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeArea {
    origin: (u32, u32),
    size: (u32, u32),
}

impl SafeArea {
    /// Convert left/top/right/bottom logical insets once, rounding each unsafe edge outwards.
    pub fn from_insets(physical: (u32, u32), scale: f64, logical: [f64; 4]) -> Option<Self> {
        if !scale.is_finite() || scale <= 0. || logical.iter().any(|v| !v.is_finite() || *v < 0.) {
            return None;
        }
        let [left, top, right, bottom] = logical.map(|v| (v * scale).ceil() as u32);
        let w = physical.0.checked_sub(left)?.checked_sub(right)?;
        let h = physical.1.checked_sub(top)?.checked_sub(bottom)?;
        (w > 0 && h > 0).then_some(Self {
            origin: (left, top),
            size: (w, h),
        })
    }

    /// Center the original preview inside the safe rectangle and return surface-global coordinates.
    pub fn plan(self, mode: PreviewMode, pixel: (u32, u32)) -> Option<ViewportPlan> {
        let mut plan = mode.plan(pixel, self.size)?;
        plan.origin.0 += self.origin.0;
        plan.origin.1 += self.origin.1;
        Some(plan)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewMode {
    Pixel,
    Scene,
}

/// 來源與顯示尺寸分離。僅 plan 建立，避免把空矩形送入 GPU。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportPlan {
    pub source: (u32, u32),
    pub origin: (u32, u32),
    pub display: (u32, u32),
    pub mode: PreviewMode,
}

// One texel for the fractional crop plus four for the widest outline.
const BORDER: u32 = 5;
const UNIT: i64 = 65536;

/// Per-submission displacement of the continuous image from its snapped raster (Q16 pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelGrid {
    source: (u32, u32),
    shift: [i32; 2],
}

impl PixelGrid {
    /// Return the visible dimensions before adding the guard band.
    pub fn visible_size(self) -> (u32, u32) {
        self.source
    }

    /// Allocate both margins without changing the display rectangle.
    pub fn raster_size(self) -> (u32, u32) {
        (self.source.0 + 2 * BORDER, self.source.1 + 2 * BORDER)
    }
}

impl ViewportPlan {
    /// Snap only an orthographic Pixel matrix copy. Rows X/Y already encode camera right/up.
    pub fn stabilize(self, matrix: &mut [f32; 16], orthographic: bool) -> Option<PixelGrid> {
        let (w, h) = self.source;
        if !orthographic
            || self.mode != PreviewMode::Pixel
            || w == 0
            || h == 0
            || w > MAX_SOURCE.0 - 2 * BORDER
            || h > MAX_SOURCE.1 - 2 * BORDER
        {
            return None;
        }
        let mut shift = [0; 2];
        for (axis, size) in [w, h].into_iter().enumerate() {
            let sign = if axis == 0 { 1. } else { -1. };
            let t = sign * f64::from(matrix[12 + axis]) * f64::from(size) * 0.5;
            let snapped = (t + 0.5).floor();
            shift[axis] = ((t - snapped) * UNIT as f64).round() as i32;
            let full = f64::from(size + 2 * BORDER);
            for column in 0..3 {
                let value = &mut matrix[column * 4 + axis];
                *value = (f64::from(*value) * f64::from(size) / full) as f32;
            }
            matrix[12 + axis] = (sign * 2. * snapped / full) as f32;
        }
        Some(PixelGrid {
            source: self.source,
            shift,
        })
    }
}

/// Integer sampling parameters shared by CPU readback and the surface shader.
#[derive(Clone, Copy, Debug)]
pub struct SampleAxis {
    pub source: u32,
    pub display: u32,
    pub bias: u64,
}

impl SampleAxis {
    /// Map one display-local coordinate to a padded texel, including the center convention.
    pub fn texel(self, position: u32) -> u32 {
        ((u64::from(position) * u64::from(self.source) + self.bias) / u64::from(self.display))
            as u32
    }
}

/// Derive the inverse crop once per output size, including resizes of a pending CPU frame.
pub fn sample_axes(
    raster: (u32, u32),
    display: (u32, u32),
    grid: Option<PixelGrid>,
) -> [SampleAxis; 2] {
    let (source, border, shift) = grid.map_or((raster, 0, [0; 2]), |g| (g.source, BORDER, g.shift));
    [0, 1].map(|i| {
        let source = [source.0, source.1][i];
        let display = [display.0, display.1][i];
        let crop = i64::from(border) * UNIT - i64::from(shift[i]);
        let bias = (i64::from(source) * UNIT / 2 + crop * i64::from(display)) / UNIT;
        SampleAxis {
            source,
            display,
            bias: bias as u64,
        }
    })
}

impl PreviewMode {
    /// 只切換呈現方式，保留呼叫者的 Pixel 尺寸與遊戲資料。
    pub fn toggle(self) -> Self {
        match self {
            Self::Pixel => Self::Scene,
            Self::Scene => Self::Pixel,
        }
    }

    /// 提供兩個 host 共用的顯示標籤。
    pub fn label(self) -> &'static str {
        match self {
            Self::Pixel => "Pixel render",
            Self::Scene => "3D preview",
        }
    }

    /// 先固定兩種模式共用的可見區，再為 Scene 選擇實體解析度。
    pub fn plan(self, pixel: (u32, u32), area: (u32, u32)) -> Option<ViewportPlan> {
        let (pw, ph) = pixel;
        let (w, h) = area;
        if w == 0 || h == 0 || pw == 0 || ph == 0 {
            return None;
        }
        let factor = (w / pw).min(h / ph);
        let display = if factor == 0 {
            shrink(pixel, area)
        } else {
            (pw * factor, ph * factor)
        };
        Some(ViewportPlan {
            source: match self {
                Self::Pixel => pixel,
                Self::Scene => shrink(display, MAX_SOURCE),
            },
            display,
            origin: ((w - display.0) / 2, (h - display.1) / 2),
            mode: self,
        })
    }
}

/// 僅縮小且不裁切。交叉乘法用 u64，極窄區域至少保留一列與一行。
fn shrink((w, h): (u32, u32), (mw, mh): (u32, u32)) -> (u32, u32) {
    let x = u64::from(mw.min(w)) * u64::from(h);
    let y = u64::from(mh.min(h)) * u64::from(w);
    (
        ((x.min(y) / u64::from(h)) as u32).max(1),
        ((x.min(y) / u64::from(w)) as u32).max(1),
    )
}

/// 取目的像素中心對應的來源像素，剛好跨界時選右／下，與 upscale.wgsl 一致。
pub fn nearest_index(position: u32, source: u32, display: u32) -> u32 {
    ((u64::from(position) * u64::from(source) + u64::from(source / 2)) / u64::from(display)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verify outward rounding, DPI changes, asymmetric rotation, tiny areas and invalid metrics.
    #[test]
    fn safe_area_is_physical() {
        for scale in [1., 1.5, 2., 3.] {
            let full = SafeArea::from_insets((1280, 720), scale, [0.; 4]).unwrap();
            assert_eq!(
                full.plan(PreviewMode::Pixel, (320, 180)),
                PreviewMode::Pixel.plan((320, 180), (1280, 720))
            );
        }
        let area = SafeArea::from_insets((1001, 601), 1.5, [10.5, 5., 2., 0.]).unwrap();
        assert_eq!((area.origin, area.size), ((16, 8), (982, 593)));
        for mode in [PreviewMode::Pixel, PreviewMode::Scene] {
            let view = area.plan(mode, (320, 180)).unwrap();
            assert_eq!((view.origin, view.display), ((27, 34), (960, 540)));
        }
        let tiny = SafeArea::from_insets((3, 3), 2., [0.5; 4]).unwrap();
        assert_eq!(
            tiny.plan(PreviewMode::Pixel, (640, 360)).unwrap().display,
            (1, 1)
        );
        for bad in [-1., f64::INFINITY, f64::NAN, f64::MAX] {
            assert!(SafeArea::from_insets((10, 10), 1., [bad, 0., 0., 0.]).is_none());
            assert!(SafeArea::from_insets((10, 10), bad, [1.; 4]).is_none());
        }
        assert!(SafeArea::from_insets((10, 10), 0., [0.; 4]).is_none());
        assert!(SafeArea::from_insets((10, 10), 2., [3., 0., 2., 0.]).is_none());
        assert!(SafeArea::from_insets((0, 10), 1., [0.; 4]).is_none());
    }

    /// 奇數餘量放右／下，縮小、空表面及 4K 以上都不產生越界矩形。
    #[test]
    fn physical_rectangles_and_modes() {
        for pixel in [(320, 180), (640, 360)] {
            for area in [
                (1, 1),
                (159, 89),
                (319, 179),
                (640, 360),
                (1001, 601),
                (1920, 1080),
                (5120, 2880),
                (u32::MAX, 1),
            ] {
                let plan = PreviewMode::Pixel.plan(pixel, area).unwrap();
                let scene = plan.mode.toggle().plan(pixel, area).unwrap();
                assert_eq!(scene.display, plan.display);
                assert_eq!(scene.origin, plan.origin);
                assert_eq!(plan.source, pixel);
                assert_eq!(
                    scene.source,
                    (plan.display.0.min(3840), plan.display.1.min(2160))
                );
                assert_eq!(scene.mode.toggle().plan(pixel, area), Some(plan));
                assert!(plan.display.0 > 0 && plan.display.1 > 0);
                assert!(
                    plan.origin.0 + plan.display.0 <= area.0
                        && plan.origin.1 + plan.display.1 <= area.1
                );
            }
            assert!(PreviewMode::Pixel.plan(pixel, (0, 1)).is_none());
            assert!(PreviewMode::Scene.plan(pixel, (1, 0)).is_none());
        }
        let fit = PreviewMode::Pixel.plan((320, 180), (1001, 601)).unwrap();
        assert_eq!((fit.origin, fit.display), ((20, 30), (960, 540)));
        let small = PreviewMode::Pixel.plan((640, 360), (319, 179)).unwrap();
        assert_eq!((small.origin, small.display), ((0, 0), (318, 179)));
    }

    /// 放大時每個來源像素恰好重複 N 次；縮小使用中心取樣。
    #[test]
    fn nearest_blocks_and_shrink() {
        for n in 1..=8 {
            for i in 0..640 * n {
                assert_eq!(nearest_index(i, 640, 640 * n), i / n);
            }
        }
        assert_eq!(nearest_index(0, 320, 160), 1);
        assert_eq!(nearest_index(159, 320, 160), 319);
        assert_eq!(nearest_index(0, 319, 1), 159);
    }
}

#[cfg(test)]
mod stability_tests {
    use super::*;

    /// Sweep both profiles across grid boundaries, tiny windows and integer magnifications.
    #[test]
    fn diagonal_crop_and_bounds() {
        for source in [(320, 180), (640, 360)] {
            for area in [(1, 1), (319, 179), source, (1001, 601), (2560, 1440)] {
                let plan = PreviewMode::Pixel.plan(source, area).unwrap();
                for tick in -32..=32 {
                    let t = tick as f32 / 16.;
                    let mut m = [0.; 16];
                    m[0] = 0.6;
                    m[4] = 0.8;
                    m[1] = -0.8;
                    m[5] = 0.6;
                    m[10] = 0.25;
                    m[14] = 0.7;
                    m[15] = 1.;
                    m[12] = 2. * t / source.0 as f32;
                    m[13] = 2. * t / source.1 as f32;
                    let grid = plan.stabilize(&mut m, true).unwrap();
                    let size = grid.raster_size();
                    assert_eq!((m[10], m[14], m[15]), (0.25, 0.7, 1.));
                    assert!((m[4] * size.0 as f32 - 0.8 * source.0 as f32).abs() < 0.001);
                    for (i, axis) in sample_axes(size, plan.display, Some(grid))
                        .into_iter()
                        .enumerate()
                    {
                        let snapped = m[12 + i]
                            * [size.0, size.1][i] as f32
                            * 0.5
                            * if i == 0 { 1. } else { -1. };
                        let delta = if i == 0 { t } else { -t };
                        assert!((snapped - snapped.round()).abs() < 0.0001);
                        assert!((snapped + grid.shift[i] as f32 / 65536. - delta).abs() < 0.0001);
                        assert!(axis.texel(0) >= 4);
                        assert!(axis.texel(axis.display - 1) < axis.source + 6);
                    }
                }
            }
        }
    }

    /// Bypass other projections, native preview and sizes without room for overscan.
    #[test]
    fn bypass_and_center_sampling() {
        for (mode, ortho, source) in [
            (PreviewMode::Scene, true, (320, 180)),
            (PreviewMode::Pixel, false, (320, 180)),
            (PreviewMode::Pixel, true, MAX_SOURCE),
        ] {
            let plan = mode.plan(source, (1001, 601)).unwrap();
            let mut m = [0.123; 16];
            assert_eq!(plan.stabilize(&mut m, ortho), None);
            assert_eq!(m, [0.123; 16]);
            for axis in sample_axes(plan.source, plan.display, None) {
                for p in 0..axis.display {
                    assert_eq!(axis.texel(p), nearest_index(p, axis.source, axis.display));
                }
            }
        }
    }
}
