# tools/rita-cook/src/texture.rs

建置主機使用 image 匯入 PNG。保留完整 RGBA8，另可附加 BC1 sRGB，輸出符合 [RTX1](cooked.md)。RGB565 量化會捨去低位，僅用索引 0、1，不使用內插或透明碼。每層從未壓縮的上一層產生。暫存區在返回或失敗時釋放。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `blocks` | 壓縮單一 mip | 可寫 Vec、RGBA、寬高 | Option<()> | texture → position、to_le_bytes | 4×4 區塊尾端複製邊界。閉包尋找已有或空端點，先放兩個小端 RGB565，再放 16 個兩位索引。超過兩色回 None，由呼叫者回滾 | 雙色 GPU 取樣、三色退回 |
| `texture` | 建立具基準的貼圖 | PNG bytes、BC1 要求 | Result<Vec<u8>> | cook／測試 → ImageReader.decode、bc1_len、blocks、next_mip | 輸入 16 MiB、每軸 4096、解碼上限 128 MiB。all 閉包檢查 alpha，未對齊或任一層過於複雜只留 RGBA。壞 PNG 回錯 | 2×2 Station、12×4 非方形與透明案例 |
| `texture_policy_and_corruption` | 邊界與格式退回 | 合成 PNG 及竄改資料 | 測試斷言 | cargo test → encode 閉包呼叫 PngEncoder、texture，再用 unpack | 暫存於記憶體，逐一截短，改 header、alpha、尾端和壓縮政策；漏接即失敗 | rita-cook 單測 |
