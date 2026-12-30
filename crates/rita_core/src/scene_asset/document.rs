//! 場景原稿與獨立的唯讀 ECS 投影。原稿保留未知元件的完整 JSON。
mod hierarchy;
pub mod inspector;
pub mod prefab;
use super::*;
use bevy_app::App;
use bevy_transform::{TransformPlugin, components::GlobalTransform};
use serde_json::value::{RawValue, to_raw_value};

pub const MAX_BYTES: usize = 4 << 20;
const TRANSFORM: &str = "rita.transform";
const LINK: &str = "rita.entity_ref";
const MESH: &str = "rita.mesh_instance";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Scene,
    Template,
}

/// 只更換明確指定的已知引用，不重編節點或遍歷不透明元件。
pub enum Repair {
    Parent(SceneEntityId, SceneEntityId),
    Material(AssetGuid, AssetGuid),
    Library(String),
}

#[derive(Deserialize)]
struct Version {
    version: u32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    version: u32,
    kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    template_guid: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    prefabs: Vec<prefab::Prefab>,
    #[serde(default)]
    pub(super) pixel_profile: PixelProfile,
    pub(super) materials: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camera: Option<inspector::CameraSettings>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(super) material_overrides: std::collections::BTreeMap<String, inspector::Overrides>,
    nodes: Vec<Record>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    parent: Option<String>,
    components: Vec<Box<RawValue>>,
}

#[derive(Deserialize)]
struct Header<'a> {
    #[serde(rename = "type")]
    key: String,
    version: u32,
    #[serde(rename = "data", borrow)]
    _data: &'a RawValue,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Component<T> {
    #[serde(rename = "type")]
    key: String,
    version: u32,
    data: T,
}

#[derive(Serialize, Deserialize, bevy_reflect::Reflect)]
#[serde(deny_unknown_fields)]
struct Pose {
    translation: [f32; 3],
    #[serde(default)]
    rotation_degrees: [f32; 3],
    scale: [f32; 3],
}

#[derive(Serialize, Deserialize, bevy_reflect::Reflect)]
#[serde(deny_unknown_fields)]
struct Mesh {
    mesh: String,
    material: String,
    layers: Option<u32>,
}

#[derive(Serialize, Deserialize, bevy_reflect::Reflect)]
#[serde(deny_unknown_fields)]
struct EntityLink {
    target: String,
}

/// 對外序列化只包含作者原稿，避免快照帶入執行期資料。
#[derive(Serialize)]
#[serde(transparent)]
pub struct SceneDocument {
    pub(super) file: File,
    #[serde(skip)]
    pub(super) nodes: Vec<Node>,
    #[serde(skip)]
    diagnostics: Vec<String>,
    #[serde(skip)]
    pub source_version: u32,
}

/// 把 v1 平坦欄位包成兩個穩定元件，保留原順序、局部角度、ID 與完整 profile。
fn migrate(file: SceneFile) -> Result<File> {
    ensure!(file.version == 1, "expected v1 scene");
    let mut nodes = Vec::new();
    for n in file.nodes {
        nodes.push(Record {
            id: n.id,
            parent: n.parent,
            components: vec![
                to_raw_value(&Component {
                    key: TRANSFORM.into(),
                    version: 1,
                    data: Pose {
                        translation: n.translation,
                        rotation_degrees: n.rotation_degrees,
                        scale: n.scale,
                    },
                })?,
                to_raw_value(&Component {
                    key: MESH.into(),
                    version: 1,
                    data: Mesh {
                        mesh: n.mesh,
                        material: n.material,
                        layers: n.layers,
                    },
                })?,
            ],
        });
    }
    Ok(File {
        version: 2,
        kind: Kind::Scene,
        template_guid: None,
        prefabs: Vec::new(),
        camera: None,
        material_overrides: Default::default(),
        pixel_profile: file.pixel_profile,
        materials: file.materials,
        nodes,
    })
}

