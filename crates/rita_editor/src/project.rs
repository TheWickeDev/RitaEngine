//! Validated .rita workspace, with all authoring paths rooted in the chosen manifest.
pub mod assets;
pub mod commands;
pub mod play;
pub mod prefab;
use rita_core::scene_asset::models::{CATALOG, MAX_CATALOG};
pub mod session;
use anyhow::{Context, Result, ensure};
use rita_core::scene_asset::document::inspector::{CameraSettings, Group, Registry, Rule};
use rita_core::scene_asset::document::{EditWorld, MAX_BYTES, Repair, SceneDocument};
use rita_core::{identity::SceneEntityId, scene::find_entity};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub name: String,
    pub assets: String,
    pub scene: String,
    pub backend: String,
    pub resolution: [u32; 2],
    pub layers: u32,
    pub camera: CameraSettings,
    #[serde(default)]
    labels: BTreeMap<String, String>,
}

/// 範例專案以明確版本註冊作者資料，不將範例邏輯加入 Player。
#[derive(Deserialize, Serialize, bevy_reflect::Reflect)]
#[serde(deny_unknown_fields)]
struct Gate {
    opening: f32,
    label: String,
}

pub struct Project {
    pub assets: assets::Assets,
    pub path: PathBuf,
    pub settings: Settings,
    registry: Registry,
    document: SceneDocument,
    diagnostics: Vec<String>,
    edit: EditWorld,
    inputs: BTreeMap<String, String>,
    journal: commands::Journal,
    pub files: Vec<(String, usize)>,
    pub backend: String,
}

/// Resolve the bundled development workspace independently of the caller's working directory.
pub fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rita_demo/Station.rita")
}

/// Require existing, correctly cased components and reject escapes through directory junctions.
fn resolve(root: &Path, key: &str) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for segment in key.split('/') {
        ensure!(
            !segment.is_empty()
                && !matches!(segment, "." | "..")
                && !segment.contains(['\\', ':', '\0'])
                && !segment.ends_with([' ', '.']),
            "expected portable relative path: {key:?}"
        );
        let mut found = false;
        for item in fs::read_dir(&path)? {
            if item?.file_name() == segment {
                found = true;
                break;
            }
        }
        ensure!(found, "missing or incorrectly cased: {key}");
        path = path.join(segment).canonicalize()?;
        ensure!(path.starts_with(root), "path escapes root: {key}");
    }
    Ok(path)
}

/// Bound reads even if the selected file grows while it is being loaded.
fn read(path: &Path, max: u64) -> Result<Vec<u8>> {
    ensure!(path.is_file(), "not a file: {}", path.display());
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(max + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= max,
        "file exceeds {max} bytes: {}",
        path.display()
    );
    Ok(bytes)
}

/// 由資產根讀取有界依賴，場景、貼圖與材質各有大小上限。
fn asset_bytes(root: &Path, key: &str) -> Result<Vec<u8>> {
    let limit = if key == CATALOG {
        MAX_CATALOG as u64
    } else if key.ends_with(".png") {
        16 << 20
    } else if key.ends_with(".scene") {
        MAX_BYTES as u64
    } else {
        1 << 20
    };
    read(&resolve(root, key)?, limit)
}

/// 依同一規則重建候選，記錄實際用到的來源並拒絕已知輸入於重建中改變。
fn project_scene(
    root: &Path,
    document: &SceneDocument,
    inputs: &mut BTreeMap<String, String>,
    files: &mut Vec<(String, usize)>,
    staged: Option<&[u8]>,
) -> Result<EditWorld> {
    let deps = Mutex::new(BTreeMap::new());
    let edit = pollster::block_on(document.rebuild(
        |key| {
            let data = match staged {
                Some(bytes) if key == CATALOG => bytes.to_vec(),
                _ => asset_bytes(root, key)?,
            };
            let digest = blake3::hash(&data).to_string();
            if let Some(original) = inputs.get(key) {
                ensure!(original == &digest, "external change: {key}");
            }
            deps.lock()
                .unwrap()
                .insert(key.to_owned(), (data.len(), digest));
            Ok(data)
        },
        4096,
    ))?;
    files.truncate(1);
    for (key, (len, digest)) in deps.into_inner().unwrap() {
        inputs.insert(key.clone(), digest);
        files.push((key, len));
    }
    prefab::track(root, document, inputs, files)?;
    Ok(edit)
}

