# RitaEngine 開發環境

更新日期：2026-10-21。初始平台為 Windows x64，Rust 使用 MSVC target。

## 已安裝或確認的工具

| 工具 | 本機版本／用途 |
| --- | --- |
| Rustup | 1.29.1；管理 Rust toolchains |
| Rust／Cargo | 1.99.1；專案由 `rust-toolchain.toml` 固定 |
| rustfmt／Clippy | 隨固定 toolchain 安裝；格式化與程式診斷 |
| rust-src／rust-analyzer | 已安裝；原始碼導覽與 Rust 語言分析 |
| Visual Studio Community | 2026，18.7.2；沿用現有安裝 |
| MSVC | 14.51.36231，x64／x86 C++ 編譯與連結工具 |
| Windows SDK | 10.0.26100.0；含 resource compiler 與 FXC |
| Spectre libraries | 已補裝 Visual Studio 的 x64／x86 元件 |
| CMake／Ninja | 4.3.1-msvc1／1.13.2；使用 Visual Studio 附帶版本 |
| Git | 2.55.0.windows.3；沿用現有安裝 |
| GitHub CLI | 2.102.0；使用 Windows credential store 登入 |
| VS Code Insiders | 沿用現有安裝 |
| 編輯器擴充 | rust-analyzer、CodeLLDB、wgsl-analyzer |

Rust 工具依[官方安裝方式](https://rust-lang.org/tools/install/)安裝。Windows 原生依賴參考 [GPUI／Zed 的建置指南](https://zed.dev/docs/development/windows)；Rust 編輯環境參考 [VS Code 官方說明](https://code.visualstudio.com/docs/languages/rust)。

RitaEngine 的主要語言為 Rust 與 WGSL。C++／Windows SDK 支援原生相依套件與連結；GPUI 發布版亦使用 Windows shader 工具。Python 可用於日後資產腳本，目前不是編譯此 workspace 的必要條件。其他語言的 SDK 與獨立 Vulkan SDK 尚無已確認的必需用途。

## 開啟開發環境

安裝完成後，重新開啟 terminal 或編輯器可取得更新後的 PATH。在專案根目錄的 PowerShell 執行：

```powershell
. .\scripts\dev-shell.ps1
```

這個腳本會尋找已安裝的 Visual Studio，載入 x64 MSVC 與 Windows SDK，並讓目前 terminal 找到 Rust、GitHub CLI、CMake 與 Ninja。它只調整目前 process 的環境。

若 PowerShell 的既有原則禁止本地腳本，可在單次開發 shell 中啟動：

```powershell
powershell -NoExit -ExecutionPolicy Bypass -Command ". .\scripts\dev-shell.ps1"
```

這不修改系統永久執行原則。組織原則若禁止腳本，應改用現有的 Visual Studio Developer PowerShell。

在此 shell 中啟動現有編輯器：

```powershell
code-insiders .
```

專案提供 Rust 格式化設定、擴充建議及 CodeLLDB 的環境驗證程式除錯設定。

## Workspace 與依賴

目前 workspace 僅包含 `tools/env-check`，用途是驗證工具與模組組合；正式引擎 crates 依 roadmap 逐步建立。

- Bevy 九個核心模組固定為 `0.20.0`，包含已確認採用的 `bevy_time`、`bevy_input`。
- `bevy_input` 啟用 `keyboard` 與 `mouse`；作業系統輸入轉接與遊戲 actions 尚待引擎實作。
- wgpu 固定為 `30.0.1`，以 `gpu` feature 啟用 Windows DX12／Vulkan 與 WGSL 驗證。
- GPUI 的工具驗證使用 crates.io `0.2.2`，以 `gpui-check` feature 啟用；正式 editor 的 revision 仍需 viewport 整合驗證。
- `Cargo.lock` 納入版本控制。更新依賴時重新執行驗證，不直接改為無限制的版本。

## 驗證命令與範圍

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo run --locked -p rita-env-check
```

核心驗證會檢查 Bevy plugins 初始化、固定 tick、鍵盤按下／持續按住／放開、滑鼠資源、父子 transform、反射註冊、task pool 與 AssetServer 的存在。資產 loader 與平台輸入事件尚未實作。

原生 GPU 與 GPUI 依賴驗證：

```powershell
cargo run --locked -p rita-env-check --all-features
```

此命令會額外建立本機 wgpu device 與 WGSL compute pipeline，並編譯／連結 GPUI 依賴。它不開啟 GPUI 視窗，也不驗證 surface presentation 或 GPUI／wgpu texture 共享，因此不代表 M0 的 viewport 已完成。

GPU 測試需要可用的顯示卡與 driver，不應強制在一般 GitHub hosted runner 執行。基本 CI 在 Windows runner 檢查格式、Clippy 與核心驗證程式。

## 本機驗證結果

2026-10-21 已通過：

- `cargo fmt --all -- --check`。
- `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`。
- `cargo run --locked -p rita-env-check`。
- `cargo run --locked -p rita-env-check --all-features`；GPU 為 NVIDIA GeForce RTX 3060 Ti，選用 Vulkan backend。
- 開發 shell 可找到 `rustc`、`cargo`、`cl`、`link`、`rc`、`fxc`、`cmake`、`ninja` 與 `gh`。

Cargo 另回報第三方依賴 `proc-macro-error2 2.0.1` 的未來 Rust 相容性警告。目前固定工具鏈可完成建置；升級 Rust 或 GPUI 時需重新檢查此依賴。這不影響本次格式、Clippy 與執行驗證結果。

## GitHub

私人儲存庫：[TheWickeDev/RitaEngine](https://github.com/TheWickeDev/RitaEngine)。本機 commit identity 使用 GitHub 帳號名稱與 GitHub noreply email，僅設定於此 repository。

工具安裝目錄、編譯產物、快取、環境檔及登入憑證不納入版本控制。授權憑證由 GitHub CLI 與 Windows credential store 管理。
