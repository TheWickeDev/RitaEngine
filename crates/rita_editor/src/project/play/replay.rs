//! 固定 tick 輸入與無視窗比對。控制序列只改變呈現時間，不按影格消費輸入。
use super::*;
use rita_core::input::ActionEdge;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    version: u32,
    id: String,
    scene: String,
    source: String,
    inputs: std::collections::BTreeMap<String, String>,
    initial: String,
    target: String,
    step_ns: u64,
    tolerance: f32,
    ticks: Vec<Sample>,
    controls: Vec<Control>,
    alternate: Vec<Control>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    tick: u64,
    input: ActionInput,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "op", deny_unknown_fields)]
enum Control {
    Frame { ns: u64 },
    Pause,
    Resume,
    Step,
    Stop,
}

#[derive(Serialize)]
struct Pose {
    id: String,
    local: [f32; 3],
    world: [f32; 16],
}

#[derive(Serialize)]
struct Observation {
    tick: u64,
    input: ActionInput,
    interactions: u64,
    poses: Vec<Pose>,
}

#[derive(Resource)]
pub(super) struct Tape {
    samples: Vec<Sample>,
    observations: Vec<Observation>,
    missing: Option<u64>,
}

/// 排在真人輸入發布之後，逐 tick 完整取代 ActionInput，索引缺步即記錄不可比較。
pub(super) fn inject(
    tape: Option<ResMut<Tape>>,
    driver: Res<Driver>,
    mut input: ResMut<ActionInput>,
) {
    let Some(mut tape) = tape else { return };
    if let Some(sample) = tape.samples.get(driver.tick as usize) {
        *input = sample.input.clone();
    } else {
        tape.missing.get_or_insert(driver.tick + 1);
        *input = ActionInput::default();
    }
}

/// 固定排程尾端記下已傳播的矩陣，依穩定 ID 排序，不把 ECS handle 寫入報告。
pub(super) fn observe(
    tape: Option<ResMut<Tape>>,
    driver: Res<Driver>,
    members: Res<Members>,
    input: Res<ActionInput>,
    q: Query<(&Transform, &GlobalTransform)>,
) {
    let Some(mut tape) = tape else { return };
    if tape.missing.is_some() {
        return;
    }
    let poses = members
        .0
        .iter()
        .filter_map(|&(id, e)| {
            let (local, world) = q.get(e).ok()?;
            Some(Pose {
                id: format!("{id:032x}"),
                local: local.translation.to_array(),
                world: world.to_matrix().to_cols_array(),
            })
        })
        .collect();
    tape.observations.push(Observation {
        tick: driver.tick,
        input: input.clone(),
        interactions: driver.interactions,
        poses,
    });
}

/// 取得與目前專案、作者版本及 Core 步長綁定的可執行四步範例。
fn example(project: &Project) -> Result<Case> {
    use Control::*;
    let target = project
        .snapshot()
        .nodes
        .iter()
        .find(|n| n.layers & project.settings.layers != 0)
        .context("no visible target")?
        .object
        .id;
    let play = Play::start(project, target)?;
    let step = play
        .runtime
        .world()
        .resource::<Time<Fixed>>()
        .timestep()
        .as_nanos() as u64;
    play.stop();
    let mut ticks: Vec<_> = (1..=4)
        .map(|tick| Sample {
            tick,
            input: ActionInput::default(),
        })
        .collect();
    ticks[0].input.travel = [1., 0., 0.];
    for action in [Action::StrafeRight, Action::Interact] {
        for pressed in [true, false] {
            ticks[0].input.edges.push(ActionEdge { action, pressed });
        }
    }
    ticks[1].input.look_delta = [6., -3.];
    ticks[2].input.movement = [0., 1.];
    Ok(Case {
        version: 1,
        id: "play-smoke".into(),
        scene: project.settings.scene.clone(),
        source: project.snapshot().source.into(),
        inputs: project.inputs.clone(),
        initial: "authored".into(),
        target: format!("{target:032x}"),
        step_ns: step,
        tolerance: 0.00001,
        ticks,
        controls: vec![
            Frame { ns: 0 },
            Frame { ns: step },
            Pause,
            Frame { ns: step * 4 },
            Step,
            Resume,
            Frame { ns: step * 2 },
            Stop,
        ],
        alternate: vec![
            Frame { ns: step / 2 },
            Frame {
                ns: step * 2 - step / 2,
            },
            Pause,
            Step,
            Resume,
            Frame { ns: step },
            Stop,
        ],
    })
}

