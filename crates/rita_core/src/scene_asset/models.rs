//! Editor 與 Player 共用的靜態模型快照。只讀取有界純資料，不需要 glTF 或檔案系統。
use super::*;
use crate::identity::AssetCatalog;
use rita_render::{AssetKey, Vertex};
use std::collections::BTreeMap;

pub const CATALOG: &str = "rita.assets.json";
pub const MAX_CATALOG: usize = 32 << 20;
pub const IMPORTER: u32 = 1;

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub version: u32,
    pub models: Vec<Model>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub guid: String,
    pub path: String,
    pub importer: u32,
    pub digest: String,
    pub dependencies: BTreeMap<String, String>,
    pub parts: Vec<Part>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub guid: String,
    pub name: String,
    pub parent: Option<String>,
    pub translation: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub scale: [f32; 3],
    pub base_color: [f32; 4],
    pub unlit: bool,
    pub vertices: Vec<[f32; 8]>,
    pub indices: Vec<u32>,
}

impl Catalog {
    /// 不信任磁碟快照，逐一核對版本、雙向唯一性、父先子後及所有 GPU 輸入。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_CATALOG, "model catalog exceeds 32 MiB");
        let catalog: Self = serde_json::from_slice(bytes).context(CATALOG)?;
        ensure!(catalog.version == 1, "unknown catalog version");
        let mut paths = AssetCatalog::default();
        let mut folded = HashSet::new();
        let mut ids = HashSet::from([0, 1]);
        let mut reserve = |s: &str| -> Result<()> {
            ensure!(
                s == s.to_ascii_lowercase() && ids.insert(identifier(s)?),
                "duplicate, reserved or noncanonical GUID {s}"
            );
            Ok(())
        };
        for model in &catalog.models {
            reserve(&model.guid)?;
            paths.set_path(AssetGuid::from_u128(identifier(&model.guid)?), &model.path)?;
            ensure!(
                folded.insert(model.path.to_lowercase())
                    && (model.path.ends_with(".gltf") || model.path.ends_with(".glb")),
                "invalid or conflicting model path {}",
                model.path
            );
            ensure!(
                model.importer == IMPORTER && (1..=64).contains(&model.parts.len()),
                "unsupported importer or part count"
            );
            for key in model.dependencies.keys() {
                ensure!(
                    asset_key(Path::new(key))? == *key && key.ends_with(".bin"),
                    "invalid buffer path {key}"
                );
            }
            for digest in model.dependencies.values().chain([&model.digest]) {
                ensure!(
                    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
                    "invalid asset digest"
                );
            }
            let mut names = HashSet::new();
            for part in &model.parts {
                reserve(&part.guid)?;
                ensure!(
                    part.parent.as_ref().is_none_or(|p| names.contains(p))
                        && !part.name.trim().is_empty()
                        && part.name.len() <= 256
                        && !part.name.chars().any(char::is_control)
                        && names.insert(&part.name),
                    "missing parent or ambiguous part {}",
                    part.name
                );
                ensure!(
                    part.translation
                        .iter()
                        .chain(&part.rotation_degrees)
                        .all(|x| x.is_finite())
                        && part.scale.iter().all(|x| x.is_finite() && *x > 0.)
                        && part.base_color.iter().all(|x| (0.0..=1.).contains(x)),
                    "invalid TRS or color for {}",
                    part.name
                );
                ensure!(
                    !part.indices.is_empty()
                        && part.indices.len().is_multiple_of(3)
                        && part
                            .indices
                            .iter()
                            .all(|i| (*i as usize) < part.vertices.len())
                        && part.vertices.iter().all(|v| v.iter().all(|x| x.is_finite())
                            && ((v[3] * v[3] + v[4] * v[4] + v[5] * v[5]) - 1.).abs() < 0.002),
                    "invalid triangles or normals for {}",
                    part.name
                );
            }
        }
        Ok(catalog)
    }

    /// 將用到的子資產轉為共享幾何及材質，保留場景材質覆寫流程。
    pub(super) fn resolve(
        self,
        nodes: &[Node],
        library: &mut Vec<(AssetGuid, MaterialFile)>,
        meshes: &mut HashMap<u128, Arc<MeshAsset>>,
    ) -> Result<()> {
        let mut needed: HashSet<_> = nodes.iter().map(|n| n.mesh).filter(|id| *id != 1).collect();
        let materials: HashSet<_> = library.iter().map(|(id, _)| *id).collect();
        for p in self.models.into_iter().flat_map(|model| model.parts) {
            let id = identifier(&p.guid)?;
            let guid = AssetGuid::from_u128(id);
            ensure!(!materials.contains(&guid), "ambiguous material {}", p.guid);
            if needed.remove(&id) {
                let vertices = p
                    .vertices
                    .into_iter()
                    .map(|[x, y, z, nx, ny, nz, u, v]| Vertex {
                        position: [x, y, z],
                        normal: [nx, ny, nz],
                        uv: [u, v],
                    })
                    .collect();
                meshes.insert(
                    id,
                    Arc::new(MeshAsset {
                        key: AssetKey {
                            id,
                            revision: next_revision(),
                        },
                        vertices,
                        indices: p.indices.into(),
                    }),
                );
            }
            library.push((
                guid,
                MaterialFile {
                    id: p.guid,
                    base_color: p.base_color,
                    uv_scale: None,
                    texture: None,
                    transparent: false,
                    alpha_cutoff: None,
                    linear_filter: false,
                    smooth_minification: false,
                    mipmaps: false,
                    unlit: p.unlit,
                    no_outline: false,
                },
            ));
        }
        if let Some(id) = needed.iter().next() {
            anyhow::bail!("missing model part {id:032x} in {CATALOG}")
        }
        Ok(())
    }
}
