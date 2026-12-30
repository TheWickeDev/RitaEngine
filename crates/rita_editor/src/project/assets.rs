//! 專案模型登錄、工作票據及整批發布。來源和場景原稿都不由匯入器改寫。
mod import;
use super::*;
use commands::{EditorCommand, Transaction};
use rita_core::scene_asset::models::{CATALOG, Catalog, IMPORTER, MAX_CATALOG, Model, Part};
use serde_json::{Value, json};

pub struct Assets {
    pub catalog: Catalog,
    pub(super) base: Option<String>,
    pub warnings: Vec<String>,
    pending: Option<String>,
}

pub struct Job {
    token: String,
    root: PathBuf,
    previous: BTreeMap<String, String>,
    model: Model,
}
pub struct Candidate {
    token: String,
    model: Model,
}

/// 以獨立亂數識別新來源、子資產、場景實例和單次工作，不由路徑推算。
fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// 對原始位元組求摘要，與場景依賴使用相同格式。
fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_string()
}

/// 回讀登錄檔，只有檔案不存在才能視為首次建立。
fn disk(root: &Path) -> Result<Option<Vec<u8>>> {
    if !root.join(CATALOG).try_exists()? {
        return Ok(None);
    }
    Ok(Some(read(&resolve(root, CATALOG)?, MAX_CATALOG as u64)?))
}

/// 匯入前後、重開專案時逐一檢查來源與外部依賴，診斷包含原鍵。
fn verify_model(root: &Path, model: &Model) -> Result<()> {
    ensure!(model.importer == IMPORTER, "stale importer version");
    for (path, expected) in std::iter::once((&model.path, &model.digest)).chain(&model.dependencies)
    {
        let bytes = read(&resolve(root, path)?, 16 << 20)?;
        ensure!(&digest(&bytes) == expected, "changed asset {path}");
    }
    Ok(())
}

impl Assets {
    /// 重建瀏覽資料，保留缺檔來源的最後良好快照和受影響的場景節點。
    pub(super) fn open(root: &Path, edit: &EditWorld) -> Result<Self> {
        let bytes = disk(root)?;
        let catalog = match &bytes {
            Some(data) => Catalog::decode(data)?,
            None => Catalog {
                version: 1,
                models: vec![],
            },
        };
        let mut warnings = vec![];
        for m in &catalog.models {
            if let Err(e) = verify_model(root, m) {
                let affected: Vec<_> = edit
                    .nodes
                    .iter()
                    .filter(|n| {
                        m.parts.iter().any(|p| {
                            p.guid == format!("{:032x}", n.object.mesh.key.id)
                                || p.guid == format!("{:032x}", n.object.material.key.id)
                        })
                    })
                    .map(|n| format!("{:032x}", n.object.id))
                    .collect();
                warnings.push(format!(
                    "{} {}: {e:#}, nodes {affected:?}, using last good model",
                    m.guid, m.path
                ));
            }
        }
        Ok(Self {
            catalog,
            base: bytes.as_deref().map(digest),
            warnings,
            pending: None,
        })
    }

    /// CLI 瀏覽僅輸出來源、依賴、身分及階層，不傾印頂點。
    pub fn listing(&self) -> Value {
        let models: Vec<_> = self
            .catalog
            .models
            .iter()
            .map(|m| {
                let parts:Vec<_>=m.parts.iter().map(|p|json!({
                "name":p.name, "guid":p.guid, "parent":p.parent, "triangles":p.indices.len()/3
            })).collect();
                json!({
                    "guid":m.guid, "path":m.path, "digest":m.digest,
                    "dependencies":m.dependencies, "importer":m.importer, "parts":parts
                })
            })
            .collect();
        json!({"models":models,"warnings":self.warnings})
    }
}

impl Job {
    /// 工作端使用自有資料建立候選。第三方解析器對異常檔案的 panic 也不得進入發布階段。
    pub fn run(mut self) -> Result<Candidate> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            import::parse(&self.root, &mut self.model, &self.previous)
        }))
        .map_err(|_| anyhow::anyhow!("malformed glTF rejected"))??;
        Ok(Candidate {
            token: self.token,
            model: self.model,
        })
    }
}

impl Project {
    /// 同鍵換版、異鍵複製，僅明示來源 GUID 時搬移。單專案新票取代舊票。
    pub fn begin_import(&mut self, path: &str, relink: Option<&str>) -> Result<Job> {
        ensure!(
            path.ends_with(".gltf") || path.ends_with(".glb"),
            "expected .gltf or .glb"
        );
        let root = resolve(self.path.parent().unwrap(), &self.settings.assets)?;
        resolve(&root, path)?;
        let models = &self.assets.catalog.models;
        let existing = models.iter().find(|m| m.path.eq_ignore_ascii_case(path));
        let old = if let Some(id) = relink {
            let old = models
                .iter()
                .find(|m| m.guid == id)
                .context("unknown relink GUID")?;
            ensure!(
                existing.is_none_or(|m| m.guid == id),
                "destination already registered"
            );
            Some(old)
        } else {
            ensure!(
                existing.is_none_or(|m| m.path == path),
                "case collision, use explicit relink"
            );
            existing
        };
        let model = Model {
            guid: old.map_or_else(new_id, |m| m.guid.clone()),
            path: path.into(),
            importer: IMPORTER,
            digest: String::new(),
            dependencies: BTreeMap::new(),
            parts: vec![],
        };
        let previous = old
            .into_iter()
            .flat_map(|m| &m.parts)
            .map(|p| (p.name.clone(), p.guid.clone()))
            .collect();
        let token = new_id();
        self.assets.pending = Some(token.clone());
        Ok(Job {
            token,
            root,
            previous,
            model,
        })
    }

