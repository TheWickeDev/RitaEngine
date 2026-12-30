# RitaEngine 研習與實作對照

更新：2026-12-27。收錄使用者提出的書籍、專案與遊戲，並對應 [M0～M6](roadmap.md)。以下優先順序及實作練習是 RitaEngine 的規劃，不是書籍作者對本引擎的建議，也不是已完成的研讀紀錄。

## 先讀哪些

| 時機 | 主線 | 應產出的練習／設計證據 |
| --- | --- | --- |
| 現在 → M1 | 3D Math Primer／FGED Vol.1 擇一主讀；Game Engine Architecture 選讀主迴圈與資產；Bevy ECS；DOD 基礎 | 親自推導 model/view/projection、座標系及滑鼠方向；建立同場景五個 rig；畫出資料所有權與 fixed tick 流程 |
| M2 | Learn WGPU → FGED Vol.2／Real-Time Rendering；PBRT 選讀光照與取樣 | 從一個最小光照 pass 到陰影／輪廓；保存固定相機路徑、影像差異、CPU／GPU 成本 |
| M3 | A Philosophy of Software Design、The Design of Everyday Things、Zed／Godot 工具流程 | 設計 EditorCommand、undo transaction 與保存；實測新使用者能否辨識選取、拖曳、Play／Stop 和錯誤 |
| M4 | Crafting Interpreters → Engineering a Compiler 選讀；Game Programming Patterns | 先做無 GUI 的 typed graph→IR→executor；加入錯誤 source map、指令預算、Delay 取消，再接圖編輯器 |
| M5 | Real-Time Collision Detection、Rapier、GEA 動畫／音訊／資產部分；完整引擎對照 | 完成角色移動、碰撞、鏡頭避障、開門 Blueprint、存檔與獨立遊戲包 |
| M6（觀念可提前） | Rust Atomics and Locks、DOD 進階、C++ Concurrency in Action、記憶體管理講座；Rayon／Tokio 原始碼選讀 | 先量測再優化；記錄共享狀態、同步與取消契約；比對同 workload 的分位數、記憶體和長時間穩定性 |

Rust 的所有權、借用、traits、錯誤處理與測試是全程必備。C++ 書籍用來理解引擎及硬體觀念；RitaEngine 的產品實作仍以 Rust／WGSL 為主。不要把書中的自製 allocator、lock-free 結構或排程器當作 M1 必做項，先使用標準庫與既有 Bevy 能力，待量測證明需求再評估。

## 書籍與講座完整對照

優先提供作者／出版社／官方線上版本，方便核對目錄、版本及勘誤。這次核對公開介紹與可讀目錄，未宣稱已逐頁閱讀使用者連結中的全部 PDF。