/// 另存後舊入口的標籤可能仍指向已刪節點。保留有效的顯示提示並列出過期 ID。
fn scene_diagnostics(
    registry: &Registry,
    settings: &Settings,
    doc: &SceneDocument,
    assets: &assets::Assets,
    inputs: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut messages = registry.diagnostics(doc);
    messages.extend(assets.warnings.iter().cloned());
    for p in doc.prefabs() {
        if inputs.get(&p.source) != Some(&p.digest) {
            messages.push(format!("Prefab {} source changed or missing: {}. Preserved {} overrides. Inspect --prefabs before refresh.",p.root,p.source,p.overrides.len()));
        }
    }
    let ids: std::collections::HashSet<_> =
        doc.entity_ids().map(|id| format!("{id:032x}")).collect();
    for key in settings.labels.keys().filter(|key| !ids.contains(*key)) {
        messages.push(format!("Ignored unused project label {key}"));
    }
    messages
}

impl Project {
    /// 從同一快照的節點和已解出材質取得可編輯群組。
    pub fn inspect(&self, id: u128) -> Result<Vec<Group>> {
        let node = self
            .edit
            .nodes
            .iter()
            .find(|n| n.object.id == id)
            .context("missing selection")?;
        self.registry.inspect(
            &self.document,
            id,
            &node.object.material,
            &self.settings.camera,
        )
    }

    /// 一般開啟只讀取檔案，絕不就地遷移。
    pub fn open(path: &Path, override_backend: Option<&str>) -> Result<Self> {
        Self::stage(path, override_backend, &[])
    }

    /// 在獨立候選原稿套用指定引用修復，驗證所有相依資源及標籤後才交付。
    pub fn stage(path: &Path, override_backend: Option<&str>, repairs: &[Repair]) -> Result<Self> {
        ensure!(
            path.extension().is_some_and(|ext| ext == "rita"),
            "choose a .rita project"
        );
        let path = path
            .canonicalize()
            .with_context(|| format!("open {}", path.display()))?;
        let manifest = read(&path, 64 << 10)?;
        let settings: Settings =
            serde_json::from_slice(&manifest).context("invalid project JSON")?;
        let s = &settings;
        ensure!(s.version == 1, "unsupported project version {}", s.version);
        let valid_label = |label: &str| {
            !label.trim().is_empty()
                && label.chars().count() <= 64
                && !label.chars().any(char::is_control)
        };
        ensure!(
            valid_label(&s.name) && s.labels.values().all(|v| valid_label(v)),
            "invalid project or node label"
        );
        ensure!(
            s.layers != 0 && matches!(s.resolution, [320, 180] | [640, 360]),
            "invalid layer mask or preview resolution"
        );
        s.camera.validate()?;
        let mut registry = Registry::builtins()?;
        registry.register::<Gate>(
            "sample.gate",
            3,
            &[("opening", Rule::Range(0., 1.)), ("label", Rule::ReadOnly)],
        )?;
        rita_render_wgpu::resolve_backend(&s.backend)?;
        let backend = override_backend.unwrap_or(&s.backend).to_owned();
        rita_render_wgpu::resolve_backend(&backend)?;
        let root = resolve(path.parent().context("missing project root")?, &s.assets)?;
        ensure!(
            root.is_dir() && s.scene.ends_with(".scene"),
            "expected assets directory and .scene entry"
        );
        let bytes = read(&resolve(&root, &s.scene)?, MAX_BYTES as u64)?;
        let document = SceneDocument::decode(&bytes, repairs)
            .with_context(|| format!("decoding {}", s.scene))?;
        let mut inputs = BTreeMap::from([
            (String::new(), blake3::hash(&manifest).to_string()),
            (s.scene.clone(), blake3::hash(&bytes).to_string()),
        ]);
        let mut files = vec![(s.scene.clone(), bytes.len())];
        let edit = project_scene(&root, &document, &mut inputs, &mut files, None)
            .with_context(|| format!("loading {}", s.scene))?;
        for id in s.labels.keys() {
            ensure!(
                id.len() == 32
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
                "invalid label ID {id}"
            );
            if document.source_version == 1 {
                ensure!(
                    edit.nodes
                        .iter()
                        .any(|n| format!("{:032x}", n.object.id) == *id),
                    "unknown label ID {id}"
                );
            }
        }
        let assets = assets::Assets::open(&root, &edit)?;
        if let Some(hash) = &assets.base {
            ensure!(
                inputs.get(CATALOG).is_none_or(|v| v == hash),
                "catalog changed during load"
            );
            inputs.insert(CATALOG.into(), hash.clone());
        } else {
            ensure!(
                !inputs.contains_key(CATALOG),
                "catalog disappeared during load"
            )
        }
        let diagnostics = scene_diagnostics(&registry, s, &document, &assets, &inputs);
        let journal = commands::Journal::new(&document, &inputs, s.labels.keys())?;
        Ok(Self {
            path,
            assets,
            settings,
            document,
            registry,
            diagnostics,
            edit,
            inputs,
            journal,
            files,
            backend,
        })
    }

