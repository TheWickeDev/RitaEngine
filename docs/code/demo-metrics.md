# crates/rita_demo/src/metrics.rs

用途：收集有容量上限、可輸出 JSON 的驗收樣本。Metrics 以 BTreeMap 保存穩定排序的名稱，每個名稱最多 20,000 筆。單位寫在 metric 名稱，例如 ms 或 submissions；不把提交間隔叫做 input-to-photon latency。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `for_host` | 每個視窗工作階段選擇是否量測固定路徑 | 環境變數 RITA_M2_BASELINE | 新 Metrics | Player.run、GPUI.run／Preview.new → std::env::var | 僅值 1 啟用，缺少或無效回預設，未建立計時起點 | 一般啟動與 M2-12 JSON |
| `begin_sample` | 決定目前鏡位與本次回呼是否收樣 | 可變 Runtime、單調遞增的 host 經過時間 | 無 | redraw／update_frame → settings_loaded、sample_baseline | 場景和設定到齊才設起點，暖機 30 秒以四倍速走完一輪，接下來 120 秒記組號，其餘略過。一般模式無動作 | baseline_path_and_window |
| `record` | 保存有限數值 | 名稱、f64 樣本 | 無 | renderer／hosts → map entry | 基準模式僅在取樣窗內寫入全域與 caseN_ 兩份。跨組非同步資料依收件時點歸類。丟棄 NaN／infinity 及超過容量的後續樣本；不淘汰舊樣本 | JSON count、長測容量界限 |
| `report` | 產生 count／p50／p95／p99／max | 已保存樣本 | JSON Value | host 結束 → percentile | 複製排序，不改原始樣本；空集合略過 | 保存的驗收 JSON |
| `percentile` | nearest-rank 分位數 | 非空排序 slice、q | f64 | report → percentile | 僅內部呼叫；report 保證非空；索引限制於合法範圍 | 小樣本對照與報告順序 |

一般 GUI hosts 的間隔量測略過開頭一秒的 warm-up；互動操作／最小化造成的間隔仍在人工測試紀錄內，不能拿該紀錄充當穩態 benchmark。固定時長無操作 run 才用於 bridge 的量測決策。
