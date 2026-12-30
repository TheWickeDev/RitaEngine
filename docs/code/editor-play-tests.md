# crates/rita_editor/src/project/play/tests.rs

以 Gate 和暫存模板驗證 [Play](editor-play.md) 不依賴桌面視窗。入口為 cargo test -p rita_editor project::play。依賴 [交易](editor-commands.md)、[模板測資](editor-prefab-tests.md)、Core 時鐘和 HostEvent。斷言或 Result 失敗使測試失敗，專案及各試玩 World 於測試結束釋放。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `isolated_sessions` | 隔離原稿、實體索引和兩局輸入 | 未另存 Gate 欄位及位置 | Result<()> | cargo test → transact、start、objects、event、advance、stop | 驗證未存元件、World ID 與父子位移，第二局故意投遞上一局事件。核對原稿、摘要及歷史不變 | 兩局 session 不同且第二局維持初始矩陣 |
| `focused_steps` | 控制遊戲焦點與固定時間 | Gate、HostEvent | Result<()> | cargo test → focus、event、pause、step、advance | tap 閉包依序按放，核對失焦清除、拖曳、半步餘額、暫停及追趕不重播 | 第一步 6 個有序邊緣，第二步歸零 |
| `play_prefab_gate` | 固定模板版本 | 臨時 pair 模板 | Result<()> | cargo test → pair、transact、start、advance、stop | 比對展平實例與作者連結，開局後僅破壞暫存來源。現有局仍可推進，新局被拒 | 作者快照不變 |
