# crates/rita_core/src/platform_assets.rs

HostServices 持有一個 Arc<dyn PlatformServices>。遊戲組裝時將同一實例註冊為 World resource 與 Bevy 的預設唯讀 AssetReader。AssetServer 在 worker 上依鍵讀取，沿用既有 loader。World、reader 與正在處理的請求依 Rust 借用與引用計數決定存活時間。遊戲系統可透過 World 中的 HostServices 查詢能力。依賴為 Bevy App／ECS／Asset 與 rita_platform。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `install_asset_source` | 安裝主機的具名資產來源 | 可變 App、主機服務 Arc | io::Result<()> | Runtime.build 的設定閉包 → capabilities、register_asset_source、insert_resource | 缺少讀取能力回 Unsupported。AssetServer、HostServices 或預設 source 已存在時回 AlreadyExists。工廠閉包建立共用同一 adapter 的 reader | 能力不足與來源重複測試 |
| `asset_key` | 產生可攜的邏輯鍵 | Bevy 相對 Path | io::Result<String> | read／AssetCatalog.set_path／scene_asset.source_path → Path.components、to_str | 保留原始大小寫與 Unicode，使用 / 分隔。錯誤閉包產生 InvalidInput，拒絕非 UTF-8、根目錄、上層、磁碟前綴、空鍵及不適用的字元 | portable_asset_keys_preserve_spelling |
| `read` | 將 host bytes 交給 Bevy loader | 相對 Path | VecReader 或 AssetReaderError | AssetServer → asset_key → PlatformServices.read_asset | 缺檔保留 Bevy 請求的 Path，其餘 I/O 錯誤原樣包入；取消等待會 drop 內層 future | 替身房間、缺檔與 pending 測試 |
| `read_meta` | 選用 loader 預設 metadata | 資產 Path | AssetReaderError::NotFound | AssetServer 的 metadata 查詢 → 建立缺檔結果 | 此來源無獨立 Bevy .meta，沒有額外主機讀取 | 真實 RoomLoader 載入 |
| `read_directory` | 回應列舉目錄的要求 | 路徑 | AssetReaderError::Io | Bevy 的資料夾載入 → Unsupported | 具名來源不提供列舉，不建立 stream | 對應 ErrorKind 的 reader 契約 |
| `is_directory` | 回應目錄型別查詢 | 路徑 | AssetReaderError::Io | Bevy 的資料夾查詢 → Unsupported | 呼叫者可區分不支援與空目錄 | 對應 ErrorKind 的 reader 契約 |
| `capabilities` | 宣告 PendingRead 測試替身能力 | adapter 借用 | Capabilities | 安裝測試 → PendingRead | 唯讀能力為 true | competing_source_keeps_original_service |
| `read_asset` | 模擬已開始且尚未完成的 I/O | 測試鍵 | AssetRead | read → PendingRead 的 async 區塊 → pending | 首次 poll 後持有探針，drop 取消時釋放 | dropping_pending_read_cancels_host_request |
| `dropping_pending_read_cancels_host_request` | 驗證 Bevy reader 的取消傳遞 | 合成未完成請求 | 測試斷言 | cargo test → reader.read → poll → drop | 以 Arc 引用數核對 poll 前後及取消後的存活狀態 | cargo test -p rita_core |
| `competing_source_keeps_original_service` | 驗證二次安裝的失敗邊界 | 同一 App、兩個不同服務實例 | 測試斷言 | cargo test → install_asset_source → World.resource | 回報 AlreadyExists，Arc 身分維持第一次安裝的實例 | cargo test -p rita_core |
| `portable_asset_keys_preserve_spelling` | 驗證鍵與錯誤處理 | 中英混用鍵與非法路徑 | 測試斷言 | cargo test → asset_key | 在本機目標使用真實 Path 語意，不讀磁碟 | x64／i686 core 測試 |
