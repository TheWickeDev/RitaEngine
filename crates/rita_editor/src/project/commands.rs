//! GPUI 與 CLI 共用的原稿交易。此模組不依賴 UI 型別，不交出可寫的 ECS。
mod history;
use super::{Project, asset_bytes, project_scene, read, resolve};
use anyhow::{Context, Result, ensure};
pub use history::Direction;
use history::Entry;
use rita_core::scene_asset::{PixelProfile, ScenePreviewNode, document::SceneDocument};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    path::Path,
};

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct EditorCommand {
    pub target: String,
    pub component: String,
    pub field: String,
    pub value: Value,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Transaction {
    pub transaction_id: String,
    pub source: String,
    pub expected_revision: u64,
    pub commands: Vec<EditorCommand>,
}

/// CLI 序列化原稿，視窗直接借用對應的渲染資料，不會複製或輸出 GPU 資源。
#[derive(Serialize)]
pub struct EditorSnapshot<'a> {
    pub source: &'a str,
    pub revision: u64,
    pub history_depth: usize,
    pub redo_depth: usize,
    pub scene: &'a SceneDocument,
    pub camera: &'a rita_core::scene_asset::document::inspector::CameraSettings,
    pub diagnostics: &'a [String],
    #[serde(skip)]
    pub nodes: &'a [ScenePreviewNode],
    #[serde(skip)]
    pub profile: &'a PixelProfile,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Change {
    target: String,
    component: String,
    field: String,
    before: Value,
    after: Value,
}

#[derive(Serialize, Debug)]
pub struct Receipt {
    pub transaction_id: String,
    pub committed: bool,
    pub expected_revision: u64,
    pub revision: u64,
    pub next_revision: u64,
    pub source: String,
    pub history_depth: usize,
    pub redo_depth: usize,
    pub changes: Vec<Change>,
}

pub(super) struct Journal {
    source: String,
    revision: u64,
    used: HashSet<String>,
    reserved: HashSet<u128>,
    history: VecDeque<Entry>,
    redo: Vec<Entry>,
}

/// 以排序後的來源清單及原稿內容辨識同版不同檔，排除路徑前綴和裝置狀態。
pub(super) fn fingerprint(inputs: &BTreeMap<String, String>, scene: &[u8]) -> Result<String> {
    let mut hash = blake3::Hasher::new();
    hash.update(&serde_json::to_vec(inputs)?);
    hash.update(scene);
    Ok(hash.finalize().to_string())
}

/// 以複本根和來源子 ID 的固定寬度大端編碼衍生可重現的節點 ID。
pub(crate) fn derived_id(root: u128, original: u128) -> u128 {
    let mut hash = blake3::Hasher::new();
    hash.update(b"rita.hierarchy.v1");
    hash.update(&root.to_be_bytes());
    hash.update(&original.to_be_bytes());
    u128::from_be_bytes(hash.finalize().as_bytes()[..16].try_into().unwrap())
}

impl Journal {
    /// 匯入更新來源而非編輯原稿。讓雙向歷史在下次重建時核對同一份已發布快照。
    pub(super) fn rebind(&mut self, source: String, revision: u64, hash: &str) {
        self.source = source;
        self.revision = revision;
        for entry in self.history.iter_mut().chain(&mut self.redo) {
            entry.inputs.insert(super::CATALOG.into(), hash.into());
        }
    }

    /// 新開專案的交易序號從零起算，內容指紋可由另一個程序重算。
    pub(super) fn new<'a>(
        doc: &SceneDocument,
        inputs: &BTreeMap<String, String>,
        labels: impl Iterator<Item = &'a String>,
    ) -> Result<Self> {
        let mut reserved: HashSet<_> = doc.entity_ids().collect();
        for key in labels {
            reserved.insert(u128::from_str_radix(key, 16)?);
        }
        Ok(Self {
            source: fingerprint(inputs, &doc.encode()?)?,
            revision: 0,
            reserved,
            used: HashSet::new(),
            history: VecDeque::new(),
            redo: Vec::new(),
        })
    }
}

