//! 一個 CLI 程序持有一個編輯工作階段。每行一筆 JSON，EOF 即捨棄，不開視窗或寫檔。
use super::{
    Project,
    commands::{Direction, Transaction},
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::io::{BufRead, Read, Write};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Snapshot,
    Preview {
        transaction: Transaction,
    },
    Commit {
        transaction: Transaction,
    },
    History {
        direction: Direction,
        source: String,
        expected_revision: u64,
    },
}

/// 直接序列化快照以保留原稿中的 RawValue，所有變更都經 Project 的版本檢查。
fn respond(project: &mut Project, line: &[u8]) -> Result<String> {
    Ok(match serde_json::from_slice(line)? {
        Request::Snapshot => serde_json::to_string(&project.snapshot())?,
        Request::Preview { transaction } => {
            serde_json::to_string(&project.transact(&transaction, false)?)?
        }
        Request::Commit { transaction } => {
            serde_json::to_string(&project.transact(&transaction, true)?)?
        }
        Request::History {
            direction,
            source,
            expected_revision,
        } => serde_json::to_string(&project.restore(direction, &source, expected_revision)?)?,
    })
}

/// 每列最多 256 KiB 加換行，格式或交易錯誤回報後可繼續，超限或 I/O 失敗則結束。
pub fn run(project: &mut Project, mut input: impl BufRead, mut output: impl Write) -> Result<()> {
    const MAX: u64 = 256 << 10;
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.by_ref().take(MAX + 3).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let data = line.strip_suffix(b"\n").unwrap_or(&line);
        let data = data.strip_suffix(b"\r").unwrap_or(data);
        ensure!(data.len() as u64 <= MAX, "session request exceeds 256 KiB");
        match respond(project, data) {
            Ok(mut reply) => {
                // 原稿的 RawValue 可以跨行，移除 JSON 字串外的實體換行，維持單列回覆。
                reply.retain(|c| c != '\n' && c != '\r');
                writeln!(output, "{reply}")?;
            }
            Err(e) => writeln!(
                output,
                "{}",
                serde_json::json!({"error":format!("{e:#}"), "revision":project.snapshot().revision})
            )?,
        }
        output.flush()?;
    }
}

/// 一行一回覆，畸形列可恢復，提交回執可直接供後續復原，不另取快照。
#[test]
fn session_round_trip() -> Result<()> {
    use serde_json::{Value, json};
    let mut p = Project::open(&crate::project::example().with_file_name("Gate.rita"), None)?;
    let initial = p.snapshot().source.to_owned();
    let command = json!({"op":"commit","transaction":{"source":initial,"expected_revision":0,
        "transaction_id":"test","commands":[{"target":"scene","component":"rita.camera","field":"zoom","value":2}]}});
    let mut replies = Vec::new();
    run(&mut p, format!("?\r\n{command}\n").as_bytes(), &mut replies)?;
    let lines = String::from_utf8(replies)?;
    let rows = lines
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(rows.len(), 2);
    assert!(rows[0]["error"].is_string());
    assert_eq!(rows[1]["history_depth"], 1);
    let undo = json!({"op":"history","direction":"undo","source":rows[1]["source"],"expected_revision":rows[1]["revision"]});
    let restored: Value = serde_json::from_str(&respond(&mut p, undo.to_string().as_bytes())?)?;
    assert_eq!(restored["source"], initial);
    assert_eq!(restored["redo_depth"], 1);
    let huge = vec![b' '; (256 << 10) + 1];
    assert!(run(&mut p, huge.as_slice(), std::io::sink()).is_err());
    assert_eq!(p.snapshot().revision, 2);
    Ok(())
}
