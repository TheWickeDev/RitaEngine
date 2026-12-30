# crates/rita_render/src/cooked.rs

無 GPU 與檔案存取的貼圖契約，僅使用標準庫。RTX1 開頭為四個 ASCII bytes，接小端序 u32 寬高和一 byte 旗標。先存逐列 RGBA8 sRGB 直通 alpha，旗標 1 才續存 BC1 全 mip 鏈。借用的 Texture 不得比輸入活得久。CPU 資產載入後持有獨立 Arc，供各裝置自行選擇。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `bc1_len` | 計算完整鏈的精確長度 | 寬高 | Option<usize> | texture／unpack／upload_texture → div_ceil、max | 首層每軸 4～4096 且整除 4，每層兩軸減半到最小 1，各區塊八 bytes。非法回 None | 12×4 和 8×8 都為 56 bytes |
| `unpack` | 驗證後借用兩種表示 | RTX1 bytes | Option<Texture> | cook／TextureAsset.decode／Host.initialize → bc1_len、split_at_checked | 拒絕未知旗標、截斷、多餘資料、零或過大尺寸，all 閉包要求 BC1 的基準完全不透明 | texture_policy_and_corruption |
| `decode_srgb` | 還原線性強度 | sRGB byte | f32 | next_mip → 分段線性或 powf | 純運算，不處理 alpha | 256 值往返 |
| `encode_srgb` | 編碼線性強度 | 0 至 1 的 f32 | sRGB byte | next_mip → 分段曲線、round | 純運算，四捨五入至八位元 | 黑白平均得到 188 |
| `next_mip` | 計算下一級 RGB 和直通 alpha | 已驗證 RGBA8、非零寬高 | 新層 Vec<u8> | upload_texture／blocks 的上層 texture → decode_srgb、encode_srgb | 兩軸各減半下取整至少 1，用像素覆蓋面積加權，CPU 暫存一層輸出，alpha 直接平均 | 1×2、5×1 及 GPU 縮小 |
| `linear_mip_reference` | 核對色彩和奇數尺寸 | 合成 bytes | 測試斷言 | cargo test → decode_srgb、encode_srgb、next_mip | 失配則測試失敗，無裝置依賴 | 末欄權重 40%、alpha 102 |