    /// 在來源旁以新檔名發布已驗證的 v2 原稿，不覆寫專案、原稿或既有輸出。
    pub fn save_as(&self, name: &str) -> Result<PathBuf> {
        self.write_document(name, &self.document)
    }

    /// 驗證已知輸入後只建立同目錄的新場景，不覆寫任何作者檔案。
    fn write_document(&self, name: &str, doc: &SceneDocument) -> Result<PathBuf> {
        ensure!(
            name.ends_with(".scene") && name.len() > 6 && !name.contains(['/', '\\', ':', '\0']),
            "expected sibling filename ending in .scene"
        );
        let root = resolve(
            self.path.parent().context("missing project root")?,
            &self.settings.assets,
        )?;
        self.verify_inputs(&root, &self.inputs)?;
        let dir = match self.settings.scene.rsplit_once('/') {
            Some((dir, _)) => resolve(&root, dir)?,
            None => root,
        };
        let path = dir.join(name);
        let bytes = doc.encode()?;
        let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(&path)
            .with_context(|| format!("cannot create {}", path.display()))?;
        Ok(path)
    }

    /// Show optional editor labels without changing the stable scene or material identifiers.
    pub fn label(&self, index: usize) -> String {
        let key = format!("{:032x}", self.edit.nodes[index].object.id);
        self.settings.labels.get(&key).cloned().unwrap_or_else(|| {
            let id = self.edit.nodes[index].object.mesh.key.id;
            let label = self
                .assets
                .catalog
                .models
                .iter()
                .flat_map(|m| &m.parts)
                .find(|p| p.guid == format!("{id:032x}"))
                .map_or("Cube", |p| p.name.as_str());
            format!("{label} · {}", &key[24..])
        })
    }