impl Record {
    /// 解碼已知欄位，在候選副本套用修復，將不認識的元件留在原位置。
    fn compile(
        &mut self,
        repairs: &[Repair],
        hits: &mut [bool],
        diagnostics: &mut Vec<String>,
        links: &mut Vec<(String, SceneEntityId)>,
    ) -> Result<NodeFile> {
        identifier(&self.id)?;
        let mut keys = HashSet::new();
        let mut pose = None;
        let mut mesh = None;
        for raw in &mut self.components {
            ensure!(raw.get().starts_with('{'), "expected component object");
            let header: Header = serde_json::from_str(raw.get())?;
            let key = header.key.as_str();
            ensure!(
                crate::identity::valid_type_key(key) && header.version > 0,
                "invalid component {key} v{}",
                header.version
            );
            ensure!(keys.insert(header.key.clone()), "duplicate component {key}");
            match (key, header.version) {
                (TRANSFORM, 1) => {
                    pose = Some(serde_json::from_str::<Component<Pose>>(raw.get())?.data)
                }
                (MESH, 1) => {
                    let mut component: Component<Mesh> = serde_json::from_str(raw.get())?;
                    let original = AssetGuid::from_u128(identifier(&component.data.material)?);
                    for (i, repair) in repairs.iter().enumerate() {
                        if let Repair::Material(old, new) = repair
                            && original == *old
                        {
                            component.data.material =
                                format!("{:032x}", u128::from_be_bytes(new.0));
                            *raw = to_raw_value(&component)?;
                            hits[i] = true;
                        }
                    }
                    mesh = Some(component.data);
                }
                (LINK, 1) => {
                    let link: Component<EntityLink> = serde_json::from_str(raw.get())?;
                    links.push((
                        self.id.clone(),
                        SceneEntityId::from_u128(identifier(&link.data.target)?),
                    ));
                }
                (TRANSFORM | MESH, version) => {
                    anyhow::bail!("unsupported required component {key} v{version}")
                }
                _ => diagnostics.push(format!(
                    "{}: preserved unknown component {key} v{}",
                    self.id, header.version
                )),
            }
        }
        if let Some(parent) = &mut self.parent {
            let original = SceneEntityId::from_u128(identifier(parent)?);
            for (i, repair) in repairs.iter().enumerate() {
                if let Repair::Parent(old, new) = repair
                    && original == *old
                {
                    *parent = format!("{:032x}", u128::from_be_bytes(new.0));
                    hits[i] = true;
                }
            }
        }
        let pose = pose.context("missing rita.transform")?;
        let mesh = mesh.context("missing rita.mesh_instance")?;
        Ok(NodeFile {
            id: self.id.clone(),
            parent: self.parent.clone(),
            mesh: mesh.mesh,
            material: mesh.material,
            layers: mesh.layers,
            translation: pose.translation,
            rotation_degrees: pose.rotation_degrees,
            scale: pose.scale,
        })
    }
}

