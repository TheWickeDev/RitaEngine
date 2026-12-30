//! Editor 的 Prefab 來源檢查與提案。所有原稿變更仍由 Project.transact 發布。
use super::*;
use commands::{EditorCommand, Transaction, derived_id};
use rita_core::scene_asset::document::prefab::Request;
use serde_json::{Value, json};
use uuid::Uuid;

pub(super) const MISSING: &str = "missing-prefab";

/// 記錄首次觀察的來源摘要，即使來源消失仍允許開啟上次展開資料供修復。
pub(super) fn track(
    root: &Path,
    doc: &SceneDocument,
    inputs: &mut BTreeMap<String, String>,
    files: &mut Vec<(String, usize)>,
) -> Result<()> {
    doc.check_mapping(derived_id)?;
    let mut seen = std::collections::HashSet::new();
    for p in doc.prefabs() {
        if !seen.insert(&p.source) {
            continue;
        }
        ensure!(files[0].0 != p.source, "cyclic prefab source");
        if let Ok(bytes) = asset_bytes(root, &p.source) {
            inputs
                .entry(p.source.clone())
                .or_insert_with(|| blake3::hash(&bytes).to_string());
            files.push((p.source.clone(), bytes.len()));
        } else {
            inputs
                .entry(p.source.clone())
                .or_insert_with(|| MISSING.into());
        }
    }
    Ok(())
}

/// 核對提案指定的來源位元組和入口，建立完整候選，絕不改寫來源檔。
pub(super) fn apply(
    root: &Path,
    entry: &str,
    doc: &SceneDocument,
    cmd: &EditorCommand,
    registry: &Registry,
    inputs: &mut BTreeMap<String, String>,
) -> Result<(SceneDocument, Value, Value)> {
    let request: Request = serde_json::from_value(cmd.value.clone())?;
    ensure!(
        request.source.ends_with(".scene") && request.source != entry,
        "invalid or cyclic prefab source"
    );
    let bytes = asset_bytes(root, &request.source)?;
    let hash = blake3::hash(&bytes).to_string();
    ensure!(
        hash == request.digest,
        "stale prefab proposal: {}",
        request.source
    );
    let source = SceneDocument::decode(&bytes, &[])?;
    inputs.insert(request.source.clone(), hash);
    doc.with_prefab(
        &cmd.target,
        &cmd.field,
        request,
        &source,
        registry,
        derived_id,
    )
}

impl Project {
    /// 視窗及 CLI 都先讀來源生成版本化命令，保留同一請求給預覽及提交。
    pub fn prefab_transaction(
        &self,
        path: &str,
        instance: Option<&str>,
        action: &str,
    ) -> Result<Transaction> {
        let root = resolve(self.path.parent().unwrap(), &self.settings.assets)?;
        ensure!(path.ends_with(".scene"), "expected template .scene");
        let hash = blake3::hash(&asset_bytes(&root, path)?).to_string();
        let target = instance
            .map(str::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().simple().to_string());
        Ok(Transaction {
            transaction_id: Uuid::new_v4().simple().to_string(),
            source: self.snapshot().source.into(),
            expected_revision: self.snapshot().revision,
            commands: vec![EditorCommand {
                target,
                component: "rita.prefab".into(),
                field: action.into(),
                value: json!({"source":path,"digest":hash}),
            }],
        })
    }

    /// 逐實例列出來源版本、可修復差異和換版診斷，不自動接受結構變更。
    pub fn prefab_status(&self) -> Value {
        let mut items = Vec::new();
        let original = serde_json::to_value(&self.document);
        for p in self.document.prefabs() {
            let mut current = None;
            let check = (|| -> Result<()> {
                let tx = self.prefab_transaction(&p.source, Some(&p.root), "refresh")?;
                let cmd = &tx.commands[0];
                current = cmd.value["digest"].as_str().map(str::to_owned);
                let root = resolve(self.path.parent().unwrap(), &self.settings.assets)?;
                let mut inputs = self.inputs.clone();
                let (doc, _, _) = apply(
                    &root,
                    &self.settings.scene,
                    &self.document,
                    cmd,
                    &self.registry,
                    &mut inputs,
                )?;
                // 已開啟的場景已驗證依賴，只有內容相同才允許移除連結。
                let next = serde_json::to_value(&doc)?;
                ensure!(
                    original.as_ref().is_ok_and(|v| *v == next),
                    "refresh required"
                );
                Ok(())
            })();
            items.push(json!({
                "instance":p, "current_digest":current,
                "issue":check.err().map(|e|format!("{e:#}"))
            }));
        }
        Value::Array(items)
    }

    /// 輸出與 Play 共用門檻，必須能從當前來源重建所有實例並保留相同原稿。
    pub(super) fn verify_prefabs(&self) -> Result<()> {
        for item in self.prefab_status().as_array().unwrap() {
            ensure!(
                item["issue"].is_null(),
                "unresolved prefab {}: {}",
                item["instance"]["root"],
                item["issue"]
            );
        }
        Ok(())
    }

    /// 另存新模板，或核對所有來源與重建結果後另存剝除作者連結的場景。
    pub fn save_prefab_output(&self, name: &str, template: bool) -> Result<PathBuf> {
        let doc = if template {
            self.document
                .as_template(Uuid::new_v4().simple().to_string())?
        } else {
            self.verify_prefabs()?;
            self.document.flattened()?
        };
        self.write_document(name, &doc)
    }
}

#[cfg(test)]
pub(crate) mod tests;
