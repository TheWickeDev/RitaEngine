//! Editor 專用操控器。左鍵起點固定視角、父矩陣與原稿版本，放開才產生交易。
mod handles;
#[cfg(test)]
mod tests;
use super::{ImageFrame, Stage, Viewport};
use crate::project::{
    Project,
    commands::{EditorCommand, Transaction},
};
use anyhow::{Context, Result, ensure};
use bevy_math::{EulerRot, Mat4, Quat, Vec2, Vec3};
use handles::Handles;
use rita_core::scene_asset::ScenePreviewNode;
use serde_json::json;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Options {
    pub tool: Tool,
    pub local: bool,
    pub snap: bool,
}

#[derive(Default)]
pub struct Tools {
    pub options: Options,
    binding: Option<(u128, Stage)>,
    drag: Option<Drag>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pose {
    pos: Vec3,
    rot: Quat,
    scale: Vec3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Overlay {
    id: u128,
    dpi: f32,
    tool: Tool,
    local: bool,
    axis: Option<usize>,
    preview: Option<Pose>,
}

struct Drag {
    id: u128,
    source: String,
    revision: u64,
    stage: Stage,
    options: Options,
    parent: Mat4,
    initial: Pose,
    handles: Handles,
    axis: usize,
    start: Vec2,
    image_origin: Vec2,
    preview: Option<Pose>,
    status: String,
}

impl Pose {
    /// 以原稿相同的 S、R、T 順序組出正縮放局部矩陣。
    fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rot, self.pos)
    }

    /// 只接受正行列式、可用 TRS 重組的世界編輯，保留沒有變動的欄位。
    fn world_delta(self, parent: Mat4, change: Mat4) -> Result<Self> {
        let mut m = parent.inverse() * change * parent * self.matrix();
        m.w_axis = self.pos.extend(1.);
        ensure!(
            m.is_finite() && m.determinant().is_finite() && m.determinant() > 0.,
            "Invalid parent transform"
        );
        let axes = [
            m.x_axis.truncate(),
            m.y_axis.truncate(),
            m.z_axis.truncate(),
        ];
        let [x, y, z] = axes.map(|a| a.normalize());
        ensure!(
            [x.dot(y), y.dot(z), z.dot(x)]
                .iter()
                .all(|v| v.abs() <= 1e-5),
            "World edit requires shear · try Local"
        );
        let (scale, rot, _) = m.to_scale_rotation_translation();
        let rot = rot.normalize();
        let result = Self {
            pos: self.pos,
            scale: if ((scale - self.scale) / self.scale).abs().max_element() < 1e-6 {
                self.scale
            } else {
                scale
            },
            rot: if (rot * self.rot.inverse()).xyz().length() < 1e-6 {
                self.rot
            } else {
                rot
            },
        };
        ensure!(
            result
                .matrix()
                .to_cols_array()
                .into_iter()
                .zip(m.to_cols_array())
                .all(|(a, b)| (a - b).abs() <= 1e-4 * b.abs().max(1.)),
            "World transform lost precision"
        );
        Ok(result)
    }
}

/// 借用選取物件及父世界矩陣，拒絕已消失或不可見的目標。
fn target(project: &Project, id: u128) -> Result<(&ScenePreviewNode, Mat4)> {
    let nodes = project.snapshot().nodes;
    let n = nodes
        .iter()
        .find(|n| n.object.id == id && n.layers & project.settings.layers != 0)
        .context("Missing gizmo target")?;
    let parent = if let Some(p) = n.parent {
        let node = nodes
            .iter()
            .find(|a| a.object.id == u128::from_be_bytes(p.0))
            .context("Missing parent")?;
        Mat4::from_cols_array(&node.object.model)
    } else {
        Mat4::IDENTITY
    };
    Ok((n, parent))
}

impl Overlay {
    /// 只允許同一次操作相同軸的中間幀暫時顯示，取消後的預覽不再發布。
    pub(super) fn continuous(self, next: Self) -> bool {
        self.axis.is_some()
            && self.preview.is_some()
            && next.preview.is_some()
            && Self {
                preview: None,
                ..self
            } == Self {
                preview: None,
                ..next
            }
    }

