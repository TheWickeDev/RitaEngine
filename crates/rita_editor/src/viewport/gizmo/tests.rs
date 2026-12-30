//! Transform gizmo 的交易、投影與離屏驗收。
use super::*;
use crate::project::example;
use crate::viewport::{navigation::Orbit, tests::settle};
use rita_render::{RenderOutput, viewport::PreviewMode};

const ROOT: u128 = 0x40000000000000000000000000000001;
const POST: u128 = ROOT + 2;

/// 建立不依賴 GPU 的 Gate 拖曳起點。與正式路徑使用同一份軸投影。
fn fixture(p: &Project, id: u128, tool: Tool, local: bool, axis: usize) -> Result<Drag> {
    let (n, parent) = target(p, id)?;
    let stage = Stage::measure(
        Vec2::ZERO,
        Vec2::new(960., 540.),
        1.,
        Vec2::new(1200., 850.),
    );
    let plan = PreviewMode::Scene.plan((320, 180), stage.area).unwrap();
    let overlay = Overlay {
        id,
        dpi: 1.,
        local,
        tool,
        axis: None,
        preview: None,
    };
    let image = ImageFrame {
        play: None,
        plan,
        output: RenderOutput {
            grid: None,
            frame_id: 1,
            target_generation: 1,
            width: 960,
            height: 540,
        },
        revision: p.snapshot().revision,
        camera: Orbit::from(p.snapshot().camera),
        overlay: Some(overlay),
    };
    let handles = Handles::new(p, image, overlay).unwrap();
    let start = handles.center + handles.direction(axis) * 60.;
    Ok(Drag {
        id,
        stage,
        options: Options {
            tool,
            local,
            snap: true,
        },
        parent,
        initial: Pose {
            pos: n.local.translation,
            rot: n.local.rotation,
            scale: n.local.scale,
        },
        source: p.snapshot().source.into(),
        revision: image.revision,
        handles,
        axis,
        start,
        image_origin: Vec2::ZERO,
        preview: None,
        status: String::new(),
    })
}

/// 驗證非均勻父縮放下的世界格線及局部位移，並以旋轉後的選取驗證兩種軸向不同。
#[test]
fn coordinate_spaces() -> Result<()> {
    let mut p = Project::open(&example().with_file_name("Gate.rita"), None)?;
    let world = fixture(&p, POST, Tool::Move, false, 0)?;
    let end = world.start + world.handles.direction(0) * 22.;
    let (Some(pose), _) = world.sample(end)? else {
        anyhow::bail!("expected move")
    };
    let moved = world.parent.transform_point3(pose.pos);
    assert!((moved.x * 4. - (moved.x * 4.).round()).abs() < 1e-5);
    assert!(pose.scale == world.initial.scale && pose.rot == world.initial.rot);
    let tx = world.transaction(pose);
    p.transact(&tx, true)?;
    let after = target(&p, POST)?.0.object.model;
    assert!((after[12] - moved.x).abs() < 1e-5);
    let mut turn = fixture(&p, POST, Tool::Rotate, true, 2)?;
    turn.start = turn.handles.center + turn.handles.plane(2) * Vec2::X;
    let end = turn.handles.center + turn.handles.plane(2) * Vec2::Y;
    let rotated = turn.sample(end)?.0.unwrap();
    p.transact(&turn.transaction(rotated), true)?;
    let local = fixture(&p, POST, Tool::Move, true, 0)?;
    let world = fixture(&p, POST, Tool::Move, false, 0)?;
    assert!(
        local
            .handles
            .direction(0)
            .dot(world.handles.direction(0))
            .abs()
            < 0.5
    );
    let local_end = local.start + local.handles.direction(0) * 40.;
    let delta = local.sample(local_end)?.0.unwrap().pos - local.initial.pos;
    assert!(
        delta.x.abs() < 1e-5
            && delta.y > 0.
            && (delta.y * 4. - (delta.y * 4.).round()).abs() < 1e-5
    );
    assert!(p.transact(&tx, true).is_err());
    Ok(())
}

