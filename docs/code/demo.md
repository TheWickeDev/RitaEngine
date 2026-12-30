# crates/rita_demo/src/lib.rs

rita_demo 是 Pixel Room 的共用遊戲入口。對外提供 runtime、assets 與 metrics 三個模組，讓 GPUI 預覽、原生 Player 和無視窗驗證選擇相同的相機、固定更新及房間檔。此 crate 只傳出後端中立的渲染資料。獨立 Player 注入桌面平台服務，預覽與檔案測試使用專案目錄，兩條入口共用 RoomLoader 與 [SceneLoader](scene-asset.md)。

本檔僅宣告模組。實例的輸入是 host 時間、控制與房間內容，輸出包含相機與物件快照、診斷與有界量測。資產錯誤由 AssetServer 記錄，runtime 的建立與釋放由呼叫端負責。執行 crate 測試可在沒有視窗的環境中檢查投影和輸入。
