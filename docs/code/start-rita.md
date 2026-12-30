# scripts/start-rita.ps1

用途：在正確的 workspace 與 MSVC 環境中，增量建置並開啟 RitaEngine 原型。此腳本只有參數區與頂層 try／catch／finally 流程，沒有具名函式；程式中的命令呼叫與清理責任如下。

| 參數 | 預設 | 行為 |
| --- | --- | --- |
| Mode | editor | editor 開 M0 GPUI，window 開獨立 wgpu 視窗，studio 開 Rita Editor |
| Backend | vulkan | 可改 dx12；studio 省略時讀取專案值，明列時覆寫本次工作階段，交給 renderer 明確選擇，不靜默切換 |
| Width | 320 | studio 拒絕此參數，其他模式可改 640；內部高度由 CLI 以 16:9 計算 |
| Project | 無 | .rita 路徑在切換目錄前依呼叫者位置解析。未指定 Mode 時自選 studio，明列其他模式則報錯 |
| Seconds | 0 | 持續運作；1～180 秒供有界啟動驗證 |

流程：由 `$PSScriptRoot` 得到 repository → 將 Mode／Backend 正規化為小寫 → `Push-Location` → dot-source [dev-shell.ps1](dev-shell.md) → 依模式執行 `cargo run --locked -p rita-m0 --all-features -- ...` 或 `cargo run --locked -p rita_editor -- ...` → 保存 Cargo 退出碼 → `finally` 還原工作目錄 → `exit` 回傳結果。

呼叫者是 [Start-RitaEngine.cmd](start-rita-cmd.md)，也可使用 `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\start-rita.ps1`。不要 dot-source 本腳本，因為末尾 `exit` 是 launcher process 的結束界線；開發 shell 才使用 dot-source。

Cargo 會確認來源及依賴是否改變，只重新建置必要項目，成功後執行其所選的 binary。因此不會把上一次建置的過期或缺少 desktop features 的執行檔誤當現行版本，也支援 Cargo 的自訂 target directory。`--locked` 保護 lockfile；缺少已安裝的工具或無法取得依賴時會顯示原始錯誤，並非離線發行包。

副作用：僅修改 launcher process 的環境、寫入 Cargo 建置／快取產物、建立一個應用程式視窗。正常關閉回傳 0；建置／應用非零退出保留該退出碼；環境載入等 PowerShell exception 顯示原因並回傳 1；參數不合法由 PowerShell 拒絕。外層 CMD 負責錯誤時保留 console。沒有背景常駐程序，沒有自動提權。

[Studio 驗收](../validation/M3.md) 使用不同目錄的相對路徑與 DX12 覆寫。其餘驗證方式包括預設 editor 與 window／DX12／640 的有界 smoke run，確認不同入口參數確實到達 CLI；不合法 Width 必須非零退出且不啟動 renderer。逐次驗證結果記錄於 [啟動器驗收](../validation/launcher.md)。
