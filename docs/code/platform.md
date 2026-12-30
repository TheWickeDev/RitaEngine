# crates/rita_platform/src/lib.rs

HostEvent、HostKey 與 HostMouseButton 是 host 交給 runtime 的值型資料。Player 和 GPUI 將實體方向鍵、WASD、U／J、H、E／C、左鍵、相對位移、焦點及生命週期依到達順序送入 CoreRuntime::handle_event。按鍵與按鈕帶有 pressed 狀態。桌面 host 以邏輯像素提供相對位移，採右、下為正。焦點取得與失去分開傳送；失焦會讓當前輸入狀態失效。

平台 adapter 也實作 PlatformServices。Capabilities.read_assets 描述主機是否接受具名唯讀請求。資產鍵採用區分大小寫的 UTF-8 相對名稱，以 / 分隔。AssetRead 是可在 worker 上輪詢的 future，成功回傳自有 bytes，缺檔與不支援服務透過 std::io::ErrorKind 區分。呼叫者放棄 future 即取消等待，尚未完成的工作由各 adapter 管理。這個 crate 只依賴 Rust 標準庫。

可寫能力以 storage() 的查詢結果為準，不重複設置旗標。StorageTask 持有借用至完成或取消等待，單槽上限 SLOT_LIMIT 為 1 MiB。發出提交後取消等待仍可能寫入，重試前重讀。[Windows 實作](player-storage.md)

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `storage` | 查詢使用者儲存 | host 借用 | Storage 借用或錯誤 | 呼叫端 → PlatformServices 實作 | 預設 Unsupported，不影響唯讀功能 | 唯讀 host 與桌面替身 |
| `read` | 取得單一完整版本 | u32 槽號 | StorageTask 的自有 bytes | SceneRefs.load → adapter | 缺檔 NotFound，超限 InvalidData | 滿槽與超限檔測試 |
| `replace` | 替換完整槽 | u32 槽號、Vec | StorageTask 的提交結果 | SceneRefs.save → adapter | 超限 InvalidInput，失敗保舊，並行同槽最後成功提交者生效 | 部分寫入故障及重開 |
| `capabilities` | 查詢 host 提供的服務 | adapter 借用 | Capabilities | HostServices.install_asset_source 或遊戲系統 → host 實作 | 呼叫者可在建立 World 資產來源前檢查 read_assets，結果描述該實例的服務 | 無服務替身、Player 內建來源測試 |
| `read_asset` | 讀取單一邏輯資產鍵 | 與 future 同期借用的 UTF-8 鍵 | AssetRead，完成後為 io::Result<Vec<u8>> | Bevy reader → host 實作；預設 async 區塊回傳 Unsupported | 服務以未找到、權限或其他 I/O 錯誤表達失敗；呼叫者擁有成功結果，可 drop 未完成 future | 確切鍵、缺檔、預設 Unsupported、取消測試 |