impl Project {
    /// 在同一個借用期間取得一致的原稿、版本與唯讀預覽。
    pub fn snapshot(&self) -> EditorSnapshot<'_> {
        EditorSnapshot {
            source: &self.journal.source,
            revision: self.journal.revision,
            history_depth: self.journal.history.len(),
            redo_depth: self.journal.redo.len(),
            scene: &self.document,
            camera: self.document.camera(&self.settings.camera),
            diagnostics: &self.diagnostics,
            nodes: &self.edit.nodes,
            profile: &self.edit.profile,
        }
    }

    /// 重新核對所有已讀來源的內容，包括同長度變更或消失的檔案。
    pub(super) fn verify_inputs(
        &self,
        root: &Path,
        inputs: &BTreeMap<String, String>,
    ) -> Result<()> {
        for (key, expected) in inputs {
            let (label, bytes) = if key.is_empty() {
                (".rita", read(&self.path, 64 << 10))
            } else {
                (key.as_str(), asset_bytes(root, key))
            };
            if expected == super::prefab::MISSING && bytes.is_err() {
                continue;
            }
            let bytes =
                bytes.with_context(|| format!("external change: {label}, reload project"))?;
            ensure!(
                blake3::hash(&bytes).to_hex().as_str() == expected,
                "external change: {label}, reload project"
            );
        }
        Ok(())
    }

    /// 先依序驗證每個命令及其引用，預覽丟棄候選，提交則一次交換原稿、投影和一筆歷史。
    pub fn transact(&mut self, tx: &Transaction, commit: bool) -> Result<Receipt> {
        let id = &tx.transaction_id;
        ensure!(
            (1..=64).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
            "invalid transaction ID"
        );
        ensure!(
            (1..=64).contains(&tx.commands.len()),
            "expected 1 to 64 commands"
        );
        let revision = self.journal.revision;
        let next_revision = self
            .journal
            .next_revision(&tx.source, tx.expected_revision)?;
        ensure!(
            !self.journal.used.contains(id),
            "transaction {id} already committed"
        );
        let root = resolve(
            self.path.parent().context("missing project root")?,
            &self.settings.assets,
        )?;
        let mut inputs = self.inputs.clone();
        let mut files = self.files.clone();
        let mut candidate = None;
        let mut projection = None;
        let mut changes = Vec::new();
        let mut net = BTreeMap::new();
        let mut reserved = self.journal.reserved.clone();
        // 整棵模型只新增節點，沒有命令能遮蔽先前的壞參照，最後一次投影即可核對全部依賴。
        let creates_only = tx
            .commands
            .iter()
            .all(|c| c.component == "rita.hierarchy" && c.field == "create");
        let mut refreshed = HashSet::new();
        let mut structural = false;
        for (i, cmd) in tx.commands.iter().enumerate() {
            let context = || {
                format!(
                    "transaction {id} command[{i}] {} {}.{}",
                    cmd.target, cmd.component, cmd.field
                )
            };
            let current = candidate.as_ref().unwrap_or(&self.document);
            let tree = cmd.component == "rita.hierarchy";
            let prefab = cmd.component == "rita.prefab";
            let (doc, before, after) = if tree || prefab {
                structural = true;
                let result = if prefab {
                    let result = super::prefab::apply(
                        &root,
                        &self.settings.scene,
                        current,
                        cmd,
                        &self.registry,
                        &mut inputs,
                    )
                    .with_context(context)?;
                    refreshed.insert(result.2["source"].as_str().unwrap().to_owned());
                    result
                } else {
                    current
                        .with_hierarchy(&cmd.target, &cmd.field, &cmd.value, derived_id)
                        .with_context(context)?
                };
                let active: HashSet<_> = current.entity_ids().collect();
                for new in result.0.entity_ids().filter(|id| !active.contains(id)) {
                    ensure!(
                        reserved.insert(new),
                        "{}: reserved ID {new:032x}",
                        context()
                    );
                }
                result
            } else if cmd.component == "rita.camera" {
                ensure!(
                    cmd.target == "scene",
                    "{}: expected scene target",
                    context()
                );
                self.registry
                    .edit_view(current, &self.settings.camera, None, &cmd.field, &cmd.value)
                    .with_context(context)?
            } else if cmd.component == "rita.material" {
                let rebuilt;
                let edit = if i == 0 {
                    &self.edit
                } else {
                    rebuilt = project_scene(&root, current, &mut inputs, &mut files, None)
                        .with_context(context)?;
                    &rebuilt
                };
                let node = edit
                    .nodes
                    .iter()
                    .find(|n| {
                        format!("{:032x}", n.object.material.key.id)
                            .eq_ignore_ascii_case(&cmd.target)
                    })
                    .context("expected material GUID used by this scene")
                    .with_context(context)?;
                self.registry
                    .edit_view(
                        current,
                        &self.settings.camera,
                        Some(&node.object.material),
                        &cmd.field,
                        &cmd.value,
                    )
                    .with_context(context)?
            } else {
                self.registry
                    .edit_node(current, &cmd.target, &cmd.component, &cmd.field, &cmd.value)
                    .with_context(context)?
            };
            // 立即核對新增的材質依賴，避免後續刪除掩蓋壞引用。
            if prefab
                || cmd.field == "material"
                || (tree && !creates_only && matches!(cmd.field.as_str(), "create" | "assign"))
                || i + 1 == tx.commands.len()
            {
                projection = Some(
                    project_scene(&root, &doc, &mut inputs, &mut files, None)
                        .with_context(context)?,
                );
            }
            let key = (cmd.target.to_ascii_lowercase(), &cmd.component, &cmd.field);
            net.entry(key)
                .or_insert_with(|| (before.clone(), Value::Null))
                .1 = after.clone();
            changes.push(Change {
                target: cmd.target.clone(),
                component: cmd.component.clone(),
                field: cmd.field.clone(),
                before,
                after,
            });
            candidate = Some(doc);
        }
        let doc = candidate.context("empty transaction")?;
        let edit = projection.context("missing projection")?;
        let before = self.document.encode()?;
        let after = doc.encode()?;
        ensure!(
            if structural {
                before != after
            } else {
                net.values().any(|(old, new)| old != new)
            },
            "transaction has no net change"
        );
        let source = fingerprint(&inputs, &after)?;
        self.verify_inputs(&root, &inputs)?;
        if commit {
            let entry = Entry {
                id: id.clone(),
                document: std::mem::replace(&mut self.document, doc),
                inputs: std::mem::replace(&mut self.inputs, inputs),
            };
            self.journal.redo.clear();
            if self.journal.history.len() == history::LIMIT {
                self.journal.history.pop_front();
            }
            self.journal.history.push_back(entry);
            // 來源換版獨立於 Undo。棧內仍保留當時的差異與展開，回復後標明已過期。
            for key in refreshed {
                for entry in &mut self.journal.history {
                    if let Some(hash) = entry.inputs.get_mut(&key) {
                        hash.clone_from(&self.inputs[&key])
                    }
                }
            }
            self.journal.used.insert(id.clone());
            self.journal.revision = next_revision;
            self.journal.source = source;
            self.journal.reserved = reserved;
            self.diagnostics = super::scene_diagnostics(
                &self.registry,
                &self.settings,
                &self.document,
                &self.assets,
                &self.inputs,
            );
            self.files = files;
            self.edit = edit;
        }
        Ok(Receipt {
            transaction_id: id.clone(),
            committed: commit,
            expected_revision: revision,
            revision: self.journal.revision,
            next_revision,
            source: self.journal.source.clone(),
            history_depth: self.journal.history.len(),
            redo_depth: self.journal.redo.len(),
            changes,
        })
    }
}

