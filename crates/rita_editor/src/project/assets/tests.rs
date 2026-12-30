//! 在隔離資產根驗證 GUID、舊工作、依賴變更與原稿交易。
use super::super::tests::fixture;
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use commands::Direction;

/// 從範例拆出外部 buffer，讓測試可獨立改動主檔和二進位依賴。
fn setup() -> Result<(tempfile::TempDir, Project, PathBuf, Value)> {
    let (tmp, path) = fixture()?;
    let root = path.parent().unwrap().join("content").canonicalize()?;
    let mut doc: Value =
        serde_json::from_str(include_str!("../../../../rita_demo/assets/fin.gltf"))?;
    let bytes = STANDARD.decode(
        doc["buffers"][0]["uri"]
            .as_str()
            .unwrap()
            .split_once(',')
            .unwrap()
            .1,
    )?;
    fs::write(root.join("fin.bin"), bytes)?;
    doc["buffers"][0]["uri"] = "fin.bin".into();
    fs::write(root.join("fin.gltf"), doc.to_string())?;
    Ok((tmp, Project::open(&path, None)?, root, doc))
}

/// 匯入、實例、分配、歷史、搬移、另存重開及來源缺失仍使用最後良好版本。
#[test]
fn model_round_trip() -> Result<()> {
    let (_tmp, mut p, root, mut doc) = setup()?;
    let job = p.begin_import("fin.gltf", None)?;
    p.publish(job.run()?)?;
    let m = p.assets.catalog.models[0].clone();
    let fin = &m.parts[0];
    assert_eq!(m.parts[1].parent.as_deref(), Some("Fin"));
    assert_eq!(fin.translation, [0., 0., -1.]);
    assert_eq!(fin.vertices[2], [0., 2., 0., 0., 0., 1., 0.5, 1.]);
    let tx = p.model_transaction(&m.guid, None)?;
    p.transact(&tx, false)?;
    assert_eq!(p.edit.nodes.len(), 2);
    p.transact(&tx, true)?;
    assert_eq!(p.edit.nodes.len(), 4);
    let target = p.edit.nodes[0].object.id;
    let assign = p.model_transaction(&fin.guid, Some(target))?;
    p.transact(&assign, true)?;
    let key = p.edit.nodes[0].object.mesh.key;
    assert_eq!(format!("{:032x}", key.id), fin.guid);
    assert_eq!(p.edit.nodes[0].object.material.base_color, fin.base_color);
    let mut invalid = assign.clone();
    invalid.transaction_id = new_id();
    invalid.expected_revision = p.snapshot().revision;
    invalid.source = p.snapshot().source.into();
    invalid.commands[0].value["mesh"] = new_id().into();
    assert!(p.transact(&invalid, true).is_err());
    doc["meshes"].as_array_mut().unwrap().reverse();
    doc["nodes"][1]["mesh"] = 1.into();
    doc["nodes"][2]["mesh"] = 0.into();
    fs::write(root.join("fin.gltf"), doc.to_string())?;
    let job = p.begin_import("fin.gltf", None)?;
    p.publish(job.run()?)?;
    assert_eq!(p.edit.nodes[0].object.mesh.key.id, key.id);
    assert_ne!(p.edit.nodes[0].object.mesh.key.revision, key.revision);
    assert_eq!(p.edit.nodes[0].object.material.base_color, fin.base_color);
    for dir in [Direction::Undo, Direction::Redo] {
        let source = p.snapshot().source.to_owned();
        p.restore(dir, &source, p.snapshot().revision)?;
        assert_eq!(
            p.edit.nodes[0].object.mesh.key.id,
            if matches!(dir, Direction::Undo) {
                1
            } else {
                key.id
            }
        );
    }
    fs::rename(root.join("fin.gltf"), root.join("move.gltf"))?;
    let job = p.begin_import("move.gltf", Some(&m.guid))?;
    p.publish(job.run()?)?;
    fs::copy(root.join("move.gltf"), root.join("copy.gltf"))?;
    let job = p.begin_import("copy.gltf", None)?;
    p.publish(job.run()?)?;
    let models = &p.assets.catalog.models;
    assert_eq!(models[0].guid, m.guid);
    assert_ne!(models[1].guid, m.guid);
    assert_ne!(models[1].parts[0].guid, fin.guid);
    p.save_as("model.scene")?;
    let mut manifest: Value = serde_json::from_slice(&fs::read(&p.path)?)?;
    manifest["scene"] = "world/model.scene".into();
    fs::write(&p.path, manifest.to_string())?;
    fs::rename(root.join("move.gltf"), root.join("lost.gltf"))?;
    let bytes = fs::read(root.join("world/model.scene"))?;
    pollster::block_on(rita_core::scene_asset::SceneAsset::stage_render_assets(
        &bytes,
        |key| asset_bytes(&root, key),
        4096,
    ))?;
    let reopened = Project::open(&p.path, None)?;
    assert_eq!(reopened.edit.nodes[0].object.mesh.key.id, key.id);
    assert!(
        reopened
            .snapshot()
            .diagnostics
            .iter()
            .any(|d| d.contains("move.gltf") && d.contains(&format!("{target:032x}")))
    );
    Ok(())
}

