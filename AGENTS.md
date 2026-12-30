# RitaEngine 開發規則

依使用者要求，以下規則適用後續所有引擎開發。

- 每支自有程式、腳本、shader 都必須有對應的 `docs/code/` 說明檔；包含入口、責任、輸入輸出、依賴、錯誤與生命週期。
- 每個自有函式（包含私有方法、trait 實作、測試、shader entry point）都要有原始碼註解及說明檔中的個別條目。閉包及事件回呼在所屬函式條目說明。
- 說明檔記錄函式的呼叫者、呼叫對象、副作用及驗證方式；架構和流程以 `docs/code/README.md` 與 Mermaid 維護。
- 修改程式時同步更新文件，執行文件覆蓋檢查；不把自動產生的名稱清單當成完整解釋。
- 里程碑驗收紀錄保存實際命令、環境、結果與限制；未實測項不得標示通過。
- 文件以繁體中文為主，API 名稱保留原文。第三方來源及編譯生成檔不在逐函式文件範圍。
- 跨平台需求指產出多平台遊戲；Editor 目前維持 Windows x64。依 `docs/platforms.md` 維護 Player targets、建置主機及驗收；core／Blueprint 不依賴 GPUI／原生 SDK，Player 不依賴 Editor。
- 保持 renderer 契約與 wgpu 實作、平台服務與 host adapter 的邊界，為 PlayStation／Xbox／Switch 保留替換空間；未實機驗證的平台不得標示支援。