/// 旋轉或世界縮放不可靜默產生剪切，取消、無位移、過期版本及非法尺度不得提交。
#[test]
fn rejected_drags() -> Result<()> {
    let mut p = Project::open(&example().with_file_name("Gate.rita"), None)?;
    let mut turn = fixture(&p, POST, Tool::Rotate, false, 2)?;
    turn.start = turn.handles.center + turn.handles.plane(2) * Vec2::X;
    let bad = turn.handles.center + turn.handles.plane(2) * Vec2::from_angle(0.5);
    assert!(turn.sample(bad).unwrap_err().to_string().contains("shear"));
    let mut scale = fixture(&p, ROOT, Tool::Scale, true, 0)?;
    let start = scale.start;
    let stage = scale.stage;
    let axis = scale.handles.direction(0);
    assert!(scale.sample(start)?.0.is_none());
    assert!(scale.sample(start - axis * 90.).is_err());
    assert!(scale.sample(Vec2::NAN).is_err());
    let pose = scale.sample(start + axis * 21.)?.0.unwrap();
    assert!((pose.scale.x - 2.6).abs() < 1e-5);
    scale.options.snap = false;
    assert!((scale.sample(start + axis * 21.)?.0.unwrap().scale.x - 2.525).abs() < 1e-5);
    let tx = scale.transaction(pose);
    let mut tools = Tools {
        options: scale.options,
        drag: Some(scale),
        ..Default::default()
    };
    tools.motion(stage, start + axis * 20.);
    assert!(tools.drag.as_ref().unwrap().preview.is_some());
    tools.motion(stage, start - axis * 90.);
    assert!(tools.drag.as_ref().unwrap().preview.is_none());
    tools.cancel();
    assert!(tools.finish(&p, stage, start)?.is_none());
    assert_eq!(p.snapshot().history_depth, 0);
    let stale = fixture(&p, ROOT, Tool::Move, true, 0)?;
    tools.options = stale.options;
    tools.drag = Some(stale);
    p.transact(&tx, true)?;
    assert!(tools.finish(&p, stage, start).is_err());
    assert_eq!(p.snapshot().revision, 1);
    Ok(())
}

/// 由測試明確指定輸出目錄時保留實際顯示的影像。BGRA 轉回 RGBA，檔名依工具和 DPI 分開。
fn capture(
    image: &gpui::RenderImage,
    plan: rita_render::viewport::ViewportPlan,
    tool: Tool,
    dpi: f32,
) -> Result<()> {
    if let Some(path) = std::env::var_os("RITA_GIZMO_DIR") {
        let mut bytes = image.as_bytes(0).unwrap().to_vec();
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        image::save_buffer(
            std::path::Path::new(&path).join(format!("{tool:?}-{}.png", (dpi * 100.) as u32)),
            &bytes,
            plan.display.0,
            plan.display.1,
            image::ColorType::Rgba8,
        )?;
    }
    Ok(())
}

