//! v1／v2 場景與材質庫的非同步匯入。先驗證所有參照，完成後才在主執行緒建立實體。

pub mod document;
pub mod models;

use crate::{
    cpu_assets::{MaterialAsset, MeshAsset, MeshInstance, TextureAsset, next_revision},
    identity::{AssetGuid, SceneEntityId},
    platform_assets::asset_key,
    scene,
};
use anyhow::{Context, Result, ensure};
use bevy_asset::{Asset, AssetLoader, AssetPath, LoadContext, io::Reader};
use bevy_ecs::world::World;
use bevy_math::{EulerRot, Quat};
use bevy_reflect::TypePath;
use bevy_transform::components::Transform;
use rita_render::{Grading, Lighting, OutlineSettings, ShadowSettings};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::Path,
    sync::Arc,
};

// Keep JSON dependencies out of the renderer contract.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Lighting", deny_unknown_fields)]
struct LightingFile {
    direction: [f32; 3],
    ambient: [f32; 3],
    direct: [f32; 3],
    #[serde(default)]
    ramp: Vec<f32>,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "ShadowSettings", deny_unknown_fields)]
struct ShadowFile {
    enabled: bool,
    center: [f32; 3],
    extent: f32,
    bias: f32,
    soft: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "OutlineSettings", deny_unknown_fields)]
