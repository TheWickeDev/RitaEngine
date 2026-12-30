# RitaEngine 開發環境

更新日期：2026-12-27。初始平台為 Windows x64，Rust 使用 MSVC target。

## M3 Windows x64 Editor

### 隔離試玩與逐步回放

Windows x64 依[操作指南](demo-guide.md#m3-11-play)產生與執行案例。專項回歸可在 PowerShell 7 執行下列命令，不需開啟視窗。

```powershell
. ./scripts/dev-shell.ps1
cargo test --locked --offline -p rita_editor project::play
foreach($backend in 'vulkan','dx12'){
    $env:RITA_TEST_BACKEND=$backend
    cargo test --locked --offline -p rita_editor offscreen_play -- --ignored --nocapture --test-threads=1
    if($LASTEXITCODE){exit $LASTEXITCODE}
}
```

案例 v1 指定初始作者場景、依賴摘要、穩定 ID、步長、相同的逐步輸入與兩組控制序列。每組必須以 Stop 結束。檔案上限 4 MiB，最多 4,096 步、步數乘節點數 65,536、每步 128 個邊緣、每組 16,384 個控制。案例錯誤或首個觀測差異使程序非零退出。離屏組應見 `accepted=false` 和 `restart=identical edit=identical`。完整[驗收命令與限制](validation/M3.md#m3-11-play)。

### Prefab 驗證

載入開發環境後執行 `cargo test --locked --offline -p rita_editor project::prefab`。離屏組 `offscreen_prefab` 使用暫存工作區，核對子節點拾取、重設和 Undo 影像。手動整合請使用 Station 副本及 Gate。連結作者場景需以 `--flatten-as` 產生可供 Runtime 開啟的資料。[操作](demo-guide.md#m3-10-最小-prefab) · [完整驗收命令](validation/M3.md#m3-10-最小-prefab)

### 靜態模型驗證

Windows x64 的 rita_editor 使用 gltf 1.4.1（utils、names、KHR_materials_unlit，停用預設功能）、base64 0.22 和 uuid v4。首次取得依賴後可用 `cargo test --locked --offline -p rita_editor project::assets`。離屏組新增 `offscreen_model`，輸出 MODEL 摘要。請在暫存專案驗證匯入，避免修改版控內的登錄表。[示例](demo-guide.md#m3-09-assets-與靜態-gltf-匯入) · [M3-09 指令](validation/M3.md#m3-09-assets-與靜態-gltf-匯入)

### 無視窗驗證 Undo／Redo

載入 `. ./scripts/dev-shell.ps1` 後，執行 `cargo test --locked --offline -p rita_editor` 驗證工作階段、歷史分支、引用、容量和失敗重試。`cargo build --locked --offline -p rita_editor` 產生可供 [JSONL 工作階段](demo-guide.md#m3-08-undoredo)使用的程式。下方離屏組另輸出 HISTORY，核對兩方向的畫面、棧深和過期拾取。[M3-08 完整指令](validation/M3.md#m3-08-undoredo)

### 無視窗驗證 Viewport

Windows x64 在工作區根目錄依序執行以下命令。整段不啟動原生視窗、不接管鍵盤滑鼠。一般組可在沒有 GPU 的環境跑。離屏組需要本機對應的圖形裝置。

```powershell
. ./scripts/dev-shell.ps1
cargo test --locked --offline -p rita_editor
foreach ($backend in 'vulkan','dx12') {
    $env:RITA_TEST_BACKEND=$backend
    $env:RITA_GIZMO_DIR=(New-Item -ItemType Directory -Force -Path "logs/m3-07-$backend").FullName
    cargo test --locked --offline -p rita_editor offscreen_ -- --ignored --nocapture --test-threads=1
    if ($LASTEXITCODE) { throw "Viewport test failed on $backend" }
}
```

[M3-07 操控器測試](code/editor-gizmo-tests.md)會輸出 GIZMO 列，記錄每次拖曳的起始、預覽、提交幀和交易結果。上方命令同時跑拾取與操控器。僅跑後者可用 `offscreen_gizmos`。指定 `RITA_GIZMO_DIR` 會覆寫該目錄內同名的工具預覽 PNG，移除這個環境變數即可停用存圖。[M3-07 驗收與比對](validation/M3.md#m3-07-transform-gizmos)

[拾取離屏組](code/editor-pick-tests.md)直接使用 Editor 的 renderer、BGRA 讀回與拾取流程。GPU 列包含裝置資訊，EDGE 記錄畫面邊界和子節點命中，STALE 記錄隱藏物件後的結果。原生滑鼠事件、實際螢幕 DPI 切換及 GPUI 捲動另列視窗檢查，不由離屏測試推定。下方 `--smoke` 會開啟視窗。[M3-06 驗收](validation/M3.md#m3-06-viewport-操作與-picking)

### Editor 其他測試

M3-05 [反射式 Inspector](demo-guide.md#m3-05-反射式-inspector) 可用 `cargo test --locked -p rita_core -p rita_editor` 驗證。新增元件時在 [Project.stage](code/editor-project.md) 登錄原稿 struct、版本和欄位規則。數值、布林、字串和 unit enum 共用預設表單。額外控制項可依 [WIDGETS](code/editor-inspector.md) 的色票範例接入。記得測試錯型、未登錄版本及另存重開。[實測與指令](validation/M3.md#m3-05-反射式-inspector)

M3-04 的 [Hierarchy](demo-guide.md#m3-04-hierarchy) 可用 `cargo test --locked -p rita_core scene_asset::document::hierarchy` 和 `cargo test --locked -p rita_editor` 驗證。另見[驗收指令](validation/M3.md#m3-04-hierarchy)。

M3-03 可執行 `cargo test --locked -p rita_editor project::commands` 單獨驗證交易，或 `./target/debug/rita_editor.exe crates/rita_demo/Gate.rita --smoke --seconds 8` 執行含 M3-05 的 16 步視窗回歸。[命令列操作](demo-guide.md#m3-03-快照與批次修改) · [實機驗收](validation/M3.md#m3-03-editorcommand-與-snapshot)。使用同一個 target 目錄時，建議讓 workspace、單套件與不同 features 的 Cargo 作業依序結束，避免 rustdoc 讀到正在被其他建置替換的 GPUI 產物。

M3-02 增加 [v2 原稿、另存與引用修復](demo-guide.md#m3-02-場景遷移與引用修復)。核心解碼測試用 `cargo test --locked -p rita_core scene_asset::document`，另存重開與 ECS 重建測試用 `cargo test --locked -p rita_editor`。

在 workspace 根目錄用下列命令建置、驗證和啟動。使用鎖定的 GPUI、wgpu 和現有 Windows 開發環境。獨立 Editor 不需要 rita-m0 features。啟動範例需要 checkout 中的來源檔案。

```powershell
. ./scripts/dev-shell.ps1
cargo build --locked -p rita_editor
cargo test --locked -p rita_editor
./target/debug/rita_editor.exe crates/rita_demo/Station.rita --check
./target/debug/rita_editor.exe crates/rita_demo/Gate.rita --check
./target/debug/rita_editor.exe crates/rita_demo/Station.rita
```

[操作與設定](demo-guide.md#m3-01-專案與-editor-shell) · [驗收指令和實測範圍](validation/M3.md)

## M1-16 桌面建置與測試

Windows 開發機另安裝 Rust 1.99.1 的 Linux x64、Intel Mac、Apple Silicon 標準庫，未安裝這些 OS 的完整 SDK。由專案根目錄執行以下指令，首次下載需網路。交叉建置完成後可在 target/<triple>/debug 找到六份 librita*.rlib。請勿將它們當成可直接啟動的遊戲。

```powershell
. ./scripts/dev-shell.ps1
python scripts/verify-desktop.py x86_64-pc-windows-msvc test
foreach ($t in 'x86_64-unknown-linux-gnu','x86_64-apple-darwin','aarch64-apple-darwin') {
    rustup target add $t
    python scripts/verify-desktop.py $t check
    python scripts/verify-desktop.py $t lib
}
. ./scripts/dev-shell.ps1 -TargetArch x86
python scripts/verify-desktop.py i686-pc-windows-msvc test
```

Linux／Mac 原生環境使用 `python3 scripts/verify-desktop.py TARGET test`，TARGET 替換成 rustc -vV 的 host。完整條件見[桌面驗收腳本](code/verify-desktop.md)。Windows 上交叉編譯 Apple Silicon 以純 Rust 依賴檢查，正式連結需回到 Mac builder。設定 CARGO_NET_OFFLINE=true 前先確保快取完整。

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

RitaEngine 的主要語言為 Rust 與 WGSL。C++／Windows SDK 支援原生相依套件與連結；GPUI 發布版亦使用 Windows shader 工具。Python 3 用於文件覆蓋檢查，不參與 Rust 編譯。跨平台遊戲輸出另需平台 SDK／linker／封裝工具，以下區分已安裝環境與未實施規劃。

### 多平台遊戲建置環境（規劃，尚未安裝／驗證）

製作端維持 Windows x64 GPUI Editor；跨平台指產生其他 OS 的遊戲，並非把 Editor 全部移植。Windows Editor 可以觸發適當 builder，再取回產物與錯誤。

| 遊戲 target | 所需建置環境 |
| --- | --- |
| Windows x86 | 現有 x64 Rust host、i686 target、x86 MSVC／native dependencies；另測 32-bit OS／driver |
| macOS ARM64／Intel | Mac builder、Xcode／Apple SDK、對應 Rust targets，簽章與必要公證流程 |
| Linux x64 | 鎖定 distro／glibc 的 Linux builder、linker、runtime window/audio 相依 |
| iOS ARM64 | Mac builder、Xcode／iOS SDK、真機／Simulator 分開、簽章、薄原生 app host |
| Android ARM64 | SDK／NDK／JDK／Gradle、adb、Rust target、Activity glue 與實機 |
| PlayStation／Xbox／Switch | 後續取得授權 SDK／開發硬體後建立私有 builder，依 C0～C3 驗證 |

Rust／WGSL 持續負責遊戲核心與主要渲染；Swift／Objective-C、Kotlin／Java 或 C++ 僅在必要的原生 host／SDK adapter 使用。每個新增 script／function 都需文件；導入語言時同步擴充覆蓋檢查。具體 target、原生依賴及官方資料見 [platforms.md](platforms.md)。本次計畫更新沒有安裝這些 SDK，也沒有將 Windows 啟動器變成跨平台匯出工具。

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

workspace 包含六個引擎 crates、環境工具 tools/env-check 和 GPUI 預覽／回歸工具 tools/m0-lab。載入 dev-shell 後可用 `cargo run --locked -p rita_player -- vulkan 320` 開啟 Pixel Room。以 `cargo test --locked --workspace --all-features` 涵蓋各 crate 的測試。[M1 驗收](validation/M1.md)

- Bevy 九個核心模組固定為 `0.20.0`，包含已確認採用的 `bevy_time`、`bevy_input`。
- `bevy_input` 啟用 `keyboard` 與 `mouse`；M0 已轉接原生方向鍵與 GPUI 拖曳，完整 action mapping 在 M1 實作。
- wgpu 固定為 `30.0.1`，以 `gpu` feature 啟用 Windows DX12／Vulkan 與 WGSL 驗證。
- GPUI 固定 crates.io `0.2.2`；`rita-env-check` 以 `gpui-check` 驗證連結，`rita-m0` 以 `desktop` 開啟真實視窗。已驗證非同步 CPU image bridge，沒有上游 patch。
- M0 的 `dev` profile 對 `rita-m0` 與 `gpui` 設 `opt-level=2`，保留 debug assertions。逐像素轉換與 UI 的未最佳化成本會顯著影響預覽；量測需使用同一 profile。
- `Cargo.lock` 納入版本控制。更新依賴時重新執行驗證，不直接改為無限制的版本。

## 驗證命令與範圍

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo run --locked -p rita-env-check
```

核心驗證會檢查 Bevy plugins 初始化、固定 tick、鍵盤按下／持續按住／放開、滑鼠資源、父子 transform、反射註冊、task pool 與 AssetServer 的存在。實際 loader 與平台輸入由下列 M0 laboratory 驗證。

原生 GPU 與 GPUI 依賴驗證：

```powershell
cargo run --locked -p rita-env-check --all-features
```

此命令會額外建立本機 wgpu device 與 WGSL compute pipeline，並編譯／連結 GPUI 依賴。它不開啟 GPUI 視窗，也不驗證 surface presentation 或 GPUI／wgpu texture 共享，因此不代表 M0 的 viewport 已完成。

GPU 測試需要可用的顯示卡與 driver，不應強制在一般 GitHub hosted runner 執行。基本 CI 在 Windows runner 檢查格式、Clippy 與核心驗證程式。

### M0 laboratory 與文件驗證

日常使用可雙擊根目錄的 [Start-RitaEngine.cmd](../Start-RitaEngine.cmd)。它透過 `scripts/start-rita.ps1` 載入同一開發環境並執行 Cargo 增量建置，預設開啟 GPUI；詳細參數與錯誤流程見 [啟動器說明](code/start-rita.md)。它不安裝依賴工具、不修改系統永久執行原則，仍是開發版本入口。

```powershell
cargo build --locked -p rita-m0 --all-features
cargo test --locked -p rita-m0 --all-features
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
python scripts/check-docs.py
.\target\debug\rita-m0.exe assets
.\target\debug\rita-m0.exe window vulkan 320 0
.\target\debug\rita-m0.exe editor vulkan 320 0
```

一次執行一個互動模式。`0` 表示持續運作；window 使用方向鍵／Space，Escape 關閉；editor 可拖曳 viewport、方向鍵旋轉、Space 切換自動旋轉、Escape 釋放焦點、Q 關閉。Space 只暫停自動鏡頭，不是正式遊戲暫停。

可重現的批次測試使用 `scripts/verify-m0.ps1`，GUI 模式加 `-Interactive` 才會顯示視窗。每次測試保存 stdout、stderr 和 JSON 至忽略版控的 `logs/m0/`；精選驗收證據見 [M0 報告](validation/M0.md)。腳本會檢查 exit code、timeout，以及 GUI 是否確實提交／接收渲染影格。CI 新增無 GPU 的 M0 tests 和文件檢查；新 workflow 尚需提交後由 GitHub 執行。

所有自有來源檔與函式的責任、呼叫關係和錯誤行為見 [程式文件索引](code/README.md)。`AGENTS.md` 固定此開發要求，檔案與函式覆蓋由 `scripts/check-docs.py` 檢查。

## 本機驗證結果

2026-10-21 已通過：

- `cargo fmt --all -- --check`。
- `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`。
- `cargo run --locked -p rita-env-check`。
- `cargo run --locked -p rita-env-check --all-features`；GPU 為 NVIDIA GeForce RTX 3060 Ti，選用 Vulkan backend。
- 開發 shell 可找到 `rustc`、`cargo`、`cl`、`link`、`rc`、`fxc`、`cmake`、`ninja` 與 `gh`。

Cargo 另回報第三方依賴 `proc-macro-error2 2.0.1` 的未來 Rust 相容性警告。目前固定工具鏈可完成建置；升級 Rust 或 GPUI 時需重新檢查此依賴。這不影響本次格式、Clippy 與執行驗證結果。

## GitHub

2026-10-22 增補：已安裝 `i686-pc-windows-msvc` 標準庫；`. .\scripts\dev-shell.ps1 -TargetArch x86` 可啟用 x64-host x86 MSVC 環境。`rita-m0 --features player` 不含 GPUI，`editor` 為 Windows GPUI，`desktop` 是兩者的相容集合；建置命令與驗證狀態見 [Windows x86 報告](validation/M0-windows-x86.md)。執行 `scripts/platform-inventory.ps1` 可重建本機工具清單。其他平台 SDK 安裝與設備確認依使用者指示暫緩。

私人儲存庫：[TheWickeDev/RitaEngine](https://github.com/TheWickeDev/RitaEngine)。本機 commit identity 使用 GitHub 帳號名稱與 GitHub noreply email，僅設定於此 repository。

工具安裝目錄、編譯產物、快取、環境檔及登入憑證不納入版本控制。授權憑證由 GitHub CLI 與 Windows credential store 管理。
