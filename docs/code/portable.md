# crates/rita_core/src/portable.rs

M1-14 的 SceneRefs 保存一個場景 GUID 和有序的節點引用，允許空清單與重複 ID。呼叫端決定場景和槽位，以 [Storage](platform.md) 執行非同步 I/O。編解碼只依賴標準庫、[穩定 ID](identity.md) 和平台契約。資料自有，沒有 World 借用。讀取成功只表示格式有效，目標是否仍存在由使用者核對。M5-08 再定義玩法進度、完整性校驗與回退。

| 位移 | 格式 | 意義 |
| --- | --- | --- |
| 0..4 | ASCII RRF1 | 引用格式第一版，和場景 JSON 的版本分開 |
| 4..20 | 16 bytes | AssetGuid 原始 big-endian 位元組 |
| 20..24 | u32 big-endian | 引用筆數 N |
| 24..末尾 | N × 16 bytes | SceneEntityId 依原順序，禁止尾隨資料 |

單槽 1 MiB，最多 65,534 筆。N 為 u32，先提升至 u64 計算 24 + 16N，即使最大值也不會溢位。配置前檢查 usize、isize 上限和槽位預算。這是單筆 I/O 上限，沒有推算整個遊戲的記憶體預算。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `encoded_len` | 驗證格式長度 | u32 筆數 | io::Result<usize> | encode／decode → try_from | 超限回 InvalidData，無配置 | 32 位元邊界及最大筆數 |
| `encode` | 寫入標頭及 ID | 借用 SceneRefs | 自有 bytes | save／測試 → encoded_len、try_reserve_exact | 超限 InvalidInput，配置錯誤 OutOfMemory，未寫入平台 | 固定 40 bytes、空清單、上限 |
| `decode` | 還原引用清單 | byte slice | SceneRefs 或錯誤 | load／測試 → encoded_len、as_chunks | 先拒絕未知標記、截斷及多餘資料，再保留容量並依序轉換 | 所有截斷點及偽造筆數 |
| `save` | 提交一槽 | Storage、槽號、引用 | 非同步 io::Result<()> | 呼叫端 → encode → replace | 編碼失敗不碰舊檔，傳遞 I/O 錯誤 | Player 暫存目錄重開 |
| `load` | 載入一槽 | Storage、槽號 | 非同步 SceneRefs 結果 | 呼叫端 → read → decode | 傳遞缺檔及格式錯誤，不修改 World | 損壞檔與往返 |
| `stable_bytes_match_v1_ids` | 鎖定 ABI | 固定 GUID、首節點與手寫位元組 | 測試斷言 | cargo test → encode、decode | 逐長度截斷、追加及改版本，僅記憶體操作 | x64、i686 同一測資 |
| `reject_impossible_lengths_before_allocation` | 驗證容量防線 | 空表、邊界表及假標頭 | 測試斷言 | cargo test → encode、decode | 修改計數模擬巨型配置，僅建立預算內測資及多一筆的輸入 | 65,534／65,535、2^27、2^28、u32::MAX |
