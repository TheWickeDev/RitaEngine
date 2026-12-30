//! 桌面 Player 開發入口。完整遊戲封裝與資產部署依 M5 計畫處理。

use anyhow::{Context, ensure};

use rita_render_wgpu::{BACKENDS, resolve_backend};

/// 驗證命令列後，以 16:9 內部尺寸啟動獨立 Player。說明與格式錯誤可在沒有 GPU 時使用。
fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let &(default, _) = BACKENDS
        .first()
        .context("no desktop backend for this target")?;
    let choices = BACKENDS
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join("|");
    let usage = format!(
        "rita_player [{choices}] [320|640] [SECONDS]\nDefaults: {default}, 320 x 180, interactive (0 seconds). P toggles Pixel / 3D. G switches 320 / 640. Escape closes the window."
    );
    let backend = args.next().unwrap_or_else(|| default.into());
    if backend == "--help" || backend == "-h" {
        println!("{usage}");
        return Ok(());
    }
    resolve_backend(&backend).with_context(|| usage.clone())?;
    let width = args
        .next()
        .map(|raw| raw.parse::<u32>())
        .transpose()
        .context("width must be 320 or 640")?
        .unwrap_or(320);
    ensure!(matches!(width, 320 | 640), "width must be 320 or 640");
    let seconds = args
        .next()
        .map(|raw| raw.parse::<u64>())
        .transpose()
        .context("duration must be a nonnegative number of seconds")?
        .unwrap_or(0);
    ensure!(args.next().is_none(), "{usage}");
    rita_player::run(&backend, width, width * 9 / 16, seconds)
}

/// 無視窗核對 CLI 的預設順序、編入功能與錯誤路徑。
#[test]
fn target_backends_match_player_policy() {
    let expected: &[&str] = match std::env::consts::OS {
        "windows" => &["vulkan", "dx12"],
        "linux" | "android" => &["vulkan"],
        "macos" | "ios" => &["metal"],
        _ => &[],
    };
    assert_eq!(
        BACKENDS.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        expected
    );
    for name in ["vulkan", "dx12", "metal", "gles", "invalid"] {
        assert_eq!(resolve_backend(name).is_ok(), expected.contains(&name));
    }
}
