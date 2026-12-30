//! 使用相同的邏輯像素線段作為把手外觀和點擊區。
use super::*;
use bevy_math::Mat2;

const COLORS: [[u8; 3]; 3] = [[255, 97, 106], [104, 231, 144], [95, 164, 255]];
const RADIUS: f32 = 65.;

pub(super) struct Handles {
    pub center: Vec2,
    pixels: [Vec2; 3],
    depth: [f32; 3],
    ring: [Vec2; 3],
}

/// 以邏輯像素的線段距離計算游標命中或畫面覆蓋率。
fn distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let v = b - a;
    p.distance(a + v * ((p - a).dot(v) / v.length_squared().max(1e-8)).clamp(0., 1.))
}

/// 在最終 BGRA 以一個實體像素的過渡帶畫圓端線段，剪裁到影像內。
fn stroke(data: &mut [u8], size: (u32, u32), a: Vec2, b: Vec2, r: f32, color: [u8; 3]) {
    let lo = (a.min(b) - Vec2::splat(r + 1.))
        .floor()
        .max(Vec2::ZERO)
        .as_uvec2();
    let hi = (a.max(b) + Vec2::splat(r + 1.)).ceil().as_uvec2();
    for y in lo.y..hi.y.min(size.1) {
        for x in lo.x..hi.x.min(size.0) {
            let at = ((y * size.0 + x) * 4) as usize;
            let weight =
                (r + 0.5 - distance(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), a, b)).clamp(0., 1.);
            for i in 0..3 {
                let old = data[at + i] as f32;
                data[at + i] = (old + (color[2 - i] as f32 - old) * weight).round() as u8;
            }
        }
    }
}

impl Handles {
    /// 使用顯示幀的工作相機。Pixel 的 snap 已由放大裁切抵消，計算未量化的投影和局部導數。
    pub fn new(p: &Project, image: ImageFrame, o: Overlay) -> Option<Self> {
        let (n, parent) = target(p, o.id).ok()?;
        let world = o.preview.map_or_else(
            || Mat4::from_cols_array(&n.object.model),
            |pose| parent * pose.matrix(),
        );
        let vp = image.camera.sample().1.view_projection;
        let clip = vp * world.w_axis;
        if !clip.is_finite() || clip.w <= 0. || clip.z < 0. || clip.z > clip.w {
            return None;
        }
        let ndc = clip.truncate().truncate() / clip.w;
        if ndc.abs().max_element() > 1. {
            return None;
        }
        let (w, h) = image.plan.display;
        let half = Vec2::new(w as f32, h as f32) / (2. * o.dpi);
        let screen = half * Vec2::new(1., -1.);
        let center = half + screen * ndc;
        let units = Vec3::AXES.map(|axis| {
            if o.local {
                let rot = o.preview.map_or(n.local.rotation, |pose| pose.rot);
                parent.transform_vector3(rot * axis)
            } else {
                axis
            }
        });
        let tangent = units.map(|unit| vp * unit.extend(0.) / clip.w);
        let pixels = tangent.map(|d| (d.truncate().truncate() - ndc * d.w) * screen);
        let depth = tangent.map(|d| d.w);
        let span = vp.row(1).truncate().length() * half.y / clip.w;
        let ring = [0, 1, 2].map(|i| pixels[i] * RADIUS / (span * units[i].length()));
        if !pixels.iter().chain(&ring).all(|p| p.is_finite()) {
            return None;
        }
        Some(Self {
            center,
            pixels,
            depth,
            ring,
        })
    }

    /// 軸向把手固定長度，只沿可見方向拖動。
    pub fn direction(&self, i: usize) -> Vec2 {
        self.pixels[i].normalize_or_zero()
    }

