# crates/rita_editor/src/project/prefab/tests.rs

入口為 `cargo test --locked --offline -p rita_editor project::prefab`。沿用 [暫存工作區](editor-project.md)，依賴 serde_json、tempfile 與 [Prefab 交易](editor-prefab.md)。只修改暫存專案，離開測試即清理。錯誤以 Result 或斷言回報，GPU 案例見[離屏驗收](editor-pick-tests.md)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `pair` | 準備獨立模板和固定根提案 | 內建 fixture | TempDir、Project、來源路徑和交易 | 本組與 offscreen_prefab → fixture、save_prefab_output、prefab_transaction | 加入子到父的 EntityRef，刻意讓來源與場景 ID 相同，子節點先列 | 測試共享 |
| `edit` | 提交單筆編輯 | 專案、目標、元件、欄位和值 | Result<()> | 本組測試 → snapshot、transact | 產生新命令 ID，使用正式提交規則 | 欄位、複製和刪除 |
| `node` | 檢查一個作者記錄 | Project、ID | JSON 值 | 本組測試 → serde_json、find | 搜尋閉包依 ID 定址，缺記錄時測試失敗 | 引用和有效值比較 |
| `prefab_identity` | 驗證預覽、複製和跨重開穩定性 | pair | Result<()> | cargo test → transact、edit、open、save_prefab_output、stage_render_assets | 檢查內外引用與禁止局部修改，閉包供應執行期依賴。比較作者檔和展開檔的載入結果 | 原稿重開相等，刪除實例不影響另一份 |
| `prefab_refresh` | 驗證重排、過期及重設 | pair | Result<()> | cargo test → edit、prefab_transaction、transact、restore | 預覽後改來源，舊請求不改快照。新請求繼承未覆寫值並保留兩筆差異 | 單欄 Revert、Undo、Redo、整批重設 |
| `prefab_conflicts` | 模擬節點被同位置新 ID 取代 | pair | Result<()> | cargo test → edit、transact、save_prefab_output | 明示結構接受仍不可錯套差異。確認舊差異可查，明示重設後才能發布 | 衝突輸出失敗，修復後成功 |
| `prefab_invalid_sources` | 驗證結構、來源與修復界線 | pair | Result<()> | cargo test → decode、edit、prefab_status、open、save_as | 製造循環、巢狀、GUID 更換、元件刪除及來源消失。閉包查找重開診斷 | 可另存作者修復檔，不能輸出執行檔 |
| `prefab_schema_change` | 拒絕跨型別版本重放 | sample.gate v3 改為 v4 | Result<()> | cargo test → edit、transact、encode、node | 換版失敗時保留原稿，重設後仍保留未知元件資料 | 原稿 bytes 相同及 extra 欄位留存 |
