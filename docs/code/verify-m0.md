# scripts/verify-m0.ps1

用途：對已建置的 M0 或獨立 Player 執行檔執行有時限的驗收，保存每輪 stdout、stderr 與彙整 JSON。頂層腳本沒有具名函式。參數 Mode 選 assets／gpu／window／editor／player，Backend 選 vulkan／dx12，Width 選 320／640，Cycles 1～100，Seconds 1～180。Target 選 native（預設 x64 `target/debug`）、x86_64-pc-windows-msvc 或 i686-pc-windows-msvc（`target/<triple>/debug`）。GUI 模式必須帶 Interactive，否則直接拒絕；非 GUI 模式可隱藏 console。

流程：從腳本位置解析 repository／Target 執行檔 → 檢查 MZ／PE signature、machine 欄位（x86=0x014c、x64=0x8664）→ 計算 binary SHA256 → 建立 logs/m0/時間戳-target 目錄 → 逐輪 Start-Process → 保留 process handle → 有上限 WaitForExit → 讀 ExitCode 和最後一行 JSON → 寫 results.json → 回報成功。BinaryReader 由 finally 釋放；錯誤架構不能僅憑路徑名冒充。保留 process handle 是為避免 Windows PowerShell 在 process 結束後失去 ExitCode。

輸出是忽略於 Git 的量測目錄；JSON 附 target、PE machine、binary SHA256、host_os_64bit 與 interactive，區分 WOW64 和原生 32-bit OS。每個子程序的限時為 Seconds+30 秒，逾時只終止本輪建立的 process 並報錯；非零退出、缺少量測、GUI 未提交任何影格或 GPUI 沒有取得顯示影格亦失敗。畫面測試仍需實際觀察，提交影格不等於視覺品質通過。

呼叫者為人工驗收；呼叫對象為 CLI main。它不執行建置、不輸入滑鼠鍵盤、不改系統設定。重複開關及 GPU 測試使用它保存證據；resize、焦點和拖曳仍須實際 UI 操作驗收。

## 獨立 Player 循環

[verify-m1.ps1](verify-m1.md) 呼叫 player 模式，選用 rita_player.exe，命令列只傳後端、寬度與秒數。每輪等候該子程序退出，釋放程序控制代碼，保存 stdout、stderr 和 results.json 至 logs/m1。依退出 JSON 核對視窗模式、後端、內部尺寸、定時退出、設定載入、正數固定 tick、場景節點、零診斷及三軸玩家位置。有效場景幀至少一幀且不超過總提交數。提前關閉、舊版缺少欄位、只有清屏或替代場景均無法通過。實測見 M1-12。

## M2-12 記憶體樣本

`RITA_M2_BASELINE=1` 時每一秒以 WaitForExit 等待子程序，尚未結束才 Refresh 並取啟動後秒數、PrivateMemorySize64 和 WorkingSet64。最多取到 Seconds，最後只等待總時限的剩餘時間。每輪獨立保存 memory 陣列，交給 [m2-baseline.py](m2-baseline.md)。取樣含啟動與暖機，值包含診斷緩衝及配置器保留空間，不代表 VRAM。

## M2-13 後端能力

gpu、window、editor、player 讀取 capabilities，比對實際後端、四附件、三個輸出、每樣本至少 20 bytes，以及計時狀態。player／window 額外檢查 surface_generation。設定 `RITA_DISABLE_TIMESTAMPS=1` 時只對 Player 要求 disabled_by_host。其他情況依硬體支援決定 enabled 或 unsupported_by_adapter。任何停用狀態都不應有 GPU 樣本。`RITA_RECREATE_SURFACE=1` 要求 Player 至少兩個呈現世代且重建後有效場景幀大於零。失敗保留該輪 JSON 並拋錯。[實測](../validation/M2.md#第十三批-m2-13-backend-與-capability)