struct OutlineFile {
    width: u32,
    color: [f32; 3],
    depth_threshold: f32,
    normal_cosine: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Grading", deny_unknown_fields)]
struct GradeFile {
    gain: [f32; 3],
    saturation: f32,
    levels: u32,
    #[serde(default)]
    dither: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PixelProfile {
    pub resolution: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grading: Option<ProfileGrade>,
    #[serde(with = "LightingFile", default)]
    pub lighting: Lighting,
    #[serde(with = "ShadowFile", default)]
    pub shadow: ShadowSettings,
    #[serde(with = "OutlineFile", default)]
    pub outline: OutlineSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfileGrade(#[serde(with = "GradeFile")] pub Grading);

impl PixelProfile {
    /// Validate both scene settings and named presets before they enter the runtime.
    pub fn validate_profile(&self) -> Result<()> {
        ensure!(
            matches!(self.resolution, None | Some([320, 180] | [640, 360])),
            "unsupported pixel_profile.resolution"
        );
        if let Some(grade) = self.grading {
            grade
                .0
                .validate_grading()
                .map_err(anyhow::Error::msg)
                .context("pixel_profile.grading")?;
        }
        self.lighting
            .validate()
            .map_err(anyhow::Error::msg)
            .context("pixel_profile.lighting")?;
        self.shadow
            .validate_shadow()
            .map_err(anyhow::Error::msg)
            .context("pixel_profile.shadow")?;
        self.outline
            .validate_outline()
            .map_err(anyhow::Error::msg)
            .context("pixel_profile.outline")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneFile {
    #[serde(default)]
    pixel_profile: PixelProfile,
    version: u32,
    materials: String,
    nodes: Vec<NodeFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeFile {
    id: String,
    parent: Option<String>,
    mesh: String,
    #[serde(default)]
    rotation_degrees: [f32; 3],
    layers: Option<u32>,
    material: String,
    translation: [f32; 3],
    scale: [f32; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MaterialLibrary {
    version: u32,
    materials: Vec<MaterialFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MaterialFile {
    id: String,
    base_color: [f32; 4],
    uv_scale: Option<[f32; 2]>,
    texture: Option<String>,
    #[serde(default)]
    transparent: bool,
    alpha_cutoff: Option<u8>,
    #[serde(default)]
    linear_filter: bool,
    #[serde(default)]
    smooth_minification: bool,
    #[serde(default)]
    mipmaps: bool,
    #[serde(default)]
    unlit: bool,
    #[serde(default)]
    no_outline: bool,
}

#[derive(Clone)]
struct Node {
    mesh: u128,
    layers: u32,
    id: SceneEntityId,
    parent: Option<SceneEntityId>,
    transform: Transform,
    material: AssetGuid,
}

#[derive(Asset, TypePath, Clone)]
pub struct SceneAsset {
    pub pixel_profile: PixelProfile,
    nodes: Vec<Node>,
    meshes: HashMap<u128, Arc<MeshAsset>>,
    materials: HashMap<AssetGuid, Arc<MaterialAsset>>,
    pub diagnostics: Vec<String>,
}

#[derive(TypePath)]
pub struct SceneLoader;

/// A detached Edit World node for read-only tools. Never exposes mutable World state.
pub struct ScenePreviewNode {
    pub parent: Option<SceneEntityId>,
    pub local: Transform,
    pub layers: u32,
    pub object: rita_render::RenderObject,
}

/// 解析固定 32 位十六進位識別字，避免 JSON 浮點數與平台字寬影響精度。
fn identifier(text: &str) -> Result<u128> {
    ensure!(
        text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid ID {text:?}"
    );
    Ok(u128::from_str_radix(text, 16)?)
}

/// 要求來源鍵已採用標準的可攜相對路徑，並限定匯入的檔案類型。
fn source_path<'a>(key: &'a str, extension: &str) -> Result<AssetPath<'a>> {
    let path = Path::new(key);
    ensure!(
        asset_key(path)? == key && path.extension().is_some_and(|ext| ext == extension),
        "invalid {extension} asset key {key:?}"
    );
    Ok(AssetPath::from_path(path))
}

/// 解析節點的旋轉與可見層，依父節點優先排序並檢查完整仿射變換。
fn prepare_nodes(files: Vec<NodeFile>) -> Result<Vec<Node>> {
    ensure!(
        (1..=1024).contains(&files.len()),
        "expected 1 to 1024 scene nodes"
    );
    let mut ids = HashSet::new();
    let mut pending = Vec::with_capacity(files.len());
    for file in files {
        let id = SceneEntityId::from_u128(identifier(&file.id)?);
        ensure!(ids.insert(id), "duplicate node {}", file.id);
        let mesh = if file.mesh == "cube" {
            1
        } else {
            let id = identifier(&file.mesh).context("unsupported mesh")?;
            ensure!(id > 1, "reserved mesh id");
            id
        };
        ensure!(
            file.translation.iter().all(|v| v.is_finite())
                && file.scale.iter().all(|v| v.is_finite() && *v > 0.),
            "invalid transform for {}",
            file.id
        );
        let layers = file.layers.unwrap_or(u32::MAX);
        ensure!(layers != 0, "empty layers for {}", file.id);
        let [x, y, z] = file.rotation_degrees.map(f32::to_radians);
        let rotation = Quat::from_euler(EulerRot::XYZ, x, y, z);
        ensure!(rotation.is_finite(), "invalid rotation for {}", file.id);
        let parent = file
            .parent
            .as_deref()
            .map(identifier)
            .transpose()?
            .map(SceneEntityId::from_u128);
        pending.push(Node {
            mesh,
            layers,
            id,
            parent,
            transform: Transform::from_translation(file.translation.into())
                .with_rotation(rotation)
                .with_scale(file.scale.into()),
            material: AssetGuid::from_u128(identifier(&file.material)?),
        });
    }
    for node in &pending {
        if let Some(parent) = node.parent {
            ensure!(
                ids.contains(&parent),
                "node {:032x}: missing parent {:032x}",
                u128::from_be_bytes(node.id.0),
                u128::from_be_bytes(parent.0)
            );
        }
    }
    let mut ordered = Vec::with_capacity(pending.len());
    let mut ready = HashMap::new();
    while !pending.is_empty() {
        let before = pending.len();
        let mut deferred = Vec::new();
        for node in pending {
            let (parent_transform, depth) = match node.parent {
                None => (bevy_math::Mat4::IDENTITY, 0),
                Some(parent) => match ready.get(&parent) {
                    Some(&pose) => pose,
                    None => {
                        deferred.push(node);
                        continue;
                    }
                },
            };
            ensure!(depth < 64, "scene hierarchy exceeds 64 levels");
            let global = parent_transform * node.transform.to_matrix();
            ensure!(
                global.is_finite()
                    && [global.x_axis, global.y_axis, global.z_axis]
                        .iter()
                        .all(|axis| axis.abs().max_element() > 0.),
                "invalid inherited transform for {:?}",
                node.id
            );
            ready.insert(node.id, (global, depth + 1));
            ordered.push(node);
        }
        pending = deferred;
        ensure!(pending.len() < before, "scene hierarchy contains a cycle");
    }
    Ok(ordered)
}

/// 檢查材質庫格式、色彩範圍與參照，轉為具 GUID 的材料清單。
fn parse_library(bytes: &[u8]) -> Result<Vec<(AssetGuid, MaterialFile)>> {
    ensure!(bytes.len() <= 1024 * 1024, "material file exceeds 1 MiB");
    let library: MaterialLibrary = serde_json::from_slice(bytes)?;
    ensure!(
        library.version == 1,
        "unknown material version {}",
        library.version
    );
    let mut result = Vec::new();
    let mut ids = HashSet::new();
    for file in library.materials {
        let guid = AssetGuid::from_u128(identifier(&file.id)?);
        ensure!(ids.insert(guid), "duplicate material {}", file.id);
        ensure!(
            file.base_color.iter().all(|v| (0.0..=1.0).contains(v)),
            "invalid base color for {}",
            file.id
        );
        ensure!(
            !file.transparent || file.alpha_cutoff.is_none(),
            "conflicting alpha modes for {}",
            file.id
        );
        if let Some(scale) = file.uv_scale {
            ensure!(
                scale.iter().all(|v| v.is_finite() && *v > 0.),
                "invalid UV scale for {}",
                file.id
            );
        }
        if let Some(path) = &file.texture {
            source_path(path, "png")?;
        }
        result.push((guid, file));
    }
    Ok(result)
}

type ReloadReader<'a> = dyn Fn(&str) -> Result<Vec<u8>> + Sync + 'a;
enum DependencySource<'a, 'b> {
    Asset(&'a mut LoadContext<'b>),
    Reload(&'a ReloadReader<'a>),
}

impl DependencySource<'_, '_> {
    /// Read a previously validated relative asset key via the active host adapter.
    async fn dependency(&mut self, key: &str) -> Result<Vec<u8>> {
        match self {
            Self::Asset(context) => Ok(context
                .read_asset_bytes(AssetPath::from_path(Path::new(key)))
                .await?),
            Self::Reload(read) => read(key),
        }
    }
}

/// 載入有用到的材質及共用貼圖，對失敗的參照提供替代內容並記錄路徑。
async fn load_scene(bytes: &[u8], source: DependencySource<'_, '_>) -> Result<SceneAsset> {
    let doc = document::SceneDocument::decode(bytes, &[])?;
    ensure!(
        doc.prefabs().is_empty(),
        "linked prefabs require verified flattening before runtime"
    );
    let mut scene = resolve_scene(&doc, source).await?;
    scene.diagnostics.extend_from_slice(doc.diagnostics());
    Ok(scene)
}

/// 依原稿解出材質及共用貼圖，資產錯誤與未知元件診斷分開處理。
async fn resolve_scene(
    doc: &document::SceneDocument,
    mut source: DependencySource<'_, '_>,
) -> Result<SceneAsset> {
    let nodes = doc.nodes.clone();
    let file = &doc.file;
    let mut needed: HashSet<_> = nodes.iter().map(|node| node.material).collect();
    let mut diagnostics = Vec::new();
    source_path(&file.materials, "material")?;
    let mut library = source
        .dependency(&file.materials)
        .await
        .and_then(|bytes| parse_library(&bytes))
        .unwrap_or_else(|error| {
            diagnostics.push(format!("{}: {error:#}", file.materials));
            Vec::new()
        });
    let mut meshes = HashMap::from([(1, Arc::new(MeshAsset::cube()))]);
    if nodes.iter().any(|n| n.mesh != 1) {
        let bytes = source
            .dependency(models::CATALOG)
            .await
            .context(models::CATALOG)?;
        models::Catalog::decode(&bytes)?.resolve(&nodes, &mut library, &mut meshes)?;
    }
    let mut textures = HashMap::<String, Arc<TextureAsset>>::new();
    let mut materials = HashMap::new();
    let mut remaining = 128 * 1024 * 1024;
    for (guid, mut material) in library {
        if !needed.remove(&guid) {
            continue;
        }
        if let Some(patch) = file
            .material_overrides
            .get(&format!("{:032x}", u128::from_be_bytes(guid.0)))
        {
            material.base_color = patch.base_color.unwrap_or(material.base_color);
            material.unlit = patch.unlit.unwrap_or(material.unlit);
            material.no_outline = patch.no_outline.unwrap_or(material.no_outline);
        }
        let texture = if let Some(path) = material.texture {
            if let Some(existing) = textures.get(&path) {
                Some(existing.clone())
            } else {
                let result = source
                    .dependency(&path)
                    .await
                    .and_then(|bytes| TextureAsset::decode(&bytes))
                    .and_then(|image| {
                        let bytes = image.rgba8.len() + image.bc1.as_deref().map_or(0, <[u8]>::len);
                        ensure!(bytes <= remaining, "scene texture budget exceeded");
                        remaining -= bytes;
                        Ok(image)
                    });
                let image = Arc::new(result.unwrap_or_else(|error| {
                    diagnostics.push(format!("{path}: {error:#}"));
                    TextureAsset::missing()
                }));
                textures.insert(path, image.clone());
                Some(image)
            }
        } else {
            None
        };
        materials.insert(
            guid,
            Arc::new(MaterialAsset {
                revision: next_revision(),
                options: rita_render::MaterialOptions {
                    alpha: match (material.transparent, material.alpha_cutoff) {
                        (true, _) => rita_render::AlphaMode::Blend,
                        (_, Some(value)) => rita_render::AlphaMode::Cutout(value),
                        _ => rita_render::AlphaMode::Opaque,
                    },
                    linear_filter: material.linear_filter,
                    smooth_minification: material.smooth_minification,
                    mipmaps: material.mipmaps,
                    unlit: material.unlit,
                    no_outline: material.no_outline,
                },
                base_color: material.base_color,
                uv_scale: material.uv_scale.unwrap_or([1.; 2]),
                texture,
            }),
        );
    }
    for node in &nodes {
        let id = node.material;
        if !needed.remove(&id) {
            continue;
        }
        diagnostics.push(format!(
            "{}: missing material {:032x}",
            file.materials,
            u128::from_be_bytes(id.0)
        ));
        materials.insert(id, missing_material());
    }
    Ok(SceneAsset {
        pixel_profile: file.pixel_profile.clone(),
        nodes,
        meshes,
        materials,
        diagnostics,
    })
}

/// 建立缺失材質的白色基底與棋盤格貼圖。
fn missing_material() -> Arc<MaterialAsset> {
    Arc::new(MaterialAsset {
        revision: next_revision(),
        options: Default::default(),
        base_color: [1.; 4],
        uv_scale: [1.; 2],
        texture: Some(Arc::new(TextureAsset::missing())),
    })
}

impl AssetLoader for SceneLoader {
    type Asset = SceneAsset;
    type Settings = ();
    type Error = io::Error;

    /// 在 Bevy 載入工作讀取場景主檔，再透過同一個 LoadContext 取得依賴。
    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        context: &mut LoadContext<'_>,
    ) -> io::Result<SceneAsset> {
        let mut bytes = Vec::new();
        // 只多讀一個 byte 交給既有的超限診斷，避免複製無界輸入。
        let mut limited = bevy_asset::AsyncReadExt::take(reader, document::MAX_BYTES as u64 + 1);
        bevy_asset::AsyncReadExt::read_to_end(&mut limited, &mut bytes).await?;
        load_scene(&bytes, DependencySource::Asset(context))
            .await
            .map_err(io::Error::other)
    }

    /// 將 .scene 副檔名交給此 loader。
    fn extensions(&self) -> &[&str] {
        &["scene"]
    }
}

impl SceneAsset {
    /// Stage a full dependency set; a reload must never install diagnostic placeholders.
    pub async fn stage_render_assets(
        bytes: &[u8],
        read: impl Fn(&str) -> Result<Vec<u8>> + Sync,
        limit: u32,
    ) -> Result<Self> {
        let scene = load_scene(bytes, DependencySource::Reload(&read)).await?;
        scene.check_dependencies(limit)?;
        Ok(scene)
    }

    /// 共用嚴格依賴檢查，阻止遺失材質或過大貼圖進入編輯及熱換版。
    fn check_dependencies(&self, limit: u32) -> Result<()> {
        ensure!(
            self.diagnostics.is_empty(),
            "{}",
            self.diagnostics.join("; ")
        );
        for material in self.materials.values() {
            if let Some(image) = &material.texture {
                ensure!(
                    image.width <= limit && image.height <= limit,
                    "PNG exceeds device limit {limit}"
                );
            }
        }
        Ok(())
    }

    /// Validate live identities before the last fallible operation, then update only render assets.
    pub fn install_materials(
        &mut self,
        world: &mut World,
        count: usize,
        commit: impl FnOnce() -> Result<u64>,
    ) -> Result<u64> {
        ensure!(
            self.nodes.len() == count && self.diagnostics.is_empty(),
            "reload requires the same scene entities"
        );
        let mut assignments = Vec::with_capacity(count);
        let mut checked = HashSet::new();
        for node in &self.nodes {
            let entity = scene::find_entity(world, node.id)
                .context("reload cannot change scene identities")?;
            let old = world
                .get::<MeshInstance>(entity)
                .context("missing live mesh")?;
            let material = self
                .materials
                .get_mut(&node.material)
                .context("missing staged material")?;
            if old.material_id == node.material && checked.insert(node.material) {
                let previous = &old.material;
                if let (Some(a), Some(b)) = (&previous.texture, &material.texture)
                    && a.width == b.width
                    && a.height == b.height
                    && a.rgba8 == b.rgba8
                    && a.bc1 == b.bc1
                {
                    Arc::make_mut(material).texture = Some(a.clone());
                }
                if previous.options == material.options
                    && previous.base_color == material.base_color
                    && previous.uv_scale == material.uv_scale
                    && previous.texture.as_ref().map(|t| t.revision)
                        == material.texture.as_ref().map(|t| t.revision)
                {
                    *material = previous.clone();
                }
            }
            assignments.push((entity, node.material, node.mesh));
        }
        let revision = commit()?;
        for (entity, id, geometry) in assignments {
            let mut mesh = world
                .get_mut::<MeshInstance>(entity)
                .expect("validated under exclusive world access");
            mesh.mesh = self.meshes[&geometry].clone();
            mesh.material_id = id;
            mesh.material = self.materials[&id].clone();
        }
        Ok(revision)
    }

    /// 主檔載入失敗時提供所有可見層均可見的診斷棋盤格立方體。
    pub fn placeholder(message: String) -> Self {
        let material = AssetGuid::from_u128(0);
        Self {
            pixel_profile: PixelProfile::default(),
            nodes: vec![Node {
                mesh: 1,
                layers: u32::MAX,
                id: SceneEntityId::from_u128(0),
                parent: None,
                transform: Transform::IDENTITY,
                material,
            }],
            meshes: HashMap::from([(1, Arc::new(MeshAsset::cube()))]),
            materials: HashMap::from([(material, missing_material())]),
            diagnostics: vec![message],
        }
    }

    /// 在現有根節點下建立場景並將可見層寫入每個網格實例。先檢查碰撞，途中遇錯則逆序回收本次新增的節點。
    pub fn instantiate(&self, world: &mut World, root: SceneEntityId) -> Result<usize> {
        scene::find_entity(world, root).context("missing scene root")?;
        for node in &self.nodes {
            ensure!(
                scene::find_entity(world, node.id).is_none(),
                "scene ID already in use: {:?}",
                node.id
            );
        }
        let mut created = Vec::new();
        for node in &self.nodes {
            let parent = node.parent.unwrap_or(root);
            let entity = match scene::spawn_entity(world, node.id, node.transform, Some(parent)) {
                Ok(entity) => entity,
                Err(error) => {
                    for entity in created.into_iter().rev() {
                        world.despawn(entity);
                    }
                    return Err(error);
                }
            };
            created.push(entity);
            world.entity_mut(entity).insert(MeshInstance {
                layers: node.layers,
                mesh: self.meshes[&node.mesh].clone(),
                material_id: node.material,
                material: self.materials[&node.material].clone(),
            });
        }
        Ok(created.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreRuntime;
    use bevy_transform::components::GlobalTransform;
    use std::time::Duration;

    /// 建立無旋轉、預設全層且可指定父節點的 v1 立方體測資。
    fn cube_node(id: u128, parent: Option<u128>) -> NodeFile {
        NodeFile {
            id: format!("{id:032x}"),
            parent: parent.map(|value| format!("{value:032x}")),
            mesh: "cube".into(),
            rotation_degrees: [0.; 3],
            layers: None,
            material: format!("{:032x}", 0),
            translation: [1., 0., 0.],
            scale: [1.; 3],
        }
    }

    /// Round-trip the portable profile and preserve the legacy scene default.
    #[test]
    fn profile_round_trip() {
        let legacy: SceneFile =
            serde_json::from_str(r#"{"version":1,"materials":"a.material","nodes":[]}"#).unwrap();
        assert_eq!(legacy.pixel_profile, PixelProfile::default());
        let profile:PixelProfile=serde_json::from_str(r#"{"lighting":{"direction":[1,2,3],"ambient":[0.2,0.3,0.4],"direct":[1,0.9,0.8],"ramp":[0,0.4,1]},"shadow":{"enabled":true,"center":[1,0,0],"extent":10,"bias":0.004,"soft":false},"outline":{"width":2,"color":[0,0.1,0.2],"depth_threshold":0.25,"normal_cosine":0.5}}"#).unwrap();
        profile.validate_profile().unwrap();
        let graded: PixelProfile = serde_json::from_str(
            r#"{"resolution":[320,180],"grading":{"gain":[1,1,1],"saturation":1,"levels":16}}"#,
        )
        .unwrap();
        graded.validate_profile().unwrap();
        assert!(!graded.grading.unwrap().0.dither);
        assert_eq!(
            graded,
            serde_json::from_slice(&serde_json::to_vec(&graded).unwrap()).unwrap()
        );
        let mut invalid = graded;
        invalid.resolution = Some([0, 0]);
        assert!(invalid.validate_profile().is_err());
        invalid.resolution = None;
        invalid.grading.as_mut().unwrap().0.levels = 1;
        assert!(invalid.validate_profile().is_err());
        profile.shadow.validate_shadow().unwrap();
        assert!(profile.shadow.enabled);
        assert_eq!(profile.outline.width, 2);
        let materials=parse_library(br#"{"version":1,"materials":[{"id":"00000000000000000000000000000001","base_color":[1,1,1,1],"no_outline":true}]}"#).unwrap();
        assert!(materials[0].1.no_outline);
        assert!(!materials[0].1.smooth_minification);
        assert!(materials[0].1.alpha_cutoff.is_none() && !materials[0].1.transparent);
        for fields in [
            r#""alpha_cutoff":256"#,
            r#""alpha_cutoff":128,"transparent":true"#,
        ] {
            let json = format!(
                r#"{{"version":1,"materials":[{{"id":"00000000000000000000000000000001","base_color":[1,1,1,1],{fields}}}]}}"#
            );
            assert!(parse_library(json.as_bytes()).is_err());
        }
        let bytes = serde_json::to_vec(&profile).unwrap();
        assert_eq!(
            serde_json::from_slice::<PixelProfile>(&bytes).unwrap(),
            profile
        );
        assert!(serde_json::from_str::<PixelProfile>(r#"{"lighting":{"oops":1}}"#).is_err());
    }

    /// 先列子節點也能正確建立，既有 ID 衝突時禁止部分寫入。
    #[test]
    fn unordered_nodes_install_atomically() {
        let mut scene = SceneAsset::placeholder(String::new());
        scene.nodes = prepare_nodes(vec![cube_node(2, Some(1)), cube_node(1, None)]).unwrap();
        let mut runtime = CoreRuntime::start(|_| Ok(())).unwrap();
        let root = SceneEntityId::from_u128(10);
        let child = SceneEntityId::from_u128(2);
        let world = runtime.world_mut();
        scene::spawn_entity(world, root, Transform::IDENTITY, None).unwrap();
        scene::spawn_entity(world, child, Transform::IDENTITY, None).unwrap();
        assert!(scene.instantiate(world, root).is_err());
        assert_eq!(scene::find_entity(world, SceneEntityId::from_u128(1)), None);
        scene::despawn_subtree(world, child).unwrap();
        assert_eq!(scene.instantiate(world, root).unwrap(), 2);
        runtime.advance(Duration::ZERO);
        let world = runtime.world();
        let child_entity = scene::find_entity(world, child).unwrap();
        assert_eq!(
            world
                .get::<GlobalTransform>(child_entity)
                .unwrap()
                .translation()
                .x,
            2.
        );
        assert!(world.get::<MeshInstance>(child_entity).is_some());
    }

    /// 舊資料預設全層與單位姿態，旋轉以角度設定，拒絕空遮罩及非有限角度。
    #[test]
    fn node_rotation_and_layers() {
        let original = prepare_nodes(vec![cube_node(1, None)]).unwrap();
        assert_eq!(original[0].layers, u32::MAX);
        assert_eq!(original[0].transform.rotation, Quat::IDENTITY);
        let mut ramp = cube_node(1, None);
        ramp.rotation_degrees[0] = 45.;
        ramp.layers = Some(2);
        let nodes = prepare_nodes(vec![ramp]).unwrap();
        assert_eq!(nodes[0].layers, 2);
        let uphill = nodes[0].transform.rotation * bevy_math::Vec3::NEG_Z;
        assert!((uphill.y - uphill.z.abs()).abs() < 1e-5 && uphill.y > 0.);
        let mut bad = cube_node(1, None);
        bad.layers = Some(0);
        assert!(prepare_nodes(vec![bad]).is_err());
        let mut bad = cube_node(1, None);
        bad.rotation_degrees[0] = f32::NAN;
        assert!(prepare_nodes(vec![bad]).is_err());
    }

    /// 拒絕無效識別、資產路徑、階層、材質及尺寸。
    #[test]
    fn invalid_scene_data_is_rejected() {
        assert!(identifier("1234").is_err());
        assert!(source_path("../outside.png", "png").is_err());
        assert!(source_path("file.png", "material").is_err());
        assert!(prepare_nodes(vec![cube_node(1, None), cube_node(1, None)]).is_err());
        assert!(prepare_nodes(vec![cube_node(1, Some(2))]).is_err());
        assert!(prepare_nodes(vec![cube_node(2, Some(1)), cube_node(1, Some(2))]).is_err());
        let mut bad = cube_node(1, None);
        bad.scale[1] = 0.;
        assert!(prepare_nodes(vec![bad]).is_err());
        let mut parent = cube_node(1, None);
        parent.scale[0] = f32::MAX;
        let mut child = cube_node(2, Some(1));
        child.scale[0] = 2.;
        assert!(prepare_nodes(vec![parent, child]).is_err());
        let deep = (1..=65)
            .map(|id| cube_node(id, (id > 1).then_some(id - 1)))
            .collect();
        assert!(prepare_nodes(deep).is_err());
        assert!(parse_library(br#"{"version":1,"materials":[{"id":"00000000000000000000000000000001","base_color":[1,2,1,1]}]}"#).is_err());
        assert!(parse_library(br#"{"version":1,"materials":[{"id":"00000000000000000000000000000001","base_color":[1,1,1,1],"mipmaps":"yes"}]}"#).is_err());
        assert!(parse_library(br#"{"version":1,"materials":[{"id":"00000000000000000000000000000001","base_color":[1,1,1,1],"smooth_minification":"yes"}]}"#).is_err());
        assert!(parse_library(br#"{"version":2,"materials":[]}"#).is_err());
        assert!(TextureAsset::decode(b"corrupt PNG").is_err());
    }
}
