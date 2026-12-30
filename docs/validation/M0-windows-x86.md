# M0 Windows x86 Player 可行性

日期：2026-10-22。範圍為本機工作樹、Rust x64 host 交叉建置 i686 Player，並在 **Windows 11 x64 的 WOW64** 執行。依使用者本輪「先跳過」指示，其他平台設備確認、SDK 安裝與實測暫緩；這份報告不將 M0-13～15 整體標示完成。

## 結論

**不含 GPUI 的 32 位元 Player 已可建置，Vulkan 已完成 core→GPU→surface 的最小驗證。** DX12 可建立裝置，但 room pipeline 建立回報 `0x80070057`，列為未通過。原生 32-bit Windows、其他 GPU／driver 與最低系統版本未驗證，尚非正式遊戲發行包。

| 項目 | 結果 |
| --- | --- |
| 工具 | Rust／Cargo 1.99.1，x64 host；新增官方 `i686-pc-windows-msvc` 標準庫；MSVC 14.51.36231／Windows SDK 10.0.26100.0；x64-host x86 linker 存在 |
| 主機 | Windows 11 Pro 10.0.22631 x64；RTX 3060 Ti；driver 32.0.16.1656／NVIDIA 616.56 |
| 依賴邊界 | `--no-default-features --features player` 的 i686 active dependency tree 無 GPUI／gpui 子套件；Player 的 editor 模式回 exit 1 |
| 執行檔識別 | 驗收腳本實際解析 PE：x86 `0x014c`，x64 `0x8664`；附 binary SHA256，不只依賴目錄名稱 |
| x86 核心 | 4／4 測試通過（資產、fixed tick／focus、滑鼠方向、viewport 尺寸）；Clippy 通過；獨立 assets 模式 exit 0 |
| x86 Vulkan | 320×180／640×360 各收到 120 個有效讀回影格，exit 0 |
| x86 真實視窗 | 320×180 模式運行 45 秒，自動關閉 exit 0；以 computer-use 確認實際 3D 畫面。640×360 模式另做 3／3 次兩秒啟閉，均提交影格、exit 0 |
| x86 DX12 | 640×360 room pipeline 失敗；開發 shell 與一般執行環境均重現，不列通過 |
| x64 回歸 | all-features 4／4 測試、Clippy、build 通過；DX12 640×360 讀回 120 幀通過；GPUI Vulkan 320×180 有界啟動／呈現／關閉通過 |
| 文件／CI | 新增逐腳本說明；CI 已設定 x86 build／test／Clippy／依賴檢查，本機等價命令通過，遠端尚未執行 |

量測與 binary 身分見 [JSON 證據](evidence/m0-windows-x86.json)，[實際 x86 視窗截圖](evidence/m0-x86-vulkan.png)，[本機工具清單](evidence/platform-inventory-20261022.json)。本輪有 UI 自動化與其他建置同時進行，時序數據只供診斷，不作固定 workload 性能驗收。

## 實作改動與流程

```mermaid
flowchart LR
    Audit["platform-inventory：本機工具基線"] --> Shell["dev-shell -TargetArch x86：x64 host / x86 linker"]
    Shell --> Cargo["Cargo i686 + player"]
    Cargo --> Binary["32-bit PE；無 GPUI"]
    Binary --> Verify["verify-m0 -Target i686：架構 / hash / exit / frames"]
    Verify --> Vulkan["Vulkan：GPU 讀回及可見 surface 通過"]
    Verify --> DX12["DX12：pipeline error 0x80070057"]
```

- `player` feature 只加入 gpu／winit；`editor` 加入 gpu／GPUI／image。`desktop` 保留為兩者的相容集合，原 x64 啟動器仍使用 all-features。x86 Player 不使用 desktop／all-features。
- `dev-shell.ps1` 增加 TargetArch x64／x86，預設 x64；Rust 工具本身仍為 x64。
- `verify-m0.ps1` 增加 Target，驗證 PE 架構、保存 SHA256 與 OS 位元數；GUI 未明確指定 Interactive 直接拒絕，避免把隱藏視窗當作已看見畫面。
- `Renderer::new` 提早回報原始 pipeline 錯誤；`configure_present` 回傳 Result，失敗由 host 結束。這解決後續 invalid-layout 訊息掩蓋第一個錯誤的診斷問題。