    /// 反解沿指定軸的透視位移，拒絕越過投影消失點。
    pub fn translation(&self, i: usize, diff: Vec2) -> Result<f32> {
        let axis = self.pixels[i];
        let t = diff.dot(axis) / axis.length_squared();
        let divisor = 1. - t * self.depth[i];
        ensure!(
            divisor > 1e-4 && divisor.is_finite(),
            "Move exceeds projected axis"
        );
        Ok(t / divisor)
    }

    /// 按右手規則選兩條互相垂直的環面基軸，投影後可能接近一條線。
    pub(super) fn plane(&self, i: usize) -> Mat2 {
        Mat2::from_cols(self.ring[(i + 1) % 3], self.ring[(i + 2) % 3])
    }

    /// 在投影橢圓的參數空間取有號角，側對鏡頭時改沿長軸拖動。
    pub fn angle(&self, i: usize, start: Vec2, end: Vec2) -> f32 {
        let plane = self.plane(i);
        if plane.determinant().abs() < 0.08 * RADIUS * RADIUS {
            let long = if plane.x_axis.length_squared() > plane.y_axis.length_squared() {
                plane.x_axis
            } else {
                plane.y_axis
            };
            return (end - start).dot(long.normalize_or_zero()) / RADIUS;
        }
        let inv = plane.inverse();
        let a = inv * (start - self.center);
        let b = inv * (end - self.center);
        a.perp_dot(b).atan2(a.dot(b))
    }

    /// 列舉旋轉環、移動箭頭或縮放端點的線段和半徑。端視退化的移動軸不顯示。
    fn segments(&self, tool: Tool, i: usize, mut visit: impl FnMut(Vec2, Vec2, f32)) {
        let c = self.center;
        if tool == Tool::Rotate {
            let plane = self.plane(i);
            let mut prev = c + plane.x_axis;
            for k in 1..=80 {
                let next = c + plane * Vec2::from_angle(k as f32 * std::f32::consts::TAU / 80.);
                visit(prev, next, 1.35);
                prev = next;
            }
            return;
        }
        if self.ring[i].length() < 3. {
            return;
        }
        let dir = self.direction(i);
        let tip = c + dir * RADIUS;
        visit(c + dir * 8., tip, 1.6);
        if tool == Tool::Move {
            for side in [-1., 1.] {
                visit(tip, tip - dir * 10. + dir.perp() * side * 5., 1.9);
            }
        } else {
            for row in -2..=2 {
                let mid = tip + Vec2::Y * (row as f32 * 1.8);
                visit(mid - Vec2::X * 3.6, mid + Vec2::X * 3.6, 1.7);
            }
        }
    }

    /// 選擇最近線段的軸，保留約五個邏輯像素的點擊容差。
    pub fn hit(&self, tool: Tool, pos: Vec2) -> Option<usize> {
        let mut best = None;
        let mut nearest = 5.;
        for i in 0..3 {
            self.segments(tool, i, |a, b, r| {
                let d = distance(pos, a, b) - r;
                if d < nearest {
                    nearest = d;
                    best = Some(i);
                }
            });
        }
        best
    }

    /// 繪製深色外框、紅綠藍三軸、白色樞紐與金色活動軸。
    pub fn paint(&self, o: Overlay, size: (u32, u32), data: &mut [u8]) {
        let dark = [21, 24, 33];
        for outline in [true, false] {
            for (i, color) in COLORS.into_iter().enumerate() {
                let active = o.axis == Some(i);
                let color = if outline {
                    dark
                } else if active {
                    [255, 218, 97]
                } else {
                    color
                };
                self.segments(o.tool, i, |a, b, r| {
                    let radius = r + if outline { 1.4 } else { 0. } + if active { 0.6 } else { 0. };
                    stroke(data, size, a * o.dpi, b * o.dpi, radius * o.dpi, color);
                });
            }
        }
        let c = self.center * o.dpi;
        for (r, color) in [(5., dark), (3., [246, 248, 253])] {
            stroke(data, size, c, c, r * o.dpi, color);
        }
    }
}
