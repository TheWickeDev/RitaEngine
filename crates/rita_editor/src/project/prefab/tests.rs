//! 故意讓模板 ID 與外部節點相同，以驗證引用不依賴編排或名稱。
use super::super::tests::fixture;
use super::*;
use commands::Direction;
const SOURCE: &str = "world/pair.scene";
const ROOT: &str = "10000000000000000000000000000001";
const CHILD: &str = "10000000000000000000000000000002";
const INSTANCE: &str = "60000000000000000000000000000001";

/// 在獨立專案建立子先父後、帶內部 EntityRef 的模板，回傳未提交的固定根提案。
pub(crate) fn pair() -> Result<(tempfile::TempDir, Project, PathBuf, Transaction)> {
    let (tmp, path) = fixture()?;
    let root = path.parent().unwrap().join("content");
    let p = Project::open(&path, None)?;
    let saved = p.save_prefab_output("pair.scene", true)?;
    let mut source: Value = serde_json::from_slice(&fs::read(&saved)?)?;
    assert_eq!(source["nodes"][0]["id"], CHILD);
    source["nodes"][0]["components"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"rita.entity_ref","version":1,"data":{"target":ROOT}}));
    source["nodes"][1]["components"][0]["data"]["translation"] = json!([-2., 0., 0.]);
    source["nodes"][1]["components"][0]["data"]["scale"] = json!([1., 1., 1.]);
    fs::write(&saved, source.to_string())?;
    let tx = p.prefab_transaction(SOURCE, Some(INSTANCE), "instantiate")?;
    Ok((tmp, p, root.join(SOURCE), tx))
}

/// 以目前版本提交一個普通欄位或階層操作。
fn edit(p: &mut Project, target: &str, component: &str, field: &str, value: Value) -> Result<()> {
    let tx = Transaction {
        transaction_id: Uuid::new_v4().simple().to_string(),
        source: p.snapshot().source.into(),
        expected_revision: p.snapshot().revision,
        commands: vec![EditorCommand {
            target: target.into(),
            component: component.into(),
            field: field.into(),
            value,
        }],
    };
    p.transact(&tx, true)?;
    Ok(())
}

/// 由穩定 ID 找到展開節點的作者資料。
fn node(p: &Project, id: &str) -> Value {
    serde_json::to_value(&p.document).unwrap()["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap()
        .clone()
}

/// 驗證映射、複製、外部目標、刪除界線、重開一致性與執行期扁平化。
#[test]
fn prefab_identity() -> Result<()> {
    let (_tmp, mut p, _, tx) = pair()?;
    let preview = p.transact(&tx, false)?;
    assert_eq!(p.edit.nodes.len(), 2);
    let receipt = p.transact(&tx, true)?;
    assert_eq!(preview.changes, receipt.changes);
    let child = p.document.prefabs()[0].members[CHILD].clone();
    assert_eq!(node(&p, &child)["parent"], INSTANCE);
    assert_eq!(
        node(&p, &child)["components"][2]["data"]["target"],
        INSTANCE
    );
    assert!(edit(&mut p, &child, "rita.hierarchy", "delete", Value::Null).is_err());
    assert!(
        edit(
            &mut p,
            ROOT,
            "rita.hierarchy",
            "reparent",
            json!({"parent":INSTANCE,"mode":"keep_local"})
        )
        .is_err()
    );
    let copy = "60000000000000000000000000000002";
    edit(
        &mut p,
        INSTANCE,
        "rita.hierarchy",
        "duplicate",
        json!({"new_id":copy}),
    )?;
    let other = p.document.prefabs()[1].members[CHILD].clone();
    assert_ne!(child, other);
    assert_eq!(node(&p, &other)["components"][2]["data"]["target"], copy);
    edit(&mut p, &child, "rita.entity_ref", "target", json!(ROOT))?;
    assert_eq!(node(&p, &child)["components"][2]["data"]["target"], ROOT);
    assert!(
        p.prefab_status()
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["issue"].is_null())
    );
    p.save_as("linked.scene")?;
    let mut manifest: Value = serde_json::from_slice(&fs::read(&p.path)?)?;
    manifest["scene"] = "world/linked.scene".into();
    fs::write(&p.path, manifest.to_string())?;
    let mut reopened = Project::open(&p.path, None)?;
    assert_eq!(reopened.document.encode()?, p.document.encode()?);
    let flat = reopened.save_prefab_output("flat.scene", false)?;
    let root = flat.parent().unwrap().parent().unwrap().canonicalize()?;
    for (name, ok) in [("flat.scene", true), ("linked.scene", false)] {
        let bytes = fs::read(root.join("world").join(name))?;
        assert_eq!(
            pollster::block_on(rita_core::scene_asset::SceneAsset::stage_render_assets(
                &bytes,
                |key| asset_bytes(&root, key),
                4096
            ))
            .is_ok(),
            ok
        );
    }
    edit(&mut reopened, copy, "rita.hierarchy", "delete", Value::Null)?;
    assert_eq!(reopened.document.prefabs().len(), 1);
    assert_eq!(reopened.edit.nodes.len(), 4);
    Ok(())
}