    /// Report the exact project inputs and counts for headless checks and GUI acceptance.
    pub fn summary(&self) -> serde_json::Value {
        let indexed = self
            .edit
            .nodes
            .iter()
            .filter(|n| {
                find_entity(self.edit.world(), SceneEntityId::from_u128(n.object.id)).is_some()
            })
            .count();
        serde_json::json!({
            "revision":self.snapshot().revision,"history_depth":self.snapshot().history_depth,"redo_depth":self.snapshot().redo_depth,"source":self.snapshot().source,
            "source_version":self.document.source_version, "schema":2,
            "kind":self.document.kind(), "diagnostics":self.diagnostics,
            "edit_entities":indexed, "name":self.settings.name,
            "scene":self.settings.scene, "assets":self.settings.assets,
            "backend":self.backend, "resolution":self.settings.resolution,
            "nodes":self.edit.nodes.len(),
            "visible":self.edit.nodes.iter().filter(|n|n.layers & self.settings.layers!=0).count(),
            "files":self.files
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Create a movable, Unicode-named workspace with nested scene, library and texture keys.
    pub(crate) fn fixture() -> Result<(tempfile::TempDir, PathBuf)> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("場景 01");
        let assets = root.join("content/world");
        fs::create_dir_all(&assets)?;
        let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(example())?)?;
        doc["name"] = "Nested".into();
        doc["assets"] = "content".into();
        doc["scene"] = "world/start.scene".into();
        doc["resolution"] = serde_json::json!([640, 360]);
        doc["labels"] = serde_json::json!({});
        let file = root.join("demo.rita");
        fs::write(&file, doc.to_string())?;
        let material = "20000000000000000000000000000001";
        let parent = "10000000000000000000000000000001";
        let scene = serde_json::json!({"version":1,"materials":"world/library.material","nodes":[
            {"id":"10000000000000000000000000000002","mesh":"cube","parent":parent,"material":material,"translation":[0,2,0],"scale":[1,1,1],"layers":2},
            {"id":parent,"mesh":"cube","material":material,"translation":[3,0,0],"scale":[2,2,2],"layers":1}
        ]});
        fs::write(assets.join("start.scene"), scene.to_string())?;
        let materials = serde_json::json!({"version":1,"materials":[{"id":material,"base_color":[1,1,1,1],"texture":"world/tiles.png"}]});
        fs::write(assets.join("library.material"), materials.to_string())?;
        fs::copy(
            example().parent().unwrap().join("assets/tiles.png"),
            assets.join("tiles.png"),
        )?;
        Ok((tmp, file))
    }

    /// Loading, moving and reopening must preserve identifiers, world pose and original bytes.
    #[test]
    fn movable_project() -> Result<()> {
        let (tmp, file) = fixture()?;
        let original = fs::read(&file)?;
        let first = Project::open(&file, Some("dx12"))?;
        assert_eq!(first.backend, "dx12");
        assert_eq!(first.settings.resolution, [640, 360]);
        assert_eq!(first.edit.nodes.len(), 2);
        assert_eq!(first.files.len(), 3);
        assert_eq!(&first.edit.nodes[1].object.model[12..15], &[3., 4., 0.]);
        assert_eq!(first.summary()["visible"], 1);
        let moved = tmp.path().join("moved");
        fs::rename(file.parent().unwrap(), &moved)?;
        let path = moved.join("demo.rita");
        let second = Project::open(&path, None)?;
        assert_eq!(second.backend, "vulkan");
        assert_eq!(
            first.edit.nodes[1].object.id,
            second.edit.nodes[1].object.id
        );
        assert_eq!(fs::read(path)?, original);
        Ok(())
    }

    /// Reject traversal, Windows path prefixes, incorrect case, invalid settings and missing assets.
    #[test]
    fn reject_invalid_inputs() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let source: serde_json::Value = serde_json::from_slice(&fs::read(&file)?)?;
        for key in [
            "../content",
            "/content",
            "C:/content",
            "content/.",
            r"content\world",
            "content//world",
            "Content",
            "content:stream",
            "content.",
        ] {
            assert!(resolve(file.parent().unwrap(), key).is_err(), "{key}");
        }
        for (field, value) in [
            ("version", serde_json::json!(2)),
            ("resolution", serde_json::json!([321, 180])),
            ("scene", "world/Start.scene".into()),
            ("backend", "metal".into()),
            ("name", " ".into()),
            ("layers", 0.into()),
            ("extra", true.into()),
        ] {
            let mut doc = source.clone();
            doc[field] = value;
            fs::write(&file, doc.to_string())?;
            assert!(Project::open(&file, None).is_err(), "{field}");
        }
        fs::write(&file, source.to_string())?;
        let texture = file.parent().unwrap().join("content/world/tiles.png");
        fs::rename(&texture, texture.with_extension("missing"))?;
        let failure = Project::open(&file, None)
            .err()
            .context("missing texture was accepted")?;
        assert!(format!("{failure:#}").contains("tiles.png"));
        fs::write(&file, vec![b' '; 65537])?;
        assert!(Project::open(&file, None).is_err());
        Ok(())
    }

