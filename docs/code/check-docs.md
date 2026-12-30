# scripts/check-docs.py

用途：逐檔與逐函式文件覆蓋守門。入口 `python scripts/check-docs.py`；使用 Python 標準函式庫，不連網、不修改來源。`coverage.json` 將來源路徑對應至本目錄 Markdown。此工具只檢查結構，人工仍須檢查語意。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `functions` | 擷取來源中的具名函式，包含測試、trait 方法與 Rust const fn | Path、UTF-8 原始碼 | 名稱列表，保留重複次數 | check → functions → Python AST 或宣告 regex | Python 語法錯誤直接回報；Rust／WGSL 掃描受文件索引所列語法範圍限制 | 以 identity.rs 中兩個同名 const fn 核對次數；新增宣告風格時擴充 |
| `check` | 比對來源集合、文件存在性、函式次數、表格欄位及過時項目 | repository、coverage.json | 0 成功／1 失敗 | __main__ → check → functions、檔案讀取 | stdout 輸出缺項；不改檔；讀不到設定則失敗 | 實際執行完整 repo；缺一筆函式或文件時須非零結束 |

掃描專案根目錄、tools／scripts，以及後續 crates／apps／examples／tests／benches 的 rs、wgsl、ps1、py、cmd，加上 GitHub workflow yml；排除 target。根目錄僅掃描直接存在的來源檔，不遞迴建置快取。CMD 啟動入口僅有頂層流程；若未來引入 batch subroutine，需擴充宣告掃描器。表格以第一欄的反引號函式名稱配對。巨集生成內容不算自有函式。新增其他來源根目錄或語言時須擴充掃描規則，不能僅列入 manifest 跳過函式檢查。