impl Case {
    /// 兩條控制流共同使用同一份完整、有限且來源相符的輸入資料。
    fn validate(&self, project: &Project) -> Result<u128> {
        ensure!(
            self.version == 1
                && !self.id.trim().is_empty()
                && self.id.len() <= 128
                && self.initial == "authored",
            "incomparable case version or initial state"
        );
        ensure!(
            self.scene == project.settings.scene
                && self.inputs == project.inputs
                && self.source == project.snapshot().source,
            "incomparable scene or dependencies"
        );
        ensure!(
            self.target.len() == 32 && self.target.bytes().all(|c| c.is_ascii_hexdigit()),
            "invalid target"
        );
        ensure!(
            (0.0..=0.001).contains(&self.tolerance),
            "invalid absolute tolerance"
        );
        ensure!(
            !self.ticks.is_empty()
                && self.ticks.len() <= 4096
                && self.ticks.len() * project.snapshot().nodes.len() <= 65536,
            "case exceeds observation budget"
        );
        for (i, t) in self.ticks.iter().enumerate() {
            ensure!(
                t.tick == i as u64 + 1,
                "incomparable: missing or unordered tick {}",
                i + 1
            );
            ensure!(
                t.input.edges.len() <= 128
                    && t.input
                        .movement
                        .iter()
                        .chain(&t.input.travel)
                        .all(|v| matches!(*v, -1. | 0. | 1.))
                    && t.input.look_delta.iter().all(|v| v.is_finite()),
                "invalid action at tick {}",
                t.tick
            );
        }
        Ok(u128::from_str_radix(&self.target, 16)?)
    }

    /// 獨立開局，依序套用影格與控制命令，核對步長、暫停及結束邊界。
    fn run(
        &self,
        project: &Project,
        controls: &[Control],
    ) -> Result<(u64, Vec<Observation>, Vec<u64>)> {
        let target = self.validate(project)?;
        ensure!(
            controls.len() <= 16384 && matches!(controls.last(), Some(Control::Stop)),
            "expected final Stop"
        );
        let mut play = Play::start(project, target)?;
        ensure!(
            Duration::from_nanos(self.step_ns)
                == play.runtime.world().resource::<Time<Fixed>>().timestep(),
            "incomparable fixed timestep"
        );
        play.runtime.world_mut().insert_resource(Tape {
            samples: self.ticks.clone(),
            observations: vec![],
            missing: None,
        });
        let mut progress = Vec::new();
        for (i, control) in controls.iter().enumerate() {
            let before = play.tick();
            match *control {
                Control::Frame { ns } => {
                    ensure!(ns <= 100_000_000, "frame exceeds 100 ms");
                    play.advance(Duration::from_nanos(ns));
                    ensure!(
                        !play.paused() || before == play.tick(),
                        "paused frame advanced"
                    );
                }
                Control::Pause => play.pause(true)?,
                Control::Resume => play.pause(false)?,
                Control::Step => play.step()?,
                Control::Stop => ensure!(i + 1 == controls.len(), "early Stop"),
            }
            if let Some(tick) = play.runtime.world().resource::<Tape>().missing {
                anyhow::bail!("incomparable: missing input tick {tick}")
            }
            progress.push(play.tick());
        }
        let tape = play.runtime.world_mut().remove_resource::<Tape>().unwrap();
        ensure!(
            tape.observations.len() == self.ticks.len(),
            "incomparable: observed {} of {} ticks",
            tape.observations.len(),
            self.ticks.len()
        );
        let session = play.session();
        play.stop();
        Ok((session, tape.observations, progress))
    }
}

