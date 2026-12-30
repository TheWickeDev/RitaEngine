# tools/m0-lab/src/standalone.rs

實驗工具的 window 子命令經由此模組呼叫 [rita_player::run](player.md)。輸入沿用 backend、內部寬高與運行秒數，輸出為 Result 與結束時的量測 JSON。Player crate 擁有原生事件迴圈、視窗與裝置。

本檔僅在 player feature 下編譯，沒有額外初始化或自己的回呼。建立視窗、取得 GPU 或呈現失敗時，錯誤經相同回傳值交給實驗工具的 main。以 rita-m0 window 和獨立 rita_player 入口均可驅動同一個桌面 host。
