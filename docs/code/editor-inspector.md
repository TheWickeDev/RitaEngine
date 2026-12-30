# crates/rita_editor/src/shell/inspector.rs

GPUI 的[反射欄位](scene-inspector.md)表單，由 panels.inspector 每幀建立。Shell 只保留一個 Draft，含繪製時的交易、世代、選取、軸和文字。確認走 [submit 與共用交易](editor-commands.md)，錯誤在 Console。更換選取、重載成功或取消會清除草稿。自訂 widget 在 WIDGETS 按元件鍵和葉路徑登錄，收 Shell、Transaction 和 Context，回 Div。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `palette` | 線性色票換算 | 目前 RGBA | 六組 RGB 與候選值 | swatches／測試 → powf | map 逐色轉換三個通道，保留原 alpha | scalar_and_palette |
| `input_value` | 草稿轉值 | 舊值、可選軸及文字 | Result<Value> | draft_key → get_mut、from_str | 複製候選，只改一格。錯軸或非數值 JSON 回錯，字串保留前導零 | scalar_and_palette |
| `exercise_field` | 視窗測試編輯布林和列舉 | Context、步數 | Result<()> | exercise → inspect、field_tx、activate | 閉包找出目標群組和欄位，提交後比對反射值。缺件或未更新即失敗 | 雙後端第 14、15 步 |
| `field_tx` | 凍結修改地址 | Group、Field | 單筆交易 | field_row／exercise_field → snapshot | 以世代與版本組成 ID，保留來源、目標和整欄舊值 | 雙後端 smoke |
| `activate` | 啟動編輯 | 世代、選取、交易、軸、選項及 Context | 無 | field_row／exercise_field → submit、notify | 先擋過期或忙碌事件，閉包找列舉索引、選軸、轉文字。布林及列舉立即提交，其餘覆蓋舊草稿 | Gate opening 與鏡頭實測 |
| `draft_key` | 處理輸入中按鍵 | KeyDownEvent、Context | 無 | Shell.key → read_from_clipboard、input_value、submit、message | 閉包取得貼上內容或可列印字，限制 256 bytes。Enter 成功或 Esc 清除，失敗保留可重打。版本或選取改變則捨棄 | Gate 鍵盤輸入、交易失敗測試 |
| `swatches` | 具體色票 widget | 交易、Context | Div | field_row → palette、submit | map 建立不同候選，hover 加邊框，點擊確認選取後交由交易檢查世代與版本 | Gate 換色另存 |
| `field_row` | 依型別建立控制項 | Group、Field、Context | Div | form → field_tx、activate、WIDGETS | 閉包找活動草稿、軸及已註冊 widget。唯讀無點擊，其他儲存格 hover 和點擊回呼捕捉繪製時交易 | Gate mesh、label 和色票 |
| `form` | 依序排列屬性區塊 | 當前節點索引、Context | Div | panels.inspector → Project.inspect、field_row、nudge、submit | 錯誤顯示訊息，空群組唯讀。位置列 map 建立六個步進按鈕，hover 和點擊核對選取，提交後重繪 | Gate 視窗 |
| `scalar_and_palette` | 輸入及色票測試 | 純量、數組和文字 | Result 及斷言 | cargo test → input_value、palette | 閉包檢查所有色票透明度，斷言單軸、前導零與物件注入拒絕 | Editor 測試 |
