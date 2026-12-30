//! 單層模板實例。展開資料供編輯顯示，差異永遠以來源 ID 定址。
use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefab {
    pub version: u32,
    pub root: String,
    pub source_root: String,
    pub source: String,
    pub guid: String,
    pub digest: String,
    pub members: BTreeMap<String, String>,
    pub overrides: Vec<Patch>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub node: String,
    pub component: String,
    pub version: u32,
    pub field: String,
    pub value: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Revert {
    node: String,
    component: String,
    field: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub source: String,
    pub digest: String,
    parent: Option<String>,
    #[serde(default)]
    accept_structure: bool,
    revert: Option<Revert>,
}

/// 依來源 ID 建立與作者排列無關的完整實例對照。
fn mapping(
    source: &SceneDocument,
    root: u128,
    derive: impl Fn(u128, u128) -> u128,
) -> Result<(String, BTreeMap<u128, u128>)> {
    let mut ids = BTreeMap::new();
    let mut origin = None;
    for record in &source.file.nodes {
        let id = identifier(&record.id)?;
        let actual = if record.parent.is_none() {
            origin = Some(format!("{id:032x}"));
            root
        } else {
            derive(root, id)
        };
        ids.insert(id, actual);
    }
    Ok((origin.context("missing template root")?, ids))
}

/// 核對已展開實例的所有權、來源、父子範圍與差異鍵，拒絕手改巢狀及不完整的實例。
pub(super) fn validate(file: &File) -> Result<()> {
    if let Some(id) = &file.template_guid {
        ensure!(
            file.kind == Kind::Template && format!("{:032x}", identifier(id)?) == *id,
            "invalid template GUID"
        );
    }
    ensure!(
        file.kind == Kind::Scene || file.prefabs.is_empty(),
        "nested prefab"
    );
    if file.prefabs.is_empty() {
        return Ok(());
    }
    let mut owners = HashMap::new();
    let mut paths = HashMap::new();
    let mut guids = HashMap::new();
    for p in &file.prefabs {
        source_path(&p.source, "scene")?;
        ensure!(
            p.version == 1
                && p.digest.len() == 64
                && p.digest.bytes().all(|c| c.is_ascii_hexdigit())
                && p.guid == format!("{:032x}", identifier(&p.guid)?),
            "invalid prefab metadata"
        );
        ensure!(
            *paths.entry(p.source.to_lowercase()).or_insert(&p.guid) == &p.guid
                && *guids.entry(&p.guid).or_insert(&p.source) == &p.source,
            "conflicting prefab source"
        );
        ensure!(
            p.members.get(&p.source_root) == Some(&p.root),
            "invalid prefab root"
        );
        for (src, id) in &p.members {
            ensure!(
                *src == format!("{:032x}", identifier(src)?)
                    && *id == format!("{:032x}", identifier(id)?)
                    && owners.insert(id.clone(), p.root.clone()).is_none(),
                "invalid or shared prefab member {id}"
            );
        }
        let mut keys = HashSet::new();
        for patch in &p.overrides {
            ensure!(
                p.members.contains_key(&patch.node)
                    && keys.insert((&patch.node, &patch.component, &patch.field)),
                "duplicate or unknown override {}",
                patch.node
            );
        }
    }
    let mut found = 0;
    for n in &file.nodes {
        let id = n.id.to_ascii_lowercase();
        let parent = n
            .parent
            .as_ref()
            .and_then(|x| owners.get(&x.to_ascii_lowercase()));
        if let Some(root) = owners.get(&id) {
            ensure!(id == n.id, "noncanonical prefab member {}", n.id);
            found += 1;
            ensure!(
                if *root == id {
                    parent.is_none()
                } else {
                    parent == Some(root)
                },
                "prefab structure changed at {id}"
            );
        } else {
            ensure!(parent.is_none(), "cannot add children inside a prefab");
        }
    }
    ensure!(found == owners.len(), "missing prefab member");
    Ok(())
}

impl Prefab {
    /// 反查實體所屬的來源節點，供 Inspector 與結構防護使用。
    pub fn origin(&self, id: &str) -> Option<&str> {
        self.members
            .iter()
            .find(|(_, local)| local.eq_ignore_ascii_case(id))
            .map(|(src, _)| src.as_str())
    }

    /// 只更新一筆穩定欄位差異，不因值與新來源恰好相等而取消覆寫。
    pub(super) fn record(&mut self, id: &str, key: &str, version: u32, field: &str, value: &Value) {
        let Some(node) = self.origin(id).map(str::to_owned) else {
            return;
        };
        self.overrides
            .retain(|x| x.node != node || x.component != key || x.field != field);
        self.overrides.push(Patch {
            node,
            component: key.into(),
            version,
            field: field.into(),
            value: value.clone(),
        });
    }

    /// 複製完整實例時以新根及原始模板 ID 重算後代，並同步外層子樹的引用映射。
    pub(super) fn duplicate(
        &self,
        ids: &mut BTreeMap<u128, u128>,
        derive: &impl Fn(u128, u128) -> u128,
    ) -> Result<Self> {
        let mut copy = self.clone();
        let root = ids[&identifier(&self.root)?];
        copy.root = format!("{root:032x}");
        for (src, local) in &mut copy.members {
            let new = if *src == self.source_root {
                root
            } else {
                derive(root, identifier(src)?)
            };
            *ids.get_mut(&identifier(local)?)
                .context("partial prefab duplicate")? = new;
            *local = format!("{new:032x}");
        }
        Ok(copy)
    }
}

impl SceneDocument {
    /// 取得作者層實例資料，不暴露可變節點。
    pub fn prefabs(&self) -> &[Prefab] {
        &self.file.prefabs
    }

    /// 驗證磁碟上的實例 ID 仍符合目前版本的固定推導規則。
    pub fn check_mapping(&self, derive: impl Fn(u128, u128) -> u128) -> Result<()> {
        for p in self.prefabs() {
            let root = identifier(&p.root)?;
            for (src, local) in &p.members {
                let expected = if src == &p.source_root {
                    root
                } else {
                    derive(root, identifier(src)?)
                };
                ensure!(
                    identifier(local)? == expected,
                    "invalid derived prefab ID {local}"
                );
            }
        }
        Ok(())
    }

    /// 另存新單根模板時賦予獨立來源 GUID，禁止巢狀實例和場景級材質差異。
    pub fn as_template(&self, guid: String) -> Result<Self> {
        let mut file = self.file.clone();
        ensure!(
            file.material_overrides.is_empty(),
            "template cannot inherit scene material overrides"
        );
        file.kind = Kind::Template;
        file.template_guid = Some(guid);
        Self::validate(file, 2, &[])
    }

    /// 僅在宿主完成來源核對及重新展開後產生無作者連結的執行資料。
    pub fn flattened(&self) -> Result<Self> {
        let mut file = self.file.clone();
        file.prefabs.clear();
        Self::validate(file, 2, &[])
    }

    /// 建立或換版單根實例。所有欄位覆寫先套在映射後的節點，最後一次驗證整份場景。
    pub fn with_prefab(
        &self,
        target: &str,
        action: &str,
        request: Request,
        source: &Self,
        registry: &inspector::Registry,
        derive: impl Fn(u128, u128) -> u128,
    ) -> Result<(Self, Value, Value)> {
        ensure!(
            self.kind() == Kind::Scene
                && source.kind() == Kind::Template
                && source.prefabs().is_empty(),
            "expected scene and non-nested single-root template"
        );
        ensure!(
            source.file.materials == self.file.materials
                && source.file.material_overrides.is_empty(),
            "template must use the same library without scene material overrides"
        );
        let guid = source
            .file
            .template_guid
            .clone()
            .context("missing template_guid")?;
        let root = identifier(target)?;
        let root_key = format!("{root:032x}");
        let (source_root, ids) = mapping(source, root, derive)?;
        let members: BTreeMap<_, _> = ids
            .iter()
            .map(|(a, b)| (format!("{a:032x}"), format!("{b:032x}")))
            .collect();
        let mut file = self.file.clone();
        let mut parent = request.parent;
        let mut overrides = Vec::new();
        let mut before = Value::Null;
        let mut position = file.nodes.len();
        let mut slot = file.prefabs.len();
        if action != "instantiate" {
            ensure!(
                matches!(action, "refresh" | "revert" | "revert_all") && parent.is_none(),
                "invalid prefab operation"
            );
            slot = file
                .prefabs
                .iter()
                .position(|x| x.root == root_key)
                .context("unknown instance root")?;
            let old = file.prefabs.remove(slot);
            ensure!(
                old.guid == guid && old.source == request.source && old.source_root == source_root,
                "prefab source identity changed"
            );
            before = serde_json::to_value(&old)?;
            let old_ids: HashSet<_> = old.members.values().cloned().collect();
            position = file
                .nodes
                .iter()
                .position(|n| old_ids.contains(&n.id))
                .context("missing instance")?;
            let parents: HashMap<_, _> = file
                .nodes
                .iter()
                .filter(|n| old_ids.contains(&n.id))
                .map(|n| (&n.id, &n.parent))
                .collect();
            parent = (*parents.get(&root_key).context("missing expanded root")?).clone();
            let same = old.members == members
                && source.file.nodes.iter().all(|n| {
                    let Some(p) = &n.parent else { return true };
                    let local = &members[&n.id.to_ascii_lowercase()];
                    parents[local].as_ref() == members.get(&p.to_ascii_lowercase())
                });
            ensure!(
                same || request.accept_structure,
                "structure changed, explicit accept_structure required"
            );
            file.nodes.retain(|n| !old_ids.contains(&n.id));
            overrides = old.overrides;
            if action == "revert_all" {
                overrides.clear()
            }
        } else {
            ensure!(!request.accept_structure, "unexpected structure flag");
        }
        ensure!(
            request.revert.is_some() == (action == "revert"),
            "expected a single override key only on revert"
        );
        if let Some(key) = request.revert {
            let count = overrides.len();
            overrides.retain(|p| {
                p.node != key.node || p.component != key.component || p.field != key.field
            });
            ensure!(overrides.len() < count, "override not found");
        }
        ensure!(
            file.nodes.len() + source.file.nodes.len() <= 1024,
            "prefab exceeds scene capacity"
        );
        let mut expanded = Vec::with_capacity(source.file.nodes.len());
        for record in &source.file.nodes {
            let mut copy = hierarchy::copy_record(record, &ids)?;
            if record.parent.is_none() {
                copy.parent = parent.clone()
            }
            expanded.push(copy);
        }
        // 值中的實體參照已在目的場景定址，先映射模板再套用，避免外部目標被誤映。
        for patch in &overrides {
            let local = members
                .get(&patch.node)
                .with_context(|| format!("removed override node {}", patch.node))?;
            registry
                .apply_override(&mut expanded, local, patch)
                .with_context(|| {
                    format!(
                        "invalid override {} {}.{}",
                        patch.node, patch.component, patch.field
                    )
                })?;
        }
        file.nodes.splice(position..position, expanded);
        let instance = Prefab {
            version: 1,
            root: root_key,
            source_root,
            source: request.source,
            guid,
            digest: request.digest,
            members,
            overrides,
        };
        let after = json!(instance);
        file.prefabs.insert(slot, instance);
        let doc = Self::validate(file, 2, &[])?;
        doc.encode()?;
        Ok((doc, before, after))
    }
}
