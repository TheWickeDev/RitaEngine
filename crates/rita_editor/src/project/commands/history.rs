//! 原稿只在目前工作階段內轉移所有權，不保存 World、GPU 資源或命令的反向推測。
use super::{Journal, Project, SceneDocument, fingerprint, project_scene, resolve};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) const LIMIT: usize = 16;

pub(super) struct Entry {
    pub id: String,
    pub document: SceneDocument,
    pub inputs: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Undo,
    Redo,
}

#[derive(Debug, Serialize)]
pub struct HistoryReceipt {
    pub direction: Direction,
    pub transaction_id: String,
    pub revision: u64,
    pub source: String,
    pub history_depth: usize,
    pub redo_depth: usize,
}

impl Journal {
    /// 即使撤銷後內容相同，舊版的回呼也不得再次修改專案。
    pub(super) fn next_revision(&self, source: &str, expected: u64) -> Result<u64> {
        ensure!(
            expected == self.revision,
            "stale revision: expected {expected}, current {}",
            self.revision
        );
        ensure!(source == self.source, "stale source: read a new snapshot");
        self.revision.checked_add(1).context("revision overflow")
    }
}

impl Project {
    /// 先借用目標原稿驗證依賴並重建投影，所有可失敗工作完成後才把目前版本推到反向歷史。
    pub fn restore(
        &mut self,
        direction: Direction,
        source: &str,
        expected_revision: u64,
    ) -> Result<HistoryReceipt> {
        let revision = self.journal.next_revision(source, expected_revision)?;
        let target = match direction {
            Direction::Undo => self.journal.history.back().context("nothing to undo")?,
            Direction::Redo => self.journal.redo.last().context("nothing to redo")?,
        };
        let root = resolve(
            self.path.parent().context("missing project root")?,
            &self.settings.assets,
        )?;
        let mut inputs = target.inputs.clone();
        let mut files = self.files.clone();
        let edit = project_scene(&root, &target.document, &mut inputs, &mut files, None)
            .with_context(|| format!("{direction:?} {}: rebuild failed", target.id))?;
        ensure!(inputs == target.inputs, "history dependencies changed");
        let source = fingerprint(&inputs, &target.document.encode()?)?;
        let diagnostics = super::super::scene_diagnostics(
            &self.registry,
            &self.settings,
            &target.document,
            &self.assets,
            &inputs,
        );
        self.verify_inputs(&root, &self.inputs)?;
        if self.inputs != inputs {
            self.verify_inputs(&root, &inputs)?;
        }

        // 已核對棧頂，接下來的轉移不讀磁碟、不重播命令，也不釋出使用過的 ID。
        let mut entry = match direction {
            Direction::Undo => self.journal.history.pop_back().unwrap(),
            Direction::Redo => self.journal.redo.pop().unwrap(),
        };
        let transaction_id = entry.id.clone();
        std::mem::swap(&mut self.document, &mut entry.document);
        std::mem::swap(&mut self.inputs, &mut entry.inputs);
        match direction {
            Direction::Undo => self.journal.redo.push(entry),
            Direction::Redo => self.journal.history.push_back(entry),
        }
        self.edit = edit;
        self.files = files;
        self.diagnostics = diagnostics;
        self.journal.revision = revision;
        self.journal.source.clone_from(&source);
        Ok(HistoryReceipt {
            direction,
            transaction_id,
            revision,
            source,
            history_depth: self.journal.history.len(),
            redo_depth: self.journal.redo.len(),
        })
    }
}