impl SceneDocument {
    /// 在記憶體遷移並驗證所有節點，修復依原始 ID 比對，拒絕歧義或未命中的要求。
    pub fn decode(bytes: &[u8], repairs: &[Repair]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_BYTES, "scene exceeds 4 MiB");
        let source_version = serde_json::from_slice::<Version>(bytes)?.version;
        let file: File = match source_version {
            1 => {
                ensure!(bytes.len() <= 1 << 20, "v1 scene exceeds 1 MiB");
                migrate(serde_json::from_slice(bytes)?)?
            }
            2 => serde_json::from_slice(bytes)?,
            _ => anyhow::bail!("unknown scene version {source_version}"),
        };
        Self::validate(file, source_version, repairs)
    }

    /// 解碼與欄位修改共用完整結構驗證，避免旁路產生無效的投影。
    fn validate(mut file: File, source_version: u32, repairs: &[Repair]) -> Result<Self> {
        file.pixel_profile.validate_profile()?;
        if let Some(camera) = &file.camera {
            camera.validate()?;
        }
        for (key, patch) in &file.material_overrides {
            ensure!(
                format!("{:032x}", identifier(key)?) == *key,
                "invalid override GUID"
            );
            patch.validate()?;
        }
        ensure!(
            (1..=1024).contains(&file.nodes.len()),
            "expected 1 to 1024 scene nodes"
        );
        prefab::validate(&file)?;
        ensure!(
            repairs.is_empty() || file.prefabs.is_empty(),
            "repair linked prefabs through their source"
        );
        let mut hits = vec![false; repairs.len()];
        let mut seen = HashSet::new();
        for (i, repair) in repairs.iter().enumerate() {
            let key = match repair {
                Repair::Parent(old, new) => {
                    ensure!(old != new, "unchanged parent");
                    (0, old.0)
                }
                Repair::Material(old, new) => {
                    ensure!(old != new, "unchanged material");
                    (1, old.0)
                }
                Repair::Library(path) => {
                    ensure!(file.materials != *path, "unchanged library");
                    file.materials.clone_from(path);
                    hits[i] = true;
                    (2, [0; 16])
                }
            };
            ensure!(seen.insert(key), "duplicate repair source at {i}");
        }
        source_path(&file.materials, "material")?;
        let mut diagnostics = Vec::new();
        let mut links = Vec::new();
        let mut files = Vec::new();
        for node in &mut file.nodes {
            files.push(
                node.compile(repairs, &mut hits, &mut diagnostics, &mut links)
                    .with_context(|| format!("node {}", node.id))?,
            );
        }
        if let Some(index) = hits.iter().position(|hit| !hit) {
            anyhow::bail!("unmatched repair at {index}");
        }
        let nodes = prepare_nodes(files)?;
        for (owner, id) in links {
            ensure!(
                nodes.iter().any(|n| n.id == id),
                "node {owner}: dangling entity reference {:032x}",
                u128::from_be_bytes(id.0)
            );
        }
        if file.kind == Kind::Template {
            ensure!(
                nodes.iter().filter(|n| n.parent.is_none()).count() == 1,
                "template requires exactly one root"
            );
        }
        Ok(Self {
            file,
            nodes,
            diagnostics,
            source_version,
        })
    }

    /// 依穩定鍵修改候選中的一個已知欄位，傳回驗證後的原稿及實際前後值。
    pub fn with_field(
        &self,
        target: &str,
        component: &str,
        field: &str,
        value: &serde_json::Value,
    ) -> Result<(Self, serde_json::Value, serde_json::Value)> {
        inspector::Registry::builtins()?.edit_node(self, target, component, field, value)
    }

    /// 輸出可再次讀回的 v2 原稿，保留元件內部字節及原始排列。
    pub fn encode(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(&self.file)?;
        ensure!(bytes.len() <= MAX_BYTES, "encoded scene exceeds 4 MiB");
        Ok(bytes)
    }

    /// 回傳共用格式中的根節點規則。
    pub fn kind(&self) -> Kind {
        self.file.kind
    }

    /// 按來源順序列出跳過執行且仍會保存的元件。
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// 嚴格驗證主機提供的依賴，建立無遊戲排程、無合成根的獨立 Edit World。
    pub async fn rebuild(
        &self,
        read: impl Fn(&str) -> Result<Vec<u8>> + Sync,
        limit: u32,
    ) -> Result<EditWorld> {
        let asset = resolve_scene(self, DependencySource::Reload(&read)).await?;
        asset.check_dependencies(limit)?;
        let mut app = App::new();
        app.add_plugins(TransformPlugin);
        crate::identity::configure(&mut app)?;
        scene::configure(&mut app);
        for node in &self.nodes {
            let entity =
                scene::spawn_entity(app.world_mut(), node.id, node.transform, node.parent)?;
            app.world_mut().entity_mut(entity).insert(MeshInstance {
                layers: node.layers,
                mesh: asset.meshes[&node.mesh].clone(),
                material_id: node.material,
                material: asset.materials[&node.material].clone(),
            });
        }
        app.update();
        let world = std::mem::take(app.world_mut());
        let mut nodes = Vec::new();
        for node in &self.nodes {
            let entity = scene::find_entity(&world, node.id).context("missing edit entity")?;
            let mesh = world
                .get::<MeshInstance>(entity)
                .context("missing edit mesh")?;
            let model = world
                .get::<GlobalTransform>(entity)
                .context("missing global transform")?
                .to_matrix();
            nodes.push(ScenePreviewNode {
                parent: node.parent,
                local: node.transform,
                layers: mesh.layers,
                object: mesh.render_object(node.id, model.to_cols_array()),
            });
        }
        Ok(EditWorld {
            world,
            nodes,
            profile: asset.pixel_profile,
        })
    }
}

