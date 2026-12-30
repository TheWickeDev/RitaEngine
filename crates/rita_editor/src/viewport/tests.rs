//! 真實離屏 wgpu + Editor 影像橋接及選取測試，不初始化 Application 或桌面視窗。
use super::*;
use crate::project::{
    commands::{EditorCommand, Transaction},
    example,
};
use std::time::{Duration, Instant};

/// 使用與 Shell 相同的影像及拾取輪詢，設定超時避免無限等候。
pub(super) fn settle(
    view: &mut Viewport,
    p: &Project,
    stage: Stage,
) -> Result<(Option<Arc<RenderImage>>, Option<PickResult>)> {
    let start = Instant::now();
    let mut image = None;
    let mut hit = None;
    loop {
        if let Some(frame) = view.update(p, stage.area)? {
            image = Some(frame);
        }
        if let Some(result) = view.poll_pick(stage, p.snapshot().revision)? {
            ensure!(hit.replace(result).is_none(), "multiple accepted results");
        }
        if !view.waiting(stage.area) {
            return Ok((image, hit));
        }
        ensure!(start.elapsed() < Duration::from_secs(10), "GPU timeout");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 在真正的 BGRA 中找門板左邊界，逐一點擊相鄰兩像素，獨立驗證顏色與 ID 的對齊。
fn edge(view: &mut Viewport, p: &Project, stage: Stage, image: &RenderImage) -> Result<()> {
    let shown = view.shown.unwrap();
    let plan = shown.plan;
    let (w, h) = plan.display;
    let bytes = image.as_bytes(0).unwrap();
    let row = &bytes[(h / 2 * w * 4) as usize..][..w as usize * 4];
    let left = row
        .as_chunks::<4>()
        .0
        .iter()
        .position(|bgra| bgra != &row[..4])
        .unwrap();
    ensure!(left > 0 && left < w as usize / 2);
    let pos = |x: usize| {
        stage.origin
            + stage.offset(plan)
            + Vec2::new(x as f32 + 0.5, (h / 2) as f32 + 0.5) / stage.scale
    };
    let post = 0x40000000000000000000000000000003u128;
    let root = 0x40000000000000000000000000000001u128;
    let click =
        |v: &mut Viewport, x| v.click(stage, pos(x), shown.output.frame_id, p.snapshot().revision);
    assert!(!view.click(
        stage,
        stage.origin + Vec2::ONE,
        view.frame(),
        p.snapshot().revision
    ));
    assert!(!view.begin(stage, stage.origin + Vec2::ONE, Gesture::Pan));
    assert!(!view.zoom(stage, stage.origin + Vec2::ONE, 1.));
    assert!(click(view, left - 1));
    let (_, empty) = settle(view, p, stage)?;
    assert_eq!(empty.unwrap().object, None);
    // 門板比門柱寬。由左柱正面中心的世界座標獨立預測游標位置。
    let model = p
        .snapshot()
        .nodes
        .iter()
        .find(|n| n.object.id == post)
        .unwrap()
        .object
        .model;
    let front = bevy_math::Mat4::from_cols_array(&model).transform_point3(bevy_math::Vec3::Z);
    let ndc = shown
        .camera
        .sample()
        .1
        .view_projection
        .project_point3(front);
    let column = stage.origin
        + stage.offset(plan)
        + Vec2::new((1. + ndc.x) * w as f32, (1. - ndc.y) * h as f32) / (2. * stage.scale);
    let pick_column =
        |v: &mut Viewport| v.click(stage, column, shown.output.frame_id, p.snapshot().revision);
    assert!(pick_column(view));
    let child = settle(view, p, stage)?.1.unwrap();
    assert_eq!(child.object, Some(post));
    // 左柱要求先送出，緊接著改點中央，僅最後一筆可發布。
    assert!(pick_column(view));
    assert!(click(view, w as usize / 2));
    let (redraw, center) = settle(view, p, stage)?;
    assert!(redraw.is_none());
    assert_eq!(center.unwrap().object, Some(root));
    assert!(click(view, left));
    let hit = settle(view, p, stage)?.1.unwrap();
    assert_eq!(hit.object, Some(root));
    assert_eq!(hit.output, shown.output);
    assert_eq!(view.frame(), hit.output.frame_id);
    assert_eq!(p.inspect(post)?[0].target, format!("{post:032x}"));
    println!(
        "EDGE {}",
        serde_json::json!({"frame":hit.output.frame_id,"generation":hit.output.target_generation,"dpi":stage.scale,
        "mode":plan.mode.label(),"projection":format!("{:?}",view.camera.projection),"display":plan.display,"origin":plan.origin,
        "grid":format!("{:?}",hit.output.grid),"left":left,"texel":hit.texel,"edge":format!("{root:032x}"),"child":format!("{post:032x}"),"child_texel":child.texel,"center":format!("{root:032x}"),"before":null})
    );
    Ok(())
}

/// 不依賴原生視窗，驗證手勢、當幀點選、DPI、縮小和兩種相機，含讀回競態。
#[test]
#[ignore = "requires offscreen GPU, RITA_TEST_BACKEND selects vulkan or dx12"]
fn offscreen_picking() -> Result<()> {
    let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
    let mut project = Project::open(&example().with_file_name("Gate.rita"), Some(&backend))?;
    let p = &project;
    let before = serde_json::to_vec(&p.snapshot())?;
    let mut v = Viewport::new(p)?;
    println!("GPU {}", v.renderer.capability_report());
    let stage_at = |dpi| {
        Stage::measure(
            Vec2::new(101.35, 72.45),
            Vec2::new(734., 445.),
            dpi,
            Vec2::new(1400., 880.),
        )
    };
    let stage = stage_at(1.25);
    let (image, _) = settle(&mut v, p, stage)?;
    edge(&mut v, p, stage, &image.unwrap())?;
    let center = stage.origin + Vec2::new(367., 222.);
    let first = v.frame();
    assert!(v.click(stage, center, first, 0));
    v.cancel_input();
    assert!(settle(&mut v, p, stage)?.1.is_none());
    assert!(v.click(stage, center, first, 0));
    let scaled = Stage {
        scale: 1.5,
        ..stage
    };
    assert!(settle(&mut v, p, scaled)?.1.is_none());
    assert!(v.click(stage, center, first, 0));
    assert!(v.begin(stage, center, Gesture::Pan));
    assert!(v.motion(stage, center + Vec2::new(2.2, 3.3), Some(Gesture::Pan)));
    v.end_drag();
    assert!(!v.motion(stage, center, Some(Gesture::Pan)));
    assert!(v.moved());
    assert!(!v.click(stage, center, first, 0));
    let (pan, stale) = settle(&mut v, p, stage)?;
    assert!(stale.is_none() && v.frame() > first);
    assert!(!v.click(stage, center, first, 0));
    let shown = v.shown.unwrap();
    assert_ne!(
        shown.output.grid.unwrap(),
        snapshot(p, shown.plan, v.base).grid.unwrap()
    );
    edge(&mut v, p, stage, &pan.unwrap())?;
    assert!(v.begin(stage, center, Gesture::Orbit));
    assert!(v.motion(stage, center + Vec2::new(22., 12.), Some(Gesture::Orbit)));
    assert!(!v.motion(stage, center, None));
    assert!(v.zoom(stage, center, 2.));
    assert!(v.camera.zoom > v.base.zoom && v.camera.angles != v.base.angles);
    let (rotated, _) = settle(&mut v, p, stage)?;
    edge(&mut v, p, stage, &rotated.unwrap())?;
    v.home();
    assert!(!v.moved());
    assert!(v.update(p, stage.area)?.is_none());
    assert!(v.waiting(stage.area));
    v.mode = PreviewMode::Scene;
    let stage2 = stage_at(1.5);
    let (scene, _) = settle(&mut v, p, stage2)?;
    assert_eq!(v.presented().unwrap().mode, PreviewMode::Scene);
    assert!(v.shown.unwrap().output.grid.is_none());
    edge(&mut v, p, stage2, &scene.unwrap())?;
    assert!(v.click(stage2, center, v.frame(), 0));
    assert!(settle(&mut v, p, Stage::default())?.1.is_none());
    assert!(v.presented().is_none());
    v.mode = PreviewMode::Pixel;
    v.resolution = (640, 360);
    let small = Stage::measure(stage.origin, Vec2::new(293., 185.), 1., stage.window);
    let (shrunk, _) = settle(&mut v, p, small)?;
    edge(&mut v, p, small, &shrunk.unwrap())?;
    assert_eq!(before, serde_json::to_vec(&p.snapshot())?);
    let pos = small.origin + Vec2::new(146., 92.);
    assert!(v.click(small, pos, v.frame(), 0));
    let tx = Transaction {
        source: p.snapshot().source.into(),
        expected_revision: 0,
        transaction_id: "projection".into(),
        commands: vec![EditorCommand {
            target: "scene".into(),
            component: "rita.camera".into(),
            field: "projection".into(),
            value: "Perspective".into(),
        }],
    };
    project.transact(&tx, true)?;
    let (perspective, stale) = settle(&mut v, &project, stage)?;
    assert!(stale.is_none() && v.shown.unwrap().output.grid.is_none());
    assert_eq!(v.camera.projection, Projection::Perspective);
    assert!(!v.click(stage, center, v.frame(), 0));
    edge(&mut v, &project, stage, &perspective.unwrap())?;
    assert!(v.click(stage, center, v.frame(), 1));
    v.mode = PreviewMode::Scene;
    let (scene, stale) = settle(&mut v, &project, stage)?;
    assert!(stale.is_none());
    edge(&mut v, &project, stage, &scene.unwrap())?;
    // 不動鏡頭或版面，只將原命中的門板移到隱藏圖層。舊結果不得套用到新版本。
    let saved_frame = v.frame();
    assert!(v.click(stage, center, saved_frame, 1));
    let hide = Transaction {
        source: project.snapshot().source.into(),
        expected_revision: 1,
        transaction_id: "hide".into(),
        commands: vec![EditorCommand {
            target: "40000000000000000000000000000001".into(),
            component: "rita.mesh_instance".into(),
            field: "layers".into(),
            value: 1.into(),
        }],
    };
    project.transact(&hide, true)?;
    let (_, old_hit) = settle(&mut v, &project, stage)?;
    assert!(old_hit.is_none() && v.frame() > saved_frame);
    assert!(!v.click(stage, center, saved_frame, 2));
    assert!(v.click(stage, center, v.frame(), 2));
    let background = settle(&mut v, &project, stage)?.1.unwrap();
    assert!(background.object.is_none());
    println!(
        "STALE {}",
        serde_json::json!({"previous":saved_frame,"current":v.frame(),"revision":project.snapshot().revision,
        "old_hit_accepted":old_hit.is_some(),"new_center":background.object})
    );
    Ok(())
}

/// 將內嵌 glTF 加到暫存場景，以實際新增色塊驗證網格 ID，並比較復原前後畫面。
#[test]
#[ignore = "requires offscreen GPU, RITA_TEST_BACKEND selects vulkan or dx12"]
fn offscreen_model() -> Result<()> {
    let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
    let (_tmp, path) = crate::project::tests::fixture()?;
    std::fs::copy(
        example().parent().unwrap().join("assets/fin.gltf"),
        path.parent().unwrap().join("content/fin.gltf"),
    )?;
    // 從 +Z 正視三角形，避免測試場景既有的大立方體遮住新增幾何。
    let mut settings: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    settings["camera"]["yaw"] = 0.into();
    settings["camera"]["pitch"] = 0.into();
    std::fs::write(&path, settings.to_string())?;
    let mut p = Project::open(&path, Some(&backend))?;
    let job = p.begin_import("fin.gltf", None)?;
    p.publish(job.run()?)?;
    let tx = p.model_transaction(&p.assets.catalog.models[0].guid, None)?;
    let mut view = Viewport::new(&p)?;
    let stage = Stage::measure(Vec2::ZERO, Vec2::new(640., 360.), 1., Vec2::new(640., 360.));
    let before = settle(&mut view, &p, stage)?.0.unwrap();
    p.transact(&tx, true)?;
    let after = settle(&mut view, &p, stage)?.0.unwrap();
    let changed: Vec<_> = before
        .as_bytes(0)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_bytes(0).unwrap().as_chunks::<4>().0.iter())
        .enumerate()
        .filter_map(|(i, (a, b))| (a != b && b[2] > b[1] && b[1] > b[0]).then_some(i))
        .collect();
    ensure!(changed.len() > 20, "imported triangle not visible");
    let index = changed[changed.len() / 2];
    let plan = view.shown.unwrap().plan;
    let w = plan.display.0 as usize;
    let pos = stage.origin
        + stage.offset(plan)
        + Vec2::new((index % w) as f32 + 0.5, (index / w) as f32 + 0.5);
    assert!(view.click(stage, pos, view.frame(), p.snapshot().revision));
    let hit = settle(&mut view, &p, stage)?.1.unwrap();
    assert_eq!(
        hit.object,
        Some(u128::from_str_radix(&tx.commands[0].target, 16)?)
    );
    let source = p.snapshot().source.to_owned();
    p.restore(
        crate::project::commands::Direction::Undo,
        &source,
        p.snapshot().revision,
    )?;
    let restored = settle(&mut view, &p, stage)?.0.unwrap();
    assert!(before.as_bytes(0) == restored.as_bytes(0));
    let source = p.snapshot().source.to_owned();
    p.restore(
        crate::project::commands::Direction::Redo,
        &source,
        p.snapshot().revision,
    )?;
    assert!(after.as_bytes(0) == settle(&mut view, &p, stage)?.0.unwrap().as_bytes(0));
    let file = path.parent().unwrap().join("content/fin.gltf");
    let mut doc: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
    doc["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"] =
        serde_json::json!([0., 0., 1., 1.]);
    std::fs::write(file, doc.to_string())?;
    let job = p.begin_import("fin.gltf", None)?;
    p.publish(job.run()?)?;
    let updated = settle(&mut view, &p, stage)?.0.unwrap();
    let pixels = updated.as_bytes(0).unwrap();
    ensure!(
        changed
            .iter()
            .all(|i| pixels[i * 4..i * 4 + 3] == [255, 0, 0]),
        "reimport did not replace every Fin pixel"
    );
    println!(
        "MODEL {backend} changed={} pick=Fin undo=identical redo=identical reimport=blue",
        changed.len()
    );
    Ok(())
}

/// 由真實影像的差異區拾取模板子節點，確認覆寫、重設與 Undo 的投影。
#[test]
#[ignore = "requires offscreen GPU, RITA_TEST_BACKEND selects vulkan or dx12"]
fn offscreen_prefab() -> Result<()> {
    use anyhow::Context;
    let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
    let (_tmp, mut p, _, mut tx) = crate::project::prefab::tests::pair()?;
    p.backend = backend.clone();
    let mut view = Viewport::new(&p)?;
    let stage = Stage::measure(Vec2::ZERO, Vec2::new(640., 360.), 1., Vec2::new(640., 360.));
    let before = settle(&mut view, &p, stage)?.0.unwrap();
    p.transact(&tx, true)?;
    let image = settle(&mut view, &p, stage)?.0.unwrap();
    let changed: Vec<_> = before
        .as_bytes(0)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(image.as_bytes(0).unwrap().as_chunks::<4>().0)
        .enumerate()
        .filter_map(|(i, (a, b))| (a != b).then_some(i))
        .collect();
    ensure!(changed.len() > 100, "instance not visible");
    let index = changed[changed.len() / 2];
    let plan = view.shown.unwrap().plan;
    let w = plan.display.0 as usize;
    let pos = stage.origin
        + stage.offset(plan)
        + Vec2::new((index % w) as f32 + 0.5, (index / w) as f32 + 0.5);
    assert!(view.click(stage, pos, view.frame(), p.snapshot().revision));
    let hit = settle(&mut view, &p, stage)?
        .1
        .unwrap()
        .object
        .context("no prefab hit")?;
    let instance = &p.snapshot().scene.prefabs()[0];
    let child = format!("{hit:032x}");
    assert_eq!(
        instance.origin(&child),
        Some("10000000000000000000000000000002")
    );
    let root = instance.root.clone();
    let path = instance.source.clone();
    tx.commands = vec![EditorCommand {
        target: child,
        component: "rita.transform".into(),
        field: "translation".into(),
        value: serde_json::json!([0., -1., 0.]),
    }];
    tx.transaction_id = "prefab-move".into();
    tx.source = p.snapshot().source.into();
    tx.expected_revision = p.snapshot().revision;
    p.transact(&tx, true)?;
    let moved = settle(&mut view, &p, stage)?.0.unwrap();
    assert!(moved.as_bytes(0) != image.as_bytes(0));
    p.transact(
        &p.prefab_transaction(&path, Some(&root), "revert_all")?,
        true,
    )?;
    assert!(settle(&mut view, &p, stage)?.0.unwrap().as_bytes(0) == image.as_bytes(0));
    let source = p.snapshot().source.to_owned();
    p.restore(
        crate::project::commands::Direction::Undo,
        &source,
        p.snapshot().revision,
    )?;
    assert!(settle(&mut view, &p, stage)?.0.unwrap().as_bytes(0) == moved.as_bytes(0));
    println!(
        "PREFAB {backend} pixels={} hit={hit:032x} revert=identical undo=identical",
        changed.len()
    );
    Ok(())
}

/// 只收目前工作階段的實際離屏影像，過期回覆不能短暫顯示。
fn play_image(
    view: &mut Viewport,
    p: &Project,
    area: (u32, u32),
    play: &Play,
) -> Result<Arc<RenderImage>> {
    let start = Instant::now();
    loop {
        if let Some(frame) = view.update_source(p, area, Some(play))? {
            assert_eq!(
                view.shown.unwrap().play,
                Some((play.session(), play.tick()))
            );
            return Ok(frame);
        }
        ensure!(
            start.elapsed() < Duration::from_secs(10),
            "Play GPU timeout"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 刻意讓第一局位移後的 GPU 讀回跨越 Stop 和下一次 Play，驗證過期拒收與原稿復原。
#[test]
#[ignore = "requires offscreen GPU, RITA_TEST_BACKEND selects vulkan or dx12"]
fn offscreen_play() -> Result<()> {
    use rita_platform::{HostEvent, HostKey};
    let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
    let p = Project::open(&example().with_file_name("Gate.rita"), Some(&backend))?;
    let mut view = Viewport::new(&p)?;
    let stage = Stage::measure(Vec2::ZERO, Vec2::new(640., 360.), 1., Vec2::new(640., 360.));
    let before = settle(&mut view, &p, stage)?.0.unwrap();
    let id = 0x40000000000000000000000000000001;
    let mut play = Play::start(&p, id)?;
    let first = play.session();
    let initial = play_image(&mut view, &p, stage.area, &play)?;
    assert!(initial.as_bytes(0) == before.as_bytes(0));
    play.focus(true);
    play.event(
        first,
        HostEvent::Key {
            key: HostKey::KeyD,
            pressed: true,
        },
    );
    play.pause(true)?;
    play.step()?;
    let moved = play_image(&mut view, &p, stage.area, &play)?;
    assert!(moved.as_bytes(0) != initial.as_bytes(0));
    play.advance(Duration::from_millis(80));
    assert!(view.update_source(&p, stage.area, Some(&play))?.is_none());
    assert!(view.pending.is_none());
    play.step()?;
    assert!(view.update_source(&p, stage.area, Some(&play))?.is_none());
    assert_eq!(view.pending.unwrap().play, Some((first, 2)));
    play.stop();
    let next = Play::start(&p, id)?;
    let second = next.session();
    assert_ne!(first, second);
    let fresh = play_image(&mut view, &p, stage.area, &next)?;
    assert!(fresh.as_bytes(0) == initial.as_bytes(0));
    next.stop();
    let edit = settle(&mut view, &p, stage)?.0.unwrap();
    assert!(before.as_bytes(0) == edit.as_bytes(0));
    println!(
        "PLAY {backend} sessions={first},{second} stale_tick=2 accepted=false step=changed restart=identical edit=identical"
    );
    Ok(())
}
