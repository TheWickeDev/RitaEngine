# crates/rita_core/src/scene_asset/models.rs

[場景解析](scene-asset.md)和 [Editor 匯入](editor-assets.md)共用的 CPU 資料契約。一次讀取資產根的 `rita.assets.json`，以純 JSON 保存 GUID、路徑、來源與依賴摘要、局部 TRS、頂點、索引及材質。無 Editor、glTF、檔案或裝置依賴。失敗捨棄候選，成功後場景只持有要用的 Arc。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `decode` | 驗證版本 1 完整快照 | 最多 32 MiB 的 bytes | Result<Catalog> | Assets.open、publish、resolve_scene → serde_json、AssetCatalog.set_path、asset_key、identifier | reserve 閉包拒絕保留值和重複 GUID，折疊路徑檢查大小寫，逐一檢查摘要、父先子後、名稱、正尺度、線性色域、單位法線與三角形範圍。錯誤不產出部分模型 | reject_bad_models、stale_jobs、binary_model |
| `resolve` | 解析網格和基礎材質 | 已驗證 Catalog、節點、可寫材質庫和幾何表 | Result<()> | resolve_scene → identifier、next_revision、Vertex、MeshAsset | 篩出被引用的網格，頂點閉包拆出 position、normal、UV。加入對應材質供既有覆寫，與庫重號或引用不存在時中止整份候選。版本只存在本次程序 | model_round_trip、offscreen_model |