/// 讓同 GUID 舊結果晚到，並分開驗證來源、依賴、匯入器、競爭寫入和取消。
#[test]
fn stale_jobs() -> Result<()> {
    let (_tmp, mut p, root, mut doc) = setup()?;
    let job = p.begin_import("fin.gltf", None)?;
    p.publish(job.run()?)?;
    let mut competing = Project::open(&p.path, None)?;
    let old_job = p.begin_import("fin.gltf", None)?;
    let (ready, started) = std::sync::mpsc::channel();
    let (resume, wait) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || -> Result<_> {
        let result = old_job.run()?;
        ready.send(result.model.guid.clone())?;
        wait.recv()?;
        Ok(result)
    });
    let guid = started.recv()?;
    doc["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"][0] = 0.25.into();
    fs::write(root.join("fin.gltf"), doc.to_string())?;
    let new = p.begin_import("fin.gltf", None)?.run()?;
    assert_eq!(new.model.guid, guid);
    p.publish(new)?;
    let current = fs::read(root.join(CATALOG))?;
    resume.send(())?;
    let old = worker.join().unwrap()?;
    assert!(p.publish(old).unwrap_err().to_string().contains("stale"));
    let other = competing.begin_import("fin.gltf", None)?.run()?;
    assert!(competing.publish(other).is_err());
    let cancelled = p.begin_import("fin.gltf", None)?.run()?;
    p.assets.pending = None;
    assert!(p.publish(cancelled).is_err());
    let mut v = p.begin_import("fin.gltf", None)?.run()?;
    v.model.importer += 1;
    assert!(p.publish(v).is_err());
    let source = p.begin_import("fin.gltf", None)?.run()?;
    fs::write(root.join("fin.gltf"), format!("{doc} "))?;
    assert!(p.publish(source).is_err());
    let removed = p.begin_import("fin.gltf", None)?.run()?;
    fs::rename(root.join("fin.bin"), root.join("away.bin"))?;
    assert!(p.publish(removed).is_err());
    fs::rename(root.join("away.bin"), root.join("fin.bin"))?;
    let dep = p.begin_import("fin.gltf", None)?.run()?;
    let mut buf = fs::read(root.join("fin.bin"))?;
    buf[0] ^= 1;
    fs::write(root.join("fin.bin"), buf)?;
    assert!(p.publish(dep).is_err());
    assert_eq!(fs::read(root.join(CATALOG))?, current);
    assert_eq!(p.snapshot().revision, 2);
    let mut duplicate = p.assets.catalog.clone();
    let mut copy = duplicate.models[0].clone();
    copy.path = "FIN.gltf".into();
    copy.guid = new_id();
    for part in &mut copy.parts {
        part.guid = new_id();
    }
    duplicate.models.push(copy);
    assert!(Catalog::decode(&serde_json::to_vec(&duplicate)?).is_err());
    doc["nodes"][1]["name"] = "replacement".into();
    fs::write(root.join("fin.gltf"), doc.to_string())?;
    assert!(p.begin_import("fin.gltf", None)?.run().is_err());
    assert_eq!(fs::read(root.join(CATALOG))?, current);
    Ok(())
}

