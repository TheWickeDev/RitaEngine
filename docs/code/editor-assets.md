# crates/rita_editor/src/project/assets.rs

[Project](editor-project.md) 持有一份 [Catalog](scene-models.md) 與一張有效票據，外部來源由 [背景解析器](editor-gltf.md) 讀取。`begin_import → run → publish` 與原稿交易分開。候選丟棄、換案、過期均不得改正式檔。CLI 與 GPUI 各自持有專案，跨程序靠鎖及登錄檔摘要比對。見[測試](editor-asset-tests.md)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `new_id` | 分配無路徑相依的 32 位十六進位 ID | 無 | String | begin_import、parse、model_transaction → Uuid.new_v4、simple | 取得亂數，落盤前檢查唯一性 | model_round_trip 複製 |
| `digest` | 取得內容指紋 | 原始位元組 | String | open、verify_model、parse、buffers、publish → blake3.hash | 不看時間戳，無寫入 | stale_jobs 同長變更 |
| `disk` | 讀取整份現行目錄 | 正規化資產根 | Result<Option<Vec<u8>>> | open、publish → try_exists、resolve、read | 僅缺檔回空，越界、過大或權限錯誤往上傳 | 首次建立與競爭寫入 |
| `verify_model` | 核對原始與相依內容 | 根、Model | Result<()> | open、publish → resolve、read、digest | 串接主鍵及依賴，版本或摘要不同、缺檔時報錯 | stale_jobs |
| `open` | 建立可瀏覽清單 | 根及現行 EditWorld | Result<Assets> | Project.stage → disk、Catalog.decode、verify_model | 掃描閉包以 mesh 與 material GUID 找出受影響的實體。缺來源保留模型並警告，快照不合法則中止 | model_round_trip 缺檔重開 |
| `listing` | 列舉來源和子項 | Assets 借用 | JSON | main → json!、map | 巢狀閉包投影路徑、摘要、GUID、父名及三角形數，不含大型頂點 | --assets |
| `run` | 隔離第三方解碼 | 自有 Job | Result<Candidate> | main、Shell.import_model → catch_unwind、import.parse | 閉包只寫私有模型，回傳原票。解析錯誤或可展開的 panic 不發布 | binary_model、reject_bad_models |
| `begin_import` | 啟動單一工作 | 專案相對鍵與可選舊 GUID | Result<Job> | main、Shell.import_model → resolve、new_id | 查找閉包區分原鍵與明示重連，複製舊名稱對照，拒絕衝突並使前票過期 | stale_jobs、搬移、複製 |
| `publish` | 全量驗證後換版 | 自有 Candidate | Result<()> | main、Shell.import_model → Catalog.decode、project_scene、fingerprint、try_lock、disk、verify_inputs、verify_model、persist、rebind | 只消耗相符票。按 GUID 置換單位，先用候選位元組重建投影，再同步暫存檔和持鎖比對。成功更新來源、版本、檔案與診斷。錯誤保留上版，TempFile 自行回收 | stale_jobs、model_round_trip、offscreen_model |
| `model_transaction` | 製作新增或指派命令 | 模型 GUID 或子項 GUID 加節點 ID | Result<Transaction> | main、Shell.use_model → snapshot、new_id | 查找閉包驗證歸屬。模板用 find 閉包取得既有根作為錨點，父先子後配實例 ID，指派只替換 mesh 與 material，不寫原稿 | model_round_trip、--instantiate |
