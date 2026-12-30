# RitaEngine：M0～M6 目標與驗收計畫

更新：2026-12-27。技術架構見 [architecture.md](architecture.md)，已完成的工具安裝與執行驗證見 [development.md](development.md)。

2026-10-22 補充：[目前完成度與下一步](current-status.md)、[M0 展示修改](demo-guide.md)、[研習與實作對照](study-plan.md)。保留 106 個固定 ID，依[Acacia 研究](acacia-review.md)細化未完成項目的交付與驗收，歷史結果不變。

2026-12-27 依 [OP Nova 固定版本研究](op-nova-review.md)加入[重播與驗收計畫](#nova-plan)。沿用 106 個 ID。已通過項目只作為後續整合的輸入，未完成項目補充交付條件。

**這份計畫的終點是可輸出多平台遊戲的 RitaEngine 0.1 Alpha：使用 Windows x64 GPUI Editor 製作場景和 Blueprint，輸出 Windows x64／x86、macOS、Linux、iOS、Android 遊戲，並保留 PlayStation／Xbox／Switch 移植邊界。** 跨平台指遊戲輸出，不要求把完整編輯器移植到每個平台；詳細 target、建置主機與驗收規格見 [跨平台計畫](platforms.md)。

原 M0-01～11 已完成 Windows x64 本機原型驗收，證據見 [M0 報告](validation/M0.md)。本次擴大遊戲輸出範圍後，追加 M0-12～15；其中規劃已完成，跨平台可行性與環境驗證仍待辦，不能沿用 Windows 成功結果宣稱其他平台通過。正式引擎 crates 從 M1 開始。

## 1. 範圍、階段與完成規則

### 1.1 固定產品範圍

- 核心：Rust、`bevy_app`、`bevy_ecs`、`bevy_reflect`、`bevy_math`、`bevy_tasks`、`bevy_transform`、`bevy_asset`、**`bevy_time`、`bevy_input`**。
- 畫面採多用途渲染架構，首個 backend 為自訂 wgpu。像素化與風格化 3D 作為預設目標與開發基準，保留其他畫風、原生解析度、光照與後處理路徑。Top-Down／Side 2.5D 是預設示範，亦支援自由旋轉、平面 2D 玩法、第一與第三人稱。
- 編輯：GPUI 桌面編輯器，涵蓋場景、資產、屬性、執行預覽與 Blueprint。
- 邏輯：Rust 節點註冊、型別化圖表、IR 與 Rust executor；新增 Rust 節點能擴充可視化介面。
- 製作端：Windows x64 GPUI Editor；匯出遊戲時可呼叫適當的本機／CI／遠端建置主機，不要求每個目標 OS 都有完整 Editor。
- 遊戲輸出：Windows x64／x86（32 位元）、macOS Apple Silicon／Intel、Linux x86_64、iOS ARM64、Android ARM64。最低 OS、GPU 和 SDK 由 M0 擴充驗證鎖定；Linux ARM64 等額外 ABI 另列擴充。
- 主機移植：M1～M6 預留 renderer、host、input、storage、platform services 與 cooking 邊界；PlayStation／Xbox／Switch 實際移植走 [C0～C3](platforms.md)，不把主機 SDK 或 GPU backend 視為現成可用。
- 預設風格參考：t3ssel8r 與《SIGNALIS》。驗收依 RitaEngine 自己的測試場景和美術規格，不假設參考作品使用相同內部技術。

第一版的「Rust Native Blueprint」指原生 Rust 節點與執行器。**把整張圖編譯成原生程式碼的 AOT 屬於後續擴充**，不列為 0.1 Alpha 必要條件。若將來把 AOT 改為首版必要需求，必須另增工作量及行為一致性驗收。

### 1.2 共同示範內容：Pixel Room

所有階段持續擴充同一個小型場景：房間、走廊、階差／斜坡、門、鑰匙、可移動角色、光源與互動物件。

最終流程為：移動探索 → 取得鑰匙 → Blueprint 判斷門鎖 → 開門並切換鏡位 → 進入目標區 → 儲存及重新載入。過程可切換俯視、側視、平面移動、第一／第三人稱，也可自由觀察場景。

場景同時包含斜牆、細欄杆、遠近物件及 alpha-cutout 素材，作為像素品質、遮擋和拾取的固定測試內容。自由旋轉所需的側面與背面使用完整 3D 幾何；第一版角色以 3D 骨架模型為基準。

### 1.3 階段總表

| 階段 | 核心問題 | 必要交付物 | 通過後具備的能力 | 目前狀態 |
| --- | --- | --- | --- | --- |
| M0 技術接合驗證 | 核心、視窗及各遊戲 target 是否可接合？ | 既有 Windows 原型、平台矩陣、desktop／mobile／x86 feasibility | 有畫面與可維護的平台路徑 | 原 Windows 範圍完成；擴充待驗證 |
| M1 3D 執行核心 | 同一世界能否跨平台與視角？ | core／render 契約、wgpu 實作、platform／player hosts | 共用核心由各平台驅動 | M1-01～14 已有 Windows 驗收，15 與 16 未完成部分暫緩 |
| M2 多用途渲染 | 不同 backend 能否維持目標品質？ | 共用渲染契約、預設像素管線、PixelProfile、capability 與資產變體 | 桌面／mobile 有明確畫面與效能基準 | 進行中，M2-01～11、13、15 完成 Windows x64 驗收，M2-12 與 M2-14 已建本機基準，效能未達標，其他平台待測 |
| M3 場景編輯器 | 能否製作場景並選擇遊戲輸出平台？ | Windows GPUI 面板、交易與隔離試玩、BuildProfile、裝置預覽 | 同專案可製作及觸發跨平台建置 | 進行中，M3-01～05 已通過 Windows x64 驗收，06～11 已通過離屏驗收，下一項 M3-12 |
| M4 Rust Native Blueprint | 同一圖表能否跨 target 執行？ | registry、typed IR、有界 executor、重播比對、平台能力診斷 | Editor／各 Player 共用遊戲邏輯 | 待開始 |
| M5 可玩內容與打包 | 能否產生各平台的獨立遊戲？ | 完整玩法與審核報告、桌面／mobile 包、平台 I/O 與服務契約 | 各 Player 可安裝並完成遊戲 | 待開始 |
| M6 穩定化與 Alpha | 跨平台遊戲輸出是否可重現？ | 每 target 效能／可靠性／安裝報告、可追溯的候選包、主機邊界驗證 | 可驗收的跨平台遊戲輸出 Alpha | 待開始 |

```mermaid
flowchart LR
    M0["M0 技術接合"] --> M1["M1 3D 執行核心"]
    M1 --> M2["M2 多用途渲染"]
    M2 --> M3["M3 場景編輯器"]
    M3 --> M4["M4 Blueprint"]
    M4 --> M5["M5 可玩內容與打包"]
    M5 --> M6["M6 跨平台遊戲輸出 Alpha"]
    M0 -. "嵌入 viewport 必須通過" .-> M3
```

順序表示主要整合依賴。M1 的共同核心可沿用已通過的 Windows M0 推進；各新 Player 的 host／backend 定案須先通過對應 M0 spike，整體跨平台驗收不可跳過。Windows GPUI 嵌入是 M3 的前置條件；Blueprint 完整驗收依賴 M3 的場景、資產及編輯命令。

### 1.4 工作項目與結案規則

- `M階段-編號` 是固定追蹤 ID，可直接用於後續 issue、commit 與驗收紀錄；新增項目追加編號，不重新編排已使用的 ID。
- 每階段下列項目均屬必要範圍；「後續擴充」獨立列於第 10 節，不阻塞 M6。
- 保留原有 82 個項目 ID，跨平台遊戲輸出追加 24 項，共 106 項；主機 C0～C3 是獨立後續移植工作，不混入已實作狀態。
- 完成需同時具備實作、可重現執行方式、相關驗證證據、已知限制與更新後文件。只有編譯成功不足以結案有畫面／互動要求的項目。
- 各階段建立 `docs/validation/M0.md`～`M6.md` 驗收紀錄；此目錄及紀錄在實作時新增。記錄 commit、環境、步驟、結果與失敗項；截圖、影片或量測檔附可定位的路徑。
- 不以平均 FPS、單張截圖或項目完成比例取代階段驗收。關鍵項未通過，整個階段就不標示完成。
- 每個遊戲 target 分開標示規劃／可建置／可執行／可打包／已驗收；必要平台未通過，整體跨平台 Alpha 保持未完成。硬體或 SDK 未取得是待驗證項，不是自動豁免。

### 1.5 從內容製作到發行的跨階段驗收

依[架構第 9 節](architecture.md)追蹤同一個案例。Pixel Room 放置同一來源的 A、B 兩扇門，只有 B 需要鑰匙。M3 先驗收資料，M4 加入互動，M5 才要求完整玩法。下表列入對應 ID 的驗收，沒有新增完成項。各階段保存輸入版本、重現步驟、預期與實際差異。

| 階段與既有 ID | 操作與通過條件 | 留存證據 |
| --- | --- | --- |
| M0-13～15 | 沿用原平台檢查。將建置主機、目標 ABI、可用 backend 與未測限制交給 M1／M2，WOW64 不代表原生 x86。暫緩項保持待驗證 | 原 M0 報告及逐 target 缺口 |
| M1-14／16 | 用現有 v1 場景與小型 ID 測資測試讀寫邊界。在 x64／i686 比對固定編碼，缺檔、截斷、長度溢位及寫入失敗須可診斷，既有存檔不損壞 | 測資、位元組對照、錯誤結果及 Player 依賴樹 |
| M2-02／09／13 | 同一場景切換原始與像素模式、改尺寸及停用選用 pass。檢查附件讀寫、尺寸與回收，過期 frame 的 picking 結果不得套到新物件 | pass 清單、畫面、frame ID 與資源紀錄 |
| M3-02／03／08～12 | 工具建立兩扇門，Inspector 修改 B，撤銷、重做、存檔重開。改來源材質兩門同步，B 鎖定值保持，Revert 後繼承。移動來源 GUID 不變，刪除被覆寫欄位須報衝突 | 前後原稿、交易紀錄、引用對照、Play 前後原稿比較 |
| M4-02／09／13 | 共用一張開門圖，對 B 無鑰匙時拒絕，取得後只開 B。工具改圖後在 GPUI 重開並復原。重播相同 tick 輸入，兩個實例的狀態和取消結果互不干擾 | 圖表差異、source map、Play 與 Player 事件序列 |
| M5-08～12 | 移開原始專案後由獨立包開門、存檔、重啟，兩門狀態正確。抽掉間接材質或中斷建置時，診斷指到來源且上一包仍可啟動 | 各 target 清單、失敗鏈及存讀檔結果 |
| M6-04～06／10 | 從舊版專案與存檔遷移，在空快取重建並重播。比較實例 ID、覆寫、圖表綁定及玩法結果。故意中斷遷移後可還原備份 | 新舊 fixture、還原紀錄、分平台回歸報告 |

<a id="nova-plan"></a>

### 1.6 同一份操作如何驗到發行包

以第 1.5 節的 Pixel Room 為唯一整合案例，沿用[交易、重播和報告規格](architecture.md#nova-contracts)。下表是後續驗收安排。M0／M1 僅在恢復未完成工作時執行，M2 隨既有基準補測。M3-08～10 已使用 Gate 模板驗收，不需等待額外設備、MCP、模型帳號或完整玩法。

| 階段 | 使用的既有基礎 | 下次驗收須交給後段的資料 |
| --- | --- | --- |
| M0-13～15 | 平台矩陣、Windows 接合報告 | 每個 runner 的 host／target、可跑層級、設備與缺口。編譯紀錄不可當成執行結果 |
| M1-03／04／14 → 16 | 60 Hz、ActionInput、固定寬度識別 | 同一組按放與移動在不同 host 分幀下的逐 tick 觀測，固定編碼與 ABI 結果 |
| M2-12／14 | 固定鏡頭、離屏讀回和差異基準 | 每個視角的快照、幀、尺寸與環境對照，連同差異和容差供 M5 選取檢查點 |
| M3-08～15 | 共用命令與快照、單次拖曳交易 | 可重做的批次修改、失敗前後狀態、Play 輸入和隔離紀錄、指定來源的建置回執 |
| M4-03／05／07／10／13／15 | 同一份開門圖和兩個實例 | 無鑰匙操作 B 被拒，A 可獨立開啟。新局取得鑰匙後只開 B。比較 Play／Player 事件和取消，另存超限診斷與故意分歧 |
| M5-08～12 | 真實關卡、封裝後 Player 和存檔 | 記錄兩條路線、開門及切鏡、存檔重開後的狀態和畫面。報告可離線檢閱，機器結果與人工意見分列 |
| M6-05／06／09／10 | 來源、回放、產物及原始證據 | 從乾淨環境重跑並按 target 關聯結果。過期、缺件、不可比較和人工待審各有原因，不能合併為通過 |

**M3-08 的第一組驗收**　在同一工作階段，先以 Gate 預覽多欄位交易，核對快照未變。提交後復原、重做，再撤銷並提交另一筆操作。比較原稿、投影、穩定 ID、引用、兩棧與版本。另在撤銷回原內容後送出之前的請求，即使內容摘要再度相同，舊 revision 仍須拒絕。單次拖曳沿用 M3-07 的一筆交易。跨程序 CLI 只比較相同輸入的差異與回執，不假設開啟中的 Editor 和 CLI 共享歷史。

## 2. M0：技術接合驗證

**目標：證明 Bevy 模組、wgpu 與 GPUI 能組成可更新、可顯示、可互動、可關閉的最小應用。**

進入條件：目前開發環境已可使用。主要程式位於驗證工具內；正式模組化放在 M1。

| ID | 狀態 | 目標項目 | 交付與驗收要點 |
| --- | --- | --- | --- |
| M0-01 | 完成 | 開發工具 | Rust／Cargo、MSVC、Windows SDK、Git、GitHub CLI、Rust／WGSL 編輯工具可用；重開 shell 可按文件啟用環境。 |
| M0-02 | 完成 | 工具鏈與依賴鎖定 | toolchain、workspace 與 lockfile 已建立；九個 Bevy 模組、wgpu、GPUI 已完成編譯，並在 M0 原型實際執行；本次新增版本鎖定變更仍在本機工作樹。 |
| M0-03 | 完成 | 核心 smoke check | 已驗證固定 tick、合成鍵盤狀態、滑鼠資源、父子 transform、反射註冊、task pool 及 AssetServer 存在；尚不含 OS 輸入或實際資產載入。 |
| M0-04 | 完成 | 私人儲存庫與基本 CI | GitHub 私人儲存庫及 Windows CI 已建立並通過格式、Clippy 與核心 smoke check；GPU／GUI 執行仍需本機驗證。 |
| M0-05 | 完成 | 非同步資產與關閉 | `.room` loader 已驗證成功、缺檔、格式錯誤及載入中 drop；有界背景工作結束，World 只由 host 存取。 |
| M0-06 | 完成 | 真正的 wgpu 渲染視窗 | color／depth、相機、六個立體實例與 nearest surface 呈現；Vulkan／DX12，320×180／640×360 實際渲染讀回。 |
| M0-07 | 完成 | GPUI host 與輸入原型 | GPUI 面板與嵌入 viewport；實機按鈕、拖曳、方向鍵轉接、焦點清除及關閉。 |
| M0-08 | 完成 | 嵌入 viewport 路徑 | 固定 GPUI 0.2.2；Windows D3D11 無可直接使用的外部 wgpu texture 接口，採三槽非同步 CPU image，無 patch；格式與所有權已記錄。 |
| M0-09 | 完成 | 視窗與資源生命週期 | GPUI／獨立視窗各 20 次啟閉通過；實機 resize、最小化／還原、失焦；零尺寸及 DPI 數學測試。實機僅 100% DPI，高 DPI／跨螢幕矩陣在 M3／M6。 |
| M0-10 | 完成 | 整合量測與技術決策 | 硬體／版本／尺寸及 p50／p95／p99 已存證；CPU bridge p95 約 17 ms；Vulkan 首要、DX12 替代，GPUI 0.2.2 無 patch。 |
| M0-11 | 完成 | Host 與輸出契約 | 初始化、更新、關閉、focus、frame ID、Renderer 實例世代及 owned bytes 有效期已定義；驗收報告與逐函式文件已建立。 |
| M0-12 | 完成（規劃） | 遊戲輸出平台矩陣 | Windows Editor 與跨平台 Player 分離；targets、backend 候選、主機擴充、建置與驗收分層已寫入 platforms.md；本項不等於跨平台 build 通過。 |
| M0-13 | 部分完成 | 桌面／x86 Player 可行性 | 已建置無 GPUI 的 i686 Player，Windows x64／WOW64 下 Vulkan GPU／surface 通過；DX12 pipeline 失敗已定位錯誤並列疑點。原生 32-bit OS、macOS／Linux 仍待實測；見 [x86 報告](validation/M0-windows-x86.md)。 |
| M0-14 | 暫緩（使用者） | iOS／Android 最小 host | 2026-10-22 使用者要求設備確認與其他平台實測先跳過。後續仍需 Apple Metal／Android Vulkan、Bevy 更新、touch、surface 建立／銷毀、suspend／resume 及最小裝機包；Simulator 不替代 ARM64 真機。 |
| M0-15 | 部分完成 | 平台工具與參考設備 | Windows toolchain／SDK／GPU／driver／x86 linker 基線已保存，i686 Rust 標準庫已安裝。其他 target 的 Mac builder／NDK／實機與最低版本基線依使用者指示暫緩；未取得者仍待辦。恢復時分列可執行的無視窗測試、離屏 GPU、原生視窗與實機層級，記錄缺少的設備或工具。 |

建議順序：M0-05／06／07 → M0-08 → M0-09／10 → M0-11。已有的 smoke check 保留作回歸基準。

跨平台新增順序：M0-12 → M0-15 環境清單與取得 → M0-13／14 實測；與 M1 共用核心拆分交錯進行。原 M0 驗收報告是 Windows 原型歷史證據，不回填未執行的新平台結果。

**階段交付：** 可執行的核心、渲染與 GPUI 接合原型，以及版本／接合方式的決策紀錄。CPU image 路徑可以通過，但須符合量測後確定的互動預算。

**離開條件：**

1. 3D 低解析度畫面實際出現在 GPUI viewport，並可持續更新、旋轉及 resize。
2. 資產載入成功與失敗都能回報；關閉時不留下阻塞工作。
3. GPUI 與 runtime 的事件迴圈、焦點及資源所有權有明確邊界。
4. 量測結果足以選定接合路徑；若需 patch，列出修改位置、維護方式與回退方案。
5. 擴充範圍結案時，M0-13～15 的每個必要遊戲 target 有 build／最小呈現與生命週期證據；任何阻礙保留在對應平台欄。

範圍止於接合原型；完整場景編輯、像素效果及 Blueprint 分別在後續階段完成。

## 3. M1：3D 執行核心與多視角

**目標：同一個完整 3D 世界，可在獨立 player 中自由移動、旋轉並切換目標視角。**

進入條件：M0 核心 host、非同步資產與獨立 wgpu 視窗通過；若嵌入整合仍未通過，明確保留該阻塞。

| ID | 目標項目 | 交付與驗收要點 |
| --- | --- | --- |
| M1-01 | 正式 crates 與依賴邊界 | 建立 `rita_core`、`rita_platform`、`rita_render`、`rita_render_wgpu`、`rita_player`、`rita_demo`；core 不依賴 GPUI／wgpu／原生 SDK，render 契約與 wgpu 實作分離。 |
| M1-02 | App／Plugin 生命週期 | 統一初始化、更新、停止、錯誤回報與 plugin 安裝；headless 和 player 共用核心組裝方式。 |
| M1-03 | `bevy_time` 與 schedule | 正式模擬採 60 Hz 固定 tick，設定追趕上限、暫停、時間倍率與呈現插值；定義 deferred commands 和 transform 傳播時點。 |
| M1-04 | `bevy_input` 平台轉接 | 鍵盤、滑鼠、相對位移與 focus 事件轉成 actions；含 Move、Look、Interact、切換視角。邊緣輸入排隊並只消耗一次，避免零／多個固定 tick 漏按或重複觸發。 |
| M1-05 | 世界、階層與識別 | Transform／GlobalTransform、父子關係、穩定實體與資產 ID、型別註冊；拒絕階層循環，定義刪除父節點行為。 |
| M1-06 | CPU 資產與基本載入 | Mesh／Texture／Material 的 renderer-independent 資料契約；程序化幾何、PNG、材質與最小場景描述；缺檔有診斷及替代資產。 |
| M1-07 | Render extraction 與 GPU cache | `RenderFrame` 含相機、物件、材質與資產 revision；renderer 無跨幀 ECS borrow。變更只更新必要 GPU 資源，刪除後能釋放。 |
| M1-08 | 最小 3D renderer | 靜態 mesh、UV texture、基礎材質、深度、背面剔除、基本視錐剔除；建立可檢查座標／法線／深度的 debug view。 |
| M1-09 | 五種 CameraRig | TopDown、Side、Orbit、FirstPerson、ThirdPerson；支援正交／透視投影、縮放、近遠裁切及 360° orbit。此階段第三人稱先完成跟隨，障礙物處理在 M5。 |
| M1-10 | 平面玩法與模式切換 | 自由 3D、XZ／XY／指定平面約束；切換 rig、投影和控制設定後保留玩家、實體及世界狀態。先支援立即切換。 |
| M1-11 | Pixel Room 幾何基準 | 建立房間、走廊、斜坡、門、近遠物件與完整立體角色佔位模型；使用設定檔及快捷鍵切換測試情境。 |
| M1-12 | 執行核心回歸 | 驗證座標／投影、階層、輸入邊緣與 focus reset、固定 tick、暫停／恢復、資產錯誤；獨立 player 可重複啟動及關閉。 |
| M1-13 | 平台與 renderer 替換邊界 | 定義 HostEvent、PlatformServices／Capabilities、backend-neutral RenderFrame／輸出契約；桌面 host 實作服務，recording renderer 驗證不洩漏 wgpu／GPUI 型別。 |
| M1-14 | Portable data 與資產 I/O | 持久 schema 用固定寬度型別與明確編碼，不存 usize／native handles；checked size conversion；注入 AssetReader／Storage，驗證大小寫路徑及 x86 位址空間限制。先固定 SceneEntityId／AssetGuid 測資與唯讀來源、可寫存檔的錯誤契約，保留 v1 相容性。 |
| M1-15 | Mobile host 與生命週期 | 正式 iOS／Android host 驅動相同 Runtime；touch／gamepad actions、surface generation、背景時間重設、focus 清除、memory-pressure 事件；不使用 GPUI 或桌面 blocking loop。 |
| M1-16 | 跨 target 建置與測試 | Windows／macOS／Linux core tests，i686、Apple、Android target build／link；選用各平台 features，Player dependency tree 無 GPUI；以實際 SDK runner 證明可建置。恢復時按既有 M1-04 測試，用同一短輸入測資比對各可執行 ABI 的 ActionInput 順序與步數，只有 check 的目標單列。 |

2026-12-04 第一批已實作 M1-01 的六個 crates、M1-02 的共用啟停與錯誤路徑，以及 M1-13 的 HostEvent 和 renderer 契約。第二批完成 M1-13 桌面服務邊界。具名唯讀資產經 PlatformServices／Capabilities 注入，同一遊戲可替換內容來源，x64 和 WOW64 分別驗收。當時 M1-14 的 Storage 與持久格式、M1-15 的行動 host 仍待開發。[本機驗收](validation/M1.md)

2026-12-05 完成 M1-03。兩個桌面 host 共用 60 Hz 時鐘、六步追趕上限、暫停／單步／倍率及 Orbit 呈現插值。每個 tick 的延遲命令與父子 Transform 傳播順序已用測試確認。[第三批驗收](validation/M1.md#第三批模擬時鐘)

2026-12-05 完成 M1-04。兩個桌面 host 轉送鍵鼠及焦點，固定更新消費 Move、Look、Interact 與視角切換。零 tick 保留兩個邊緣、同幀多 tick 一次交付、失焦後清除方向皆有測試。[第四批驗收](validation/M1.md#第四批固定更新輸入)

2026-12-05 完成 M1-05。每個 World 都能從穩定 ID 找到場景實體，驗證階層循環、保留本地 Transform 的改掛及子樹刪除。展示以 AssetGuid 解析房間來源鍵，持久 TypeKey 可查到對應 Bevy Reflect 資訊。[第五批驗收](validation/M1.md#第五批場景階層與穩定識別)

2026-12-14 完成 M1-06。場景檔可建立帶有 MeshInstance 的實體，並載入材質庫與 PNG。缺檔診斷、替代資產與階層衝突已測試。[第六批驗收](validation/M1.md#第六批-cpu-資產與場景載入)

2026-12-14 完成 M1-07。RenderFrame 包含穩定實體 ID、世界矩陣、材質與版本化資產。GPU 快取已驗證增量更新與刪除，並提前接通 M1-08 的索引網格、貼圖、基本材質、深度及背面剔除。[第七批驗收](validation/M1.md#第七批場景抽取與-gpu-快取)

2026-12-14 完成 M1-08。每幀依視錐略過完全在外的物件，保留資產快取。預覽與獨立 Player 共用世界座標、法線和深度檢視。[第八批驗收](validation/M1.md#第八批視錐剔除與除錯檢視)

2026-12-15 完成 M1-09。五種 CameraRig 均可使用正交或透視投影、調整倍率和裁切。以橘箱展示跟隨，環繞可轉完整一圈。[第九批驗收](validation/M1.md#第九批五種相機與投影)

2026-12-17 完成 M1-10。控制設定獨立於相機，支援自由 3D、XZ、XY 與指定局部平面。切鏡、換投影與移動模式都保留同一玩家和互動狀態。[第十批驗收](validation/M1.md#第十批平面移動與模式切換)

2026-12-18 完成 M1-11。Pixel Room 已擴充站房、45° 斜坡、走廊、門、近遠標記和立體角色。使用 valid.room 設定啟動情境，B 即時輪巡四組取景。[第十一批驗收](validation/M1.md#第十一批站房幾何與測試情境)

2026-12-20 完成 M1-12。站房回歸涵蓋投影與階層、固定更新與焦點、資產失敗後重建，獨立 Player 可在本機 Windows 重複啟停。[第十二批驗收](validation/M1.md#第十二批執行核心回歸)

2026-12-22 完成 M1-14 的 Windows x64／WOW64 驗收。RRF1 引用格式、數字槽位上限、讀寫錯誤與失敗保舊經兩 ABI 回歸。完整玩法存檔仍屬 M5-08。[第十三批與 M1 全項複核](validation/M1.md#第十三批可攜資料與儲存)

2026-12-22 M1-15 暫緩，M1-16 部分完成。五個桌面 target 依賴檢查、Windows 雙 ABI 連結與測試、Linux x64 和 macOS 雙架構交叉 check／rlib 已完成。Apple Silicon 使用替代檢查配置。WOW64 DX12 仍失敗。[第十四批驗收](validation/M1.md#第十四批桌面跨目標建置與測試)

建議順序：模組／生命週期 → 時間、輸入、世界與資產 → extraction／renderer → 相機／玩法 → 整合回歸。

**階段交付：** 獨立 3D player、可重用的核心 crates、Pixel Room 幾何樣本、資料契約與 M1 驗收報告。

**離開條件：**

1. 一次啟動即可切換五種 rig 和平面／自由移動，場景狀態不重建或遺失。
2. 30／60／高更新率呈現與單幀多 tick 情境下，移動速度和 action 次數符合固定更新規則。
3. 暫停時遊戲時間停止；UI／視窗仍有反應；失焦後不發生卡鍵或持續旋轉。
4. 在沒有 GPUI 的獨立 player 中呈現深度與階層正確的 3D 房間。
5. 每個必要 Player 的最小 host 可驅動同一核心；mobile 可 suspend／resume，x86 的序列化與尺寸轉換可驗證；平台未通過時保留 M1 對應工作未完成。

此階段角色可使用直接位移；碰撞、完整角色控制與動畫於 M5 驗收。

## 4. M2 多用途 wgpu 渲染與預設風格基準

**目標為可擴充的多用途渲染。** 本階段以像素化和風格化 3D 為預設開發基準，涵蓋正交 2.5D 與近距離透視。現行 PixelProfile、影像門檻和效能缺口照常追蹤。M3 的編輯與拾取、M5 的打包與 M6 的回歸應記錄實際採用的路徑，其他渲染風格可另定基準。

進入條件：M1 的世界、相機、資產與 renderer 資料流通過。

2026-12-22 已沿用 M1 的 Windows x64 世界、相機與渲染資料流開始 M2。依使用者指示暫緩 M1 所有未完成項目，保留 M1-15、M1-16、WOW64 DX12 及其他平台缺口。M2-01 至 M2-11 已通過 [Windows x64 驗收](validation/M2.md)。[七階段讀寫契約](code/passes.md)已定義，實際 GPU 路徑為選用主光源陰影、不透明與裁切四附件、選用輪廓、選用透明混色、調色及放大合成。材質支援個別取樣、mip 與受光設定，已驗證線性色彩和 SDR 輸出。場景 profile 可保存方向光、環境光和 2～8 階 ramp，原始預覽保留連續光照。主光源陰影支援固定世界範圍、深度偏移和硬邊／柔邊。Pixel 支援 1～4 像素輪廓、材質開關與正交／透視視距比較。2026-12-23 完成正交 Pixel 的投影格線對齊、補邊與當幀位移補償。Station 地板採用近景最近鄰與縮小線性過濾。雙投影環繞及透視圖板測試通過，遠景棋盤與細線平均幀差較無 mip 最近鄰降低 88.5% 和 78.1%。Cutout、排序透明和帶幀號的單點拾取已通過雙後端驗收，透明表面可點穿。按 **T** 可切換原場景、Pixel Diorama 和 Retro Horror。兩份預設共用 Grading 管線，固定畫面在 Vulkan 與 DX12 一致。GPUI 按 **F5** 可整批換版風格、材質、PNG 和四份 WGSL，失敗保留上一版。

**M2-12 已建立 Windows x64 基準，60 FPS 預算未通過。** [Station 八組畫面](https://github.com/TheWickeDev/RitaEngine/blob/dd0ed711d50f2c094753b6b4322de7513ee19e88/docs/validation/evidence/m2-12/comparison.mp4) 已在 Vulkan 與 DX12 逐幀比較。首要 Vulkan 每宿主各三輪，Player 幀間隔 p95 為 17.72～18.06 ms，GPUI 為 37.61～39.16 ms。保留原門檻與尖峰，列入 M6 效能追蹤。

**[M2-13 Backend 與 capability](validation/M2.md#第十三批-m2-13-backend-與-capability) 已完成 Windows x64 驗收。** Vulkan／DX12 均通過格式與上限協商、無時間戳繪製、原生 surface 重建及舊世代隔離，M2-12 的 64 張參考圖可重現。五個桌面 target 通過編譯檢查。Android／iOS ARM64 已交叉建置渲染程式庫 rlib，Metal 與行動裝置仍待實測。

**[M2-14 桌面／mobile 像素品質](validation/M2.md#第十四批-m2-14-桌面mobile-像素品質) 已完成本機畫質比對，跨平台驗收仍開放。** Windows x64 Vulkan／DX12 與 WOW64 Vulkan 各通過 Station 32 個取景、7 種版面。安全區與 2× Retina 均為模擬。已固定 [TargetProfile v1](platforms.md#m2-14-targetprofile-v1)，WOW64 Vulkan 的 x86-60 三輪記憶體和 p99 合格，幀間隔 p95 為 17.58～17.63 ms，超過 16.67 ms。WOW64 DX12 建立管線失敗。Linux、macOS、Android、iOS 待實機比對。

**[M2-15 平台 shader／texture 變體](validation/M2.md#第十五批-m2-15-平台-shadertexture-變體) 已完成本機驗收。** 七個 target 產出 18 個獨立鍵。Windows x64 Vulkan／DX12 和 WOW64 Vulkan 通過離線 WGSL 與開發版逐像素比對、BC1 取樣和 RGBA8 回退。WOW64 DX12 仍未通過，Metal 和行動裝置待實測。M2-12／14 的效能與實機缺口保留，M2 尚未整體結案。

| ID | 目標項目 | 交付與驗收要點 |
| --- | --- | --- |
| M2-01 | 低解析度渲染與放大 | 320×180／640×360 目標；nearest 整數放大與 letterbox；視窗小於內部解析度時有明確降級策略。延續 M0 的 3D preview／Pixel 切換，共用場景／相機；原始 3D 檢視依顯示尺寸重畫並略過像素專用處理，不更改作者資料。小視窗採等比 nearest 縮圖，保留低解析度來源。測試奇數留邊、空面積、模式往返及合成後逐像素結果。 |
| M2-02 | Pass 與 attachment 契約 | 固定 shadow → opaque／cutout → outline → transparency → grading → upscale／overlay 順序；管理 color／depth／normal／object ID 的尺寸、格式及生命週期。為每個 pass 列出輸入與輸出，驗證讀取前已有有效寫入或外部輸入，拒絕格式不符。 |
| M2-03 | 材質與色彩空間 | 基礎色、紋理、法線及光照資料；linear-space 運算、正確 SDR 輸出；各材質可選取樣與 mip 策略。 |
| M2-04 | 風格化光照 | 一個主要方向光、環境光、可調明暗階梯／ramp；參數可由 profile 儲存，明確定義暗部與亮部表現。 |
| M2-05 | 主要光源陰影 | Shadow map、bias 與陰影邊界控制；驗證物件移動、相機平移／旋轉的陰影跳動與漏光。 |
| M2-06 | 輪廓 | depth／normal／object ID 邊緣判斷、內部像素單位的厚度、材質或物件開關；正交與透視使用正確的深度比較。 |
| M2-07 | 正交平移穩定 | 按 camera right／up 格線 snap；保留連續模擬狀態；以 overscan 與最終位移補償處理 subpixel 平移，畫面邊緣無空洞。 |
| M2-08 | 自由旋轉與透視品質 | 固定旋轉／縮放路徑，比較細線、遠景及近景閃爍；定義取樣與 LOD／mip 使用規則。以可接受 aliasing 驗收，無任意視角零抖動承諾。 |
| M2-09 | Cutout、簡單透明與拾取資料 | Alpha-cutout 正確寫入深度／ID；簡單排序透明採明確限制；產生帶 frame ID 的 picking 資料，透明物件選取規則另行定義。 |
| M2-10 | 兩種 PixelProfile | `Pixel Diorama` 與 `Retro Horror` 共用 renderer；涵蓋解析度、輪廓、光照、陰影、調色及可選 dither，提供可重現設定。 |
| M2-11 | 渲染參數與 shader 換版 | 有效資產／shader 更新能替換；語法或 pipeline layout 不相容時顯示錯誤並保留上一個有效版本；GPU 資源換版不留下無界快取。 |
| M2-12 | 視覺與效能基準 | 固定場景、camera path、截圖及影片；記錄 CPU／GPU frame time、資源量及 bridge 成本，建立後續變更的比較基準。下一輪保存快照識別、相機、profile、幀號與讀回世代。額外取圖和效能採樣分開執行。 |
| M2-13 | Backend 與 capability | DX12／Vulkan／Metal target features、格式／limits／可選 timestamps；不足時明確診斷或降級，surface 重建不使用舊世代資源。GLES 須另行驗證才列支援。 |
| M2-14 | 桌面／mobile 像素品質 | 相同場景在每個必要 target 的色彩、深度、輪廓、旋轉與縮放比較；加入 Retina／safe area／方向變化；建立事先固定的 mobile／x86 資源與 30／60 FPS profile。逐組記錄基準、容差、實際差異與人工判讀，模擬畫面和裝置結果分開存證。 |
| M2-15 | 平台 shader／texture 變體 | 資產 cooker 依 target／renderer／compression 建 cache key；有基準格式與可選壓縮，離線 shader 路徑可替換，避免主機或 mobile 依賴桌面 import 工具。 |

建議順序：解析度／attachments／色彩 → 光影／輪廓 → 相機穩定 → 透明／profiles／換版 → 固定畫面比較。

**階段交付：** 可操作的像素風格展示、兩套 profile、渲染參數說明、靜態與動態畫面基準。

**離開條件：**

1. 兩種內部解析度、兩類投影、兩套 profile 均完成指定路徑的截圖／影片比較。
2. 平移、360° 旋轉、遮擋、陰影、cutout 和 resize 沒有未處理的嚴重畫面錯誤。
3. 放大、輪廓厚度、調色與相機補償遵守同一份規格，picking 所需映射資料完整。
4. 記錄殘留閃爍／透明排序限制與適用內容；建立可供 M6 優化的量測資料。
5. 每個必要 Player 的 backend 有實機圖像／時間／記憶體紀錄；同一 PixelProfile 的差異與降級可解釋，不以桌面 GPU 結果推定手機性能。

首版採有限光源與簡單透明；完整 PBR、多光源管線、進階材質圖及通用 render graph 依後續需求擴充。

## 5. M3：GPUI 場景編輯器

**目標：以 Windows x64 GPUI 完成場景製作、保存、試玩及遊戲目標平台選擇，形成可日常使用的編輯與匯出流程。**

進入條件：M2 畫面基準可用，且 M0 的嵌入 viewport 已通過。加入 `rita_editor`。

**[M3-01 專案與 Editor Shell](validation/M3.md) 已完成 Windows x64 驗收。** 獨立 `rita_editor` 可開啟和重載 .rita，讀取專案設定與相對資產鍵，提供 Hierarchy、Inspector、Assets、Viewport、Console 五個固定面板。Vulkan／DX12 已驗證靜態 Pixel／3D 預覽、尺寸變更及失敗保留。選取與設定切換只存在工作階段。

**[M3-02 場景 schema 與穩定引用](validation/M3.md#m3-02-場景-schema-與穩定引用) 已完成 Windows x64 驗收。** [v2 原稿](code/scene-document.md) 共用場景與單根模板格式。Station 的 235 個節點遷移後保留 ID、父子、材質與世界變換。未登錄元件可逐字節保存並診斷，Gate 的 sample.gate v3 自 M3-05 起在 Editor 登錄。Editor 從原稿重建獨立 Edit World，[CLI 另存與修復](demo-guide.md#m3-02-場景遷移與引用修復) 僅建立新檔。

**[M3-03 EditorCommand 與 Snapshot](validation/M3.md#m3-03-editorcommand-與-snapshot) 已完成 Windows x64 驗收。** GPUI 與 CLI 共用[快照、預覽與交易](code/editor-commands.md)。每批最多 64 筆，成功只遞增一次 revision，失敗保留原稿、投影和歷史。Inspector 可微調局部位置、另存場景複本。[命令列範例](demo-guide.md#m3-03-快照與批次修改)涵蓋位置與材質兩筆命令。

**[M3-04 Hierarchy](validation/M3.md#m3-04-hierarchy) 已完成 Windows x64 驗收。** [階層面板](demo-guide.md#m3-04-hierarchy)可建立、選取、複製、換父和刪除子樹。預設保留世界變換，可選保留局部變換。複製修復子樹內已知引用，拒絕循環、懸空強引用與 ID 碰撞。GPUI 和 CLI 使用同一交易入口。

**[M3-05 反射式 Inspector](validation/M3.md#m3-05-反射式-inspector) 已完成 Windows x64 驗收。** [反射表單](demo-guide.md#m3-05-反射式-inspector)從登錄的作者 struct 建立欄位。支援 TRS、鏡頭、同場景共享的材質覆寫、範例元件、基本型別、無載荷 enum、巢狀 struct、範圍、唯讀與自訂色票。CLI 和視窗共用驗證，未知版本保留原文。

**[M3-06 Viewport 操作與 picking](validation/M3.md#m3-06-viewport-操作與-picking) 已通過 Windows x64 離屏驗收。** [操作](demo-guide.md#m3-06-viewport-操作與-picking)採單點選取、平移、環繞、縮放及 Home。導覽不寫入原稿。兩個後端的七組顯示與取樣結果一致，涵蓋分數 DPI、留邊、snap、縮小及過期讀回。原生視窗輸入與階層捲動未實機操作。

**[M3-07 Transform gizmos](validation/M3.md#m3-07-transform-gizmos) 已通過 Windows x64 離屏驗收。** [操作指南](demo-guide.md#m3-07-transform-gizmos)涵蓋單軸移動、旋轉、縮放、Local／World 與吸附。子樹即時預覽，放開只提交一筆有效交易。Vulkan／DX12 各 9 組手勢的交易一致，原生 GPUI 輸入未實測。

**[M3-08 Undo／Redo](validation/M3.md#m3-08-undoredo) 已通過 Windows x64 無視窗與離屏驗收。** [操作](demo-guide.md#m3-08-undoredo)涵蓋工具列、快捷鍵與 CLI 工作階段。每筆交易可整批復原，保留 16 筆，重建失敗不改目前版本。雙後端各 9 組手勢還原畫面一致，原生鍵鼠未實測。

**[M3-09 Assets 與靜態 glTF 匯入](validation/M3.md#m3-09-assets-與靜態-gltf-匯入) 已通過 Windows x64 無視窗與雙後端離屏驗收。** [模型加入與指派](demo-guide.md#m3-09-assets-與靜態-gltf-匯入)可以整筆復原。重連保留 GUID，複製換號，舊工作晚到或依賴失效都保留上版。原生選檔與按鈕未實測。

**[M3-10 最小 Prefab](validation/M3.md#m3-10-最小-prefab) 已通過 Windows x64 無視窗與雙後端離屏驗收。** [單根模板](demo-guide.md#m3-10-最小-prefab)可重複實例化，支援穩定 ID、內部引用重映射、屬性覆寫、重設與換版。失效差異保留在作者稿，未解衝突阻擋執行場景輸出。原生選檔及點擊未測。

**[M3-11 Play／Stop／Pause／Step](validation/M3.md#m3-11-play) 已通過 Windows x64 無視窗與 Vulkan／DX12 離屏驗收。** [試玩](demo-guide.md#m3-11-play)從未儲存的作者快照建立獨立 World，單步只執行一個固定 tick，Stop 保留原稿與復原歷史。已驗證跨局輸入及影像拒收、兩種影格排程的逐步觀測一致。GPUI 原生操作未實測。下一項為 M3-12 保存可靠性與整合流程。

| ID | 目標項目 | 交付與驗收要點 |
| --- | --- | --- |
| M3-01 | 專案與 editor shell | 開啟專案、設定與相對路徑；固定多面板工作區，包含 Hierarchy、Inspector、Assets、Viewport、Console。 |
| M3-02 | 場景 schema 與穩定引用 | 版本化 scene、component type keys、entity／asset IDs；先建立 save／load 與引用修復，再接 UI。未知元件保留原始資料並診斷。場景與單根模板共用格式，原稿可重建 Edit World，v1 遷移保留 ID。 |
| M3-03 | EditorCommand 與 Snapshot | GPUI 與無視窗工具共用命令修改原稿、讀取快照；含 transaction 與 revision。失效目標或舊 revision 有可見錯誤，不直接持有可變 World。 |
| M3-04 | Hierarchy | 建立、選取、複製、刪除、重新指定父節點；reparent 提供保留世界座標的明確行為，修復複製後的內部引用。 |
| M3-05 | 反射式 Inspector | 編輯 transform、camera、material 及已註冊元件；支援基本型別／enum／struct、範圍檢查、唯讀欄位和自訂 widget 擴充點。 |
| M3-06 | Viewport 操作與 picking | 平移／旋轉／縮放、框選或點選；DPI、letterbox、snap offset 與當幀 ID 對照一致；過期 readback 結果不選到其他實體。 |
| M3-07 | Transform gizmos | 移動、旋轉、縮放，local／world 模式與格線吸附；拖曳過程有預覽，一次拖曳形成一筆編輯交易。 |
| M3-08 | Undo／redo | 支援屬性、建立／刪除、複製、reparent 與 gizmo；刪除後復原可恢復元件及引用，history 有容量界限。預覽差異後批次提交只產生一筆歷史。混入無效操作或過期版本時整批拒絕，原稿與投影不變。沿用 16 筆上限。撤銷／重做各增加一次 revision，保留 ID，新提交清 redo。第 17 筆有效編輯淘汰最舊一筆。取消預覽、過期重送與重建失敗時兩棧不變。 |
| M3-09 | Assets 與靜態 glTF 匯入 | 資產瀏覽、指派、缺檔診斷、GUID 保留與換版；支援 glTF 靜態三角網格、階層、UV、法線及基礎材質子集，未支援內容明確回報。登錄表隨專案保存，複製換 GUID，子資產重排不錯綁。驗證失敗不得發布半套匯入結果。同一 GUID 連續換版，讓舊工作最後完成，驗證來源摘要、依賴、工作識別與匯入器版本，不可覆寫新結果。 |
| M3-10 | 最小 Prefab | 可重用的一組有根節點實體；實例 ID 重映射、屬性 override、重設 override 及來源變更提示。首版限非巢狀 prefab，結構變更需明確處理。驗證跨重開的穩定 ID、內部引用重映射、循環拒絕與失效差異保留。預覽後改來源，舊提案拒絕並保留可修復差異，禁止按舊索引誤套其他子節點。 |
| M3-11 | Play／Stop／Pause／Step | Edit World 與 Play World 分離；Play 複製作者資料，Stop 丟棄遊戲變更；Pause 停止模擬，Step 恰好前進一個固定 tick，遊戲焦點有清楚邊界。先以同程序隔離 World，連續兩次 Play 間注入舊 session 回覆並確認被忽略。在無視窗 Play 注入版本化 tick 輸入，測快速按放、暫停和單步，核對零步與多步影格下的同一觀測序列。 |
| M3-12 | 保存可靠性與整合流程 | dirty 標記、明確保存／放棄提示、原子式場景寫入、Console 診斷；完成編輯 → undo → save → restart → Play → Stop 的完整回歸。復原到已存內容須清除 dirty。外部修改、暫存寫入失敗與中斷替換不得覆寫新檔或遺失可恢復版本。 |
| M3-13 | 多平台遊戲匯出介面 | Windows Editor 顯示各 Player target 的能力、所需工具與驗收狀態；同一 scene／graph 可選不同輸出，不要求 macOS／Linux／mobile Editor。有未存修改時區分試玩快照和已存建置來源，驗證明確選擇與取消路徑。 |
| M3-14 | BuildProfile 與 builder | 記錄 target triple、SDK／最低 OS、renderer、資產品質、簽章參照與 build host；Windows 發出版本化 request，Apple 由 Mac builder 完成，結果／失敗回 Console。回執綁 request ID、已存來源、target、profile、工具版本與產物摘要，舊結果不得取代目前工作。 |
| M3-15 | 裝置預覽與診斷 | 從同一內容產生 dev Player 包，部署至指定桌面／iOS／Android 裝置並讀回 log；清楚標示實機與 editor 模擬預覽差異，build／deploy 可取消與重試。裝機前替換產物須被拒絕，保留上一個有效輸出。分列產包、安裝和實測結果。 |

建議順序：唯讀 shell → scene schema／commands → Hierarchy／Inspector → picking／gizmo／undo → Assets／Prefab → Play 與保存流程。

**階段交付：** 能編輯 Pixel Room 的 GPUI editor、scene／prefab 格式、操作說明與 M3 驗收紀錄。

**離開條件：**

1. 使用 editor 建立並修改一個場景，重開後物件、元件、資產及引用一致。
2. Undo／redo 能復原場景結構與引用；Play 後 Stop 不污染作者資料。
3. 100%／150%／200% DPI 與多種 viewport 大小下，顯示、點選與 gizmo 對應正確。
4. 連續 50 次 Play／Stop 無殘留遊戲實體、持續增加的 task／handle 數或失效焦點。
5. Windows Editor 可選必要遊戲 target 並觸發合適 builder；最小裝機預覽能回報結果，缺少 SDK／設備時顯示原因，不把不存在的套件當成成功匯出。
6. 同一編輯工作階段可重現預覽、復原和分支。重播不改作者資料，過期匯入或裝機請求均被拒絕。

第一版採固定面板配置；可自由 dock、多視窗協同與完整 Prefab 巢狀／合併另列擴充。

## 6. M4：Rust Native Blueprint

**目標：Rust 開發者可註冊能力，內容作者可透過型別化圖表編排、除錯並熱更新遊戲行為。**

進入條件：M3 的場景、資產、命令、Play 與 Console 可用。加入 `rita_blueprint`，由 editor／player 安裝 plugin，避免 core 反向依賴。

| ID | 目標項目 | 交付與驗收要點 |
| --- | --- | --- |
| M4-01 | Rust node registry | `NodeDescriptor` 含穩定 type key、版本、分類、說明、pin、預設值、讀寫效果及 latent 標記；先提供可用的手動註冊 API。 |
| M4-02 | 圖表 schema 與型別 | 分離 execution／data pins；支援 bool、整數、浮點、Vec2／Vec3、Quat、Color、String、enum／struct、EntityRef／AssetRef；保存 owned values。 |
| M4-03 | 靜態驗證與版本處理 | 檢查不相容 pins、缺失節點、非法循環、錯誤預設值、引用及版本；診斷指向 graph／node／pin；轉型使用明確節點。從事件入口遍歷，區分未連接片段警告和阻止執行的錯誤，靜態可達不代表玩法通過。 |
| M4-04 | Typed IR 與 source map | 將圖表轉換成可執行的型別化 IR；指令映射回 node／pin；同一程式可由多個 instance 共用。 |
| M4-05 | Executor 與實例狀態 | 定義事件順序、pure／effect 節點、局部變數、instance state、指令預算及顯式有界迴圈；錯誤只中止相應執行並提供上下文。測每實例指令、呼叫深度和持有資料量的邊界及超限一單位。同 tick 再入不得重置預算，另一實例仍能執行。 |
| M4-06 | World adapter 與命令時序 | 第一版副作用於受控 exclusive 階段執行；即時屬性修改與延後 spawn／despawn 分開，清楚規定何時可讀到新實體或刪除結果。 |
| M4-07 | 事件、Delay 與取消 | BeginPlay、Tick、Interact、自訂事件及 Delay；以遊戲時間計時，暫停時不前進；entity 刪除、Stop、換圖時取消 continuation。限制排隊事件與待續工作數。測飽和拒絕、取消後配額回收及晚到結果不得復活。 |
| M4-08 | 基本節點庫 | 常數、算術、比較、Branch、顯式迴圈、Get／Set variable、Get／Set transform、事件、Delay、Spawn／Despawn、SetCameraMode 及遊戲節點擴充範例。 |
| M4-09 | GPUI graph editor | 建立／搜尋節點、型別感知連線、刪除、複製、群選、平移／縮放、註解、undo／redo 及保存；錯誤直接標示在節點／pin。 |
| M4-10 | 除錯協定與 UI | 斷點、繼續、以節點為單位的單步、目前 instance、watch values 與執行路徑；斷點停止 Play 模擬，editor UI 仍可操作。超限時顯示 instance、tick、node／pin、上限與請求量，無視窗輸出同一診斷。 |
| M4-11 | 圖表熱更新 | 先驗證再於固定 tick 邊界替換；失敗保留舊程式。首版換版取消舊 continuation 並重設該 graph 狀態，editor 明示此行為。 |
| M4-12 | Rust 擴充工作流 | 在 `rita_demo` 新增 `OpenDoor` 等節點，透過 registry 自動出現在搜尋與屬性 UI；不需改 graph editor 核心。Rust 程式變更採重編譯及重啟。 |
| M4-13 | Editor／player 行為一致性 | 同圖同輸入序列比較事件、變數、世界變更及取消結果；測試錯誤 pins、缺節點、循環、超預算、刪除目標及熱更新。同一圖表的實例各自綁定穩定目標，驗證工具與 GPUI 共用圖表交易和復原。重跑固定案例，刻意改一個輸入並報告首個分歧 tick、實體、欄位及預期／實際值。 |
| M4-14 | 平台服務節點與 capability | 原生節點透過服務接口取得 input／storage／可選平台功能；描述 required capabilities、非同步完成與取消；匯出 target 不支援時可定位到 graph／node。 |
| M4-15 | 跨 ABI IR 與執行語意 | Windows x64／x86、Apple、Linux、Android 使用同一版 graph／IR；固定寬度資料、序列化 fixture、事件／狀態比對與浮點容差；不需要 JIT／下載原生程式／動態 plugin 才能執行。跨 ABI 重播固定測資。拒絕不相容的 IR、輸入及執行預算版本，不能誤判為玩法差異。 |

建議順序：registry／schema → validator／IR → executor／world adapter／latent → 節點庫 → graph UI／debug → 熱更新與一致性。

**階段交付：** 圖表資產格式、Rust 節點擴充 API、執行器、可視化編輯／除錯器，以及「檢查鑰匙 → 開門 → 切換鏡位」示範。

**離開條件：**

1. 可以完全在 editor 連線建立門的互動邏輯，並於 editor Play 和獨立 player 產生相同結果。
2. 新增一個 Rust 自訂節點後，不修改 graph canvas 即可使用。
3. 非法圖無法執行；合法但超過預算的圖可中止；Delay 取消與結構修改時序符合文件。
4. 錯誤可定位到 node／pin，斷點與單步可用，無效熱更新不破壞既有執行版本。
5. 必要 Player targets 可執行同一圖表，平台差異只經明確 capabilities 與 service adapter；未知或缺少能力不靜默成功。
6. 兩扇門重播結果和執行預算符合第 1.6 節，刻意製造的首個差異可定位到來源。

指令預算不能強制中斷阻塞中的原生 Rust 函式；節點作者必須遵守不阻塞契約。原生動態外掛、完整反射所有 Rust 語法及圖表 AOT 不列入本階段。

## 7. M5：可玩內容、資產製作與獨立打包

**目標：使用 RitaEngine 完成一個有碰撞、動畫、聲音、HUD、存檔與結束條件的小型遊戲。**

進入條件：M4 editor／player 共用圖表已通過。物理與音訊套件在導入前核對所有必要遊戲 targets（含 i686／mobile）、原生相依與生命週期限制，選定後鎖定。

| ID | 目標項目 | 交付與驗收要點 |
| --- | --- | --- |
| M5-01 | 物理整合與碰撞契約 | 選定現成 Rust 物理方案，整合固定 tick、碰撞層、raycast、trigger 及 transform 同步；明確定義 ECS／物理何者擁有位置。 |
| M5-02 | 角色控制 | Kinematic 角色、地面判斷、牆面滑動、斜坡／階差及平面移動約束；不同視角共用同一玩家狀態。 |
| M5-03 | 相機遮擋與切換過渡 | 第三人稱障礙避讓、第一人稱近裁切、俯視遮擋提示；插值位置／方向／視野並匹配對焦平面，不直接插值投影矩陣。 |
| M5-04 | 骨架及動畫匯入 | 擴充 glTF 子集至 skin、inverse bind matrices、節點 TRS clips；公布 joints、weights、插值和材質支援範圍，未支援內容可診斷。 |
| M5-05 | 動畫播放與 GPU skinning | idle／walk／interact clip 播放、循環與基本 crossfade；先採 in-place 動畫，由 controller 管理位移；陰影與主 pass 使用一致變形。 |
| M5-06 | 音效與音量控制 | 一次性／循環音效、主音量、空間衰減／listener、Pause／Stop 清理；門、腳步及互動具有音效。 |
| M5-07 | Runtime HUD 與選單 | 顯示互動提示、持有鑰匙、暫停及音量設定；明確區分低解析度畫面層與顯示解析度 UI；獨立 player 不依賴 GPUI。 |
| M5-08 | 遊戲存讀檔 | 版本化保存玩家位置、鑰匙、門與進度，透過穩定 ID 恢復引用；不將編輯器 scene 直接當遊戲存檔。損壞檔案有診斷及回退。 |
| M5-09 | 完整 Pixel Room 玩法 | Blueprint 串接探索、取得鑰匙、開門、切鏡、抵達目標、重新開始；可在俯視／側視及第一／第三人稱完成流程。用兩扇門案例各跑拒絕與成功路線，驗證鎖定、互動和切鏡事件次數，保留最早失敗步驟。 |
| M5-10 | 資產建置與相依封裝 | 從入口場景列出 mesh、texture、material、graph、animation、audio 相依；輸出版本化 manifest 與可搬移的資料包，缺失依賴使打包明確失敗。依 target 展開實例並封裝已驗證 IR，排除編輯工具。切換匯入器版本或相依內容須使舊快取失效，成功才切換發布版本。核對入口、相依版本、BuildProfile 與 manifest，排除草稿、回放報告、帳號及工具設定。 |
| M5-11 | 獨立 player 發行輸出 | 提供共用 build／package 契約、平台執行檔／app、資產、設定及 notices；工作目錄不依賴 repository；平台封裝細節由 M5-13／14 驗收。 |
| M5-12 | 端到端遊戲驗收 | 每個必要 Player 從乾淨輸出／裝機包完成玩法、存檔、關閉、重開及讀檔；不依賴 RitaEngine Editor／Rust 工具鏈。輸出機器可讀的操作與狀態紀錄、關鍵 PNG 和可離線檢閱的 HTML。缺圖、過期讀回及錯包均不得判通過。 |
| M5-13 | 桌面平台遊戲封裝 | Windows x64／x86 exe、macOS ARM64／Intel app、Linux x64 bundle；相依與資產清單、Apple 簽章／公證、Linux glibc／Wayland／X11 基線、可重現產物。 |
| M5-14 | iOS／Android 遊戲封裝 | Apple app／archive 與簽章、Android APK／AAB 與 NDK ABI；實機安裝、bundle 資產讀取、版本與更新；密鑰不進專案資料。 |
| M5-15 | 平台操作、音訊與存檔 | Touch／gamepad 可完成完整玩法；sandbox save、使用者／裝置切換、audio interruption、memory pressure、suspend／resume；不要求實體鍵盤或任意檔案路徑。 |
| M5-16 | 主機 adapter 契約準備 | 私有 adapter 獨立 workspace，不影響一般依賴解析；storage／user／achievements 等 capability 的替身、錯誤／取消與 renderer 替換測例；不包含尚未取得 SDK 的真機移植。 |

建議順序：物理／角色／相機 → 匯入／動畫 → 音訊／HUD／存檔 → Blueprint 完整流程 → 打包與乾淨環境驗證。

**階段交付：** 可玩的 Pixel Room、角色與內容製作規範、打包工具和可搬移的獨立遊戲輸出。

**離開條件：**

1. 玩家不能穿越靜態障礙，指定斜坡／階差可正常通過；視角切換不破壞操作與碰撞。
2. 移動、互動動畫、音效和提示與遊戲狀態一致；Stop／重開後沒有殘留。
3. Editor 製作的同一場景與圖表能打包，從獨立輸出完成遊戲及存讀檔。
4. 缺失資產、損壞存檔與未支援匯入功能可定位，正常玩法無阻塞性缺陷。
5. 所有必要 Player 的乾淨安裝包可完成同一玩法；Windows Editor 透過平台 builder 產出它們，無須先移植完整 Editor。
6. 各目標報告包含相符的建置識別、狀態軌跡、畫面差異與人工判讀，能由失敗項找到重現所需輸入。

此階段以單人、小型場景與明確資產子集為範圍；多人、完整剛體玩法、root motion、複雜動畫圖及大型開放世界另外排期。

## 8. M6：效能、可靠性與跨平台遊戲輸出 Alpha

**目標：把已能運作的引擎整理成可重現、可量測、可教學及可持續使用的版本。**

進入條件：M5 可玩的獨立輸出通過。此階段先凍結首版功能，集中完成以下必要項目；有明確結束條件。

| ID | 目標項目 | 交付與驗收要點 |
| --- | --- | --- |
| M6-01 | 效能儀表與固定 workload | 統一 CPU 各階段、可用時的 GPU timestamps、frame-time 分位數、bridge frame age、draw calls、資產／GPU 記憶體與載入時間；保存機器可讀量測。 |
| M6-02 | 依量測優化 | 對已確認熱點採 batching／instancing、剔除、快取或上傳合併；每項保留相同內容的前後結果，達到第 9 節的互動預算。 |
| M6-03 | 資源與長時間穩定 | 60 分鐘連續遊玩／編輯、100 次 Play／Stop 及場景切換；task、handle、GPU cache 回到預期基線，沒有每次循環持續增加的資源。 |
| M6-04 | 失敗處理與資料保護 | 資產／shader 錯誤保留有效版本；surface 重建、裝置失效及未儲存編輯有處理路徑。可恢復則重建，無法恢復則保存恢復資料並清楚結束／重啟。 |
| M6-05 | 格式版本與遷移 | 為 scene／prefab／graph／存檔建立版本 fixture、至少一組舊版→新版遷移及備份；未知欄位／類型保留策略可驗證，拒絕靜默資料遺失。比較乾淨重建與遷移結果，驗證中斷後可回復上一版。加入至少一組舊版回放測資，明示遷移或拒絕原因，原始輸入保留供追查。 |
| M6-06 | CI 與回歸分層 | CI 執行格式、Clippy、核心／序列化／Blueprint 測試及必要建置；GPU／GUI 於記錄硬體的實機執行，結果連回同一 commit。逐 target 檢查 Player 未帶 GPUI／Editor，core 和 Blueprint 未依賴原生 SDK，區分無視窗與實機證據。分開彙整無視窗邏輯、離屏 GPU、原生輸入與裝機證據。缺件、過期及超時不得沿用舊通過結果。 |
| M6-07 | 遊戲輸出相容性矩陣 | 每個必要 Player 的 OS／ABI／SDK／GPU／driver／backend／顯示／輸入與安裝基線；Windows Editor 另表；只對實測組合標示通過。 |
| M6-08 | 開發者與創作者文件 | 從取得原始碼到執行範例；建立專案／場景、匯入資產、像素 profile、Blueprint 擴充、除錯、存檔及打包各有可跟做流程。 |
| M6-09 | Alpha 候選包 | 從指定 commit 與 lockfile 產生 editor、player、範例、必要資產／notices、版本資訊與檔案校驗值；附更新紀錄和已知限制。候選包可追溯至建置回執及相符版本的關卡報告，替換產物後舊證據失效。 |
| M6-10 | 最終整合驗收 | 在全新 checkout／乾淨環境依文件完成建置或啟動，從 editor 修改範例到匯出遊戲；確認資料遺失、正常流程崩潰及核心流程阻塞問題清零。獨立重跑同案例，核對來源及回執，注入錯誤後能從報告找回第一個差異和對應畫面。 |
| M6-11 | 桌面 Player 發行資格 | Windows x64、macOS ARM64／Intel、Linux x64 的乾淨安裝／完整玩法／60 分鐘運作、GPU／顯示與資料遷移驗收；建置主機與執行設備分別記錄。 |
| M6-12 | 行動端可靠性與性能 | iOS／Android 真機，100 次 suspend／resume／surface 循環、低記憶體、process 回收、音訊中斷與熱穩態；按事先固定 TargetProfile 驗收 frame time／記憶體。 |
| M6-13 | Windows x86 相容性結案 | i686 產物、原生依賴、32-bit OS／driver 與 WOW64 分列；checked allocations、內容記憶體預算及完整玩法；阻塞未解除時 x86 不標通過。 |
| M6-14 | 主機移植準備度驗收 | 使用 recording renderer／平台服務替身證明可替換、一般 checkout 不要求主機 SDK；形成 C0～C3 接入清單、風險與待取得資源，不宣稱任何主機已支援。 |

建議順序：量測／相容性基線 → 熱點與失敗處理 → 長時間／遷移／回歸 → 文件／候選包 → 最終驗收。

**階段交付：** Windows x64 Editor 與各必要 target 的 Pixel Room 遊戲候選包、建置／裝機流程、效能／相容性報告，以及主機 adapter 準備度文件。可先分批交付平台候選包；公開發布與商店上架另依專案決策。

**離開條件：**

1. 擴充後 M0～M5 必要項目均通過；M6 十四項工作具有對應證據，包含所有必要 Player targets。
2. 指定硬體與 workload 達到記錄的互動預算；若未達標，保留未通過狀態，不能以減少測試內容後的數字替換舊基準而不註明。
3. 無已知資料遺失、正常流程崩潰或阻塞製作／遊玩的缺陷；較低嚴重度限制有重現方式及影響範圍。
4. 依文件從乾淨環境完成「編輯場景 → 編輯 Blueprint → Play → 打包 → 獨立遊玩」。
5. 候選包、回執、原始證據和重跑結果可逐一對應。未完成的必要審核及未實測的平台不得標為通過。

M6 完成代表本計畫的跨平台遊戲輸出可交付，不代表 Editor 已移植到其他 OS。主機真機移植、額外 ABI、Editor 移植、新渲染系統和 AOT 各自建立後續里程碑。

## 9. 共用驗收規格與效能預算

以下是**規劃目標，尚未代表實測達成**。M0 補齊量測環境，M2 固定 Pixel Room 渲染 workload，M5 固定完整遊戲 workload；變更基準需保留版本和原因。

### 9.1 時間、畫面與效能

| 項目 | 規劃基準 |
| --- | --- |
| 模擬 | 60 Hz 固定 tick；一次 Step 前進一 tick；暫停、時間倍率與追趕上限有測例。既有 env-check 的測試步長不代表正式遊戲設定。 |
| 參考硬體 | 先使用目前開發機的 RTX 3060 Ti；M0 補記 CPU、RAM、driver、OS、backend、電源模式和顯示設定。它是量測基準，不宣稱最低配備。 |
| 解析度 | 320×180／640×360 內部目標，主要以 1280×720 輸出比較；另外驗證非整數大小、小視窗及 100%／150%／200% DPI。 |
| 互動效能 | 初始目標 60 FPS；暖機 30 秒後跑固定路徑 120 秒、重複三次。各次穩態 frame time 目標 p95 ≤ 16.67 ms、p99 ≤ 33.33 ms，editor 與 player 分開報告。 |
| Bridge 成本 | M0 比較 CPU 時間、可取得的 GPU 時間、佇列深度及 frame age；60 Hz 預覽時額外 frame age 初始目標 p95 ≤ 2 幀。UI 不同步等待 readback，不允許佇列無界累積。 |
| 量測定義 | 分開記錄處理耗時、提交／呈現間隔及等待；只量到 submit／paint 時須標明代理指標，不能稱為實際 input-to-photon latency。 |
| 載入與尖峰 | 首次載入、shader 編譯、資產換版、存檔和穩態遊玩分開統計；不把載入卡頓藏在平均 FPS。 |
| 長時間資源 | 比較暖機後與循環結束後的存活資源數與記憶體；快取有上限。配置器保留記憶體與持續增加的有效資源分開解讀。 |
| Mobile／x86 profile | 各設備預先指定記憶體與熱穩態條件；優先 60 FPS，需要 30 FPS 時明列 profile、p95 ≤ 33.33 ms／p99 ≤ 66.67 ms 及產品影響；模擬仍 60 Hz，不在測試失敗後靜默降低門檻。 |

如果 M0 bridge 無法滿足預算，必須選擇另一條接合方式，或明確修改預覽更新率／預算並記錄產品影響。獨立預覽視窗可以維持 renderer 開發，但不能替代嵌入驗收。

### 9.2 必測情境

| 類別 | 情境與證據 | 首次建立 |
| --- | --- | --- |
| 編譯／模組 | 固定工具鏈、乾淨 checkout、player 不依賴 GPUI、core 不依賴 renderer | M0／M1 |
| 時間／輸入 | 零／多 tick、快速按放、長按、失焦、文字欄位焦點、Pause／Step | M1 |
| 空間／相機 | 父子 transform、投影往返、近平面、五種 rig、平面限制與模式切換 | M1 |
| 動態畫面 | 斜向平移、360° orbit、縮放、近遠物件、陰影、細欄杆、cutout | M2 |
| 顯示／拾取 | resize、minimize／restore、DPI、letterbox、snap offset、過期 ID readback | M0／M3 |
| 作者資料 | scene round trip、複製／刪除／reparent、undo／redo、未知元件、缺失資產 | M3 |
| Blueprint | 型別錯誤、循環、指令預算、事件順序、Delay 取消、無效熱更新、debug | M4 |
| 遊戲輸出 | 碰撞、動畫、音效、HUD、存讀檔、缺依賴打包失敗、乾淨環境遊玩 | M5 |
| 可靠性 | 資源循環、裝置／surface 失敗處理、格式遷移、乾淨環境最終流程 | M6 |
| 平台 host／ABI | i686／ARM64／x64 build／link、無 GPUI Player、固定寬度資料、路徑大小寫、適用 features | M0 擴充／M1 |
| Mobile／控制器 | Touch cancel、safe area、方向、gamepad 斷接、suspend／resume、surface 銷毀、memory／audio interruption | M1／M5 |
| 多平台遊戲匯出 | Windows Editor 發出 request、平台 builder 產包、真機部署及結果回傳；缺 SDK 可診斷 | M3／M5 |
| 主機擴充界線 | recording backend、非同步服務替身、private adapter 與一般 workspace 隔離 | M1／M5／M6 |

數學與資料語意使用自動測試；GPU 正確性搭配 validation 與實機測例；像素品質同時查看固定截圖和動態影片。跨 GPU／backend 圖片採適當容差及人工確認，避免把每個像素精確相等當成通用要求。

## 10. 後續擴充與決策時點

以下不阻塞 M0～M6 結案。每項需有用途、驗收場景與成本評估，再形成新的里程碑。

Play 子程序待實測需要崩潰隔離時，以現有工作階段測試比較啟動、傳幀成本與異常回收。MCP 待有外部編輯客戶端需求再包裝既有命令。當固定 pass 無法描述多條實際管線時，再以 M2 基準評估通用 Render Graph。完整套件解析器待 BuildProfile 出現重複且無法維護的組合時再評估。

| 擴充方向 | 啟動條件／必要證據 |
| --- | --- |
| MCP 工具介面 | 有外部客戶端要接入時，先做唯讀快照與差異預覽，再用同一版本檢查提交。與 CLI 比對成功和過期回執，不提供任意 World 存取。 |
| 模型與生成任務調度 | 有重複的實際製作任務才引入。明列服務、可送出的輸入、費用與替代權限，預留工作並處理取消、遲到及重送，離線流程仍可用。 |
| 特定玩法求解器 | 僅用於能定義有限狀態與合法轉移的遊戲。找到路徑要用真實邏輯重跑，搜盡無解和預算耗盡分列。 |
| 商店上傳 | 另訂發布授權、人工確認、產物驗證、回執與重複提交規則。Alpha 到本地產包及驗收為止。 |
| 圖表 AOT → Rust | M4 語意與 source map 穩定，且 profiling 或產品需求支持；IR／AOT 使用相同測例驗證事件、狀態、取消及錯誤行為。 |
| Rust 節點程序巨集 | 手動註冊 API 穩定，確定哪些樣板可安全生成；保留錯誤可讀性。 |
| 原生動態外掛／程式熱重載 | 有明確 ABI、版本隔離、卸載與存活值規則；與 graph 資料熱更新分開設計。 |
| 更多光源／材質圖／進階透明 | 既有材質不能滿足已確認內容需求，或量測證明需要改渲染架構。 |
| 地形／水面／大型場景 | 有代表性內容及記憶體／串流預算，再決定空間分割與載入策略。 |
| 專用 2D 工具 | 專案確實需要 tilemap、2D physics、多方向 sprite 或 sprite animation workflow。 |
| 進階角色工具 | 需要 animation graph、root motion、IK 或複雜動態剛體；在既有控制與動畫契約上擴充。 |
| 主機真機移植 | PlayStation／Xbox／Switch 走 C0～C3，需官方資源與工具鏈可行性；接口準備已列 M1～M6 必要工作。 |
| 額外 ABI／Editor 移植 | Linux ARM64、Windows ARM64、其他 Android ABI 或 macOS／Linux Editor 另行評估；不影響本次已納入的必要遊戲輸出範圍。 |
| 多人／協作編輯 | 另外定義網路權威、時間同步、複製、衝突處理與測試環境。 |

核心決策追蹤：

| 決策 | 現況／預設 | 最晚決定時點 |
| --- | --- | --- |
| 工具鏈及模組版本 | Rust 1.99.1、Bevy 0.20.0、wgpu 30.0.1、GPUI 0.2.2 已通過 M0 實際接合；Cargo.lock 固定 | M0 已決定；升級時重新驗證 |
| Viewport 接合／GPUI revision | GPUI crates.io 0.2.2，三槽非同步 CPU image，無 patch；供 M1～M3 使用 | M0 已決定 |
| 首要 backend 與預覽預算 | Vulkan 首要、DX12 替代；60 Hz 預覽目標，bridge-to-image p95 ≤ 33.33 ms、CPU UI p95 ≤ 8 ms | M0 已量測，M6 擴充支援矩陣 |
| 預設美術 profile | 先交付兩套可組合 profile，以同一場景比較，其他路徑可獨立擴充 | M2 |
| 靜態／動畫資產支援子集 | M3 靜態 glTF，M5 骨架及動畫，匯入時明確診斷限制 | M3／M5 各自導入前 |
| 物理／音訊套件 | 以現成 Rust 生態方案為先，導入時核對相容性 | M5 開始前 |
| 各遊戲 target 最低 OS／SDK／GPU | platforms.md 有 target 候選與工具需求；除 Windows x64 M0 外尚未驗證 | M0-13～15，M6 逐平台定案 |
| x86 可行性與記憶體 | x64 host 交叉建置 i686；Player 不帶 GPUI；32-bit OS 與 WOW64 分開 | M0-13，M6-13 結案 |
| Apple／Linux builder 與 mobile host | Windows Editor 觸發適當建置主機；iOS／Android 最小原生 host | M0-14／15，M3-14 接 UI |
| 主機工具鏈與 backend | 保留替換契約；未取得 SDK，不預設 wgpu 或 Rust target 可用 | C0；M6 先驗收準備度 |

## 11. 實作批次與排程方法

| 批次 | 執行內容 | 可交付的檢查點 |
| --- | --- | --- |
| 第一批（原範圍完成） | Windows M0；追加跨平台 spike | Windows 接合證據保留；M0-13～15 補 macOS／Linux／i686／mobile 與建置環境。 |
| 第二批 | M1＋M2 | 共用 runtime、多視角、跨 backend 像素畫面、各平台 host。 |
| 第三批 | M3＋M4 | Windows Editor 製作場景與 Blueprint，選遊戲 target，觸發建置／裝機預覽。 |
| 第四批 | M5 | 同一小遊戲可封裝到所有必要 Player 平台，保留主機 adapters。 |
| 第五批 | M6 | 分平台候選包、效能／可靠性及乾淨安裝驗收，完成跨平台遊戲輸出 Alpha。 |

先以 M0 接合結果及實際投入人力估算 M1／M2；每階段結案後再依已完成工作更新後續工期。渲染品質、GPUI 接合與 Blueprint 除錯是主要不確定性，不能在尚未實測時把整份計畫當作有保證的日曆承諾。

**M1 未完成部分暫緩。** 恢復 M1-16 後，以 Linux、Intel Mac 與 Apple Silicon 原生 runner 的預設配置完成連結與 core 測試，另依 M0-13／15 補設備驗收。M1-15 暫緩，M1-16 的行動 SDK 建置與連結仍待驗證。[目前完成度](current-status.md)