    /// 依父先子後順序重算暫時的 RenderFrame 子樹矩陣，原稿與 Edit World 保持不變。
    pub(super) fn preview(
        self,
        project: &Project,
        frame: &mut rita_render::RenderFrame,
    ) -> Result<()> {
        let Some(pose) = self.preview else {
            return Ok(());
        };
        let (_, parent) = target(project, self.id)?;
        let mut models = std::collections::HashMap::new();
        models.insert(self.id, parent * pose.matrix());
        for n in project.snapshot().nodes {
            if let Some(id) = n.parent
                && let Some(&world) = models.get(&u128::from_be_bytes(id.0))
            {
                models.insert(n.object.id, world * n.local.to_matrix());
            }
        }
        if models.values().all(|m| m.is_finite()) {
            for object in &mut frame.objects {
                if let Some(model) = models.get(&object.id) {
                    object.model = model.to_cols_array();
                }
            }
        }
        Ok(())
    }

    /// 在已放大的 BGRA 畫面畫控制器，保留 GPU ObjectId 原值。
    pub(super) fn paint(self, project: &Project, image: ImageFrame, bytes: &mut [u8]) {
        if let Some(handles) = Handles::new(project, image, self) {
            handles.paint(self, image.plan.display, bytes);
        }
    }
}

impl Drag {
    /// 從起點重新計算總量，避免逐事件吸附造成累積誤差。
    fn sample(&self, pos: Vec2) -> Result<(Option<Pose>, String)> {
        let diff = pos - self.start;
        ensure!(diff.is_finite(), "Invalid pointer");
        if diff.length() < 2. {
            return Ok((None, String::new()));
        }
        let i = self.axis;
        let unit = Vec3::AXES[i];
        let start = self.initial;
        let mut pose = start;
        let snap = |v: f32, step: f32| {
            if self.options.snap {
                (v / step).round() * step
            } else {
                v
            }
        };
        let status = match self.options.tool {
            Tool::Move => {
                let mut amount = self.handles.translation(i, diff)?;
                let local_axis = if self.options.local {
                    amount = snap(amount, 0.25);
                    start.rot * unit
                } else {
                    let origin = self.parent.transform_point3(start.pos)[i];
                    amount = snap(origin + amount, 0.25) - origin;
                    self.parent.inverse().transform_vector3(unit)
                };
                pose.pos += local_axis * amount;
                format!("Δ {amount:+.3}")
            }
            Tool::Rotate => {
                let degrees = snap(
                    self.handles
                        .angle(i, self.start - self.image_origin, pos - self.image_origin)
                        .to_degrees(),
                    15.,
                );
                if degrees != 0. {
                    let turn = Quat::from_axis_angle(unit, degrees.to_radians());
                    if self.options.local {
                        pose.rot = (start.rot * turn).normalize();
                    } else {
                        pose = start.world_delta(self.parent, Mat4::from_quat(turn))?;
                    }
                }
                format!("{degrees:+.1}°")
            }
            Tool::Scale => {
                let ratio = snap(1. + diff.dot(self.handles.direction(i)) / 80., 0.1);
                ensure!(ratio > 0., "Scale must stay positive");
                if ratio != 1. {
                    if self.options.local {
                        pose.scale[i] *= ratio;
                    } else {
                        pose = start.world_delta(
                            self.parent,
                            Mat4::from_scale(Vec3::ONE + unit * (ratio - 1.)),
                        )?;
                    }
                }
                format!("× {ratio:.3}")
            }
            Tool::Select => anyhow::bail!("No transform tool"),
        };
        ensure!(
            pose.matrix().is_finite() && pose.scale.min_element() > 0.,
            "Invalid transform"
        );
        Ok((
            (pose != start).then_some(pose),
            format!("{}  {status}", ["X", "Y", "Z"][i]),
        ))
    }

    /// 只打包實際變動欄位，沿用拖曳開始時的來源和 revision。
    fn transaction(&self, pose: Pose) -> Transaction {
        let mut commands = Vec::new();
        let mut push = |field: &str, value: Vec3| {
            commands.push(EditorCommand {
                target: format!("{:032x}", self.id),
                component: "rita.transform".into(),
                field: field.into(),
                value: json!(value.to_array()),
            })
        };
        if pose.pos != self.initial.pos {
            push("translation", pose.pos);
        }
        if pose.rot != self.initial.rot {
            let (x, y, z) = pose.rot.to_euler(EulerRot::XYZ);
            push("rotation_degrees", Vec3::new(x, y, z).map(f32::to_degrees));
        }
        if pose.scale != self.initial.scale {
            push("scale", pose.scale);
        }
        Transaction {
            transaction_id: format!("gizmo-{}-{:032x}", self.revision, self.id),
            source: self.source.clone(),
            expected_revision: self.revision,
            commands,
        }
    }
}

