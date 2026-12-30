//! 以父節點的局部座標表示移動方向。只限制位移，不改變切換當下的座標。

use bevy_math::Vec3;

/// 由有效的法線及右方向建立正交單位基底。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovementPlane {
    right: Vec3,
    forward: Vec3,
}

impl MovementPlane {
    /// 將右方向投影到指定平面，拒絕零向量、非有限輸入及近乎平行的兩軸。
    pub fn new(normal: Vec3, right_hint: Vec3) -> anyhow::Result<Self> {
        let normal = normal
            .try_normalize()
            .ok_or_else(|| anyhow::anyhow!("invalid plane normal"))?;
        let hint = right_hint
            .try_normalize()
            .ok_or_else(|| anyhow::anyhow!("invalid right axis"))?;
        let forward = normal.cross(hint);
        anyhow::ensure!(forward.length_squared() > 1e-10, "parallel plane axes");
        let forward = forward.normalize();
        Ok(Self {
            right: forward.cross(normal),
            forward,
        })
    }
}

/// XZ 與自由模式接收水平朝向，XY 和指定平面有固定方向。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MovementConstraint {
    Free3D,
    #[default]
    XZ,
    XY,
    Plane(MovementPlane),
}

impl MovementConstraint {
    /// 將右、前、上輸入換成局部速度方向，先捨棄禁用軸再限制長度，保留類比小量。
    pub fn direction(self, axes: [f32; 3], yaw: f32) -> Vec3 {
        let [right, forward, rise] = axes;
        if !axes.iter().all(|axis| axis.is_finite()) || !yaw.is_finite() {
            return Vec3::ZERO;
        }
        let v = match self {
            Self::Free3D | Self::XZ => {
                let (s, c) = yaw.sin_cos();
                let y = if self == Self::Free3D { rise } else { 0. };
                Vec3::new(c * right - s * forward, y, -s * right - c * forward)
            }
            Self::XY => Vec3::new(right, forward, 0.),
            Self::Plane(plane) => plane.right * right + plane.forward * forward,
        };
        v.clamp_length_max(1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 驗證不同朝向下的鎖軸、斜向速度與不被垂直鍵稀釋的平面輸入。
    #[test]
    fn axes_and_speed_obey_constraint() {
        use MovementConstraint::*;
        let yaw = std::f32::consts::FRAC_PI_2;
        assert!(
            XZ.direction([0., 1., 1.], yaw)
                .abs_diff_eq(Vec3::NEG_X, 1e-6)
        );
        assert_eq!(XY.direction([0., 0.5, 1.], yaw), Vec3::Y * 0.5);
        assert_eq!(Free3D.direction([0., 0., -1.], yaw), Vec3::NEG_Y);
        for mode in [XZ, XY, Free3D] {
            let direction = mode.direction([1., 1., 1.], 0.);
            assert!((direction.length() - 1.).abs() < 1e-6);
            assert_eq!(mode.direction([0.; 3], yaw), Vec3::ZERO);
        }
    }

    /// 斜面基底需位於平面且正交，錯誤法線及退化方向必須拒絕。
    #[test]
    fn custom_plane_is_orthonormal() {
        let n = Vec3::new(2., 1., 3.);
        let plane = MovementConstraint::Plane(MovementPlane::new(n, Vec3::X).unwrap());
        let right = plane.direction([1., 0., 1.], 0.5);
        let front = plane.direction([0., 1., 1.], 0.);
        assert!(right.dot(front).abs() < 1e-6);
        for v in [right, front, plane.direction([1., 1., 1.], 1.)] {
            assert!(v.dot(n).abs() < 1e-6 && (v.length() - 1.).abs() < 1e-6);
        }
        for invalid in [Vec3::ZERO, Vec3::NAN, Vec3::INFINITY, n * 2.] {
            assert!(MovementPlane::new(invalid, n).is_err());
            assert!(MovementPlane::new(n, invalid).is_err());
        }
    }
}
