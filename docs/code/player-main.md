# crates/rita_player/src/main.rs

獨立桌面開發 Player 從命令列選擇 GPU backend 和內部尺寸。互動模式由 Escape 或關閉視窗結束，也可指定秒數進行有界測試。Player 從執行檔內的 Pixel Room 讀取設定，遊戲安裝包與通用資產部署屬 M5。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `main` | 解析參數並啟動桌面 host | 目標允許的 backend、320／640、非負秒數 | Result<()> 或用法說明 | OS → env.args → resolve_backend → rita_player::run | 從 BACKENDS 取首項並映射名稱產生說明。Windows／Linux 預設 Vulkan，macOS 預設 Metal。說明文字列出 P、G 預覽鍵。缺參數閉包補預設值，數值解析閉包傳遞錯誤；非法選項與 help 在開窗前結束 | CLI help、非法選項、限時 Player |
| `target_backends_match_player_policy` | 對照目標與後端 | 編譯 OS、選項與無效名稱 | 測試斷言 | cargo test → map 取清單名稱 → resolve_backend | 依序核對預設值及成功／拒絕結果。Android、iOS 對應 Vulkan、Metal 的 renderer 設定，GLES 一律拒絕，此表不代表 mobile host 已可啟動，不初始化硬體 | verify-desktop.py test |
