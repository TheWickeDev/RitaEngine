# Acacia 架構研究與 RitaEngine 決策

2026-12-22，靜態閱讀 [Acacia c21a6dd](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/ARCHITECTURE.md) 的跨 crate 架構、下列模組文件與部分 Rust 實作。作者自述提供設計動機，實作判斷以固定版本為準。未編譯 Acacia、量測效能或驗證其平台支援。下列取捨屬於 RitaEngine 計畫，交付條件見[里程碑第 1.5 節](roadmap.md)及[架構第 9 節](architecture.md)。

## 先決定哪一份資料可以被修改

作者希望 Agent 和人類修改同一份內容。對 RitaEngine，最直接的檢驗是工具放置一扇門後，關閉工具，使用者仍能在 Hierarchy 找到它、在 Inspector 改值、在圖表編輯器追到開門邏輯。若遊戲啟動時仍需一段 Rust 再把門生出來，編輯器就無法完整呈現關卡。這項約束只適用於要保存的創作結果，遊戲仍能動態生成物件。

## 實作觀察與取捨

| 研究來源 | Acacia 的做法 | RitaEngine 的決策與代價 |
| --- | --- | --- |
| [ECS](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-ecs/ARCHITECTURE.md) 與 [Node](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-node/ARCHITECTURE.md) | 具版本的 NodeFile 經元件描述表載入 World，製作功能和封裝讀取可分開 | M3 以現有 Bevy ECS、ChildOf 與 TypeKey 建立投影。保留原稿才能保存未知元件和未展開的差異，代價是交易提交時要同步投影 |
| [實例識別與差異版本](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-node/src/node_instance/types.rs) 和 [展開](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-node/src/node_instance/expand.rs) | remap_descendant_id 以實例根及來源節點的 32 bytes 推導 UUIDv5。展開中的路徑集合偵測遞迴，離開分支後可再引用同來源 | M3-10 採穩定來源鍵與實例映射。先鎖定跨版本測試向量，再決定推導實作。Alpha 拒絕巢狀實例，避免結構合併和多層覆寫優先順序 |
| [來源鍵](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-asset/src/uri.rs) 和 [資產登錄表](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-asset/ARCHITECTURE.md) | 套件可用路徑確定性產生 ID。專案來源首次登錄取得隨機 ID，搬移由 retarget_project_source 保留 ID。子資產以父 ID 和片段識別 | M1-14／M3-09 保留現有 [AssetGuid](../crates/rita_core/src/identity.rs)。登錄表需版控及合併檢查，不能由掃描路徑取代。刪除 cache 後仍要找回同一資產 |
| [ProjectImportStore](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-asset/ARCHITECTURE.md) | 匯入動作識別涵蓋來源、相依、設定、平台與匯入器。讀者看到不可變版本，提交才切換 HEAD | M3／M5 採暫存、驗證、發布三步。先以完整小型資料包驗證失敗復原，延後內容定址儲存、垃圾回收與獨立 worker。需預留新舊兩版的空間 |
| [Editor MCP](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-editor-mcp/ARCHITECTURE.md) | 工具轉送列舉、執行、觀察要求到指定 editor 或無視窗 session | M3／M4 先做共用命令、差異預覽和版本衝突回報。透過無視窗測試驅動相同處理器即可驗收，無需網路服務或 AI 帳號 |
| [Play 介面](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-editor-play/ARCHITECTURE.md) 與 [子程序](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-play-child/ARCHITECTURE.md) | PlayModeBackend 隔開控制與執行，JSON 行傳送請求，FrameRing 另傳畫面，後端共用契約測試 | M3-11 沿用 Windows viewport bridge，先測試工作階段隔離。跨程序畫面同步、子程序監控及崩潰隔離另行評估。獨立發行 Player 仍是必要交付 |
| [Render Graph 編譯](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-render/src/compile.rs) | 依存取關係排序、淘汰不影響輸出的 pass、計算資源存活區間與錄製排程 | M2-02 先為固定 forward passes 記錄讀寫與生命週期。像素模式關閉時驗證下游輸入。保留 rita_render 與 wgpu 邊界，暫無通用圖編譯器 |
| [套件目錄](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-engine-packages/catalog/packages.toml) 和 [執行入口](https://github.com/taconotsandwich/acacia/blob/c21a6dd977fd3a3639ccea47fbd8fa217680f5a0/crates/acacia-runtime/src/lib.rs) | 套件目錄提供相依與各組裝入口的 features。桌面 run_native 建立 app 再交給 winit | M3-14／M5-10／M6-06 由 BuildProfile 宣告目標需求，builder 驗證能力和 Cargo 依賴樹。保留目前 host adapters，避免新增一套與 Cargo 重疊的套件系統 |

## 何時才值得擴大範圍

以[平台計畫](platforms.md)為 Player 驗收依據。Acacia 的 C#、自研 ECS、no_std host、Web 和專用伺服器沒有對應的 Pixel Room 需求，不加入 Alpha。GPUI 負責 Windows 編輯器，遊戲 HUD 按 M5-07 獨立驗收。新增後端、UI 框架或執行環境前，先列出現有路徑失敗的可重現案例、替代方案、依賴變化與量測方法。測試優先覆蓋資料遺失、跨版本引用和 Play／Player 行為差異，不設定測試行數比例。
