# crates/rita_render/src/quality.rs

後端中立的 Station v1 驗收預算。TargetClass 區分 Desktop、X86 和 Mobile；TargetProfile 是啟動時選定的值，由宿主持有至關閉，依賴標準庫，不含 wgpu、GPUI 或作業系統查詢。記憶體單位是 MiB 與 bytes，時間是 ms。完整數值和熱穩態條件見[平台規格](../platforms.md#m2-14-targetprofile-v1)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `select` | 選擇明列的報告名稱與固定預算 | 本機類別、可選名稱 | Option<TargetProfile> | Player.run → match，無外部呼叫 | 缺省一律 60 FPS，僅 x86 或 mobile 有明列的 30 FPS 設定。未知名稱回 None，不依累積成本自動調整 | quality_budgets_are_explicit、非法名稱 CLI |
| `frame_interval` | 轉換重繪間隔 | select 產生的 profile | Duration | Host.about_to_wait → Duration.from_secs_f64 | 僅計算排程間隔，不更新遊戲時鐘，呼叫者使用固定的非零幀率 | 30 FPS 單測和視窗觀測 |
| `quality_budgets_are_explicit` | 凍結 v1 預算與預設值 | 三種裝置類別、兩個低頻名稱與非法值 | 測試斷言 | cargo test → select、frame_interval | 無 I/O，任一門檻、預設或預覽類別不符則失敗 | rita_render 測試 |