來源及函式細節見 [程式索引](../code/README.md)。本次沒有修改第三方 crate、放寬 Rust unsafe 規則或調整鎖定的 wgpu 版本。

## 重現命令

```powershell
# 建置階段
. .\scripts\dev-shell.ps1 -TargetArch x86
rustup target add i686-pc-windows-msvc
cargo tree --locked -p rita-m0 --target i686-pc-windows-msvc --no-default-features --features player --prefix none
cargo build --locked -p rita-m0 --target i686-pc-windows-msvc --no-default-features --features player
cargo test --locked -p rita-m0 --target i686-pc-windows-msvc --no-default-features --features player
cargo clippy --locked -p rita-m0 --target i686-pc-windows-msvc --no-default-features --features player --all-targets -- -D warnings

# 驗收階段（已有 binary 時不需再次 build）
.\scripts\verify-m0.ps1 -Target i686-pc-windows-msvc -Mode assets
.\scripts\verify-m0.ps1 -Target i686-pc-windows-msvc -Mode gpu -Backend vulkan -Width 320
.\scripts\verify-m0.ps1 -Target i686-pc-windows-msvc -Mode gpu -Backend vulkan -Width 640
.\scripts\verify-m0.ps1 -Target i686-pc-windows-msvc -Mode window -Backend vulkan -Width 320 -Seconds 45 -Interactive
.\scripts\verify-m0.ps1 -Target i686-pc-windows-msvc -Mode window -Backend vulkan -Width 640 -Seconds 2 -Cycles 3 -Interactive

# 目前預期失敗，保留診斷
.\scripts\verify-m0.ps1 -Target i686-pc-windows-msvc -Mode gpu -Backend dx12 -Width 640
```

手動開啟 x86 預覽：`target\i686-pc-windows-msvc\debug\rita-m0.exe window vulkan 320 0`。方向鍵調整視角、Space 切換自動旋轉、Escape 關閉。回到 x64 開發前重新 dot-source dev-shell（預設 x64）；根目錄啟動器也會自動設定 x64 環境。

## DX12 診斷與下一步

改善回報後取得的第一個錯誤為：

```text
In Device::create_render_pipeline, label = 'room_vertex'
Internal error in ShaderStages(VERTEX | FRAGMENT) shader:
參數錯誤。 (0x80070057)
```

檢查鎖定版 wgpu-hal 30.0.1 的 `src/dx12/device.rs` 及 `pipeline_desc.rs`，目前 pipeline state stream 的 `add_object` 使用固定 8-byte 邊界；Microsoft 要求 subobject pair 對齊系統自然 word／指標大小。因此 **32-bit stream layout 是具體疑點**，但本輪未修改上游並做 A/B 驗證，不能宣稱已證明唯一根因。[Microsoft pipeline stream 規格](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_pipeline_state_stream_desc)

本機 SDK 的 x86／x64 dxcompiler.dll 均為 1.8.2502.11；移除開發 shell 的差異後仍失敗。沒有把問題直接歸因於 shader 語法或版本，也沒有靜默切換 backend 讓 DX12 測試看似成功。

下一步若需要 x86 DX12：以最小 PSO 重現比對 32／64-bit stream，驗證上游 layout 修正或既有修復版本，再決定是否維護相容 patch；同步回歸 x64 與所有使用的 shader。現階段 x86 M0 可使用已通過的 Vulkan 路徑。

## M0-15 本機基線與暫緩項

已取得 Windows toolchain、SDK、GPU／driver、x86 linker 與 Rust targets。PATH 未找到 adb、sdkmanager、gradle；標準 Android SDK 目錄未發現安裝。java／wsl／ssh 命令存在，但沒有把它們當成 Android、Linux 或遠端 builder 已可用的證據。

依使用者指示，Mac／Linux／手機設備確認及 SDK 安裝先跳過；M0-14 暫緩，M0-15 僅 Windows 基線完成。Windows x86 原生 OS／driver、macOS／Linux／iOS／Android 的建置、裝機與最低版本仍待後續。M0 整體仍是 12 項完成、M0-13／15 部分完成、M0-14 暫緩。
