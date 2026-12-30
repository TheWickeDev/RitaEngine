# crates/rita_editor/src/project/assets/tests.rs

使用 [Project.fixture](editor-project.md) 的 Unicode 暫存專案和 [fin.gltf](../../crates/rita_demo/assets/fin.gltf)。入口為 cargo test -p rita_editor project::assets，失敗回傳 anyhow 或測試斷言，結束後刪除測試專用目錄。畫面與拾取另見[離屏測試](editor-pick-tests.md)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `setup` | 建立外部依賴案例 | 內嵌範例 | Result 含 TempDir、Project、資產根及 JSON | 下列測試 → fixture、base64.decode、write、Project.open | 拆出 fin.bin 並改臨時 glTF 的 URI，不碰範例 | 五個測試共用 |
| `model_round_trip` | 核對實例、指派和識別 | 暫存專案 | Result<()> | cargo test → setup、begin_import、publish、transact、restore、save_as、stage_render_assets、open | 先預覽再提交，查局部姿態、法線、UV 和色彩。重排網格、搬移及複製，確認失效指派遭拒。閉包提供 runtime 依賴並找缺檔節點 | 原始 GUID 跨歷史與重開不變，複製換號 |
| `stale_jobs` | 讓舊工作在新版發布後才回傳 | 同 GUID 的兩次工作、第二個 Project | Result<()> | cargo test → setup、spawn、channel、run、publish、Catalog.decode | 執行緒閉包先解析再等待放行。依序試過期、競爭、撤銷、版本漂移、來源改寫、移走與改動 .bin、大小寫碰撞及舊名消失 | 登錄 bytes 不變且 revision 維持 2 |
| `reject_bad_models` | 驗證不支援輸入的原子性 | 逐項破壞的範例 | Result<()> | cargo test → setup、pointer_mut、run、publish | and_then 僅讓成功解碼者進入發布。重名、線段、越界、循環、路徑逸出、雙面、擴充、鏡射和索引錯皆不可寫出登錄檔 | 檔案不存在且 revision 為零 |
| `binary_model` | 驗證 GLB 與屬性預設 | .bin 和 JSON | Result<()> | cargo test → setup、resize、write、run、publish | 以小端格式拼出兩段對齊資料，第一個 primitive 僅留位置 | 驗證單位面法線與零 UV |
| `model_template` | 檢查單根模板下插入模型 | fixture 轉 v2 template | Result<()> | cargo test → setup、publish、encode、open、model_transaction、transact | 只覆寫測試的入口，filter 計算無父節點的數量 | 新增兩項後唯一根仍是原節點 |