    /// 用完整 Station 驗證每一筆遷移資料及兩次獨立 ECS 投影。
    #[test]
    fn station_migration() -> Result<()> {
        let first = Project::open(&example(), None)?;
        let original: serde_json::Value = serde_json::from_slice(&fs::read(
            first.path.parent().unwrap().join("assets/pixel.scene"),
        )?)?;
        let bytes = first.document.encode()?;
        let saved: serde_json::Value = serde_json::from_slice(&bytes)?;
        assert_eq!(saved["version"], 2);
        assert_eq!(first.summary()["edit_entities"], 235);
        assert_eq!(saved["materials"], original["materials"]);
        assert_eq!(saved["nodes"].as_array().unwrap().len(), 235);
        for (before, after) in original["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .zip(saved["nodes"].as_array().unwrap())
        {
            for key in ["id", "parent"] {
                assert_eq!(after[key], before[key]);
            }
            for key in ["material", "mesh", "layers"] {
                assert_eq!(after["components"][1]["data"][key], before[key]);
            }
        }
        let reloaded = SceneDocument::decode(&bytes, &[])?;
        assert_eq!(reloaded.encode()?, bytes);
        let root = first.path.parent().unwrap().join("assets");
        let second =
            pollster::block_on(reloaded.rebuild(|key| Ok(fs::read(resolve(&root, key)?)?), 4096))?;
        assert_ne!(first.edit.world().id(), second.world().id());
        assert_eq!(first.edit.profile, second.profile);
        assert_eq!(second.nodes.len(), first.edit.nodes.len());
        for (a, b) in first.edit.nodes.iter().zip(second.nodes.iter()) {
            assert_eq!(
                (a.object.id, a.object.model, a.local, a.parent, a.layers),
                (b.object.id, b.object.model, b.local, b.parent, b.layers)
            );
            assert!(find_entity(second.world(), SceneEntityId::from_u128(a.object.id)).is_some());
        }
        Ok(())
    }

    /// 在巢狀目錄修復三種斷鏈並另存，拒絕越界、覆寫、錯誤替代和循環。
    #[test]
    fn repair_save_reopen() -> Result<()> {
        use rita_core::identity::AssetGuid;
        let (_tmp, file) = fixture()?;
        let source = file.parent().unwrap().join("content/world/start.scene");
        let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&source)?)?;
        doc["nodes"][0]["parent"] = format!("{:032x}", 10).into();
        for n in doc["nodes"].as_array_mut().unwrap() {
            n["material"] = format!("{:032x}", 11).into();
        }
        doc["materials"] = "lost.material".into();
        let original = serde_json::to_vec(&doc)?;
        fs::write(&source, &original)?;
        let parent = SceneEntityId::from_u128(0x10000000000000000000000000000001);
        let child = SceneEntityId::from_u128(0x10000000000000000000000000000002);
        let material = AssetGuid::from_u128(0x20000000000000000000000000000001);
        let mut fixes = [
            Repair::Parent(SceneEntityId::from_u128(10), parent),
            Repair::Library("world/library.material".into()),
            Repair::Material(AssetGuid::from_u128(11), material),
        ];
        let missing = Project::open(&file, None)
            .err()
            .context("expected missing parent")?;
        assert!(format!("{missing:#}").contains(
            "node 10000000000000000000000000000002: missing parent 0000000000000000000000000000000a"
        ));
        for count in 1..3 {
            assert!(Project::stage(&file, None, &fixes[..count]).is_err());
        }
        let project = Project::stage(&file, None, &fixes)?;
        fixes[0] = Repair::Parent(SceneEntityId::from_u128(10), child);
        assert!(Project::stage(&file, None, &fixes).is_err());
        fixes[0] = Repair::Parent(SceneEntityId::from_u128(99), parent);
        assert!(Project::stage(&file, None, &fixes).is_err());
        for name in ["../copy.scene", "C:foo.scene", "a.rita", "start.scene"] {
            assert!(project.save_as(name).is_err());
        }
        let copy = project.save_as("copy.scene")?;
        assert!(project.save_as("copy.scene").is_err());
        assert_eq!(fs::read(&source)?, original);
        let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&file)?)?;
        manifest["scene"] = "world/copy.scene".into();
        fs::write(&file, manifest.to_string())?;
        let second = Project::open(&file, None)?;
        assert_eq!(second.document.source_version, 2);
        assert_eq!(second.edit.nodes[1].parent, Some(parent));
        assert_eq!(second.document.encode()?, fs::read(copy)?);
        assert_eq!(&second.edit.nodes[1].object.model[12..15], &[3., 4., 0.]);
        Ok(())
    }
}
