//! Editor 的暫時視角和實體像素映射。沒有視窗或 renderer 依賴。
use bevy_math::{Vec2, Vec3};
use rita_core::{
    camera::{Camera, CameraRig, CameraView, Projection},
    scene_asset::document::inspector::{CameraSettings, Lens},
};
use rita_render::viewport::ViewportPlan;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stage {
    pub origin: Vec2,
    pub scale: f32,
    pub area: (u32, u32),
    pub window: Vec2,
}

impl Stage {
    /// 在同一輪 layout 記下邏輯原點、DPI、可用實體範圍和視窗大小。
    pub fn measure(origin: Vec2, size: Vec2, scale: f32, window: Vec2) -> Self {
        if !scale.is_finite() || scale <= 0. || !origin.is_finite() || !size.is_finite() {
            return Self::default();
        }
        let size = (size * scale).floor();
        Self {
            origin,
            scale,
            area: (size.x as u32, size.y as u32),
            window,
        }
    }

    /// 把影像邊界對齊整數實體像素，避免分數 DPI 造成一像素誤差。
    pub fn offset(self, plan: ViewportPlan) -> Vec2 {
        let start = (self.origin * self.scale).round()
            + Vec2::new(plan.origin.0 as f32, plan.origin.1 as f32);
        start / self.scale - self.origin
    }

    /// 將視窗邏輯點轉成含留邊的 stage 像素，在轉無號之前排除負值和右下界。
    pub fn point(self, pos: Vec2) -> Option<(u32, u32)> {
        // 整數實體座標經 GPUI 除以 DPI 再乘回時可能少一個浮點間距。
        let physical = (pos * self.scale).map(|v| {
            let nearest = v.round();
            if (v - nearest).abs() <= v.abs() * f32::EPSILON {
                nearest
            } else {
                v.floor()
            }
        });
        let p = physical - (self.origin * self.scale).round();
        (p.is_finite()
            && p.x >= 0.
            && p.y >= 0.
            && p.x < self.area.0 as f32
            && p.y < self.area.1 as f32)
            .then_some((p.x as u32, p.y as u32))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Pan,
    Orbit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub target: Vec3,
    pub angles: Vec2,
    pub zoom: f32,
    pub projection: Projection,
}

impl From<&CameraSettings> for Orbit {
    /// 每次載入或修改作者鏡頭時取一份獨立設定。
    fn from(c: &CameraSettings) -> Self {
        Self {
            target: c.target.into(),
            angles: Vec2::new(c.yaw, c.pitch),
            zoom: c.zoom,
            projection: match c.projection {
                Lens::Perspective => Projection::Perspective,
                Lens::Orthographic => Projection::Orthographic,
            },
        }
    }
}

impl Orbit {
    /// 平移計算與實際畫面共用核心取景和裁切參數。
    pub fn sample(self) -> (Camera, CameraView) {
        let mut lens = Camera::new(CameraRig::Orbit);
        lens.projection = self.projection;
        lens.zoom_by(self.zoom);
        (lens, lens.sample(self.target, self.angles, 16. / 9.))
    }

    /// 拖曳以畫面比例輸入。依目標深度的投影基向量反推世界位移，使畫面跟隨游標。
    pub fn drag(&mut self, gesture: Gesture, delta: Vec2) {
        if !delta.is_finite() || delta == Vec2::ZERO {
            return;
        }
        match gesture {
            Gesture::Pan => {
                let m = self.sample().1.view_projection;
                let w = (m * self.target.extend(1.)).w;
                let axis = |i| {
                    let v = m.row(i).truncate();
                    v * (2. * w / v.length_squared())
                };
                let target = self.target - axis(0) * delta.x + axis(1) * delta.y;
                if target.is_finite() {
                    self.target = target.clamp(Vec3::splat(-100000.), Vec3::splat(100000.));
                }
            }
            Gesture::Orbit => {
                let a =
                    self.angles - delta * Vec2::new(std::f32::consts::TAU, std::f32::consts::PI);
                if a.is_finite() {
                    self.angles = Vec2::new(a.x % std::f32::consts::TAU, a.y.clamp(-1.55, 1.55));
                }
            }
        }
    }

    /// 滾輪或觸控板以連續倍率縮放，沿用作者鏡頭的上下限。
    pub fn wheel(&mut self, lines: f32) {
        if lines.is_finite() {
            self.zoom = (self.zoom * 1.125_f32.powf(lines)).clamp(0.25, 4.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rita_render::viewport::PreviewMode;

    /// 非整數邏輯原點、不同 DPI 的首末像素與留邊必須對齊影像。
    #[test]
    fn dpi_edges() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let stage = Stage::measure(
                Vec2::new(113.33, 83.5),
                Vec2::new(733., 457.),
                scale,
                Vec2::splat(1024.),
            );
            let plan = PreviewMode::Pixel.plan((320, 180), stage.area).unwrap();
            let start = stage.origin + stage.offset(plan);
            assert_eq!(
                stage.point(start + Vec2::splat(0.5 / scale)),
                Some(plan.origin)
            );
            let end =
                start + Vec2::new(plan.display.0 as f32 - 0.5, plan.display.1 as f32 - 0.5) / scale;
            assert_eq!(
                stage.point(end),
                Some((
                    plan.origin.0 + plan.display.0 - 1,
                    plan.origin.1 + plan.display.1 - 1
                ))
            );
            assert!(stage.point(stage.origin - Vec2::ONE).is_none());
            assert!(stage.point(Vec2::NAN).is_none());
            let origin = (stage.origin * scale).round();
            for x in 0..stage.area.0 {
                let input = (origin + Vec2::new(x as f32, 0.)) / scale;
                assert_eq!(stage.point(input), Some((x, 0)));
            }
            assert_eq!(
                stage.point((origin + Vec2::new(stage.area.0 as f32, 0.)) / scale),
                None
            );
        }
        assert!(Stage::default().point(Vec2::ZERO).is_none());
    }

    /// 用原目標的 NDC 位移驗證兩種投影下的平移方向和倍率，並驗證旋轉與縮放界線。
    #[test]
    fn orbit_controls() {
        for projection in [Projection::Orthographic, Projection::Perspective] {
            let mut c = Orbit {
                target: Vec3::Y,
                angles: Vec2::new(0.5, 0.25),
                zoom: 1.5,
                projection,
            };
            let old = c.target;
            c.drag(Gesture::Pan, Vec2::new(0.125, -0.2));
            let ndc = c.sample().1.view_projection.project_point3(old);
            assert!(ndc.truncate().abs_diff_eq(Vec2::new(0.25, 0.4), 0.0001));
            c.drag(Gesture::Orbit, Vec2::new(0.25, 1.));
            assert!(c.angles.x < 0. && c.angles.y == -1.55);
            c.wheel(100.);
            assert_eq!(c.zoom, 4.);
            c.wheel(-100.);
            assert_eq!(c.zoom, 0.25);
            let last = c;
            c.drag(Gesture::Pan, Vec2::NAN);
            c.wheel(f32::NAN);
            assert_eq!(last, c);
        }
    }
}