/// 依 tick、穩定目標與欄位順序回報第一個差異，離散值精確比對。
fn compare(a: &[Observation], b: &[Observation], tolerance: f32) -> Result<()> {
    ensure!(a.len() == b.len(), "incomparable tick counts");
    for (left, right) in a.iter().zip(b) {
        let tick = left.tick;
        ensure!(
            tick == right.tick && left.input == right.input,
            "incomparable input at tick {tick}"
        );
        ensure!(
            left.interactions == right.interactions,
            "tick {tick} session.interactions expected {} actual {}",
            left.interactions,
            right.interactions
        );
        ensure!(
            left.poses.len() == right.poses.len(),
            "tick {tick} world.count expected {} actual {}",
            left.poses.len(),
            right.poses.len()
        );
        for (x, y) in left.poses.iter().zip(&right.poses) {
            ensure!(
                x.id == y.id,
                "tick {tick} world.id expected {} actual {}",
                x.id,
                y.id
            );
            for (key, l, r) in [
                ("local", x.local.as_slice(), y.local.as_slice()),
                ("world", x.world.as_slice(), y.world.as_slice()),
            ] {
                for (i, (v, w)) in l.iter().zip(r).enumerate() {
                    ensure!(
                        (v - w).abs() <= tolerance,
                        "tick {tick} {} {key}[{i}] expected {v} actual {w}",
                        x.id
                    );
                }
            }
        }
    }
    Ok(())
}

/// 無視窗產生案例或比較兩次開局，輸出同一份已驗證的逐 tick 觀測和控制進度。
pub fn headless(project: &Project, path: Option<&Path>) -> Result<()> {
    let Some(path) = path else {
        println!("{}", serde_json::to_string_pretty(&example(project)?)?);
        return Ok(());
    };
    let case: Case = serde_json::from_slice(&super::super::read(path, 4 << 20)?)?;
    let digest = blake3::hash(&serde_json::to_vec(&case.ticks)?).to_string();
    let (first, a, frames) = case.run(project, &case.controls)?;
    let (second, b, other) = case.run(project, &case.alternate)?;
    compare(&a, &b, case.tolerance)?;
    println!(
        "{}",
        json!({"version":1,"case":case.id,"source":case.source,"input_digest":digest,"step_ns":case.step_ns,"sessions":[first,second],"progress":[frames,other],"observations":a,"matching":true,"end":"stop"})
    );
    Ok(())
}

/// 零步、追趕及暫停單步採相同輸入，應有相同觀測。刻意竄改第二步驗證第一差異訊息。
#[test]
fn replay_equivalence() -> Result<()> {
    let project = Project::open(&crate::project::example().with_file_name("Gate.rita"), None)?;
    let case = example(&project)?;
    let (first, a, progress) = case.run(&project, &case.controls)?;
    let (next, mut b, other) = case.run(&project, &case.alternate)?;
    assert_ne!(first, next);
    assert_eq!(progress, [0, 1, 1, 1, 2, 2, 4, 4]);
    assert_eq!(other, [0, 2, 2, 3, 3, 4, 4]);
    compare(&a, &b, case.tolerance)?;
    assert_eq!(a[0].input.edges.len(), 4);
    assert!(a.iter().all(|r| r.interactions == 1));
    assert_ne!(a[0].poses[1].world, a[1].poses[1].world);
    assert_eq!(a[2].poses[0].world, a[3].poses[0].world);
    b[1].poses[0].world[12] += 1.;
    let error = compare(&a, &b, case.tolerance).unwrap_err().to_string();
    assert!(
        error.contains("tick 2 40000000000000000000000000000001 world[12] expected")
            && error.contains("actual")
    );
    Ok(())
}

/// 版本、來源、固定步長、缺步、控制順序和超出輸入範圍均須失敗。
#[test]
fn replay_rejections() -> Result<()> {
    let project = Project::open(&crate::project::example().with_file_name("Gate.rita"), None)?;
    let mut case = example(&project)?;
    let input = serde_json::to_value(&case)?;
    for key in ["version", "step_ns", "source", "inputs", "ticks"] {
        let mut bad = input.clone();
        match key {
            "source" => bad[key] = "wrong".into(),
            "inputs" => bad[key] = json!({}),
            "ticks" => bad[key][1]["tick"] = 4.into(),
            _ => bad[key] = 0.into(),
        }
        let invalid: Case = serde_json::from_value(bad)?;
        assert!(invalid.run(&project, &invalid.controls).is_err());
    }
    assert!(case.run(&project, &[Control::Step, Control::Stop]).is_err());
    assert!(case.run(&project, &[Control::Stop]).is_err());
    case.ticks.pop();
    assert!(
        case.run(&project, &case.controls)
            .err()
            .unwrap()
            .to_string()
            .contains("missing input tick 4")
    );
    Ok(())
}
