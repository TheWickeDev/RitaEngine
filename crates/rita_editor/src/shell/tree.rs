//! 將階層面板的操作轉成帶有穩定 ID 的一般交易。
use super::{EditorCommand, Project, Selection, Shell, Transaction};
use crate::project::commands::derived_id;
use gpui::Context;
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum TreeMode {
    #[default]
    Browse,
    ConfirmDelete,
    PickParent(bool),
}

#[derive(Clone, Copy)]
pub(super) enum TreeAction {
    Mode(TreeMode),
    Add { root: bool },
    Copy,
    Delete,
    Parent(Option<u128>),
}

/// 找出仍存活的目標並展開其祖先。遺失的階層命令目標可回到預設節點。
fn expand(project: &Project, expanded: &mut HashSet<u128>, desired: Option<u128>) -> Selection {
    let parents: std::collections::HashMap<_, _> = project
        .snapshot()
        .nodes
        .iter()
        .map(|n| (n.object.id, n.parent.map(|p| u128::from_be_bytes(p.0))))
        .collect();
    expanded.retain(|id| parents.contains_key(id));
    let selection = desired
        .filter(|id| parents.contains_key(id))
        .map(Selection::Node)
        .unwrap_or_else(|| Shell::initial(project));
    if let Selection::Node(mut id) = selection {
        while let Some(parent) = parents[&id] {
            expanded.insert(parent);
            id = parent;
        }
    }
    selection
}

/// GPU 命中只在瀏覽模式套用，背景、隱藏及已刪節點都不能觸發預設選取。
pub(super) fn pick_selection(
    project: &Project,
    expanded: &mut HashSet<u128>,
    mode: TreeMode,
    hit: Option<u128>,
) -> Option<Selection> {
    let id = hit?;
    if mode != TreeMode::Browse
        || !project
            .snapshot()
            .nodes
            .iter()
            .any(|n| n.object.id == id && n.layers & project.settings.layers != 0)
    {
        return None;
    }
    Some(expand(project, expanded, Some(id)))
}

/// 無視窗驗證選取左門柱會展開根，並拒絕改變選取的無效命中。
#[test]
fn picked_branch() -> anyhow::Result<()> {
    let mut p = Project::open(&crate::project::example().with_file_name("Gate.rita"), None)?;
    let mut expanded = HashSet::new();
    let root = p.snapshot().nodes[0].object.id;
    let child = p.snapshot().nodes[2].object.id;
    for (mode, id) in [
        (TreeMode::Browse, None),
        (TreeMode::Browse, Some(0)),
        (TreeMode::PickParent(true), Some(child)),
        (TreeMode::ConfirmDelete, Some(child)),
    ] {
        assert!(pick_selection(&p, &mut expanded, mode, id).is_none());
    }
    p.settings.layers = 1;
    assert!(pick_selection(&p, &mut expanded, TreeMode::Browse, Some(child)).is_none());
    assert!(expanded.is_empty());
    p.settings.layers = 6;
    assert!(
        pick_selection(&p, &mut expanded, TreeMode::Browse, Some(child))
            == Some(Selection::Node(child))
    );
    assert_eq!(expanded, HashSet::from([root]));
    Ok(())
}

impl Shell {
    /// 發布後用穩定 ID 恢復選取，清除輸入草稿並返回瀏覽。
    pub(super) fn reveal(&mut self, desired: Option<u128>) {
        self.draft = None;
        self.selected = expand(&self.project, &mut self.expanded, desired);
        self.tree_mode = TreeMode::Browse;
    }

    /// 處理樹的模式、選取和編輯，成功才切換到新節點或刪除後的父節點。
    pub(super) fn tree_action(&mut self, action: TreeAction, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if let TreeAction::Mode(mode) = action {
            self.tree_mode = mode;
            cx.notify();
            return;
        }
        let Selection::Node(id) = self.selected else {
            return;
        };
        let snapshot = self.project.snapshot();
        let Some(node) = snapshot.nodes.iter().find(|n| n.object.id == id) else {
            return;
        };
        let hex = |key: u128| format!("{key:032x}");
        let seed = blake3::hash(format!("{}:{}", snapshot.source, snapshot.revision).as_bytes());
        let fresh = derived_id(
            u128::from_be_bytes(seed.as_bytes()[..16].try_into().unwrap()),
            id,
        );
        let (target, field, value, focus) = match action {
            TreeAction::Add { root } => {
                let parent = (!root).then(|| hex(id));
                // 父立方體局部半徑為 1，新物件與它留出 0.25 的空隙。
                let translation = if root { [0., 0.5, 0.] } else { [1.5, 0., 0.] };
                (
                    fresh,
                    "create",
                    json!({"parent":parent,"material":hex(node.object.material.key.id),"layers":self.project.settings.layers,"translation":translation,"scale":[0.25,0.25,0.25]}),
                    Some(fresh),
                )
            }
            TreeAction::Copy => (id, "duplicate", json!({"new_id":hex(fresh)}), Some(fresh)),
            TreeAction::Delete if self.tree_mode == TreeMode::ConfirmDelete => (
                id,
                "delete",
                Value::Null,
                node.parent.map(|p| u128::from_be_bytes(p.0)),
            ),
            TreeAction::Parent(parent) => {
                let TreeMode::PickParent(keep_world) = self.tree_mode else {
                    return;
                };
                (
                    id,
                    "reparent",
                    json!({"parent":parent.map(hex),"keep_world":keep_world}),
                    Some(id),
                )
            }
            _ => return,
        };
        let tx = Transaction {
            transaction_id: format!("ui-{}-{}", self.generation, snapshot.revision),
            source: snapshot.source.into(),
            expected_revision: snapshot.revision,
            commands: vec![EditorCommand {
                target: hex(target),
                component: "rita.hierarchy".into(),
                field: field.into(),
                value,
            }],
        };
        self.submit(self.generation, &tx, cx);
        if self.project.snapshot().revision != tx.expected_revision {
            self.reveal(focus);
            if field == "duplicate" {
                self.message(
                    false,
                    "Copy selected · same local transform as source".into(),
                );
            }
        }
    }
}
