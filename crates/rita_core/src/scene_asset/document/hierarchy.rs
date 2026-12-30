//! 在作者原稿的候選複本執行樹操作，所有關係都使用穩定 ID。
use super::*;
use bevy_math::Mat4;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    parent: Value,
    material: String,
    mesh: Option<String>,
    #[serde(default)]
    rotation_degrees: [f32; 3],
    layers: u32,
    #[serde(default)]
    translation: [f32; 3],
    scale: Option<[f32; 3]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Duplicate {
    new_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reparent {
    parent: Value,
    keep_world: bool,
}

/// 以 null 明確表示場景根，其他輸入必須為完整的實體 ID。
fn parent_key(parent: &Value) -> Result<Option<u128>> {
    if parent.is_null() {
        Ok(None)
    } else {
        Ok(Some(identifier(
            parent.as_str().context("expected parent ID or null")?,
        )?))
    }
}

/// 還原局部 TRS。正縮放不能表達鏡射或剪切，禁止靜默近似。
fn local_pose(matrix: Mat4) -> Result<Pose> {
    let det = matrix.determinant();
    ensure!(
        matrix.is_finite() && det.is_finite() && det > 0.,
        "singular or reflected local transform"
    );
    let axes = [
        matrix.x_axis.truncate(),
        matrix.y_axis.truncate(),
        matrix.z_axis.truncate(),
    ];
    let scale = axes.map(|axis| axis.length());
    ensure!(
        scale.iter().all(|v| v.is_finite() && *v > 0.),
        "invalid local scale"
    );
    let [x, y, z] = axes.map(|axis| axis.normalize());
    ensure!(
        [x.dot(y), y.dot(z), z.dot(x)]
            .iter()
            .all(|v| v.abs() <= 1e-5),
        "keep_world requires shear; choose keep_local"
    );
    let rotation = Quat::from_mat3(&bevy_math::Mat3::from_cols(x, y, z)).normalize();
    let (rx, ry, rz) = rotation.to_euler(EulerRot::XYZ);
    Ok(Pose {
        translation: matrix.w_axis.truncate().to_array(),
        rotation_degrees: [rx, ry, rz].map(f32::to_degrees),
        scale,
    })
}

/// 按已驗證的父先子後順序計算完整世界矩陣，保留繼承剪切。
fn world_matrices(nodes: &[Node]) -> HashMap<u128, Mat4> {
    let mut matrices = HashMap::new();
    for n in nodes {
        let parent = n
            .parent
            .map_or(Mat4::IDENTITY, |id| matrices[&u128::from_be_bytes(id.0)]);
        matrices.insert(
            u128::from_be_bytes(n.id.0),
            parent * n.transform.to_matrix(),
        );
    }
    matrices
}

/// 複製一筆作者記錄，只換節點 ID、內部 parent 與已知的實體引用。
pub(super) fn copy_record(src: &Record, ids: &BTreeMap<u128, u128>) -> Result<Record> {
    let mut dst = src.clone();
    dst.id = format!("{:032x}", ids[&identifier(&src.id)?]);
    if let Some(parent) = &src.parent
        && let Some(new) = ids.get(&identifier(parent)?)
    {
        dst.parent = Some(format!("{new:032x}"));
    }
    for raw in &mut dst.components {
        let header: Header = serde_json::from_str(raw.get())?;
        if header.key == LINK && header.version == 1 {
            let mut link: Component<EntityLink> = serde_json::from_str(raw.get())?;
            if let Some(new) = ids.get(&identifier(&link.data.target)?) {
                link.data.target = format!("{new:032x}");
                *raw = to_raw_value(&link)?;
            }
        }
    }
    Ok(dst)
}

impl SceneDocument {
    /// 列出當前原稿的穩定 ID，供交易追蹤刪除及重用衝突。
    pub fn entity_ids(&self) -> impl Iterator<Item = u128> + '_ {
        self.nodes.iter().map(|n| u128::from_be_bytes(n.id.0))
    }

    /// 收集根和所有後代，無須假設作者檔案順序或子樹位於連續列。
    pub fn subtree(&self, root: u128) -> Result<BTreeSet<u128>> {
        let mut ids = BTreeSet::new();
        for n in &self.nodes {
            let id = u128::from_be_bytes(n.id.0);
            if id == root
                || n.parent
                    .is_some_and(|p| ids.contains(&u128::from_be_bytes(p.0)))
            {
                ids.insert(id);
            }
        }
        ensure!(!ids.is_empty(), "unknown target {root:032x}");
        Ok(ids)
    }

    /// 重新掛接後驗證整棵子樹，保留世界模式必須能以局部正縮放 TRS 精確重建。
    fn move_subtree(&self, target: u128, request: Reparent) -> Result<(Self, Value, Value)> {
        let subtree = self.subtree(target)?;
        let parent = parent_key(&request.parent)?;
        let mut file = self.file.clone();
        let node = file
            .nodes
            .iter_mut()
            .find(|n| identifier(&n.id).ok() == Some(target))
            .context("missing node")?;
        let old = node.parent.as_deref().map(identifier).transpose()?;
        ensure!(old != parent, "unchanged parent");
        let worlds = world_matrices(&self.nodes);
        if let Some(id) = parent {
            ensure!(worlds.contains_key(&id), "missing parent {id:032x}");
            ensure!(!subtree.contains(&id), "reparent would create a cycle");
        }
        let before = json!({"parent":node.parent});
        node.parent = parent.map(|id| format!("{id:032x}"));
        let after = json!({"parent":node.parent,"keep_world":request.keep_world});
        if request.keep_world {
            let parent_matrix = parent.map_or(Mat4::IDENTITY, |p| worlds[&p]);
            let det = parent_matrix.determinant();
            ensure!(
                det.is_finite() && det > 0.,
                "non-invertible parent transform"
            );
            let pose = local_pose(parent_matrix.inverse() * worlds[&target])?;
            for raw in &mut node.components {
                let header: Header = serde_json::from_str(raw.get())?;
                if header.key == TRANSFORM {
                    *raw = to_raw_value(&Component {
                        key: TRANSFORM.into(),
                        version: 1,
                        data: pose,
                    })?;
                    break;
                }
            }
        }
        let doc = Self::validate(file, self.source_version, &[])?;
        if request.keep_world {
            let updated = world_matrices(&doc.nodes);
            for id in subtree {
                ensure!(
                    worlds[&id]
                        .to_cols_array()
                        .into_iter()
                        .zip(updated[&id].to_cols_array())
                        .all(|(a, b)| (a - b).abs() <= 1e-4 * a.abs().max(1.)),
                    "keep_world precision loss at {id:032x}"
                );
            }
        }
        Ok((doc, before, after))
    }

    /// 建立、複製、刪除或換父。複製先完成整張 ID 映射，回呼只負責衍生子 ID。
    pub fn with_hierarchy(
        &self,
        target: &str,
        field: &str,
        value: &Value,
        derive: impl Fn(u128, u128) -> u128,
    ) -> Result<(Self, Value, Value)> {
        let id = identifier(target)?;
        ensure!(
            value.is_object() || (field == "delete" && value.is_null()),
            "expected hierarchy object"
        );
        for instance in self.prefabs() {
            if instance.origin(target).is_some() {
                ensure!(
                    instance.root.eq_ignore_ascii_case(target)
                        && matches!(field, "duplicate" | "delete"),
                    "edit the template structure or duplicate/delete the complete instance"
                );
            }
        }
        if field == "reparent" {
            return self.move_subtree(id, serde_json::from_value(value.clone())?);
        }
        let mut file = self.file.clone();
        let (before, after) = match field {
            "create" => {
                let create: Create = serde_json::from_value(value.clone())?;
                let parent = parent_key(&create.parent)?.map(|p| format!("{p:032x}"));
                let record = Record {
                    id: format!("{id:032x}"),
                    parent,
                    components: vec![
                        to_raw_value(&Component {
                            key: TRANSFORM.into(),
                            version: 1,
                            data: Pose {
                                translation: create.translation,
                                rotation_degrees: create.rotation_degrees,
                                scale: create.scale.unwrap_or([1.; 3]),
                            },
                        })?,
                        to_raw_value(&Component {
                            key: MESH.into(),
                            version: 1,
                            data: Mesh {
                                mesh: create.mesh.unwrap_or_else(|| "cube".into()),
                                material: create.material,
                                layers: Some(create.layers),
                            },
                        })?,
                    ],
                };
                let after = serde_json::to_value(&record)?;
                file.nodes.push(record);
                (Value::Null, after)
            }
            "assign" => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Assignment {
                    mesh: String,
                    material: String,
                }
                let a: Assignment = serde_json::from_value(value.clone())?;
                let record = file
                    .nodes
                    .iter_mut()
                    .find(|n| n.id.eq_ignore_ascii_case(target))
                    .context("missing assignment target")?;
                let raw = record
                    .components
                    .iter_mut()
                    .find(|r| {
                        serde_json::from_str::<Component<Mesh>>(r.get())
                            .is_ok_and(|c| c.key == MESH)
                    })
                    .context("missing mesh")?;
                let mut component: Component<Mesh> = serde_json::from_str(raw.get())?;
                let before = json!({"mesh":component.data.mesh,"material":component.data.material});
                component.data.mesh = a.mesh;
                component.data.material = a.material;
                *raw = to_raw_value(&component)?;
                (before, value.clone())
            }
            "duplicate" => {
                let copy: Duplicate = serde_json::from_value(value.clone())?;
                let root = identifier(&copy.new_id)?;
                let subtree = self.subtree(id)?;
                ensure!(
                    file.nodes.len() + subtree.len() <= 1024,
                    "copy exceeds scene capacity"
                );
                let mut ids: BTreeMap<_, _> = subtree
                    .into_iter()
                    .map(|old| (old, if old == id { root } else { derive(root, old) }))
                    .collect();
                for instance in self.prefabs() {
                    if ids.contains_key(&identifier(&instance.root)?) {
                        file.prefabs.push(instance.duplicate(&mut ids, &derive)?);
                    }
                }
                for copy in &mut file.prefabs[self.prefabs().len()..] {
                    for patch in &mut copy.overrides {
                        if patch.component == LINK && patch.field == "target" {
                            let old = identifier(
                                patch.value.as_str().context("invalid reference override")?,
                            )?;
                            if let Some(new) = ids.get(&old) {
                                patch.value = json!(format!("{new:032x}"));
                            }
                        }
                    }
                }
                for src in &self.file.nodes {
                    if ids.contains_key(&identifier(&src.id)?) {
                        file.nodes.push(copy_record(src, &ids)?);
                    }
                }
                let mapping: BTreeMap<_, _> = ids
                    .into_iter()
                    .map(|(a, b)| (format!("{a:032x}"), format!("{b:032x}")))
                    .collect();
                (
                    Value::Null,
                    json!({"id":format!("{root:032x}"),"ids":mapping}),
                )
            }
            "delete" => {
                ensure!(value.is_null(), "delete requires null");
                let removed = self.subtree(id)?;
                file.prefabs.retain(|p| {
                    !removed.contains(&identifier(&p.root).expect("validated prefab root"))
                });
                file.nodes
                    .retain(|n| !removed.contains(&identifier(&n.id).expect("validated node")));
                let ids: Vec<_> = removed.iter().map(|v| format!("{v:032x}")).collect();
                (json!({"ids":ids}), Value::Null)
            }
            _ => anyhow::bail!("unsupported hierarchy operation {field}"),
        };
        let candidate = Self::validate(file, self.source_version, &[])?;
        // 批次內每次成長都要受單檔上限約束，避免重複拷貝大型未知元件。
        if matches!(field, "create" | "duplicate") {
            candidate.encode()?;
        }
        Ok((candidate, before, after))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 建立子先父後的雙根場景，含內部、外部、未知引用和非均勻縮放。
    fn graph() -> Result<SceneDocument> {
        let mut nodes = Vec::new();
        for (id, parent, link) in [
            (3, Some(2), Some(4)),
            (1, None, None),
            (2, Some(1), Some(3)),
            (4, None, None),
        ] {
            let mut components = vec![
                json!({"type":TRANSFORM,"version":1,"data":{"translation":[id,0,0],"scale":[1,1,1]}}),
                json!({"type":MESH,"version":1,"data":{"mesh":"cube","material":format!("{:032x}",3)}}),
            ];
            if let Some(target) = link {
                components.push(
                    json!({"type":LINK,"version":1,"data":{"target":format!("{target:032x}")}}),
                );
                components.push(
                    json!({"type":"extra.test","version":1,"data":{"target":format!("{:032x}",3)}}),
                );
            }
            nodes.push(json!({"id":format!("{id:032x}"),"parent":parent.map(|p|format!("{p:032x}")),"components":components}));
        }
        nodes[1]["components"][0]["data"]["scale"] = json!([2, 1, 3]);
        nodes[3]["components"][0]["data"]["rotation_degrees"] = json!([0, 35, 0]);
        SceneDocument::decode(
            &serde_json::to_vec(
                &json!({"version":2,"kind":"scene","materials":"a.material","nodes":nodes}),
            )?,
            &[],
        )
    }

    /// 對照母樹與複本，確定跨樹引用、材質及未知元件不被重新編號。
    #[test]
    fn duplicate_links() -> Result<()> {
        let doc = graph()?;
        let request = json!({"new_id":format!("{:032x}",12)});
        let (copy, _, change) =
            doc.with_hierarchy(&format!("{:032x}", 2), "duplicate", &request, |_, n| n + 10)?;
        assert_eq!(change["ids"][format!("{:032x}", 3)], format!("{:032x}", 13));
        assert_eq!(copy.subtree(12)?, BTreeSet::from([12, 13]));
        let saved: Value = serde_json::from_slice(&copy.encode()?)?;
        let record = |id| {
            saved["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["id"] == format!("{id:032x}"))
                .unwrap()
        };
        for (id, target) in [(2, 3), (12, 13), (3, 4), (13, 4)] {
            let c = &record(id)["components"];
            assert_eq!(c[2]["data"]["target"], format!("{target:032x}"));
            assert_eq!(c[1]["data"]["material"], format!("{:032x}", 3));
            assert_eq!(c[3]["data"]["target"], format!("{:032x}", 3));
        }
        assert_eq!(record(12)["parent"], record(2)["parent"]);
        assert!(
            doc.with_hierarchy(&format!("{:032x}", 2), "duplicate", &request, |_, _| 1)
                .is_err()
        );
        let delete =
            |id| copy.with_hierarchy(&format!("{id:032x}"), "delete", &Value::Null, |_, _| 0);
        assert!(delete(3).is_err());
        assert!(delete(4).is_err());
        assert_eq!(delete(12)?.0.encode()?, doc.encode()?);
        Ok(())
    }

    /// 仍在節點數上限以內的複本也必須遵守 v2 位元組預算。
    #[test]
    fn copy_size_limit() -> Result<()> {
        let mut file = graph()?.file;
        file.nodes[0].components.push(to_raw_value(
            &json!({"type":"extra.blob","version":1,"data":"x".repeat(MAX_BYTES/2)}),
        )?);
        let doc = SceneDocument::decode(&serde_json::to_vec(&file)?, &[])?;
        let failure = doc
            .with_hierarchy(
                &format!("{:032x}", 3),
                "duplicate",
                &json!({"new_id":format!("{:032x}",30)}),
                |_, _| 0,
            )
            .err()
            .context("oversized duplicate accepted")?;
        assert!(failure.to_string().contains("4 MiB"));
        Ok(())
    }

    /// 對照換父的世界／局部兩種承諾，包含旋轉、非均勻縮放和後代矩陣。
    #[test]
    fn parent_modes() -> Result<()> {
        let doc = graph()?;
        let old = world_matrices(&doc.nodes);
        let target = format!("{:032x}", 2);
        for parent in [Value::Null, json!(format!("{:032x}", 4))] {
            for keep_world in [true, false] {
                let (moved, _, _) = doc.with_hierarchy(
                    &target,
                    "reparent",
                    &json!({"parent":parent,"keep_world":keep_world}),
                    |_, _| 0,
                )?;
                let saved = SceneDocument::decode(&moved.encode()?, &[])?;
                let current = world_matrices(&saved.nodes);
                for id in [2, 3] {
                    assert_eq!(old[&id].abs_diff_eq(current[&id], 1e-4), keep_world);
                }
                if !keep_world {
                    let local = |d: &SceneDocument| {
                        d.nodes
                            .iter()
                            .find(|n| n.id == SceneEntityId::from_u128(2))
                            .unwrap()
                            .transform
                    };
                    assert_eq!(local(&doc), local(&saved));
                }
            }
        }
        for parent in [2, 3, 99] {
            assert!(
                doc.with_hierarchy(
                    &target,
                    "reparent",
                    &json!({"parent":format!("{parent:032x}"),"keep_world":false}),
                    |_, _| 0
                )
                .is_err()
            );
        }
        let rotated = doc
            .with_field(&target, TRANSFORM, "rotation_degrees", &json!([0, 45, 0]))?
            .0;
        let err = rotated
            .with_hierarchy(
                &target,
                "reparent",
                &json!({"parent":null,"keep_world":true}),
                |_, _| 0,
            )
            .err()
            .context("accepted shear")?;
        assert!(err.to_string().contains("shear"));
        Ok(())
    }
}