/// 驗證預覽過期、重排後按來源 ID 繼承、單欄重設和兩向歷史。
#[test]
fn prefab_refresh() -> Result<()> {
    let (_tmp, mut p, file, tx) = pair()?;
    p.transact(&tx, true)?;
    let child = p.document.prefabs()[0].members[CHILD].clone();
    edit(
        &mut p,
        &child,
        "rita.transform",
        "translation",
        json!([0., 3., 0.]),
    )?;
    edit(
        &mut p,
        INSTANCE,
        "rita.transform",
        "scale",
        json!([2., 2., 2.]),
    )?;
    let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
    doc["nodes"][0]["components"][0]["data"]["translation"] = json!([0., 4., 0.]);
    doc["nodes"].as_array_mut().unwrap().reverse();
    fs::write(&file, doc.to_string())?;
    let refresh = p.prefab_transaction(SOURCE, Some(INSTANCE), "refresh")?;
    p.transact(&refresh, false)?;
    let old = serde_json::to_vec(&p.snapshot())?;
    doc["nodes"][0]["components"][0]["data"]["translation"] = json!([7., 0., 0.]);
    fs::write(&file, doc.to_string())?;
    assert!(format!("{:#}", p.transact(&refresh, true).err().unwrap()).contains("stale prefab"));
    assert_eq!(old, serde_json::to_vec(&p.snapshot())?);
    p.transact(
        &p.prefab_transaction(SOURCE, Some(INSTANCE), "refresh")?,
        true,
    )?;
    assert_eq!(
        node(&p, &child)["components"][0]["data"]["translation"],
        json!([0., 3., 0.])
    );
    assert_eq!(
        node(&p, INSTANCE)["components"][0]["data"]["translation"],
        json!([7., 0., 0.])
    );
    assert_eq!(p.document.prefabs()[0].overrides.len(), 2);
    let mut revert = p.prefab_transaction(SOURCE, Some(INSTANCE), "revert")?;
    revert.commands[0].value["revert"] =
        json!({"node":CHILD,"component":"rita.transform","field":"translation"});
    p.transact(&revert, true)?;
    assert_eq!(
        node(&p, &child)["components"][0]["data"]["translation"],
        json!([0., 4., 0.])
    );
    for (dir, n) in [(Direction::Undo, 2), (Direction::Redo, 1)] {
        let source = p.snapshot().source.to_owned();
        p.restore(dir, &source, p.snapshot().revision)?;
        assert_eq!(p.document.prefabs()[0].overrides.len(), n);
    }
    p.transact(
        &p.prefab_transaction(SOURCE, Some(INSTANCE), "revert_all")?,
        true,
    )?;
    assert!(p.document.prefabs()[0].overrides.is_empty());
    Ok(())
}

/// 失效差異不能偷偷改投其他節點，明示接受結構及重設後才能輸出。
#[test]
fn prefab_conflicts() -> Result<()> {
    let (_tmp, mut p, file, tx) = pair()?;
    p.transact(&tx, true)?;
    let child = p.document.prefabs()[0].members[CHILD].clone();
    edit(
        &mut p,
        &child,
        "rita.transform",
        "scale",
        json!([3., 2., 1.]),
    )?;
    let mut source: Value = serde_json::from_slice(&fs::read(&file)?)?;
    source["nodes"][0]["id"] = "10000000000000000000000000000003".into();
    fs::write(&file, source.to_string())?;
    let mut refresh = p.prefab_transaction(SOURCE, Some(INSTANCE), "refresh")?;
    assert!(p.transact(&refresh, true).is_err());
    refresh.commands[0].value["accept_structure"] = true.into();
    assert!(
        format!("{:#}", p.transact(&refresh, true).err().unwrap())
            .contains("removed override node")
    );
    assert_eq!(p.document.prefabs()[0].overrides[0].node, CHILD);
    assert!(p.save_prefab_output("invalid.scene", false).is_err());
    refresh.commands[0].field = "revert_all".into();
    p.transact(&refresh, true)?;
    assert_eq!(p.document.prefabs()[0].overrides.len(), 0);
    assert!(!p.document.prefabs()[0].members.contains_key(CHILD));
    p.save_prefab_output("resolved.scene", false)?;
    Ok(())
}

