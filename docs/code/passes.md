# crates/rita_render/src/passes.rs

M2-02 後端中立契約。入口 `validate` 只依賴標準庫，接受本幀 Pass 切片、內部解析度與 Target 描述。每個角色最多綁一次，外部提供的有效內容須明示 `external=true`。借到 surface 本身不保證內容有效。驗證期間用固定大小的表記錄缺席、未初始化或已初始化，函式返回即丟棄。成功回傳單位值，失敗以 ContractError 指明原因與涉入的階段或角色。資源實體由[後端](render-wgpu.md)持有。

| 固定順序 | 讀取 | 寫入 | 目前 wgpu |
| --- | --- | --- | --- |
| Shadow | 無附件 | ShadowDepth | 依 profile 啟用主光源深度繪製 |
| OpaqueCutout | 有綁定時讀 ShadowDepth | Color、Depth、Normal、ObjectId | 不透明與通過 alpha 門檻的表面 |
| Outline | Color、Depth、Normal、ObjectId | Color | Pixel 選用，Color 採 Load／Store，其餘三張唯讀 |
| Transparency | Color、Depth，有影圖時另讀 ShadowDepth | Color | 輪廓後，唯讀深度、直通 alpha 混色 |
| Grading | Color | Color | 像素調色，獨立來源與最終目標 |
| Upscale | Color | Surface | Player 合成 |
| Overlay | Surface | Surface | 預留 |

表格只列附件，場景、相機與材質由其他契約提供。讀寫同名代表邏輯上的先讀後寫。混合可載入舊值，若 fragment 取樣前一份顏色，後端需用另一張實體紋理接收結果。影圖與 Surface 尺寸可各自獨立，所有已綁定附件至少 1×1。場景附件必須匹配內部尺寸。ShadowDepth 與 Depth 用 Depth32Float，Color 用 RGBA8 sRGB，Normal 用線性 RGBA8 UNORM，ObjectId 用 R32Uint，Surface 接受 BGRA8 或 RGBA8 sRGB。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `io` | 列出每階段的邏輯讀寫 | Pass、影圖有無綁定 | 兩個靜態切片 | validate → io → match | 無分配，影圖可由外部提供 | 全鏈、無影圖與外部影圖 |
| `validate` | 檢查本幀資料流 | 順序、尺寸、描述迭代器 | Result<(), ContractError> | Renderer.validate_passes／測試 → io | 先拒絕空鏈、重複綁定、尺寸或格式不合，再用閉包比對前一階段，拒絕重複、逆序、缺件及未初始化讀取。只更新本地表 | 下列正反例與雙後端 |
| `bindings` | 建立可變測試資料 | 固定內部尺寸 | 六項 Target | 兩個單測 → map 閉包組裝角色與格式 | 每次重建，均無有效內容 | 三組獨立尺寸 |
| `ordered_and_external` | 驗證省略階段及外部供應 | 測試綁定 | 測試斷言 | cargo test → bindings、validate | 更改影圖與 Color 來源，檢查上一輪寫入不延續 | 全鏈、離屏、合成及 Overlay |
| `invalid_bindings_and_order` | 確認錯誤定位 | 損壞的綁定和順序 | 測試斷言 | cargo test → bindings、檢查閉包 → validate | 逐一比較錯誤值，失配使測試失敗 | 空鏈、亂序、重複、缺件、尺寸及整數格式 |
