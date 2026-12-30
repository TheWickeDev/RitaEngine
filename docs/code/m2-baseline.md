# scripts/m2-baseline.py

Windows x64 或 WOW64 Station 基準的離線驗收入口，依賴 Python 3 標準庫。從 [verify-m0](verify-m0.md) 的x64 兩份或 i686 一份 results.json 及可選的 [GPU 讀回](m0-renderer.md) CSV 重新計算摘要。一次執行讀取、檢查、印出結果後退出，無寫檔或網路操作。缺欄、非法 JSON、缺樣及規格不符會非零退出。請先比對兩組的機器、電源、驅動、後端及建置設定。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `check_run` | 檢查單輪完整度和原始門檻 | 一輪 JSON、host、輪號、可選 x86 profile | p95 字典、是否有超標項目 | main → math.isfinite、median、print | x86 分支核對 PE、v1 類別、事先指定的 30／60 FPS 和記憶體上限，統計程序私有取樣峰值與 Pixel 邏輯峰值。x64 保持舊門檻並拒絕跨類別預覽。檢查八組與總量、尺寸、229 物件、讀回槽、取樣上限及分位數順序。印出幀間隔、CPU、GPU、私有記憶體區間中位數及超標欄位。不完整則拋錯 | 六輪資料及 --require-budget |
| `check_visual` | 檢查逐幀資料並彙總後端差異 | comparison.csv 路徑 | stdout | main → csv.DictReader、int、max | 讀取 2880 對，核對序號、可見數、尺寸、正交補邊與物件數。遺漏或錯序即失敗，後端差異只報告，精確回歸由 Rust 讀 PNG | 雙後端錄製 |
| `main` | 驗收兩個宿主，需要時與保存的基準比較 | player、editor、可選 --visual／--reference／--require-budget | 退出碼 | __main__ → argparse、json.loads、check_run、check_visual、median | --x86-profile 僅接受 Player，拒絕與 x64 Editor 或參考資料混用。每宿主需同一執行檔三輪。比較欄為三輪 p95 的中位數差，正值代表增加。只用本次逐輪數值判定門檻。預設僅因資料錯誤失敗，要求預算時超標也回 1 | [重跑指令](../demo-guide.md) |