impl Tools {
    /// 由目標、工具和目前有效草稿產生與讀回同壽命的小型顯示資料。
    pub(super) fn overlay(&self) -> Option<Overlay> {
        let (id, stage) = self.binding?;
        if self.options.tool == Tool::Select {
            return None;
        }
        Some(Overlay {
            id,
            dpi: stage.scale,
            tool: self.options.tool,
            local: self.options.local,
            axis: self.drag.as_ref().map(|d| d.axis),
            preview: self.drag.as_ref().and_then(|d| d.preview),
        })
    }

    /// 中止未提交輸入，下一幀回到原稿投影。
    pub(super) fn cancel(&mut self) {
        self.drag = None;
    }

    /// 底欄顯示目前軸、總量或不可表示的變換原因。
    pub fn status(&self) -> Option<&str> {
        self.drag.as_ref().map(|d| d.status.as_str())
    }

    /// 將每一輪 UI 量測和選取同步給工具，換版、改尺寸或切工具會丟棄草稿。
    pub fn bind(&mut self, project: &Project, stage: Stage, id: Option<u128>) {
        self.binding = id
            .filter(|id| stage.area.0 > 0 && stage.area.1 > 0 && target(project, *id).is_ok())
            .map(|id| (id, stage));
        if self.drag.as_ref().is_some_and(|d| {
            self.binding != Some((d.id, d.stage))
                || d.options != self.options
                || project.snapshot().revision != d.revision
                || project.snapshot().source != d.source
        }) {
            self.cancel();
        }
    }

    /// 只更新記憶體預覽。無效候選清除舊值，允許滑回合法區間。
    pub fn motion(&mut self, stage: Stage, pos: Vec2) -> bool {
        let Some(d) = self.drag.as_mut() else {
            return false;
        };
        if stage != d.stage {
            self.cancel();
            return true;
        }
        (d.preview, d.status) = d.sample(pos).unwrap_or_else(|e| (None, e.to_string()));
        true
    }

    /// 釋放時重新取樣，先消耗草稿，無位移或已失效時不產生交易。
    pub fn finish(
        &mut self,
        project: &Project,
        stage: Stage,
        pos: Vec2,
    ) -> Result<Option<Transaction>> {
        let Some(d) = self.drag.take() else {
            return Ok(None);
        };
        ensure!(
            stage == d.stage
                && project.snapshot().source == d.source
                && project.snapshot().revision == d.revision
                && self.options == d.options,
            "Gizmo cancelled · view or source changed"
        );
        Ok(d.sample(pos)?.0.map(|pose| d.transaction(pose)))
    }
}

impl Viewport {
    /// 先比對顯示幀與實際繪製的把手，命中後獨占左鍵並阻止舊拾取回寫。
    pub fn grab(&mut self, p: &Project, stage: Stage, pos: Vec2, frame: u64) -> bool {
        let Some((image, _)) = self.inside(stage, pos) else {
            return false;
        };
        let Some(overlay) = image.overlay else {
            return false;
        };
        if self.pending.is_some()
            || image.output.frame_id != frame
            || image.revision != p.snapshot().revision
            || image.camera != self.camera
            || self.tools.overlay() != Some(overlay)
            || self.tools.binding != Some((overlay.id, stage))
        {
            return false;
        }
        let Some(handles) = Handles::new(p, image, overlay) else {
            return false;
        };
        let Some(axis) = handles.hit(overlay.tool, pos - stage.origin - stage.offset(image.plan))
        else {
            return false;
        };
        let Ok((n, parent)) = target(p, overlay.id) else {
            return false;
        };
        self.cancel_input();
        self.tools.drag = Some(Drag {
            id: overlay.id,
            source: p.snapshot().source.into(),
            revision: image.revision,
            stage,
            options: self.tools.options,
            parent,
            initial: Pose {
                pos: n.local.translation,
                rot: n.local.rotation,
                scale: n.local.scale,
            },
            handles,
            axis,
            start: pos,
            image_origin: stage.origin + stage.offset(image.plan),
            preview: None,
            status: format!("{} · Esc cancel", ["X", "Y", "Z"][axis]),
        });
        true
    }
}
