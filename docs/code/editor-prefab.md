# crates/rita_editor/src/project/prefab.rs

[Project](editor-project.md) 提供 GPUI、CLI 及 [EditorCommand](editor-commands.md) 的模板提案與檢查。依賴標準庫、uuid、blake3、serde_json 和 [Core 單層展開](scene-prefab.md)。場景保存上次成功展開的記錄供修復，正式輸出前重讀來源。失敗不發布 World 或場景檔。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `track` | 記錄來源相依與檔案大小 | 資產根、原稿、摘要與檔案表 | Result<()> | project_scene → check_mapping、asset_bytes、blake3 | 去重來源，閉包只填首次觀察摘要。缺失記 MISSING 以利修復，禁止入口自引 | prefab_invalid_sources |
| `apply` | 檢查提案所指向的版本 | 根、入口、文件、命令、型別表、候選摘要 | 新原稿及差異或錯誤 | transact、prefab_status → from_value、asset_bytes、hash、decode、with_prefab | 只接受資產根內 .scene，禁止自引。逐 byte 摘要不同即拒絕舊請求，只更新候選來源表 | prefab_refresh |
| `prefab_transaction` | 製作與快照綁定的單筆命令 | 相對來源、可選實例 ID、動作 | Result<Transaction> | main、Shell.use_prefab、prefab_status → resolve、asset_bytes、hash、snapshot、Uuid.new_v4 | 無根時由閉包配新 ID，保留現行版號和來源摘要，未修改場景 | CLI --add-prefab |
| `prefab_status` | 核對每個已保存的實例 | 目前專案 | JSON 陣列 | main、save_prefab_output → prefab_transaction、apply、serde_json | 閉包逐筆在副本重建並比較作者資料，輸出 current_digest、instance 和 issue。讀取失敗或覆寫不適用沿用舊稿，無提交 | --prefabs、prefab_invalid_sources |
| `verify_prefabs` | 共用發布檢查 | Project | Result<()> | Play.start、save_prefab_output → prefab_status | 逐實例核對，若有未解問題則回錯，保留原稿 | play_prefab_gate |
| `save_prefab_output` | 另存獨立模板或執行場景 | 新檔名、模板旗標 | Result<PathBuf> | main、測試 → as_template、verify_prefabs、flattened、write_document | 新模板配新 GUID。輸出執行場景前逐實例核對來源和重建結果，任何衝突均不建立輸出 | prefab_identity、prefab_conflicts |
