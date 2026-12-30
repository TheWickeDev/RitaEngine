# crates/rita_editor/src/main.rs

獨立開發程式的入口，由 [啟動器](start-rita.md) 或命令列啟動。Cargo 僅在 Windows x64 連結 GPUI 等 Editor 依賴。參數解析使用標準庫，錯誤由 anyhow 沿主程式回報，程式結束時釋放專案與視窗。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `main` | Windows x64 解析工作區與診斷旗標 | 可選 .rita、--backend、--check、--seconds 0～180、--smoke 或 --save-as、--repair-parent、--repair-material、--relink-library，或 --snapshot／--preview／--apply／--session、--assets、--import、--relink、--instantiate、--prefabs、--add-prefab、--template-as、--flatten-as、--play-example、--play-case FILE | Result、PROJECT JSON 及視窗報告 | 作業系統 → args_os、[replay.headless](editor-replay.md)、[example／open／stage／save_as](editor-project.md)、summary、[begin_import／run／publish／listing／model_transaction](editor-assets.md)、transact、[headless](editor-commands.md)、[session.run](editor-session.md)、[run](editor-shell.md) | value 閉包讀 UTF-8 選項，id 閉包驗證 32 位 hex 並分別建立實體或材質 ID。修復必須搭配另存，另存後印出 SAVED 並結束，不與檢查和視窗驗收混用。模板模式透過 prefab_status 查詢，add-prefab 呼叫 prefab_transaction 和 transact 後另存，template-as 和 flatten-as 呼叫 save_prefab_output，禁止重複輸出。模型模式僅 instantiate 搭配另存，import 和 relink 會寫入專案登錄檔。交易模式僅 apply 必須帶另存，session 從 stdin 逐行接收請求，EOF 結束。試玩模式只輸出案例或比較結果，不啟動視窗。上述模式不能與修復或視窗驗收混用，直接輸出快照或收據 JSON。未知旗標、第二個路徑、check 混合計時驗收回錯。check 只讀資料。smoke 未指定時間時給 8 秒 | Gate --session、Station --check、雙後端限時測試 |
| `main` | 其他組態阻止誤啟動 | 非 Windows x64 target | stderr 和退出碼 1 | 作業系統 → process.exit | 不載入 GUI 或資產 | cfg 程式審查，其他 OS 未實測 |