pub struct EditWorld {
    world: World,
    pub nodes: Vec<ScenePreviewNode>,
    pub profile: PixelProfile,
}

impl EditWorld {
    /// 僅提供唯讀 ECS 供查詢，禁止從 World 回寫原稿。
    pub fn world(&self) -> &World {
        &self.world
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNKNOWN: &str = r#"{ "type":"game.lock", "version":7,"extra":true, "data": { "id":"00000000000000000000000000000001", "n":12345678901234567890.00100, "s":"\u7532" } }"#;

    /// 建立雙根的最小 v2 文件，未知元件夾在兩個已知元件之間。
    fn sample() -> String {
        let mut nodes = Vec::new();
        for i in 1..=2 {
            nodes.push(format!(r#"{{"id":"{i:032x}","components":[
                {{"type":"rita.transform","version":1,"data":{{"translation":[0,0,0],"scale":[1,1,1]}}}},
                {UNKNOWN},
                {{"type":"rita.mesh_instance","version":1,"data":{{"mesh":"cube","material":"{i:032x}"}}}}
            ]}}"#));
        }
        format!(
            r#"{{"version":2,"kind":"scene","materials":"a.material","nodes":[{}]}}"#,
            nodes.join(",")
        )
    }

    /// 在改動相同字面的材質 ID 後，未知元件仍保持原字節、位置及診斷。
    #[test]
    fn preserve_opaque() -> Result<()> {
        let raw = sample();
        let repair = Repair::Material(AssetGuid::from_u128(1), AssetGuid::from_u128(3));
        let doc = SceneDocument::decode(raw.as_bytes(), &[repair])?;
        assert_eq!(doc.nodes[0].material, AssetGuid::from_u128(3));
        assert_eq!(doc.diagnostics.len(), 2);
        assert!(doc.diagnostics[0].contains(
            "00000000000000000000000000000001: preserved unknown component game.lock v7"
        ));
        let saved = doc.encode()?;
        let second = SceneDocument::decode(&saved, &[])?;
        for n in second.file.nodes {
            assert_eq!(n.components[1].get(), UNKNOWN);
        }
        Ok(())
    }

    /// 兩根可用於場景，模板必須一根，另驗證版本、欄位、型別、大小與修復衝突。
    #[test]
    fn reject_invalid_documents() -> Result<()> {
        let raw = sample();
        let template = raw.replace("\"scene\"", "\"template\"");
        let one=template.replace("\"id\":\"00000000000000000000000000000002\"",r#""id":"00000000000000000000000000000002","parent":"00000000000000000000000000000001""#);
        assert_eq!(
            SceneDocument::decode(one.as_bytes(), &[])?.kind(),
            Kind::Template
        );
        for bad in [
            template,
            raw.replace(UNKNOWN, r#"["game.lock",7,{}]"#),
            raw.replace("game.lock", "rita.transform"),
            raw.replace("game.lock", "Game::Lock"),
            raw.replace("game.lock", "game..lock"),
            raw.replace("version\":2", "version\":9"),
            raw.replace("version\":1", "version\":2"),
            raw.replace("scale", "bad"),
            raw.replace("\"mesh\":", "\"new\":0,\"mesh\":"),
            raw.replace(
                "00000000000000000000000000000002",
                "00000000000000000000000000000001",
            ),
            raw.replace("00000000000000000000000000000002", "bad"),
            raw.replace("rita.transform", "other.pose"),
            raw.replace("a.material", "../a.material"),
            raw.replace("version\":7", "version\":0"),
        ] {
            assert!(SceneDocument::decode(bad.as_bytes(), &[]).is_err(), "{bad}");
        }
        let repair = || Repair::Material(AssetGuid::from_u128(1), AssetGuid::from_u128(3));
        assert!(SceneDocument::decode(raw.as_bytes(), &[repair(), repair()]).is_err());
        assert!(SceneDocument::decode(&vec![b' '; MAX_BYTES + 1], &[]).is_err());
        Ok(())
    }
}
