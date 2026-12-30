# crates/rita_editor/src/project/commands/history.rs

Windows Editor 的 [Journal](editor-commands.md) 持有兩個方向的 Entry，合計最多 16 筆。每筆只保存交易 ID、SceneDocument 和當時的輸入摘要表。有效提交保留舊原稿並捨棄 redo，復原／重做在兩邊移動原稿。使用過的交易 ID 和節點 ID 保留到關閉專案。工作階段結束一併釋放，不寫檔或保留舊 World。

[Shell](editor-shell.md) 和 [JSONL 工具](editor-session.md) 使用 Direction 指定 undo 或 redo。依賴 anyhow、serde、[Project](editor-project.md) 與 core 的 SceneDocument，沒有 GPUI 型別。HistoryReceipt 回傳方向、原交易 ID、新 revision、目前 source、history_depth 和 redo_depth。[流程](README.md#m3-08-undoredo) · [驗收](../validation/M3.md#m3-08-undoredo)

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `next_revision` | 共用版本檢查 | Journal、來源、預期版本 | Result<u64> | transact、restore → checked_add | 純計算，拒絕來源或版本不符以及版本溢位，未消耗版本 | history_branch、reject_batch_atomically |
| `restore` | 將棧頂版本完整還原 | 可寫 Project、Direction、source、expected_revision | Result<HistoryReceipt> | restore_history、respond、step、gesture → next_revision、resolve、project_scene、encode、fingerprint、scene_diagnostics、verify_inputs、swap | 以目前發布的模型版本重建，合併來源警告，依目前觀察到的模板摘要標明過期實例。空棧、相依變動、建構失敗時保留兩棧、原稿與 World。錯誤閉包附方向和原交易 ID。成功才交換文件與來源表、更新檔案清單、投影、診斷和版本。無反向重演或磁碟寫入 | history_subtree、history_rebuild_failure、snapshot_and_history、offscreen_gizmos |
