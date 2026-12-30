# 開發版啟動器驗收

日期：2026-10-21。對象：根目錄 `Start-RitaEngine.cmd` 與 `scripts/start-rita.ps1`；本機 Windows，既有 M0 工具鏈與 GPU。這是開發版啟動入口，仍依賴已安裝的 Rust、MSVC 與 Windows SDK。

## 結果

| 驗證 | 結果 |
| --- | --- |
| 從專案外執行預設入口 | PASS；工作目錄 `D:\GameDev`，自動定位 RitaEngine、載入 dev-shell、完成 Cargo 建置 |
| GPUI／Vulkan／320×180 | PASS；開啟 3 秒後 exit 0；提交 159 幀、最近收到第 158 幀 |
| WINDOW／DX12／640×360 | PASS；大寫參數正規化後交給 CLI；開啟 3 秒後 exit 0，提交 168 幀 |
| 不合法 Width=999 | PASS；PowerShell 參數驗證回傳 1，不進入 Cargo／視窗流程 |
| PowerShell syntax parser | PASS；無解析錯誤 |
| 文件覆蓋與差異檢查 | PASS；18 份來源／workflow、61 個具名函式；`git diff --check` 通過 |

保留的應用輸出見 [launcher-smoke.json](evidence/launcher-smoke.json)。本機完整 stdout／stderr 在 `logs/launcher-editor.*.log`、`logs/launcher-window.*.log`、`logs/launcher-invalid.*.log`，不納入版本控制。

## 重現命令

從專案以外的 PowerShell 工作目錄執行：

```powershell
& 'D:\GameDev\RitaEngine\Start-RitaEngine.cmd' -Seconds 3
& 'D:\GameDev\RitaEngine\Start-RitaEngine.cmd' -Mode WINDOW -Backend DX12 -Width 640 -Seconds 3
```

平常直接雙擊 `Start-RitaEngine.cmd`，不傳 Seconds 就會持續執行。退出 GPUI 使用 Q 或視窗關閉按鈕；獨立視窗使用 Escape 或關閉按鈕。原型的使用方式未改變。

## 驗證邊界

這次直接執行與雙擊相同的 CMD 入口，並檢查實際 renderer 影格及退出碼；沒有新增 GUI 自動操作測例。M0 畫面及互動驗收沿用 [M0 報告](M0.md)。腳本錯誤時由 CMD 保留 console；自動測試的不合法參數直接呼叫 PowerShell 入口，避免人工 `pause` 阻塞驗證。

Cargo 每次啟動都會檢查來源，只有必要時重新建置；完整建置時間不包含於 Seconds 的視窗運作時間。首次建置或原生依賴改變時需要等待；這不是免工具鏈、免網路的遊戲發行包。正式 player 打包仍依 M5 計畫實作。
