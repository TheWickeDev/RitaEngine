# crates/rita_player/src/bundle.rs

僅使用標準庫和 anyhow。embedded! 巨集從 [建置步驟](player-build.md) 交付的同一鍵目錄讀取四份 WGSL、tiles.rtx、manifest.json，編譯期缺檔會中止。Bundle 持有靜態借用，主機和平台服務可共用直到行程離開。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `bundle` | 依編入的後端選包 | 後端字串 | Result<Bundle> | Player.run → cfg 分支、embedded! | 無磁碟 I/O，未編入或拼錯即回錯，不回退另一平台 | packaged_assets_match_backend、視窗報告 |
| `packaged_assets_match_backend` | 檢查每個後端的包 | BACKENDS 清單 | 測試斷言 | cargo test → bundle、serde_json、unpack | 檢查目標、後端、版本及鍵不重複。確認 2×2 貼圖的每個 byte 與不支援的名稱 | Windows x64／i686 |
