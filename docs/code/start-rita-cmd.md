# Start-RitaEngine.cmd

用途：Windows 檔案總管可直接雙擊的 RitaEngine 啟動入口。預設開啟目前的 M0 GPUI 預覽；使用現有 PowerShell 與 Rust 環境，沒有另裝啟動器套件。整個檔案為頂層 batch 流程，沒有具名函式或 subroutine。

輸入：可選的 PowerShell 參數，原樣交給 `scripts/start-rita.ps1`；例如 `-Mode window -Backend dx12 -Width 640`。沒有參數時採 editor／Vulkan／320×180／持續運行。

流程：`setlocal` 隔離 batch 變數 → 以 `%~dp0` 定位腳本 → 呼叫系統 Windows PowerShell 的 `-File` 入口 → 保存退出碼 → 非零時顯示訊息並 `pause` → 以原退出碼結束。所有路徑有引號，不依賴呼叫時的工作目錄。

呼叫者是使用者雙擊或命令列；呼叫對象是 [start-rita.ps1](start-rita.md)。PowerShell 使用 `-NoProfile`，避免個人 profile 改變啟動行為；`-ExecutionPolicy Bypass` 只作用於這個 PowerShell process，不修改永久原則，也不能越過組織強制政策。

輸出：環境／Cargo 建置進度及應用程式視窗。正常關閉會結束 launcher；建置或應用失敗時保留 console，方便閱讀錯誤。沒有檔案刪除、系統設定修改或自動提權。

驗證方式：從專案外的工作目錄呼叫此入口並帶 `-Seconds 3`，確認自動定位 workspace、Cargo 成功、editor 實際產生影格、期限到達後 exit 0；錯誤傳遞另外直接測試 PowerShell 入口，避免 batch 的人工 `pause` 阻塞自動驗證。

M3-01 仍以 %* 轉送 `-Mode studio` 或 `-Project`。相對 .rita 路徑在 PowerShell 切換到工作區前解析。[Editor 操作指南](../demo-guide.md#m3-01-專案與-editor-shell)