/// 由投影把手模擬一整次按下、多次移動及釋放，對照預覽、提交和父子矩陣。
fn gesture(p: &mut Project, v: &mut Viewport, stage: Stage, tool: Tool, local: bool) -> Result<()> {
    v.tools.options = Options {
        tool,
        local,
        snap: true,
    };
    v.tools.bind(p, stage, Some(ROOT));
    let image = settle(v, p, stage)?.0.unwrap();
    let shown = v.shown.unwrap();
    let handles = Handles::new(p, shown, shown.overlay.unwrap()).unwrap();
    let offset = stage.origin + stage.offset(shown.plan);
    let center = offset + handles.center;
    let (axis, start, end) = if tool == Tool::Rotate {
        let ring = handles.plane(2);
        (
            2,
            center + ring * Vec2::from_angle(0.6),
            center + ring * Vec2::from_angle(1.06),
        )
    } else {
        let u = handles.direction(0);
        (0, center + u * 52., center + u * 74.)
    };
    let revision = p.snapshot().revision;
    let history = p.snapshot().history_depth;
    let before = serde_json::to_vec(&p.snapshot())?;
    let frame = v.frame();
    assert!(!v.grab(p, stage, start, frame - 1));
    assert!(!v.grab(p, stage, stage.origin, frame));
    assert!(v.click(stage, center, frame, revision));
    assert!(v.grab(p, stage, start, frame));
    assert_eq!(v.tools.drag.as_ref().unwrap().axis, axis);
    assert!(v.requested.is_none());
    // 取消時即使預覽在 GPU 排隊，也不得復活。
    assert!(v.tools.motion(stage, end));
    v.update(p, stage.area)?;
    v.cancel_input();
    assert!(settle(v, p, stage)?.1.is_none());
    assert!(v.shown.unwrap().overlay.unwrap().preview.is_none());
    assert!(v.click(stage, center, v.frame(), revision));
    assert_eq!(settle(v, p, stage)?.1.unwrap().object, Some(ROOT));
    assert!(v.grab(p, stage, start, v.frame()));
    for step in 1..=12 {
        assert!(v.tools.motion(stage, start.lerp(end, step as f32 / 12.)));
    }
    let preview = settle(v, p, stage)?.0.unwrap();
    let displayed = v.shown.unwrap();
    let overlay = displayed.overlay.unwrap();
    assert!(overlay.preview.is_some());
    assert_ne!(preview.as_bytes(0), image.as_bytes(0));
    capture(&preview, displayed.plan, tool, stage.scale)?;
    let mut expected = crate::viewport::snapshot(p, displayed.plan, displayed.camera);
    overlay.preview(p, &mut expected)?;
    assert_eq!(before, serde_json::to_vec(&p.snapshot())?);
    let tx = v.tools.finish(p, stage, end)?.unwrap();
    assert!(v.tools.finish(p, stage, end)?.is_none());
    let receipt = p.transact(&tx, true)?;
    assert_eq!(receipt.revision, revision + 1);
    assert_eq!(p.snapshot().history_depth, history + 1);
    for object in &expected.objects {
        let actual = target(p, object.id)?.0.object.model;
        assert!(
            object
                .model
                .iter()
                .zip(actual)
                .all(|(a, b)| (a - b).abs() < 1e-4)
        );
    }
    // 以同一裝置的實際讀回比對兩個方向，復原前排隊的點擊不能套到新版本。
    use crate::project::commands::Direction;
    let committed = settle(v, p, stage)?.0.unwrap();
    assert!(v.shown.unwrap().overlay.unwrap().preview.is_none());
    assert_ne!(image.as_bytes(0), committed.as_bytes(0));
    let frame_after = v.frame();
    let source = p.snapshot().source.to_owned();
    assert!(v.click(stage, center, frame_after, receipt.revision));
    let undo = p.restore(Direction::Undo, &source, receipt.revision)?;
    let (restored, stale) = settle(v, p, stage)?;
    assert!(stale.is_none());
    assert_eq!(restored.unwrap().as_bytes(0), image.as_bytes(0));
    assert_eq!(undo.source, tx.source);
    assert_eq!(undo.history_depth, history);
    assert_eq!(undo.redo_depth, 1);
    let undo_frame = v.frame();
    let redo = p.restore(Direction::Redo, &undo.source, undo.revision)?;
    let reapplied = settle(v, p, stage)?.0.unwrap();
    assert_eq!(reapplied.as_bytes(0), committed.as_bytes(0));
    assert_eq!(redo.source, source);
    assert_eq!(redo.history_depth, history + 1);
    assert_eq!(redo.redo_depth, 0);
    assert!(frame_after < undo_frame && undo_frame < v.frame());
    println!(
        "HISTORY {}",
        json!({"tool":format!("{tool:?}"),"dpi":stage.scale,"mode":shown.plan.mode.label(),
        "frames":[frame_after,undo_frame,v.frame()],"undo":undo,"redo":redo,"matching_images":true,"stale_pick":false})
    );
    println!(
        "GIZMO {}",
        json!({"tool":format!("{tool:?}"),"mode":shown.plan.mode.label(),"local":local,"dpi":stage.scale,
        "projection":format!("{:?}",shown.camera.projection),"frame":frame,"preview":displayed.output.frame_id,"committed":frame_after,
        "display":shown.plan.display,"origin":shown.plan.origin,"steps":12,"history":p.snapshot().history_depth,"receipt":receipt})
    );
    Ok(())
}

/// 在不同 DPI、投影與預覽模式執行所有工具，全程不初始化 GPUI Application。
#[test]
#[ignore = "requires offscreen GPU, RITA_TEST_BACKEND selects vulkan or dx12"]
fn offscreen_gizmos() -> Result<()> {
    let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".to_owned());
    for (dpi, width, height) in [(1., 754., 452.), (1.5, 650., 415.), (2., 512., 315.)] {
        let mut p = Project::open(&example().with_file_name("Gate.rita"), Some(&backend))?;
        if dpi == 1.5 {
            let tx = Transaction {
                source: p.snapshot().source.into(),
                expected_revision: 0,
                transaction_id: "lens".into(),
                commands: vec![EditorCommand {
                    target: "scene".into(),
                    component: "rita.camera".into(),
                    field: "projection".into(),
                    value: json!("Perspective"),
                }],
            };
            p.transact(&tx, true)?;
        }
        let stage = Stage::measure(
            Vec2::new(122.25, 64.5),
            Vec2::new(width, height),
            dpi,
            Vec2::new(1200., 850.),
        );
        let mut v = Viewport::new(&p)?;
        if dpi == 2. {
            v.mode = PreviewMode::Scene;
        }
        gesture(&mut p, &mut v, stage, Tool::Move, dpi == 1.5)?;
        gesture(&mut p, &mut v, stage, Tool::Scale, dpi == 2.)?;
        gesture(&mut p, &mut v, stage, Tool::Rotate, dpi != 1.)?;
    }
    Ok(())
}
