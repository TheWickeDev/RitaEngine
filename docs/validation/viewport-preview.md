# M0 像素化前的 viewport 預覽

日期：2026-10-23（Asia/Taipei）。範圍：本機工作樹、Windows x64 GPUI viewport。Windows 11／RTX 3060 Ti／NVIDIA 616.56；Rust 1.99.1、Bevy 0.20.0、wgpu 30.0.1、GPUI 0.2.2。沿用固定版本，沒有更新依賴或修改第三方原始碼。

## 行為與資料流

新增 **3D preview／Pixel** 按鈕及 viewport **P** 快捷鍵。Pixel 保留原 320×180／640×360 profile；3D preview 以顯示像素尺寸重新畫相同幾何，渲染上限 1280×720。兩模式共用相機與顯示矩形，切換保留 yaw／pitch、自動旋轉暫停和場景狀態。預設仍為 Pixel。

`set_mode → update_frame → render_size → resize_targets → draw → take_frame → make_image → GPUI`。換尺寸時一併更換 color、depth、三個 staging slots 與 row padding，丟棄舊 pending receivers、CPU frame 和 UI image；device／pipeline／相機與單調 frame ID 保留。流程與逐函式契約見 [editor](../code/m0-editor.md)、[renderer](../code/m0-renderer.md)、[資料流](../code/README.md)。

## 自動驗證

執行命令：

```powershell
. .\scripts\dev-shell.ps1
cargo fmt --all
cargo test --workspace --all-features --locked
$env:RITA_TEST_BACKEND = 'vulkan'
cargo test --locked -p rita-m0 --all-features preview_resize_with_pending_readbacks -- --ignored --nocapture
$env:RITA_TEST_BACKEND = 'dx12'
cargo test --locked -p rita-m0 --all-features preview_resize_with_pending_readbacks -- --ignored --nocapture
cargo clippy --workspace --all-features --all-targets --locked -- -D warnings
cargo build --locked -p rita-m0 --all-features
python scripts/check-docs.py
git diff --check
```

| 檢查 | 結果 |
| --- | --- |
| Workspace all-features | 5 個測試通過；1 個需 GPU 的測試預設 ignored，另行執行 |
| 純尺寸規則 | 兩個 Pixel profiles 固定；Scene 適應 640／960、大視窗上限、319 非對齊寬度及零尺寸防護 |
| GPU Vulkan／DX12 | 兩 backend 各 1 個 GPU 測試通過 |
| GPU 切換正確性 | 320×180 → 640×360 → 319×179 → 1280×720 → 320×180；每次保留三個 pending maps 後換尺寸，驗證新尺寸、padding、RGBA 長度和遞增 ID |
| 真正重畫 | 640×360 圖片有超過 100 個非單色 2×2 區塊，排除僅將 320×180 nearest 放大；固定相機返回 Pixel 後與原圖逐 byte 一致 |
| 無效尺寸 | 零寬與超過上限會拒絕，原 320×180 targets 保留 |
| Clippy／build | 通過；Clippy 初次指出 test module 位置，移至檔尾後重跑通過 |
| 文件覆蓋 | 19 份來源／workflow、69 個具名函式；包含新增模式方法、resize helper 和測試 |

既有第三方 `proc-macro-error2 2.0.1` 仍有 future-incompatibility 提示，不影響本次編譯。驗證開始時固定工具鏈缺 cargo／rustc，元件安裝又遇殘留 DLL 衝突；停止占用該固定路徑的 proc-macro 子程序後，重新安裝相同 1.99.1 及原 components／i686 target。沒有更換專案 toolchain 或終止編輯器。

## 真實 GPUI 操作

```powershell
.\scripts\verify-m0.ps1 -Mode editor -Backend vulkan -Width 320 -Seconds 180 -Interactive
```

以 computer-use 操作可見視窗，按 Q 提早正常結束。記錄於本機 `logs/m0/20261023-023611-566-native-editor-vulkan-320`；[保存的 JSON](evidence/viewport-preview.json) 含執行檔 SHA256／PE 身分與量測，另保存 [stdout](evidence/viewport-preview.stdout.txt) 及 [空 stderr](evidence/viewport-preview.stderr.txt)。

| 動作 | 實際結果 |
| --- | --- |
| Space 暫停 | yaw 8.15、orbit paused，六個物件場景正常 |
| 點 3D preview | render 320×180 → 640×360，兩模式 display 均 640×360；yaw 仍 8.15、維持暫停 |
| 點 Pixel，再按 P | Pixel／3D 按鈕底色及模式標示正確；P 可切回 3D，鏡頭不重設 |
| 最大化 | 3D preview 重建為 1280×720，場景仍正常；無 GPU error |
| 向右拖 100 px | yaw 8.15 → 7.35，保留先前場景隨游標的旋轉規則 |
| 再按 P | 回 320×180 Pixel，display 仍 1280×720；yaw 7.35、維持暫停 |
| Q 關閉 | exit 0，約 75.39 秒；4 次模式切換，3143 submitted frames、最後顯示 3142；stderr 空 |

相同視角畫面：[Pixel 320×180](evidence/preview-pixel.png)、[3D preview 640×360](evidence/preview-3d.png)。另有 [最大化 1280×720](evidence/preview-3d-maximized.png)。截圖保留完整 UI，模式／尺寸／相機狀態可直接對照。

此輪含 UI 自動化、視窗大小與模式變動，JSON timing 為診斷資料，不能當作固定 workload 的效能比較。本輪 GPU 切換涵蓋 x64 Vulkan／DX12；實際互動 UI 為 Vulkan，未重跑所有平台或長時間生命週期矩陣。

## 目前邊界

M0 像素效果只有低解析度與 nearest；3D preview 共用 room shader，沒有新增抗鋸齒或 M2 的正式光照／材質／輪廓。超過 1280×720 的顯示區域仍需放大；本輪沒有改寫 CPU bridge。兩種模式實際渲染尺寸相同時，畫面本來就可以相同。M2 已在架構／計畫中保留略過像素專用處理的檢視，M3 再接正式選取與 gizmo。

開啟 [Start-RitaEngine.cmd](../../Start-RitaEngine.cmd) 即可使用；正在執行的舊版須先關閉。操作見 [展示指南](../demo-guide.md)。