/// 不支援格式、索引越界、路徑逃逸及名稱歧義都不能寫出部分登錄表。
#[test]
fn reject_bad_models() -> Result<()> {
    let (_tmp, mut p, root, doc) = setup()?;
    for (pointer, value) in [
        ("/nodes/2/name", json!("Fin")),
        ("/meshes/0/primitives/0/mode", json!(1)),
        ("/buffers/0/uri", json!("../world.bin")),
        ("/accessors/1/count", json!(30)),
        ("/nodes/1/children", json!([0])),
        ("/materials/0/doubleSided", json!(true)),
        ("/extensionsUsed", json!(["EXT_fake"])),
        ("/nodes/1/scale", json!([-1, 1, 1])),
    ] {
        let mut bad = doc.clone();
        let (path, key) = pointer.rsplit_once('/').unwrap();
        bad.pointer_mut(path).unwrap()[key] = value;
        fs::write(root.join("fin.gltf"), bad.to_string())?;
        let result = p
            .begin_import("fin.gltf", None)?
            .run()
            .and_then(|c| p.publish(c));
        assert!(result.is_err(), "{pointer}");
        assert!(!root.join(CATALOG).exists());
    }
    fs::write(root.join("fin.gltf"), doc.to_string())?;
    let mut buf = fs::read(root.join("fin.bin"))?;
    buf[96] = 9;
    fs::write(root.join("fin.bin"), buf)?;
    assert!(p.begin_import("fin.gltf", None)?.run().is_err());
    assert_eq!(p.snapshot().revision, 0);
    Ok(())
}

/// 組成有四位元組對齊的 GLB，驗證無索引、無法線、無 UV 的退回路徑。
#[test]
fn binary_model() -> Result<()> {
    let (_tmp, mut p, root, mut doc) = setup()?;
    doc["buffers"][0].as_object_mut().unwrap().remove("uri");
    doc["meshes"][0]["primitives"][0] = json!({"attributes":{"POSITION":0}});
    let mut text = serde_json::to_vec(&doc)?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut bin = fs::read(root.join("fin.bin"))?;
    bin.resize(bin.len().next_multiple_of(4), 0);
    let mut glb = b"glTF".to_vec();
    glb.extend(2u32.to_le_bytes());
    glb.extend(((28 + text.len() + bin.len()) as u32).to_le_bytes());
    for (tag, chunk) in [(b"JSON", text), (b"BIN\0", bin)] {
        glb.extend((chunk.len() as u32).to_le_bytes());
        glb.extend(tag);
        glb.extend(chunk);
    }
    fs::write(root.join("fin.glb"), glb)?;
    let result = p.begin_import("fin.glb", None)?.run()?;
    assert_eq!(
        result.model.parts[0].vertices[2],
        [0., 2., 0., 0., 0., 1., 0., 0.]
    );
    p.publish(result)?;
    Ok(())
}

/// 將匯入模型的頂層節點接到既有模板根之下，保持模板只有一個根。
#[test]
fn model_template() -> Result<()> {
    let (_tmp, mut p, root, _) = setup()?;
    let job = p.begin_import("fin.gltf", None)?;
    p.publish(job.run()?)?;
    let mut scene: Value = serde_json::from_slice(&p.document.encode()?)?;
    scene["kind"] = "template".into();
    fs::write(root.join("world/start.scene"), scene.to_string())?;
    let mut template = Project::open(&p.path, None)?;
    let tx = template.model_transaction(&template.assets.catalog.models[0].guid, None)?;
    assert_eq!(
        tx.commands[0].value["parent"],
        "10000000000000000000000000000001"
    );
    template.transact(&tx, true)?;
    assert_eq!(
        template
            .edit
            .nodes
            .iter()
            .filter(|node| node.parent.is_none())
            .count(),
        1
    );
    Ok(())
}
