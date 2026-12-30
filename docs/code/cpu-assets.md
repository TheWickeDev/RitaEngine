# crates/rita_core/src/cpu_assets.rs

MeshAsset、MaterialAsset、TextureAsset 是 CPU 端的 Bevy 資產。每個場景的 MeshInstance 元件帶有可見層遮罩、材質 GUID 及共享的網格、材質。材質保存線性 RGBA 基色、MaterialOptions 與可選的 sRGB 貼圖。CPU 資產保存 RGBA8 原始層和可選 BC1 鏈，RGBA8 縮圖由後端按需建立。最後一份 Arc 釋放時回收 CPU 資料。核心與 rita_render 共用 Vertex 及 AssetKey。網格和貼圖的陣列轉為不可變 Arc 切片，跨幀共享。內建立方體固定使用網格 ID 1、版本 1。材質與 PNG 在產生時取得新的程序內版本。MaterialAsset 支援 Clone，換版時 Arc.make_mut 能獨立替換候選內的貼圖參照，不改動使用中快照。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `next_revision` | 發佈新資產版本 | 無 | u64 | decode／decode_png／missing／load_scene／missing_material → AtomicU64.fetch_add | 自 1 開始，所有 World 和背景工作共用同一計數器；僅供本次程序的快取識別 | 兩種後端的增量上傳與版本替換 |
| `cube` | 建立半邊長 1 的立方體 | 無 | MeshAsset | load_scene／placeholder → Vec3.cross、頂點及索引緩衝 | 六面各自擁有四個頂點，UV 由左上起算，外側為逆時針，分配 36 個 u32 索引 | cube_faces_point_outward |
| `decode` | 接受標記的遊戲貼圖或開發來源 | 讀入的 bytes | Result<TextureAsset> | load_scene → [unpack](cooked.md)、next_revision 或 decode_png | png-source 啟用且簽名正確才走 PNG。RTX1 驗證後建立 Arc，map 將可選 BC1 切片轉為共享持有。壞檔回錯，不給版本 | 獨立 Player 與無效資料 |
| `decode_png` | 讀取 PNG 第一張影像 | 已讀入的 bytes | Result<TextureAsset> | decode → ImageReader.decode／into_rgba8 | 輸入上限 16 MiB，每邊至多 4096，解碼器設定 128 MiB 配置預算。格式錯誤傳回上層，輸出逐列直通 alpha | 磁碟場景逐 byte 核對 RGBA、損壞 PNG |
| `missing` | 建立替代貼圖 | 無 | TextureAsset | load_scene／missing_material → Vec | 產生 2×2 不透明紫黑棋盤格，可由多個實體共用 | 缺材質與缺 PNG 的整合測試 |
| `render_object` | 從 MeshInstance 抽取後端中立的單一物件 | 場景 ID、column-major 世界矩陣 | RenderObject | [rebuild](scene-document.md)／[extract_objects](demo-runtime.md) → from_be_bytes、Arc.clone | map 閉包依貼圖存在性共享 RGBA8 與 BC1 鏈，保留版本、網格、材質及可見渲染選項。不保存 World 借用 | snapshot_modes 及 M2 GPU 回歸 |
| `cube_faces_point_outward` | 檢查立方體資料 | 程序化立方體 | 測試斷言 | cargo test → cube／向量叉積 | 逐三角形展開索引，核對面法線、外向繞序、各面離原點距離及 UV 範圍 | x64／i686 core |
