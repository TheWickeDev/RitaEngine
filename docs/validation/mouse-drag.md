# M0 水平滑鼠拖曳修正驗證

日期：2026-10-22（Asia/Taipei）。範圍：目前本機工作樹、Windows x64 GPUI 預覽。基礎環境沿用 [M0 報告](M0.md)，不重寫該報告的歷史測試數字。

## 修正及契約

`editor::Preview::mouse_move` 已正確傳入「目前座標減前次座標」。問題在 `Runtime::drag` 將正 dx 加到右手座標相機 yaw，造成畫面近側場景反向移動。改為 `orbit.yaw -= dx * 0.008`，使場景跟隨水平游標方向；pitch 限制、鍵盤及自動 orbit 規則維持既有行為。

新增 `horizontal_drag_tracks_cursor_in_screen_space`：在 0、0.7、π/2、π 四個起始 yaw，各測 dx=-25／+25，取相機近側地標，透過正式 `Runtime::camera` 投影，要求地標的螢幕水平位移與 dx 同號、深度有效且 pitch 不變。這驗證實際投影結果，而非只比對 yaw 的加減公式。來源與函式說明同步更新於 [runtime 文件](../code/m0-runtime.md)。

## 自動檢查

```powershell
. .\scripts\dev-shell.ps1
cargo fmt --all -- --check
cargo test --locked -p rita-m0 --all-features
cargo clippy --locked -p rita-m0 --all-features --all-targets -- -D warnings
cargo build --locked -p rita-m0 --all-features
python scripts/check-docs.py
git diff --check
```

以上通過；all-features 共 4 個測試。文件檢查為 18 份來源／workflow、62 個具名函式。Cargo 另回報既有第三方 `proc-macro-error2 2.0.1` 的 future-incompatibility 提示，未阻止此次測試／Clippy／建置。

另執行 `cargo test --locked -p rita-m0`，預設 features 的 3 個測試全部通過，確認相機回歸測試不依賴 GPU／GPUI feature。

## 真實互動

開啟 `rita-m0.exe editor vulkan 320 120` 可見測試視窗；實際 adapter 為 NVIDIA GeForce RTX 3060 Ti、Vulkan。以 computer-use 操作 GPUI，Space 暫停自動旋轉，確認狀態列 `orbit paused` 後拖曳：

| 動作 | 實際結果 | 截圖 |
| --- | --- | --- |
| 暫停後起始狀態 | yaw 4.24，資產 Loaded | [起始畫面](evidence/drag-before.png) |
| 從 (600,430) 向右拖至 (680,430) | yaw 3.60；差值 -0.64 rad；近側房間邊緣跟隨向右移動 | [向右拖曳](evidence/drag-right.png) |
| 從 (680,430) 向左拖回 (600,430) | yaw 回到 4.24；畫面回到起始視角 | [向左返回](evidence/drag-left-return.png) |
| 按 Q | 視窗關閉並產生 editor JSON report；submitted_frames=1543、last_displayed_frame=1542 | 本機 `logs/drag-fix/visible.stdout.log` |

首次嘗試以 Hidden 啟動未取得可見操作視窗，該程序已清理，**不計為 GUI 通過證據**。隨後以可見視窗完成上列驗證。此次在 UI 自動化與其他開發工作同時進行，log 的時序資料不作效能基準，也不取代 M0 原始固定 workload 的量測。

## 限制與使用方式

目前滑鼠拖曳接在 GPUI 預覽，獨立 winit 視窗仍以原有方向鍵操作。此次未重跑全套 GPU backend／啟閉壓力矩陣；改動是共用 camera yaw 映射，GPU 與 shader 程式未變。其他平台尚未驗證。

關閉舊預覽並重新開啟 [Start-RitaEngine.cmd](../../Start-RitaEngine.cmd) 即使用新版；不要以尚在運行的舊程序判斷修正是否生效。展示空間修改位置見 [demo-guide](../demo-guide.md)。
