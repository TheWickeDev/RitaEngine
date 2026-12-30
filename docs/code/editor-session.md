# crates/rita_editor/src/project/session.rs

`rita_editor PROJECT.rita --session` 在單一程序內借用一個 Project。標準輸入與輸出逐行 UTF-8 JSON。相依為 std::io、serde、serde_json、anyhow 與 [交易](editor-commands.md)、[歷史](editor-history.md)。EOF 釋放目前狀態，不啟動 GPUI、不接入其他視窗或寫場景。跨程序保存仍用既有另存路徑。[操作](../demo-guide.md#m3-08-undoredo)

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `respond` | 解碼一個請求並分派 | 可寫 Project、JSON bytes | Result<String> | run、session_round_trip → from_slice、snapshot、transact、restore、to_string | op 為 snapshot、preview、commit、history。只有成功提交或歷史切換更改狀態，未知操作、欄位或無效版本回錯 | 單測及 Gate CLI |
| `run` | 維持一行一個回覆 | Project、BufRead、Write | Result<()> | main、session_round_trip → take、read_until、respond、writeln、flush | 每行上限 256 KiB，不計 CRLF。retain 閉包移除 RawValue 跨行排版造成的實體換行。請求錯誤輸出 error 與目前 revision，下一行仍能執行。輸入超限或 I/O 失敗結束程序 | 畸形列後繼續、過長列拒絕、實際 CLI |
| `session_round_trip` | 確認收據可直接接續 | Gate、畸形列、鏡頭命令、超長輸入 | Result 及斷言 | cargo test → open、run、map、from_str、respond、snapshot | 在記憶體解析各列，核對提交回執供復原、原來源與重做深度。超限時不得前進版本 | Windows x64 Editor |