| 資料 | 建議研習焦點 | RitaEngine 對應 |
| --- | --- | --- |
| [Data-Oriented Design — Richard Fabian](https://www.dataorienteddesign.com/dodbook.pdf) | 從資料流、存取模式與轉換設計系統，再以量測驗證布局 | M1 ECS／render extraction；M6 locality、batching |
| [Game Engine Architecture — Jason Gregory](https://gameenginebook.com/) | 作為全域導覽，按目前階段選讀主迴圈、資產、渲染、動畫與除錯 | M1 架構、M5 遊戲系統、M6 工具與效能 |
| [Rust Atomics and Locks — Mara Bos](https://mara.nl/atomics/)；[使用者提供的中文翻譯](https://github.com/rustcc/Rust_Atomics_and_Locks) | Send／Sync、共享所有權、鎖、atomic memory ordering；先理解同步再寫自訂原語 | M0 loader 關閉回顧、M1 任務邊界、M6 併發 |
| [C++ Concurrency in Action — Anthony Williams](https://www.manning.com/books/c-plus-plus-concurrency-in-action-second-edition) | 對照執行緒、同步與併發演算法；將需求轉成 Rust 契約 | M6 進階對照，不要求引進 C++ runtime |
| [Modern Memory Management — 使用者提供的 Andrei Alexandrescu 影片](https://www.youtube.com/watch?v=LIb3L4vKZ7U) | 擬研習配置策略、生命週期與成本；此影片頁本次未能取得，講者／標題沿用使用者標示，尚待核對 | M6 記憶體量測後選讀；不據此新增 allocator |
| [Foundations of Game Engine Development Vol.1 — Mathematics，Eric Lengyel](https://foundationsofgameenginedev.com/) | 向量、矩陣、變換與幾何；每個概念配實際座標／投影測試 | M1 相機、階層、座標契約 |
| [Foundations of Game Engine Development Vol.2 — Rendering，Eric Lengyel](https://foundationsofgameenginedev.com/) | 將渲染數學對應到材質、深度與可檢查的 passes | M2 自訂 renderer |
| [3D Math Primer for Graphics and Game Development](https://gamemath.com/book/) | 座標系、旋轉、投影與幾何直覺；可作 FGED Vol.1 前導或交叉驗算 | M1 camera rigs、M3 gizmo、M5 碰撞 |
| [Real-Time Collision Detection — Christer Ericson](https://realtimecollisiondetection.net/books/rtcd/) | bounding volumes、primitive tests、空間索引與數值穩健性 | M3 picking 的幾何概念、M5 collision／raycast；不必自製整套物理引擎 |
| [Physically Based Rendering](https://www.pbr-book.org/) | 選讀幾何、色彩、光照和取樣，建立對近似誤差的理解 | M2 材質／取樣；多用途渲染保留其他路徑，離線 path tracer 留待有需求時評估 |
| [A Philosophy of Software Design — John Ousterhout](https://web.stanford.edu/~ouster/cgi-bin/aposd.php) | 模組邊界、資訊隱藏與降低介面複雜度 | M1 core／host／renderer 分離；M3 commands；全程文件 |
| [The Design of Everyday Things — Don Norman](https://jnd.org/books/the-design-of-everyday-things-revised-and-expanded-edition/) | 操作映射、可見回饋、錯誤恢復與可發現性 | M3 viewport 拖曳方向、選取／焦點、undo、保存與輸出狀態 |
| [Crafting Interpreters](https://craftinginterpreters.com/contents.html) | 執行語意、狀態、錯誤與 VM；圖表已有結構，不必先建文字語言 lexer／parser | M4 最小 typed IR 與 executor；可參照官方 [Scanning on Demand](https://craftinginterpreters.com/scanning-on-demand.html) 理解 compiler／VM 分工 |
| [Engineering a Compiler — Keith Cooper／Linda Torczon，第 2 版配套](https://shop.elsevier.com/books/book-companion/9780120884780) | 選讀 IR、控制流、資料流與最佳化的前提；先定義語意再追求最佳化 | M4 graph validation／IR／source map；SSA、JIT 或機器碼產生不列首版必要條件 |
| [Real-Time Rendering](https://www.realtimerendering.com/) | 渲染管線、光照、陰影、取樣與效能作為查閱參考 | M2 畫質決策、M6 性能 |
| [Game Programming Patterns](https://gameprogrammingpatterns.com/contents.html) | Command、State、Observer、事件佇列、資料區域性；以實際需求選用 | M1 輸入、M3 undo、M4 事件、M5 玩法；不與 ECS 機械式重複建層 |
| [BehaviorTree.CPP](https://github.com/BehaviorTree/BehaviorTree.CPP) | 專案文件／實作參考，觀察 blackboard、非同步行為及中止語意 | M4 latent／取消設計、未來 AI；行為樹與通用 Blueprint 執行圖有不同語意 |

使用者提供的綜合索引：[FUTA Books](https://soclibrary.futa.edu.ng/books/)（本次無法取得頁面）、[Game-Driven-Development](https://github.com/BuggerBag/Game-Driven-Development-)。其他 PDF 鏡像保留於原始需求；上表以可核對的作者／出版社頁作研習入口。線上目錄有些頁面本次直接擷取失敗，能取得的官方搜尋索引／章節頁僅用於主題對照，不推定整本內容已讀取。

## GitHub 原始碼閱讀地圖

這是閱讀清單，不代表把所有專案加入 Cargo 依賴。真正引入依賴時，另記錄版本、功能需求、平台與整合驗證。

| 專案 | 建議追蹤的問題 | 階段與採用邊界 |
| --- | --- | --- |
| [OP Nova](op-nova-review.md) | 從 CLI／MCP 追到交易、草稿與背景工作，再讀戰鬥重播與離屏取圖。比較「有解」、「可重播」與「實機通過」的證據 | M3 復原與固定 tick、M4 執行預算、M5 審核報告、M6 產物驗證。保留 Rust Blueprint，不綁定模型服務 |
| [Bevy](https://github.com/bevyengine/bevy) | component／query 存取、schedule、commands、reflection、asset loading、task ownership | M1 核心主線；維持已選 modular crates |
| [Flecs](https://github.com/SanderMertens/flecs) | 對照另一個 ECS 的 storage／query／relations，理解設計取捨 | M1／M6 參考；不增設第二個正式 ECS |
| [Rayon](https://github.com/rayon-rs/rayon) | CPU 資料平行、工作拆分與工作量門檻 | M5 cooker／M6 候選；先評估現有 Bevy task pools 能否滿足 |
| [Tokio](https://github.com/tokio-rs/tokio) | 非同步 I/O、取消及 runtime 邊界 | 未來工具／網路服務選讀；不用它取代 fixed tick，也不無條件嵌入另一個 runtime |
| [slotmap](https://github.com/orlp/slotmap) | 帶 generation 的 key、刪除後失效引用 | M1／M3 工具資料候選；不替代 Bevy Entity |
| [generational-arena](https://github.com/fitzgen/generational-arena) | handle generation 與 ABA 類問題 | 與 slotmap 比較擇需採用；持久 scene／graph ID 另定義 |
| [glam](https://github.com/bitshifter/glam-rs) | 向量、矩陣、四元數與 SIMD 實作 | M1 數學閱讀；產品優先經 bevy_math 的型別，避免不同版本重複型別 |
| [Rapier](https://github.com/dimforge/rapier) | step、collision queries、角色與 ECS transform 同步 | M5 物理候選，版本／跨平台／玩法驗證後再鎖定 |
| [Godot](https://github.com/godotengine/godot) | 場景保存、Inspector、資產及匯出使用流程 | M3／M5 參考；不照搬另一套 object model |
| [O3DE](https://github.com/o3de/o3de) | 大型引擎的模組、資產建置與平台分層 | M1／M5 對照；首版保持範圍可驗收 |
| [Learn WGPU](https://github.com/sotrh/learn-wgpu) | surface、buffer、texture、depth、camera 的最小實驗 | M1／M2 前導；範例 API 與本專案 lockfile 版本對照 |
| [wgpu](https://github.com/gfx-rs/wgpu) | limits／features、資源使用、surface／device 錯誤與 backend | M0～M2 正式 renderer 基礎；實際支援依本引擎 target 驗收 |
| [rend3](https://github.com/BVE-Reborn/rend3) | 可自訂 renderer 的資料與渲染組織 | M2 設計參考；上游頁目前標示 maintenance mode，不作 RitaEngine renderer 的必需依賴 |
| [Fyrox](https://github.com/FyroxEngine/Fyrox) | Rust 引擎的 scene、資產、動畫及工具協作 | M3／M5 端到端參考 |
| [Zed](https://github.com/zed-industries/zed) | GPUI 的 entity／view、focus、action、背景工作和 UI 更新 | M3 編輯器；以本專案固定 GPUI 版本原始碼為可用 API 依據 |
| [BehaviorTree.CPP](https://github.com/BehaviorTree/BehaviorTree.CPP) | ports、blackboard、行為狀態與 halt | M4／未來 AI 參考；Rust Native Blueprint 仍有自己的 registry、IR 和 executor |

## 遊戲視覺研究

以下是**建議觀察與重現的畫面問題**，不據遊戲外觀反推它們的未公開 renderer 實作。M2 仍先交付既定兩套 PixelProfile；這份清單不額外承諾四種完整遊戲風格。

| 參考 | 觀察清單 | RitaEngine 的小型驗證場景 |
| --- | --- | --- |
| [SIGNALIS](https://rose-engine.org/signalis/) | 暗部辨識、空間遮擋、低解析度輪廓、鏡頭與互動提示 | Retro Horror 房間：人物經過柱後仍能判讀位置，切鏡不遺失操作上下文 |
| [REPLACED](https://www.sadcat.studio/) | 側視構圖、角色動作、前後景層次、亮暗對比與氣氛 | Side rig 街景：角色通過前景遮擋物，輪廓與動作仍可讀 |
| [The Last Night](https://oddtales.net/) | 都市場景分層、鏡頭位移時的視差、光色與像素比例 | 多深度平面的巷道：平移／旋轉路徑中比較 aliasing 與前後景比例 |
| [OCTOPATH TRAVELER](https://www.jp.square-enix.com/octopathtraveler/) | sprite 與立體背景的視覺整合、地面接觸、景深和小景構圖 | Pixel Diorama 材質／構圖研究；若需 sprite billboard，另提具體功能項及驗收 |
| t3ssel8r（原有方向） | 3D 像素物件在相機移動／旋轉下的穩定性與風格化光影 | 既定 camera path、陰影、細線與物件接縫比較，不推定影片內部技術 |

每次研究保存：目標問題、來源連結／時間點、自己的場景與參數、預期／實際結果、相關函式文件、量測及取捨。不同作品可分別參考構圖、光影或交互；共同 renderer 要提供明確可組合的能力，不把所有效果預設疊在一起。
