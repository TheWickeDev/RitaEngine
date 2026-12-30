# tools/rita-cook/src/lib.rs

Station 的建置端入口。依賴 naga、sha2、serde_json、tempfile、anyhow、rita_render 與 [PNG 匯入](cook-texture.md)。讀取四份 shader 和一張地磚，將已驗證版本放入指定根目錄的獨立子目錄。目錄名稱為 manifest.json 的 SHA-256。產物保留至外部清理，不覆蓋既有版本。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `backends` | 驗證已知組合 | target triple | Result<後端清單> | Player.build／cook → match | Windows 兩 ABI 提供 Vulkan 和 DX12，Apple 三目標用 Metal，Linux／Android 用 Vulkan。未知回錯 | 7 目標矩陣 |
| `wgsl` | 建置端驗證並重新輸出 WGSL | target、後端、檔名、原文 | Result<Vec<u8>> | cook／GPU 測試 → naga parse_str、Validator、write_string | 目前共用可攜輸出，map_err 閉包補解析位置；無原生 SDK。語法、驗證和輸出失敗皆傳遞 | 四份模組與錯誤語法 |
| `cook` | 建置單一鍵的五份資料 | 專案根、輸出、目標、後端、壓縮、編譯器 ID、編譯回呼 | Result<鍵字串> | CLI／Player.build → backends、compile、texture、unpack、Sha256、fs | 閉包補來源路徑，回呼依序接收四份 shader。摘要含來源、實際產物與配方。先在同一輸出根的暫存目錄寫完才改名，併發命中或重跑都重算並逐檔比對；缺檔、空輸出或損毀拒絕發佈 | 18 組命令、損壞案例 |
| `variant_keys_and_failure_isolation` | 驗證內容與政策隔離 | 暫存專案、最小 WGSL、地磚 | 測試斷言 | cargo test → backends、cook、wgsl | standard 閉包重跑固定配方，替身回呼以參數產生測試資料。修改編譯器版本、輸入註解、破壞輸出與 WGSL，檢查舊版與目錄數。結束釋放暫存 | rita-cook 單測 |
