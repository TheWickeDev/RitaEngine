# crates/rita_editor/src/project.rs

[專案格式](../demo-guide.md#m3-01-專案與-editor-shell)採 UTF-8 JSON。Settings 指向以 .rita 所在目錄為準的資產根。入口與相依鍵均以資產根為基準。Project 保留設定、正規化檔案位置、實際 backend、SceneDocument、私有 EditWorld、[交易記錄](editor-commands.md)與來源清單，切換成功或關閉後釋放。使用標準庫、serde、anyhow、pollster、tempfile、[SceneDocument](scene-document.md) 及 wgpu 後端名檢查，不建立 Window。

[試玩](editor-play.md)先核對來源與模板，凍結展平後的未儲存原稿。遊戲只借用專案讀取資料，停止時保留編輯歷史。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `example` | 取得開發範例位置 | 編譯期套件根 | PathBuf | main／測試 → Path.join | 不更改目前工作目錄，需要 checkout 內的 Station.rita | 未給參數的 --check |
| `resolve` | 維持大小寫與目錄邊界 | canonical 根、可攜相對鍵 | Result<PathBuf> | stage／transact／restore／save_as／測試 → read_dir、canonicalize、starts_with | 逐段核對實際檔名，拒絕空段、點段、反斜線、冒號、NUL、尾端空白或句點及解析後越界。目錄無權存取或缺件回錯 | reject_invalid_inputs |
| `read` | 限制單檔資料量 | 檔案、上限 | Result<Vec<u8>> | stage／asset_bytes／headless／verify_inputs → File.open、take、read_to_end | 只讀一般檔案，最多多讀一 byte 辨識超限。離開即釋放檔案 | 超過 64 KiB 的設定 |
| `open` | 一般唯讀開啟 | .rita、可選後端 | Result<Project> | main／Shell.load → stage | 空修復列表，不寫磁碟，失敗由呼叫端保留舊專案 | movable_project |
| `stage` | 組裝完整候選專案 | .rita 路徑、可選 backend 覆寫及修復清單 | Result<Project> | main／open → CameraSettings.validate、Registry.builtins、register、read、resolve、resolve_backend、SceneDocument.decode、project_scene、Journal.new、Assets.open、scene_diagnostics | 閉包驗證副檔名、標籤長度／控制字元、相機值與 ID。記錄設定、原稿和存在的模型登錄檔摘要，交由 project_scene 檢查依賴。核對標籤鍵格式，v1 要求節點存在，v2 對殘留顯示標籤列出診斷。先驗設定中的後端再處理工作階段覆寫，任何錯誤都不發佈 | 搬移、缺 PNG、版本、大小寫、非法參數及雙後端 |
| `label` | 查詢可選名稱 | 有效節點索引 | String | hierarchy／inspector → BTreeMap.get | 找不到時閉包以模型子名或 Cube 搭配穩定 ID 末八位，不改作者 ID | Station 的 Platform tiles 和未命名 cube |
| `summary` | 匯出診斷 | Project 借用 | JSON | main／Shell.advance → snapshot、json!、filter | filter 閉包以 find_entity 檢查每個穩定 ID，另計符合遮罩的節點，未做視錐剔除。附上 revision、source、復原和重做深度。無磁碟寫入 | Station 235／229 |
| `fixture` | 製作巢狀可搬移測資 | 範例設定和 PNG | 暫存目錄和入口路徑 | 專案測試 → tempfile、fs、example、serde_json | 生成中文含空格路徑、子先父後場景、相對素材。TempDir 結束清理 | cargo test -p rita_editor |
| `movable_project` | 驗證搬移不改作者資料 | fixture | 測試斷言 | cargo test → fixture、open、rename、summary | 比較父縮放與平移、遮罩、ID、覆寫後重開的原後端和檔案 bytes，只移動測資 | editor 單測 |
| `reject_invalid_inputs` | 驗證開啟失敗路徑 | fixture | 測試斷言 | cargo test → fixture、resolve、open、write、rename | 逐一置換設定和路徑，在暫存目錄製造缺件與過大檔案，確認診斷保留相依鍵 | editor 單測 |
| `write_document` | 共同另存出口 | 新檔名、已驗證原稿 | Result<PathBuf> | save_as、save_prefab_output → verify_inputs、encode、sync_all、persist_noclobber | 同目錄暫存後只建立新檔，拒絕輸入變更和既有檔名。失敗清理暫存 | prefab_identity、另存回歸 |
| `save_as` | 另存帶連結的作者場景 | 新檔名 | Result<PathBuf> | main、Shell.save_copy、headless → write_document | 保留原稿、實例差異與連結，輸入已變動時拒絕另存，不覆寫入口 | prefab_identity、repair_save_reopen |
| `station_migration` | 全量對照 v1 與 v2 | 隨附 Station | Result 與斷言 | cargo test → open、summary、encode、decode、rebuild、find_entity | 依賴閉包按資產根讀取。比較每筆父子、ID、材質、遮罩與重建矩陣，確認新 WorldId 及相同 profile | x64 Editor |
| `repair_save_reopen` | 驗證斷鏈恢復與檔案邊界 | 巢狀測資 | Result 與斷言 | cargo test → fixture、stage、save_as、open | 在暫存目錄製造斷鏈，測部分修復、循環、未命中、越界及覆寫，改複本入口後比對位置與原稿 bytes | x64 Editor |
| `asset_bytes` | 讀取已知資產 | 資產根和鍵 | Result<Vec<u8>> | project_scene／verify_inputs → resolve、read | 只讀，PNG 16 MiB，場景 4 MiB，材質庫 1 MiB，模型登錄表 32 MiB。路徑或大小超限失敗 | reject_external_changes |
| `project_scene` | 重建相依與候選世界 | 資產根、原稿、候選摘要、檔案列表及可選暫存快照 | Result<EditWorld> | stage／transact／restore／publish → prefab.track、block_on、rebuild、asset_bytes（匯入時改讀候選登錄資料）、blake3.hash | 讀取閉包比對已知內容，以 Mutex 和 BTreeMap 收集依賴長度與摘要。成功才刷新候選檔案列表，保留來源場景大小。驗證錯誤不發布 | snapshot_and_history、reject_external_changes |
| `scene_diagnostics` | 合併作者登錄表和專案標籤診斷 | Registry、Settings、SceneDocument、Assets、來源摘要 | Vec<String> | stage／transact／restore／publish → Registry.diagnostics、entity_ids | 合併來源缺件或過期警告，列出模板根、來源與保留的差異數，map 收集有效鍵，filter 找出已失效顯示提示，保留原入口檔案。新診斷在提交或復原／重做成功後換入 | orphan_label_reopen |
| `inspect` | 查詢選取表單 | u128 ID | Result<Vec<Group>> | form／exercise_field → Registry.inspect | find 取得目前投影的有效材質，缺失選取回錯。登錄表由 stage 建立，內含 sample.gate v3 | inspector_transactions |
