# scripts/verify-m1.ps1

Windows 的 M1 執行核心回歸入口。此 PowerShell 腳本以頂層流程執行，沒有具名函式。從專案根目錄執行 `.\scripts\verify-m1.ps1` 即可跑無視窗測試。加上 `-Interactive` 才會建立原生 Player 視窗。

1. 保存目前工作目錄，切至專案根，使用 dev-shell.ps1 設定本程序的 MSVC 與 Rust。Arch 預設 x64，x86 使用 i686-pc-windows-msvc。
2. 依 Cargo.lock 與本機快取執行六個引擎 crates 的測試。明確指定專案 target 目錄，確保後續執行的是這次建置的檔案。缺工具鏈、套件或測試失敗都會停止。
3. Interactive 模式再建置 rita_player，成功後呼叫 [verify-m0.ps1](verify-m0.md) 的 player 模式。Backend 可選 vulkan 或 dx12，Width 可選 320 或 640，Cycles 為 2 到 100，Seconds 為 1 到 180。預設 Vulkan、320、三輪、每輪三秒。每輪紀錄位於 logs/m1。
4. 外層 finally 還原工作目錄。無視窗模式不做 GPU 與啟停驗收。驗證命令與限制見 [M1-12](../validation/M1.md#第十二批執行核心回歸)。