/// 執行無視窗工具，快照直接序列化原稿以保留未知 JSON，提交需另存成功才輸出收據。
pub fn headless(project: &mut Project, request: Option<&Path>, output: Option<&str>) -> Result<()> {
    if let Some(path) = request {
        let tx: Transaction =
            serde_json::from_slice(&read(path, 256 << 10)?).context("invalid transaction JSON")?;
        let receipt = project.transact(&tx, output.is_some())?;
        if let Some(name) = output {
            project.save_as(name)?;
        }
        println!("{}", serde_json::to_string(&receipt)?);
    } else {
        println!("{}", serde_json::to_string(&project.snapshot())?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{example, tests::fixture};
    use serde_json::json;
    use std::fs;

    /// 由目前快照建立可重用的父子移動交易，保留當時的版本。
    fn moves(project: &Project) -> Transaction {
        let snapshot = project.snapshot();
        let commands = snapshot
            .nodes
            .iter()
            .take(2)
            .enumerate()
            .map(|(i, node)| EditorCommand {
                target: format!("{:032x}", node.object.id),
                component: "rita.transform".into(),
                field: "translation".into(),
                value: json!([i + 4, 1, 0]),
            })
            .collect();
        Transaction {
            transaction_id: "move-1".into(),
            source: snapshot.source.into(),
            expected_revision: snapshot.revision,
            commands,
        }
    }

    /// 預覽不發布，批次只增加一次版本及歷史，重開複本保留父子投影。
    #[test]
    fn preview_and_commit() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let mut p = Project::open(&file, None)?;
        let original = p.document.encode()?;
        let first_world = p.edit.world().id();
        let tx = moves(&p);
        let preview = p.transact(&tx, false)?;
        assert_eq!(
            (preview.revision, preview.next_revision, preview.committed),
            (0, 1, false)
        );
        assert_eq!(p.snapshot().history_depth, 0);
        assert_eq!(p.document.encode()?, original);
        assert_eq!(first_world, p.edit.world().id());
        let done = p.transact(&tx, true)?;
        assert!(done.committed);
        assert_eq!(done.changes, preview.changes);
        assert_eq!(done.changes.len(), 2);
        assert_eq!(p.snapshot().revision, 1);
        assert_eq!(p.snapshot().history_depth, 1);
        assert_eq!(p.journal.history[0].id, tx.transaction_id);
        assert_eq!(p.journal.history[0].document.encode()?, original);
        assert_ne!(first_world, p.edit.world().id());
        assert_eq!(&p.snapshot().nodes[1].object.model[12..15], &[14., 3., 0.]);
        let saved = p.save_as("result.scene")?;
        let mut manifest: Value = serde_json::from_slice(&fs::read(&file)?)?;
        manifest["scene"] = "world/result.scene".into();
        fs::write(&file, manifest.to_string())?;
        let next = Project::open(&file, None)?;
        assert_eq!(next.document.encode()?, fs::read(saved)?);
        assert_eq!(
            next.snapshot().nodes[1].object.model,
            p.snapshot().nodes[1].object.model
        );
        Ok(())
    }

    /// 逐一替換第二筆命令，確認無效欄位、型別、參照和舊命令不會污染已提交狀態。
    #[test]
    fn reject_batch_atomically() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let mut p = Project::open(&file, None)?;
        let old = moves(&p);
        p.transact(&old, true)?;
        let bytes = serde_json::to_vec(&p.snapshot())?;
        let world = p.edit.world().id();
        assert!(
            p.transact(&old, true)
                .unwrap_err()
                .to_string()
                .contains("stale revision")
        );
        let mut tx = moves(&p);
        tx.commands[0].value = json!([9, 1, 0]);
        assert!(
            p.transact(&tx, true)
                .unwrap_err()
                .to_string()
                .contains("already committed")
        );
        tx.transaction_id = "another".into();
        let target = tx.commands[1].target.clone();
        for (id, component, field, value) in [
            (
                "00000000000000000000000000000000",
                "rita.transform",
                "translation",
                json!([1, 1, 1]),
            ),
            (&target, "rita.unknown", "translation", json!([1, 1, 1])),
            (&target, "rita.transform", "bogus", json!([1, 1, 1])),
            (&target, "rita.transform", "translation", json!("bad")),
            (&target, "rita.transform", "scale", json!([1, 0, 1])),
            (&target, "rita.mesh_instance", "layers", json!(0)),
            (
                &target,
                "rita.mesh_instance",
                "material",
                json!("00000000000000000000000000000000"),
            ),
        ] {
            tx.commands[1] = EditorCommand {
                target: id.into(),
                component: component.into(),
                field: field.into(),
                value,
            };
            for commit in [false, true] {
                let err = p.transact(&tx, commit).unwrap_err();
                assert!(err.to_string().contains("command[1]"), "{err:#}");
                assert_eq!(serde_json::to_vec(&p.snapshot())?, bytes);
                assert_eq!(world, p.edit.world().id());
                assert_eq!(p.journal.used.len(), 1);
            }
        }
        tx.commands.clear();
        assert!(p.transact(&tx, true).is_err());
        Ok(())
    }

    /// 保持長度不變地置換檔案，涵蓋開啟中的工作階段和跨程序快照。
    #[test]
    fn reject_external_changes() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let mut p = Project::open(&file, None)?;
        let tx = moves(&p);
        p.transact(&tx, false)?;
        let dir = file.parent().unwrap().join("content/world");
        for path in [
            file.clone(),
            dir.join("library.material"),
            dir.join("tiles.png"),
            dir.join("start.scene"),
        ] {
            let old = fs::read(&path)?;
            let mut bytes = old.clone();
            bytes[0] ^= 1;
            fs::write(&path, bytes)?;
            assert!(
                format!("{:#}", p.transact(&tx, true).unwrap_err()).contains("external change")
            );
            assert!(p.save_as("stale.scene").is_err());
            assert!(!dir.join("stale.scene").exists());
            assert_eq!(p.snapshot().revision, 0);
            fs::write(&path, old)?;
        }
        let text = fs::read_to_string(&file)?.replace("Nested", "Edited");
        fs::write(&file, text)?;
        let mut other = Project::open(&file, None)?;
        assert!(
            other
                .transact(&tx, true)
                .unwrap_err()
                .to_string()
                .contains("stale source")
        );
        Ok(())
    }

    /// 以目前版本請求一次歷史操作，核對回執和實際快照的一致性。
    fn step(p: &mut Project, direction: Direction) -> Result<()> {
        let source = p.snapshot().source.to_owned();
        let rev = p.snapshot().revision;
        let receipt = p.restore(direction, &source, rev)?;
        let after = p.snapshot();
        assert_eq!(after.revision, rev + 1);
        assert_eq!(receipt.revision, after.revision);
        assert_eq!(receipt.source, after.source);
        assert_eq!(
            (receipt.history_depth, receipt.redo_depth),
            (after.history_depth, after.redo_depth)
        );
        Ok(())
    }

    /// 預覽、失效事件與無效交易不能消耗或清空重做分支，只有新提交可以。
    #[test]
    fn history_branch() -> Result<()> {
        let mut p = Project::open(&example().with_file_name("Gate.rita"), None)?;
        let tx = moves(&p);
        let old = p.document.encode()?;
        let model = p.snapshot().nodes[1].object.model;
        assert!(step(&mut p, Direction::Undo).is_err());
        let preview = p.transact(&tx, false)?;
        assert_eq!(p.transact(&tx, true)?.changes, preview.changes);
        let moved = p.document.encode()?;
        let after = p.snapshot().source.to_owned();
        step(&mut p, Direction::Undo)?;
        assert_eq!(p.snapshot().source, tx.source);
        assert_eq!(p.document.encode()?, old);
        assert_eq!(p.snapshot().nodes[1].object.model, model);
        let before = serde_json::to_vec(&p.snapshot())?;
        let world = p.edit.world().id();
        assert!(p.restore(Direction::Redo, &after, 2).is_err());
        assert!(p.restore(Direction::Redo, &tx.source, 0).is_err());
        assert!(
            p.transact(&tx, true)
                .unwrap_err()
                .to_string()
                .contains("stale revision")
        );
        let mut branch = moves(&p);
        assert!(
            p.transact(&branch, true)
                .unwrap_err()
                .to_string()
                .contains("already committed")
        );
        branch.transaction_id = "branch".into();
        branch.commands[0].value = json!([7, 1, 0]);
        p.transact(&branch, false)?;
        let mut bad = branch.clone();
        bad.commands[1].target = "missing".into();
        assert!(p.transact(&bad, true).is_err());
        assert_eq!(serde_json::to_vec(&p.snapshot())?, before);
        assert_eq!(p.edit.world().id(), world);
        step(&mut p, Direction::Redo)?;
        assert_eq!(p.document.encode()?, moved);
        step(&mut p, Direction::Undo)?;
        branch.expected_revision = p.snapshot().revision;
        p.transact(&branch, true)?;
        assert_eq!(p.snapshot().redo_depth, 0);
        assert!(step(&mut p, Direction::Redo).is_err());
        assert_eq!(p.snapshot().history_depth, 1);
        assert_eq!(p.snapshot().revision, 5);
        Ok(())
    }

    /// 兩個方向都注入紋理失效，驗證重建失敗不換 World、不彈棧，修復後能重試。
    #[test]
    fn history_rebuild_failure() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let mut p = Project::open(&file, None)?;
        let path = file.parent().unwrap().join("content/world/tiles.png");
        let bytes = fs::read(&path)?;
        p.transact(&moves(&p), true)?;
        for direction in [Direction::Undo, Direction::Redo] {
            let snapshot = serde_json::to_vec(&p.snapshot())?;
            let world = p.edit.world().id();
            fs::write(&path, b"bad")?;
            let err = step(&mut p, direction).unwrap_err();
            assert!(err.to_string().contains("rebuild failed"), "{err:#}");
            assert_eq!(p.edit.world().id(), world);
            assert_eq!(serde_json::to_vec(&p.snapshot())?, snapshot);
            fs::write(&path, &bytes)?;
            step(&mut p, direction)?;
        }
        let fresh = Project::open(&file, None)?;
        assert_eq!(
            (fresh.snapshot().history_depth, fresh.snapshot().redo_depth),
            (0, 0)
        );
        assert_eq!(fresh.snapshot().revision, 0);
        Ok(())
    }

    /// 逐筆建立、複製含內部引用的子樹、換父及刪除，再雙向比對完整原稿與世界矩陣。
    #[test]
    fn history_subtree() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let path = file.parent().unwrap().join("content/world/start.scene");
        let original = Project::open(&file, None)?;
        let root = original.snapshot().nodes[0].object.id;
        let child = original.snapshot().nodes[1].object.id;
        let material = original.snapshot().nodes[0].object.material.key.id;
        let mut doc: Value = serde_json::from_slice(&original.document.encode()?)?;
        let records = doc["nodes"].as_array_mut().unwrap();
        let record = records
            .iter_mut()
            .find(|r| r["id"] == format!("{child:032x}"))
            .unwrap();
        let components = record["components"].as_array_mut().unwrap();
        components.push(
            json!({"type":"rita.entity_ref","version":1,"data":{"target":format!("{root:032x}")}}),
        );
        components.push(json!({"type":"future.test","version":9,"data":{"x":[1,2]}}));
        fs::write(path, serde_json::to_vec_pretty(&doc)?)?;
        let mut p = Project::open(&file, None)?;
        let state = |p: &Project| -> Result<_> {
            Ok((
                p.document.encode()?,
                p.snapshot().source.to_owned(),
                p.diagnostics.clone(),
                p.snapshot()
                    .nodes
                    .iter()
                    .map(|n| (n.object.id, n.parent, n.object.model))
                    .collect::<Vec<_>>(),
            ))
        };
        let create = tree_command(
            10,
            "create",
            json!({"parent":null,"material":format!("{material:032x}"),"layers":1}),
        );
        let mut states = vec![state(&p)?];
        for cmd in [
            create.clone(),
            tree_command(root, "duplicate", json!({"new_id":format!("{:032x}",12)})),
            tree_command(
                12,
                "reparent",
                json!({"parent":format!("{:032x}",10),"keep_world":false}),
            ),
            tree_command(12, "delete", Value::Null),
        ] {
            let mut tx = moves(&p);
            tx.transaction_id = cmd.field.clone();
            tx.commands = vec![cmd];
            p.transact(&tx, true)?;
            states.push(state(&p)?);
        }
        assert_eq!(p.snapshot().nodes.len(), 3);
        for i in (0..4).rev() {
            step(&mut p, Direction::Undo)?;
            assert_eq!(state(&p)?, states[i]);
            if i == 3 {
                let restored: Value = serde_json::from_slice(&p.document.encode()?)?;
                let copy = restored["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["id"] == format!("{:032x}", derived_id(12, child)))
                    .unwrap();
                assert!(
                    copy["components"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|c| c["type"] == "rita.entity_ref"
                            && c["data"]["target"] == format!("{:032x}", 12))
                );
            }
        }
        let mut reuse = moves(&p);
        reuse.commands = vec![create];
        assert!(format!("{:#}", p.transact(&reuse, true).unwrap_err()).contains("reserved ID"));
        for expected in &states[1..] {
            step(&mut p, Direction::Redo)?;
            assert_eq!(&state(&p)?, expected);
        }
        Ok(())
    }

    /// 多筆連續修改同一欄位、切換材質與圖層，原稿內未知元件和歷史上限不受破壞。
    #[test]
    fn snapshot_and_history() -> Result<()> {
        let mut p = Project::open(&example().with_file_name("Gate.rita"), None)?;
        let mut tx = moves(&p);
        let mut cancel = tx.clone();
        cancel.commands[1].target = tx.commands[0].target.clone();
        cancel.commands[1].value = json!([0, 1.5, 0]);
        assert!(
            p.transact(&cancel, true)
                .unwrap_err()
                .to_string()
                .contains("no net change")
        );
        let target = tx.commands[0].target.clone();
        tx.commands[1].target = target.clone();
        for (component, field, value) in [
            (
                "rita.mesh_instance",
                "material",
                json!("20000000000000000000000000000001"),
            ),
            ("rita.mesh_instance", "layers", json!(1)),
            ("rita.transform", "rotation_degrees", json!([0, 90, 0])),
            ("rita.transform", "scale", json!([1, 2, 1])),
        ] {
            tx.commands.push(EditorCommand {
                target: target.clone(),
                component: component.into(),
                field: field.into(),
                value,
            });
        }
        let receipt = p.transact(&tx, true)?;
        assert_eq!(receipt.changes[1].before, receipt.changes[0].after);
        assert!(p.files.iter().any(|(key, _)| key == "tiles.png"));
        assert_eq!(p.snapshot().nodes[0].layers, 1);
        assert!(p.snapshot().nodes[0].object.material.texture.is_some());
        let first = p.document.encode()?;
        step(&mut p, Direction::Undo)?;
        assert_eq!(p.snapshot().source, tx.source);
        assert!(!p.files.iter().any(|(key, _)| key == "tiles.png"));
        step(&mut p, Direction::Redo)?;
        assert!(p.snapshot().nodes[0].object.material.texture.is_some());
        for n in 2..=17 {
            let mut next = moves(&p);
            next.transaction_id = format!("move-{n}");
            next.commands.truncate(1);
            next.commands[0].value = json!([n, 0, 0]);
            p.transact(&next, true)?;
        }
        assert_eq!(p.snapshot().revision, 19);
        assert_eq!(p.snapshot().history_depth, 16);
        assert_eq!(p.journal.history[0].id, "move-2");
        let last = p.document.encode()?;
        for _ in 0..16 {
            step(&mut p, Direction::Undo)?;
        }
        assert_eq!(p.document.encode()?, first);
        assert!(step(&mut p, Direction::Undo).is_err());
        assert_eq!(p.snapshot().redo_depth, 16);
        for _ in 0..16 {
            step(&mut p, Direction::Redo)?;
        }
        assert_eq!(p.document.encode()?, last);
        assert!(step(&mut p, Direction::Redo).is_err());
        let raw = serde_json::to_string(&p.snapshot())?;
        assert!(raw.contains(r#"{ "opening": 0.000, "label": "Gate A" }"#));
        let dump: Value = serde_json::from_str(&raw)?;
        assert_eq!(dump["scene"]["version"], 2);
        assert!(dump.get("nodes").is_none());
        Ok(())
    }

    /// 建立結構命令，讓測試和 CLI 共用相同的 payload。
    fn tree_command(id: u128, field: &str, value: Value) -> EditorCommand {
        EditorCommand {
            target: format!("{id:032x}"),
            component: "rita.hierarchy".into(),
            field: field.into(),
            value,
        }
    }

    /// 在同筆交易建立兩層、複製、換父和刪除，核對預覽、重開及已刪 ID 的保留。
    #[test]
    fn tree_round_trip() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let mut p = Project::open(&file, None)?;
        let root = p.snapshot().nodes[0].object.id;
        let child = p.snapshot().nodes[1].object.id;
        let material = format!("{:032x}", p.snapshot().nodes[0].object.material.key.id);
        let mut tx = moves(&p);
        let create = |id, parent| {
            tree_command(
                id,
                "create",
                json!({"parent":format!("{parent:032x}"),"material":material,"layers":2,"translation":[1,0,0]}),
            )
        };
        tx.commands = vec![
            create(10, root),
            create(11, 10),
            tree_command(10, "duplicate", json!({"new_id":format!("{:032x}",12)})),
            tree_command(
                12,
                "reparent",
                json!({"parent":format!("{child:032x}"),"keep_world":true}),
            ),
            tree_command(10, "delete", Value::Null),
        ];
        let preview = p.transact(&tx, false)?;
        assert_eq!(p.snapshot().nodes.len(), 2);
        let receipt = p.transact(&tx, true)?;
        assert_eq!(preview.changes, receipt.changes);
        let sub = derived_id(12, 11);
        assert_eq!(
            receipt.changes[2].after["ids"][format!("{:032x}", 11)],
            format!("{sub:032x}")
        );
        assert_eq!(p.document.subtree(12)?.len(), 2);
        assert_eq!(p.snapshot().nodes.len(), 4);
        assert_eq!(p.snapshot().history_depth, 1);
        let mut reuse = moves(&p);
        reuse.transaction_id = "reused".into();
        reuse.commands = vec![create(10, root)];
        assert!(
            p.transact(&reuse, true)
                .unwrap_err()
                .to_string()
                .contains("reserved ID")
        );
        p.save_as("tree.scene")?;
        let mut manifest: Value = serde_json::from_slice(&fs::read(&file)?)?;
        manifest["scene"] = "world/tree.scene".into();
        fs::write(&file, manifest.to_string())?;
        let next = Project::open(&file, None)?;
        assert_eq!(next.document.encode()?, p.document.encode()?);
        for (id, expected) in [(12, [5., 0., 0.]), (sub, [7., 0., 0.])] {
            let node = next
                .snapshot()
                .nodes
                .iter()
                .find(|n| n.object.id == id)
                .unwrap();
            assert_eq!(&node.object.model[12..15], &expected);
        }
        Ok(())
    }

    /// 原子拒絕重號、無效依賴、刪光節點、模板多根及引入循環。
    #[test]
    fn invalid_tree_batch() -> Result<()> {
        let mut p = Project::open(&example().with_file_name("Gate.rita"), None)?;
        let root = p.snapshot().nodes[0].object.id;
        let child = p.snapshot().nodes[1].object.id;
        let world = p.edit.world().id();
        let snapshot = serde_json::to_vec(&p.snapshot())?;
        let mut tx = moves(&p);
        let create = |id, material| {
            tree_command(
                id,
                "create",
                json!({"parent":format!("{root:032x}"),"material":format!("{material:032x}"),"layers":1}),
            )
        };
        for bad in [
            tree_command(root, "delete", Value::Null),
            tree_command(root, "duplicate", json!({"new_id":format!("{:032x}",1)})),
            tree_command(child, "reparent", json!({"parent":null,"keep_world":true})),
            tree_command(child, "reparent", json!({"keep_world":true})),
            tree_command(
                root,
                "reparent",
                json!({"parent":format!("{child:032x}"),"keep_world":false}),
            ),
            create(1, 123),
            create(child, 123),
            tree_command(99, "delete", Value::Null),
        ] {
            tx.commands[1] = bad;
            let err = p.transact(&tx, true).unwrap_err();
            assert!(err.to_string().contains("command[1]"), "{err:#}");
            assert_eq!(serde_json::to_vec(&p.snapshot())?, snapshot);
            assert_eq!(p.edit.world().id(), world);
        }
        Ok(())
    }

    /// 入口保有已刪節點的顯示名稱時，v2 複本仍能重開且不重綁標籤。
    #[test]
    fn orphan_label_reopen() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let mut manifest: Value = serde_json::from_slice(&fs::read(&file)?)?;
        let id = 0x10000000000000000000000000000002u128;
        manifest["labels"][format!("{id:032x}")] = "Removed".into();
        fs::write(&file, manifest.to_string())?;
        let mut p = Project::open(&file, None)?;
        let mut tx = moves(&p);
        tx.commands = vec![tree_command(id, "delete", Value::Null)];
        p.transact(&tx, true)?;
        p.save_as("deleted.scene")?;
        manifest["scene"] = "world/deleted.scene".into();
        fs::write(&file, manifest.to_string())?;
        let next = Project::open(&file, None)?;
        assert_eq!(next.snapshot().nodes.len(), 1);
        assert_eq!(next.snapshot().diagnostics, p.snapshot().diagnostics);
        assert!(next.snapshot().diagnostics[0].contains("unused project label"));
        Ok(())
    }

    /// 欄位的合法值及非法值通過相同入口，任何失敗都要保留原世界與歷史。
    #[test]
    fn inspector_transactions() -> Result<()> {
        let mut p = Project::open(&example().with_file_name("Gate.rita"), None)?;
        let node = p.snapshot().nodes[0].object.id;
        let id = format!("{node:032x}");
        let mat = format!("{:032x}", p.snapshot().nodes[0].object.material.key.id);
        let groups = p.inspect(node)?;
        assert_eq!(groups.len(), 5);
        assert!(groups.iter().all(|g| !g.fields.is_empty()));
        assert!(p.snapshot().diagnostics.is_empty());
        let command = |target: &str, c: &str, f: &str, v| EditorCommand {
            target: target.to_owned(),
            component: c.into(),
            field: f.into(),
            value: v,
        };
        let mut tx = moves(&p);
        let original = serde_json::to_vec(&p.snapshot())?;
        let world = p.edit.world().id();
        for bad in [
            command(&id, "sample.gate", "label", json!("X")),
            command(&id, "sample.gate", "opening", json!(-0.01)),
            command(&id, "rita.mesh_instance", "mesh", json!("sphere")),
            command(&id, "rita.camera", "zoom", json!(2)),
            command("scene", "rita.camera", "zoom", json!(4.01)),
            command("scene", "rita.camera", "pitch", json!(-1.56)),
            command("scene", "rita.camera", "projection", json!("Oblique")),
            command("scene", "rita.camera", "target", json!([0, 100001, 0])),
            command(&mat, "rita.material", "unlit", json!(1)),
            command(&mat, "rita.material", "base_color", json!([1, 1, 1, 1.1])),
            command(&id, "rita.material", "base_color", json!([1, 1, 1, 0])),
        ] {
            tx.commands[1] = bad;
            let err = p.transact(&tx, true).unwrap_err();
            assert!(err.to_string().contains("command[1]"), "{err:#}");
            assert_eq!(serde_json::to_vec(&p.snapshot())?, original);
            assert_eq!(p.edit.world().id(), world);
        }
        tx.commands = vec![
            command(&id, "sample.gate", "opening", json!(0.5)),
            command("scene", "rita.camera", "projection", json!("Perspective")),
            command("scene", "rita.camera", "pitch", json!(1.55)),
            command(&mat, "rita.material", "base_color", json!([1, 0, 0, 1])),
            command(&mat, "rita.material", "unlit", json!(true)),
        ];
        let preview = p.transact(&tx, false)?;
        assert_eq!(serde_json::to_vec(&p.snapshot())?, original);
        let result = p.transact(&tx, true)?;
        assert_eq!(result.changes, preview.changes);
        assert_eq!(result.revision, 1);
        assert_eq!(p.inspect(node)?[2].fields[0].value, json!(0.5));
        assert!(p.snapshot().nodes[0].object.material.options.unlit);
        assert_eq!(
            p.snapshot().nodes[0].object.material.base_color,
            [1., 0., 0., 1.]
        );
        let applied = p.document.encode()?;
        step(&mut p, Direction::Undo)?;
        assert_eq!(p.snapshot().source, tx.source);
        assert_eq!(p.inspect(node)?[2].fields[0].value, json!(0.0));
        assert_eq!(
            serde_json::to_value(p.snapshot().camera)?,
            serde_json::to_value(&p.settings.camera)?
        );
        step(&mut p, Direction::Redo)?;
        assert_eq!(p.document.encode()?, applied);
        assert!(p.snapshot().nodes[0].object.material.options.unlit);
        Ok(())
    }

    /// 兩個物件共用同一材質，另存重開後鏡頭和單一材質覆寫留在場景，來源內容不變。
    #[test]
    fn inspector_reopen() -> Result<()> {
        let (_tmp, file) = fixture()?;
        let mut p = Project::open(&file, None)?;
        let library = file
            .parent()
            .unwrap()
            .join("content/world/library.material");
        let bytes = fs::read(&library)?;
        let mut tx = moves(&p);
        tx.commands = vec![
            EditorCommand {
                target: "scene".into(),
                component: "rita.camera".into(),
                field: "zoom".into(),
                value: json!(2.5),
            },
            EditorCommand {
                target: format!("{:032x}", p.snapshot().nodes[0].object.material.key.id),
                component: "rita.material".into(),
                field: "base_color".into(),
                value: json!([0, 1, 0, 1]),
            },
        ];
        p.transact(&tx, true)?;
        let output = p.save_as("new.scene")?;
        let scene: Value = serde_json::from_slice(&fs::read(output)?)?;
        assert_eq!(
            scene["material_overrides"]
                .as_object()
                .unwrap()
                .values()
                .next()
                .unwrap()
                .as_object()
                .unwrap()
                .len(),
            1
        );
        let mut settings: Value = serde_json::from_slice(&fs::read(&file)?)?;
        settings["scene"] = json!("world/new.scene");
        fs::write(&file, serde_json::to_vec(&settings)?)?;
        let reopened = Project::open(&file, None)?;
        assert_eq!(reopened.snapshot().camera.zoom, 2.5);
        assert!(
            reopened
                .snapshot()
                .nodes
                .iter()
                .all(|n| n.object.material.base_color == [0., 1., 0., 1.])
        );
        assert_eq!(fs::read(library)?, bytes);
        Ok(())
    }
}