/// 循環、巢狀、GUID 替換、消失的來源和變版欄位均需被診斷，原稿可另存修復。
#[test]
fn prefab_invalid_sources() -> Result<()> {
    let (_tmp, mut p, file, tx) = pair()?;
    let source: Value = serde_json::from_slice(&fs::read(&file)?)?;
    let mut cyclic = source.clone();
    cyclic["nodes"][1]["parent"] = CHILD.into();
    assert!(SceneDocument::decode(&serde_json::to_vec(&cyclic)?, &[]).is_err());
    p.transact(&tx, true)?;
    let mut nested = serde_json::to_value(&p.document)?;
    nested["kind"] = "template".into();
    assert!(SceneDocument::decode(&serde_json::to_vec(&nested)?, &[]).is_err());
    assert!(p.save_prefab_output("nested.scene", true).is_err());
    let child = p.document.prefabs()[0].members[CHILD].clone();
    edit(&mut p, &child, "rita.entity_ref", "target", json!(ROOT))?;
    p.save_as("repair.scene")?;
    let mut changed = source.clone();
    changed["template_guid"] = Uuid::new_v4().simple().to_string().into();
    fs::write(&file, changed.to_string())?;
    assert!(
        p.transact(
            &p.prefab_transaction(SOURCE, Some(INSTANCE), "refresh")?,
            true
        )
        .is_err()
    );
    changed = source;
    changed["nodes"][0]["components"]
        .as_array_mut()
        .unwrap()
        .pop();
    fs::write(&file, changed.to_string())?;
    assert!(
        p.prefab_status()[0]["issue"]
            .as_str()
            .unwrap()
            .contains("invalid override")
    );
    fs::rename(&file, file.with_extension("missing"))?;
    let mut manifest: Value = serde_json::from_slice(&fs::read(&p.path)?)?;
    manifest["scene"] = "world/repair.scene".into();
    fs::write(&p.path, manifest.to_string())?;
    let reopened = Project::open(&p.path, None)?;
    assert!(reopened.diagnostics.iter().any(|d| d.contains("Prefab")));
    assert_eq!(reopened.document.prefabs()[0].overrides.len(), 1);
    reopened.save_as("recovery.scene")?;
    assert!(reopened.save_prefab_output("no.scene", false).is_err());
    Ok(())
}

/// 相同元件鍵換 schema 版本時停止，保留舊差異，重設後仍須原文保存未知資料。
#[test]
fn prefab_schema_change() -> Result<()> {
    let (_tmp, mut p, file, _) = pair()?;
    let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
    doc["nodes"][0]["components"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"sample.gate","version":3,"data":{"opening":0.1,"label":"Demo"}}));
    fs::write(&file, doc.to_string())?;
    p.transact(
        &p.prefab_transaction(SOURCE, Some(INSTANCE), "instantiate")?,
        true,
    )?;
    let child = p.document.prefabs()[0].members[CHILD].clone();
    edit(&mut p, &child, "sample.gate", "opening", json!(0.75))?;
    doc["nodes"][0]["components"][3]["version"] = 4.into();
    doc["nodes"][0]["components"][3]["data"] = json!({"opening":"unknown","extra":42});
    fs::write(&file, doc.to_string())?;
    let original = p.document.encode()?;
    let tx = p.prefab_transaction(SOURCE, Some(INSTANCE), "refresh")?;
    assert!(format!("{:#}", p.transact(&tx, true).unwrap_err()).contains("version changed"));
    assert_eq!(original, p.document.encode()?);
    p.transact(
        &p.prefab_transaction(SOURCE, Some(INSTANCE), "revert_all")?,
        true,
    )?;
    assert_eq!(node(&p, &child)["components"][3]["data"]["extra"], 42);
    Ok(())
}
