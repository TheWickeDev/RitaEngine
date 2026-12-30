//! 右手、Y 朝上、深度 0..1 的相機。由遊戲提供目標世界位置和弧度角，不保留 ECS 借用。

use bevy_math::{Mat4, Vec2, Vec3, Vec4, proj};
use bevy_transform::components::Transform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraRig {
    Orbit,
    TopDown,
    Side,
    FirstPerson,
    ThirdPerson,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Perspective,
    Orthographic,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub rig: CameraRig,
    pub projection: Projection,
    zoom: f32,
    clip: [f32; 2],
}

pub struct CameraView {
    pub view_projection: Mat4,
    /// 與齊次世界座標做內積，得到相機前方的線性距離。
    pub depth_plane: Vec4,
}

impl Camera {
    /// 為指定鏡位配置預設鏡頭，俯視及側視採正交，其餘採透視。
    pub fn new(rig: CameraRig) -> Self {
        Self {
            rig,
            projection: match rig {
                CameraRig::Side | CameraRig::TopDown => Projection::Orthographic,
                _ => Projection::Perspective,
            },
            zoom: 1.,
            clip: [0.1, 100.],
        }
    }

    /// 同時更新近遠裁切，拒絕不合法的區間並保留原設定。
    pub fn set_clip(&mut self, near: f32, far: f32) -> anyhow::Result<()> {
        anyhow::ensure!(
            near.is_finite() && far.is_finite() && near > 0. && far > near,
            "expected finite camera planes with 0 < near < far"
        );
        self.clip = [near, far];
        Ok(())
    }

    /// 讀取目前的近遠裁切距離。
    pub fn clip(&self) -> [f32; 2] {
        self.clip
    }

    /// 以倍率調整投影，限制在四分之一至四倍，忽略無效輸入。
    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0. {
            self.zoom = (self.zoom * factor).clamp(0.25, 4.);
        }
    }

    /// 讀取相對於初始取景的放大倍率。
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// 依目標與 yaw／pitch 求相機姿態，使用同一視圖產生兩種投影及線性深度平面。
    pub fn sample(&self, target: Vec3, angles: Vec2, aspect: f32) -> CameraView {
        let aspect = if aspect.is_finite() && aspect > 0. {
            aspect
        } else {
            1.
        };
        let (s, c) = angles.x.sin_cos();
        let (y, h) = angles.y.clamp(-1.55, 1.55).sin_cos();
        let back = Vec3::new(s * h, y, c * h);
        let (eye, forward, up, half_height, fov) = match self.rig {
            CameraRig::Orbit => {
                let offset = back * 11. + Vec3::Y * 0.3;
                (target + offset, -offset, Vec3::Y, 5., 50_f32)
            }
            CameraRig::TopDown => (target + Vec3::Y * 11.3, Vec3::NEG_Y, Vec3::NEG_Z, 4.25, 50.),
            CameraRig::Side => (target + Vec3::Z * 11., Vec3::NEG_Z, Vec3::Y, 2.7, 32.),
            CameraRig::FirstPerson => (target, -back, Vec3::Y, 1.8, 76.),
            CameraRig::ThirdPerson => (target + back * 4.5, -back, Vec3::Y, 2.6, 62.),
        };
        let view = Transform::from_translation(eye)
            .looking_to(forward, up)
            .to_matrix()
            .inverse();
        let [near, far] = self.clip;
        let projection = match self.projection {
            Projection::Orthographic => {
                let height = half_height / self.zoom;
                let width = height * aspect;
                proj::orthographic(-width, width, -height, height, near, far)
            }
            Projection::Perspective => {
                let radians = 2. * ((0.5 * fov.to_radians()).tan() / self.zoom).atan();
                proj::perspective(radians, aspect, near, far)
            }
        };
        CameraView {
            view_projection: projection * view,
            depth_plane: -view.row(2),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 以已知眼位驗證兩種投影的深度端點、線性距離、寬高比、倍率及錯誤保留。
    #[test]
    fn lens_preserves_depth_and_zoom() {
        let mut camera = Camera::new(CameraRig::FirstPerson);
        camera.set_clip(0.5, 20.).unwrap();
        for [near, far] in [
            [0., 1.],
            [2., 2.],
            [3., 2.],
            [0.1, f32::INFINITY],
            [f32::NAN, 1.],
        ] {
            assert!(camera.set_clip(near, far).is_err());
            assert_eq!(camera.clip(), [0.5, 20.]);
        }
        for projection in [Projection::Perspective, Projection::Orthographic] {
            camera.projection = projection;
            let view = camera.sample(Vec3::ZERO, Vec2::ZERO, 2.);
            for (distance, depth) in [(0.5, 0.), (20., 1.)] {
                let point = Vec3::NEG_Z * distance;
                assert!((view.view_projection.project_point3(point).z - depth).abs() < 1e-5);
                assert!((view.depth_plane.dot(point.extend(1.)) - distance).abs() < 1e-5);
            }
            let point = Vec3::new(1., 1., -4.);
            let before = view.view_projection.project_point3(point);
            assert!((before.x * 2. - before.y).abs() < 1e-5);
            camera.zoom_by(2.);
            let after = camera
                .sample(Vec3::ZERO, Vec2::ZERO, 2.)
                .view_projection
                .project_point3(point);
            assert!((after.x - before.x * 2.).abs() < 1e-5);
            camera.zoom_by(0.5);
        }
        camera.zoom_by(100.);
        assert_eq!(camera.zoom(), 4.);
        camera.zoom_by(0.001);
        camera.zoom_by(f32::NAN);
        assert_eq!(camera.zoom(), 0.25);
    }

    /// 環繞一圈應始終看向中心，跨越整圈後回到相同矩陣。
    #[test]
    fn orbit_completes_full_turn() {
        let camera = Camera::new(CameraRig::Orbit);
        let target = Vec3::new(-4., 2., 8.);
        let start = camera.sample(target, Vec2::new(0., 0.5), 1.);
        for step in 1..=360 {
            let angle = (step as f32).to_radians();
            let view = camera.sample(target, Vec2::new(angle, 0.5), 1.);
            let center = view.view_projection.project_point3(target);
            assert!(center.truncate().length() < 1e-5 && (0. ..1.).contains(&center.z));
            if step == 360 {
                assert!(
                    view.view_projection
                        .abs_diff_eq(start.view_projection, 1e-5)
                );
            }
        }
    }
}
