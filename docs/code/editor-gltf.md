# crates/rita_editor/src/project/assets/import.rs

僅 Windows x64 Editor 依賴 gltf 1.4.1 的 names、utils、KHR_materials_unlit 及 base64。一次 [Job](editor-assets.md) 使用自有緩衝區，失敗時整批釋放。傳回 CPU 模型後仍須通過 [Catalog](scene-models.md) 驗證。支援範圍見[操作指南](../demo-guide.md#m3-09-assets-與靜態-gltf-匯入)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `buffers` | 將 glTF buffer 解析為本地位元組 | 根、主鍵、Gltf、可寫摘要表 | Result<Vec<Vec<u8>>> | parse → resolve、read、digest、STANDARD.decode | 依副檔和相對目錄閉包取 .bin，另支援內嵌與 GLB。累計 16 MiB，檢查重複依賴、view、步長、數量和最後 byte，拒絕 sparse 及越界 | binary_model、reject_bad_models |
| `geometry` | 解碼一個靜態三角網格 | primitive、buffers、Part、剩餘配額 | Result<()> | parse → reader、read_positions、read_normals、read_tex_coords、read_indices、try_normalize | Reader 閉包只借資料。vertex 閉包組成八個 float，缺 UV 補零，無法線時展開逐面計算，無索引產生連號。拒絕不支援的屬性、材質、越界及退化面無法線 | model_round_trip、binary_model |
| `parse` | 走訪單場景 glTF 2.0 | 根、工作模型、舊名稱對照 | Result<()> | Job.run → read、Gltf.from_slice、buffers、geometry、new_id | 以迭代堆疊傳遞父名稱和群組矩陣。查找閉包依名沿用 GUID，檢查舊名未消失。拒絕重訪、不可達節點、剪切、鏡射、動畫與不支援格式，不寫檔 | reject_bad_models、stale_jobs、兩種 GPU |
