//! 不啟動 GPUI 的真人輸入、作者隔離與試玩生命週期測試。
use super::*;
use crate::project::{
    commands::{EditorCommand, Transaction},
    example,
    prefab::tests::pair,
};
use rita_platform::{HostKey, HostMouseButton};
use serde_json::json;

const ROOT: u128 = 0x40000000000000000000000000000001;

/// 檢查未另存的作者值已進入新 World，兩局之間不洩漏變換、輸入和歷史。
#[test]
fn isolated_sessions() -> Result<()> {
    let mut project = Project::open(&example().with_file_name("Gate.rita"), None)?;
    let tx = Transaction {
        source: project.snapshot().source.into(),
        expected_revision: 0,
        transaction_id: "unsaved".into(),
        commands: vec![
            EditorCommand {
                target: format!("{ROOT:032x}"),
                component: "sample.gate".into(),
                field: "opening".into(),
                value: json!(0.75),
            },
            EditorCommand {
                target: format!("{ROOT:032x}"),
                component: "rita.transform".into(),
                field: "translation".into(),
                value: json!([3., 2., 1.]),
            },
        ],
    };
    project.transact(&tx, true)?;
    let before = serde_json::to_vec(&project.snapshot())?;
    let mut play = Play::start(&project, ROOT)?;
    assert_eq!(play.scene.encode()?, project.document.encode()?);
    assert_eq!(play.revision, 1);
    let first = play.session();
    let old = play.objects(u32::MAX);
    assert_eq!(old[0].model[12..15], [3., 2., 1.]);
    assert_ne!(play.runtime.world().id(), project.edit.world().id());
    let dt = play.runtime.world().resource::<Time<Fixed>>().timestep();
    play.focus(true);
    play.event(
        first,
        HostEvent::Key {
            key: HostKey::KeyD,
            pressed: true,
        },
    );
    play.advance(dt * 3);
    assert_eq!(play.tick(), 3);
    let moved = play.objects(u32::MAX);
    for (a, b) in old.iter().zip(&moved) {
        assert!(b.model[12] > a.model[12]);
    }
    assert_eq!(project.snapshot().nodes[0].object.model, old[0].model);
    play.stop();
    let mut second = Play::start(&project, ROOT)?;
    assert_ne!(first, second.session());
    second.focus(true);
    second.event(
        first,
        HostEvent::Key {
            key: HostKey::KeyD,
            pressed: true,
        },
    );
    second.advance(dt);
    assert_eq!(second.objects(u32::MAX), old);
    second.stop();
    assert_eq!(before, serde_json::to_vec(&project.snapshot())?);
    Ok(())
}

/// 驗證短按、拖曳、焦點釋放、暫停及單步，零步保留邊緣，追趕只消費一次。
#[test]
fn focused_steps() -> Result<()> {
    let project = Project::open(&example().with_file_name("Gate.rita"), None)?;
    let mut play = Play::start(&project, ROOT)?;
    let session = play.session();
    let dt = play.runtime.world().resource::<Time<Fixed>>().timestep();
    let tap = |play: &mut Play, key| {
        for pressed in [true, false] {
            play.event(session, HostEvent::Key { key, pressed });
        }
    };
    tap(&mut play, HostKey::KeyE);
    play.focus(true);
    play.event(
        session,
        HostEvent::Key {
            key: HostKey::KeyA,
            pressed: true,
        },
    );
    play.focus(false);
    play.focus(true);
    assert!(play.step().is_err());
    play.advance(dt / 2);
    assert_eq!(play.tick(), 0);
    tap(&mut play, HostKey::KeyD);
    tap(&mut play, HostKey::KeyE);
    play.event(
        session,
        HostEvent::MouseButton {
            button: HostMouseButton::Left,
            pressed: true,
        },
    );
    play.event(session, HostEvent::MouseMotion { dx: 3., dy: -4. });
    play.event(
        session,
        HostEvent::MouseButton {
            button: HostMouseButton::Left,
            pressed: false,
        },
    );
    play.advance(Duration::ZERO);
    play.pause(true)?;
    play.advance(dt * 5);
    assert_eq!(play.tick(), 0);
    play.step()?;
    assert_eq!(play.tick(), 1);
    let input = play.runtime.world().resource::<ActionInput>();
    assert_eq!(input.travel, [1., 0., 0.]);
    assert_eq!(input.look_delta, [3., -4.]);
    assert_eq!(input.edges.len(), 6);
    assert_eq!(play.interactions(), 1);
    let one = play.objects(u32::MAX);
    play.advance(dt * 3);
    assert_eq!(play.tick(), 1);
    play.step()?;
    assert_eq!(play.tick(), 2);
    assert_eq!(play.objects(u32::MAX), one);
    play.pause(false)?;
    tap(&mut play, HostKey::KeyE);
    play.advance(dt * 3);
    assert_eq!(play.tick(), 5);
    assert_eq!(play.interactions(), 2);
    assert_eq!(
        *play.runtime.world().resource::<ActionInput>(),
        ActionInput::default()
    );
    play.advance(dt - dt / 2);
    assert_eq!(play.tick(), 6);
    Ok(())
}

/// 來源在開局前變動時拒絕新局，已固定的舊局不再追蹤磁碟。
#[test]
fn play_prefab_gate() -> Result<()> {
    let (_tmp, mut p, file, tx) = pair()?;
    let target = u128::from_str_radix(&tx.commands[0].target, 16)?;
    p.transact(&tx, true)?;
    let mut play = Play::start(&p, target)?;
    assert!(play.scene.prefabs().is_empty());
    assert_eq!(play.scene.entity_ids().count(), 4);
    assert_eq!(p.snapshot().scene.prefabs().len(), 1);
    let before = serde_json::to_vec(&p.snapshot())?;
    std::fs::write(file, b"{}")?;
    assert!(Play::start(&p, target).is_err());
    play.advance(Duration::from_millis(20));
    assert_eq!(play.tick(), 1);
    play.stop();
    assert_eq!(before, serde_json::to_vec(&p.snapshot())?);
    Ok(())
}
