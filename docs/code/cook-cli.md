# tools/rita-cook/src/main.rs

主機端命令列程式，僅使用標準庫、anyhow 與 [rita-cook](cook.md)。從 Cargo 套件位置找 Station 的來源，輸出根由呼叫者指定。每次行程處理一個組合，未連結 GPU、視窗或 Editor。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `main` | 烘製並輸出已核對的資料夾位置 | 四個參數 target、renderer、rgba8 或 bc1、out | Result<()>、stdout 印路徑 | shell → env.args、Path、cook 傳入 wgsl | 參數數量錯誤時顯示用法。格式、讀寫、編譯失敗都非零退出；產物由輸出根持有 | [18 組矩陣](../validation/M2.md#第十五批-m2-15-平台-shadertexture-變體) |