    /// 核對票據，暫存完整候選並重建目前場景，持鎖比對輸入後同目錄原子替換。
    pub fn publish(&mut self, candidate: Candidate) -> Result<()> {
        ensure!(
            self.assets.pending.as_ref() == Some(&candidate.token),
            "stale or cancelled import job"
        );
        self.assets.pending = None;
        let root = resolve(self.path.parent().unwrap(), &self.settings.assets)?;
        let model = candidate.model;
        let mut catalog = self.assets.catalog.clone();
        catalog.models.retain(|m| m.guid != model.guid);
        catalog.models.push(model);
        let data = serde_json::to_vec(&catalog)?;
        let catalog = Catalog::decode(&data)?;
        let model = catalog.models.last().unwrap();
        let hash = digest(&data);
        let mut inputs = self.inputs.clone();
        inputs.insert(CATALOG.into(), hash.clone());
        let mut files = self.files.clone();
        let edit = project_scene(&root, &self.document, &mut inputs, &mut files, Some(&data))?;
        let source = commands::fingerprint(&inputs, &self.document.encode()?)?;
        let revision = self
            .snapshot()
            .revision
            .checked_add(1)
            .context("revision exhausted")?;
        let warnings = self
            .assets
            .warnings
            .iter()
            .filter(|s| !s.starts_with(&model.guid))
            .cloned()
            .collect();
        let mut tmp = tempfile::NamedTempFile::new_in(&root)?;
        tmp.write_all(&data)?;
        tmp.as_file().sync_all()?;
        let lock = fs::File::options()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(root.join(".rita-import.lock"))?;
        lock.try_lock().context("another import publishing")?;
        ensure!(
            disk(&root)?.as_deref().map(digest) == self.assets.base,
            "catalog changed, reopen project"
        );
        self.verify_inputs(&root, &self.inputs)?;
        verify_model(&root, model)?;
        tmp.persist(root.join(CATALOG))?;
        self.assets = Assets {
            catalog,
            base: Some(hash.clone()),
            warnings,
            pending: None,
        };
        self.inputs = inputs;
        self.files = files;
        self.edit = edit;
        self.journal.rebind(source, revision, &hash);
        self.diagnostics = scene_diagnostics(
            &self.registry,
            &self.settings,
            &self.document,
            &self.assets,
            &self.inputs,
        );
        Ok(())
    }

    /// 將完整模型或指定子網格指派轉為單次可復原的穩定 ID 交易。
    pub fn model_transaction(&self, guid: &str, target: Option<u128>) -> Result<Transaction> {
        let mut commands = vec![];
        if let Some(id) = target {
            ensure!(
                self.assets
                    .catalog
                    .models
                    .iter()
                    .flat_map(|m| &m.parts)
                    .any(|p| p.guid == guid),
                "unknown part"
            );
            commands.push(EditorCommand {
                target: format!("{id:032x}"),
                component: "rita.hierarchy".into(),
                field: "assign".into(),
                value: json!({"mesh":guid,"material":guid}),
            });
        } else {
            let model = self
                .assets
                .catalog
                .models
                .iter()
                .find(|m| m.guid == guid)
                .context("unknown model")?;
            // 模板必須維持單根，匯入模型的頂層 TRS 相對於既有模板根。
            let anchor = if self.document.kind() == rita_core::scene_asset::document::Kind::Template
            {
                let root = self
                    .edit
                    .nodes
                    .iter()
                    .find(|node| node.parent.is_none())
                    .context("missing template root")?;
                Some(format!("{:032x}", root.object.id))
            } else {
                None
            };
            let mut ids = BTreeMap::<String, String>::new();
            for p in &model.parts {
                let id = new_id();
                let parent = p
                    .parent
                    .as_ref()
                    .map(|name| &ids[name])
                    .or(anchor.as_ref())
                    .cloned();
                ids.insert(p.name.clone(), id.clone());
                commands.push(EditorCommand {
                    target: id,
                    component: "rita.hierarchy".into(),
                    field: "create".into(),
                    value: json!({
                        "parent":parent, "material":p.guid, "mesh":p.guid,
                        "translation":p.translation, "rotation_degrees":p.rotation_degrees,
                        "scale":p.scale, "layers":self.settings.layers
                    }),
                });
            }
        }
        Ok(Transaction {
            transaction_id: new_id(),
            source: self.snapshot().source.into(),
            expected_revision: self.snapshot().revision,
            commands,
        })
    }
}

#[cfg(test)]
mod tests;
