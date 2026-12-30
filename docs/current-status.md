# 目前完成度與下一階段工作

更新：2026-12-27。詳細項目以 [M0～M6 計畫](roadmap.md) 的 106 個固定 ID 為準；這份文件說明現在能做什麼、下一步會增加什麼。

M1-14 已完成 Windows x64／WOW64 的[可攜引用與儲存驗收](validation/M1.md#第十三批可攜資料與儲存)。兩種 ABI 各通過 56 項無視窗測試。M1-15 行動 host 與 M1-16 完整跨平台建置尚未結案。兩扇門案例的模板覆寫與共同編輯交易從 M3 開始。

M1 所有未完成項目暫緩，保留既有結果。M1-16 本機桌面部分已完成[第十四批驗收](validation/M1.md#第十四批桌面跨目標建置與測試)。Windows 兩 ABI 各通過 57 項測試，x64 Vulkan／DX12、WOW64 Vulkan 可呈現。WOW64 DX12 仍回報 0x80070057，已排除後續事件 panic。Linux x64 與 macOS 雙架構通過交叉編譯檢查及函式庫建置，Apple Silicon 使用 portable-check。原生連結、測試與遠端 CI 待確認。

**M2-01 至 M2-11 已完成 Windows x64 驗收。** GPUI 和 Player 都可按 P 切換 Pixel／3D，G 切換 320×180／640×360。兩種後端通過逐像素合成測試。[固定 Pass 契約](code/passes.md)與四張場景附件已接入，Vulkan／DX12 通過幀失效與尺寸重建測試。材質支援最近鄰或線性取樣、選用 mip 鏈及 unlit，雙後端通過 SDR 像素驗證。場景 profile 可保存方向光、環境光和 2～8 階 ramp，原始預覽保留連續光照。主光源陰影支援固定世界範圍、深度偏移和硬邊／柔邊。Pixel 支援 1～4 像素輪廓、材質開關與正交／透視視距比較。2026-12-23 完成正交 Pixel 的投影格線對齊、補邊與當幀位移補償。Station 地板採用近景最近鄰與縮小線性過濾。雙投影環繞及透視圖板測試通過，遠景棋盤與細線平均幀差較無 mip 最近鄰降低 88.5% 和 78.1%。Cutout、排序透明和帶幀號的單點拾取已通過雙後端驗收，透明表面可點穿。按 **T** 可切換原場景、Pixel Diorama 和 Retro Horror。兩份預設共用 Grading 管線，固定畫面在 Vulkan 與 DX12 一致。GPUI 按 **F5** 可整批換版風格、材質、PNG 和四份 WGSL，失敗保留上一版。

**M2-12 已建立 Windows x64 基準，60 FPS 預算未通過。** [Station 八組畫面](https://github.com/TheWickeDev/RitaEngine/blob/dd0ed711d50f2c094753b6b4322de7513ee19e88/docs/validation/evidence/m2-12/comparison.mp4) 已在 Vulkan 與 DX12 逐幀比較。首要 Vulkan 每宿主各三輪，Player 幀間隔 p95 為 17.72～18.06 ms，GPUI 為 37.61～39.16 ms。保留原門檻與尖峰，列入 M6 效能追蹤。

**[M2-13 Backend 與 capability](validation/M2.md#第十三批-m2-13-backend-與-capability) 已完成 Windows x64 驗收。** Vulkan／DX12 均通過格式與上限協商、無時間戳繪製、原生 surface 重建及舊世代隔離，M2-12 的 64 張參考圖可重現。五個桌面 target 通過編譯檢查。Android／iOS ARM64 已交叉建置渲染程式庫 rlib，Metal 與行動裝置仍待實測。

**[M2-14 桌面／mobile 像素品質](validation/M2.md#第十四批-m2-14-桌面mobile-像素品質) 已完成本機畫質比對，跨平台驗收仍開放。** Windows x64 Vulkan／DX12 與 WOW64 Vulkan 各通過 Station 32 個取景、7 種版面。安全區與 2× Retina 均為模擬。已固定 [TargetProfile v1](platforms.md#m2-14-targetprofile-v1)，WOW64 Vulkan 的 x86-60 三輪記憶體和 p99 合格，幀間隔 p95 為 17.58～17.63 ms，超過 16.67 ms。WOW64 DX12 建立管線失敗。Linux、macOS、Android、iOS 待實機比對。

**[M2-15 平台 shader／texture 變體](validation/M2.md#第十五批-m2-15-平台-shadertexture-變體) 已完成本機驗收。** 七個 target 產出 18 個獨立鍵。Windows x64 Vulkan／DX12 和 WOW64 Vulkan 通過離線 WGSL 與開發版逐像素比對、BC1 取樣和 RGBA8 回退。WOW64 DX12 仍未通過，Metal 和行動裝置待實測。M2-12／14 的效能與實機缺口保留，M2 尚未整體結案。[操作指南](demo-guide.md) · [實測與限制](validation/M2.md)

**[M3-01 專案與 Editor Shell](validation/M3.md) 已完成 Windows x64 驗收。** 獨立 `rita_editor` 可開啟和重載 .rita，讀取專案設定與相對資產鍵，提供 Hierarchy、Inspector、Assets、Viewport、Console 五個固定面板。Vulkan／DX12 已驗證靜態 Pixel／3D 預覽、尺寸變更及失敗保留。選取與設定切換只存在工作階段。 [開啟範例](demo-guide.md#m3-01-專案與-editor-shell) · [視窗實照](validation/evidence/m3-01/station.jpg)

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

### M3-12 起的開發順序

[OP Nova 研究](op-nova-review.md)已轉入[里程碑第 1.6 節](roadmap.md#nova-plan)與[架構契約](architecture.md#nova-contracts)。M3-08 已實作工作階段歷史，M3-09 已驗證模型工作失序與完整發布，M3-10 已驗證模板換版與拒絕過期請求。M3-07／08 的離屏手勢測試未涵蓋原生操作或遊戲重播。

1. **M3-12**　保存可靠性與整合流程，串起編輯、復原、保存、重開、試玩和停止，驗證外部修改及寫入中斷。
2. **M3-13～15**　可核對的建置回執與裝機預覽。
3. **M4～M6**　先驗證 Blueprint 執行預算與首個重播差異，再以 Pixel Room 兩扇門產生可離線審核的玩法紀錄，最後核對每個候選包的實機證據。

## M1 執行核心與平台服務

Windows 開發 Player 已可由 `cargo run --locked -p rita_player -- vulkan 320` 啟動。六個引擎 crates 共用同一個房間、固定更新與相機抽取流程。M1-01 的依賴隔離、M1-02 的啟停及錯誤釋放已有測試。M1-13 的桌面替換邊界已接通。Player 用 PlatformServices 讀取執行檔內的房間，遊戲可查詢 Capabilities，headless 測試能用替身更換內容與驗證取消。GPUI 與檔案驗證維持開發目錄來源。本機 x64 Vulkan 的 surface 取得曾等候約 103 ms，底層原因待查；同機 x64 DX12 的影格間隔中位數約 17 ms。[驗收紀錄](validation/M1.md)

M1-03 已完成。模擬固定為 60 Hz，每幀最多追趕六步，支援暫停、單步及三種倍率。測試將相同總時間分成 30、60、144 次畫面更新，三者都得到 60 個 tick。GPUI 與獨立 Player 共用這套時鐘，Orbit 相機在兩次固定更新之間插值。[實測紀錄](validation/M1.md#第三批模擬時鐘)

M1-04 已完成。GPUI 與獨立 Player 共用方向鍵、左鍵拖曳、E 互動及 C 切換視角。固定更新按順序交付按下／放開，長幀只交付一次，失焦即清除動作。展示提供 Orbit 與俯視，可從狀態讀出互動次數。[實測紀錄](validation/M1.md#第四批固定更新輸入)

M1-05 已完成。每個 World 可用穩定 ID 查找場景實體。改掛會驗證父子循環並保留本地 Transform，刪除父節點會清除整棵子樹。展示房間已使用 GUID 解析資產，內建場景型別可透過持久 TypeKey 查詢。[實測紀錄](validation/M1.md#第五批場景階層與穩定識別)

M1-06 已完成。六個房間物件以 v1 場景檔與材質庫建立，共用程序化立方體，地板含 PNG。兩個 host 都會回報場景建立數與診斷數。[實測紀錄](validation/M1.md#第六批-cpu-資產與場景載入)

M1-07 已完成。GPUI 與 Player 從同一份 RenderFrame 畫出可載入的場景，按 E 可以升降橘色箱子。啟動器預覽顯示 GPU 上的物件、網格、材質和貼圖數量。[實測紀錄](validation/M1.md#第七批場景抽取與-gpu-快取)

M1-08 已完成。預覽右上方可切換材質光照、世界座標、法線及深度，頂部顯示本幀繪製與剔除數。獨立 Player 與預覽都可按 V。[實測紀錄](validation/M1.md#第八批視錐剔除與除錯檢視)

M1-09 已完成。上方工具列可選五種鏡位，支援兩種投影、縮放及近遠裁切。第一及第三人稱跟隨橘箱，按 E 可觀察效果。[操作指南](demo-guide.md#五種相機與鏡頭控制) · [實測紀錄](validation/M1.md#第九批五種相機與投影)

M1-10 已完成。預覽與 Player 皆可用 WASD 控制橘箱，按 M 切換 XZ、XY、斜面與自由 3D。預覽顯示即時局部座標。[操作指南](demo-guide.md#移動玩家與切換平面) · [驗收紀錄](validation/M1.md#第十批平面移動與模式切換)

M1-11 已完成。預設 Station 站房包含 45° 斜坡、架高走廊、門和近遠標記。可移動的機器人由 41 個零件組成。按 B 切換 Station、Ramp、Pilot、Classic，保留玩家與互動狀態。[操作與設定](demo-guide.md#四個測試情境) · [驗收紀錄](validation/M1.md#第十一批站房幾何與測試情境)

## M0 完成度

原始 Windows x64 技術接合範圍 **M0-01～11 已完成驗收**；擴大多平台遊戲輸出範圍後，共 15 項，其中 11 項原型驗證、1 項平台規劃已完成。M0-13／15 部分完成，M0-14 依使用者指示暫緩。以完整項目數計仍是 12/15；各項工時、難度不同，不能換算成整個引擎的完成百分比。擴充後的 M0 尚未全部結案。

2026-10-22 新進展：已拆出不含 GPUI 的 Player feature、安裝 i686 標準庫、成功建置 32 位元 Player，並在 Windows x64／WOW64 完成 Vulkan 320／640 讀回與真實視窗驗證。DX12 pipeline 失敗仍保留；原生 32-bit OS 與其他平台未測，見 [x86 可行性報告](validation/M0-windows-x86.md)。

| 已完成的部分 | 實際成果與邊界 |
| --- | --- |
| 開發環境與版本 | Rust／Cargo、MSVC、SDK、Git／GitHub CLI；九個 Bevy 模組、wgpu、GPUI 固定版本；私人儲存庫及基本 Windows CI。近期原型與文件仍為本機工作樹變更。 |
| 執行核心接合 | host 驅動 Bevy App、60 Hz fixed tick、鍵盤轉接與失焦清除；反射、Transform、task pool 有 smoke check。這條路徑在 M1 移入 rita_core 與 rita_demo。 |
| 資產流程 | `.room` 非同步載入、錯誤回報與載入途中關閉；此檔提供 orbit 速度與啟動情境，幾何由 pixel.scene 提供。 |
| 實際 3D 畫面 | 六個 cube instances、深度測試、透視攝影機、320×180／640×360、nearest 放大；Vulkan／DX12 的既有 Windows GPU 驗證通過。 |
| GPUI 接合與啟動器 | 真正嵌入 viewport、拖曳與鍵盤、暫停自動旋轉；雙擊啟動器會增量建置。畫面透過非同步 CPU image bridge 傳入 GPUI。 |
| 生命週期與文件 | 原型兩種 host 各 20 次啟閉、resize／最小化還原、量測、逐檔逐函式說明；見 [M0 歷史驗收](validation/M0.md) 與 [啟動器驗證](validation/launcher.md)。 |
| 遊戲輸出規劃 M0-12 | Windows Editor 與多平台 Player 分離，並預留主機 adapter；目前是 [設計與驗收矩陣](platforms.md)，未等同其他平台實測。 |

| M0 剩餘項目 | 接下來的實際工作 | 結案證據 |
| --- | --- | --- |
| M0-15 工具與設備基線 | Windows／x86 基線已保存；Mac、Android SDK／NDK、Linux runner 與參考設備確認暫緩 | 後續補各 target 最低 OS／GPU、builder／設備與工具版本 |
| M0-13 桌面／x86 可行性 | 無 GPUI 的 i686 Vulkan 最小鏈通過；x86 DX12、原生 32-bit OS、macOS／Linux 仍待 | DX12 問題分析／修復證據；其他平台 build／link、實際畫面和關閉結果 |
| M0-14 行動 host | 依使用者指示暫緩，仍需 iOS／Android touch、surface、suspend／resume 與安裝包 | SDK 建置記錄和 ARM64 真機結果；模擬器結果另列 |

目前還不能在面板內建立／保存場景、匯入模型、編輯 Blueprint 或匯出正式遊戲。現有 room 是 M0 接合測試資料，正式內容製作功能從 M1／M3 逐步建立。

2026-10-22 已修正水平拖曳方向，加入四個視角的左右投影回歸測試，並完成 GPUI 真實拖曳檢查；見 [修正驗證](validation/mouse-drag.md)。

2026-10-23 增加 viewport 的 **3D preview／Pixel** 按鈕與 **P** 快捷鍵；原始預覽會以較高解析度重畫同一場景，保留鏡頭及暫停狀態。當時 CPU bridge 暫限 1280×720，M2-01 已改為最高 3840×2160，尚非 M2 完整材質／光照／像素風格管線，見 [操作](demo-guide.md) 與 [預覽驗證](validation/viewport-preview.md)。此項改善不改變上述 M0 跨平台待辦狀態。

## M1～M6 的交付順序

| 階段 | 要完成的核心工作 | 使用者會得到的成果 | 驗收重點 |
| --- | --- | --- | --- |
| M1 執行核心／多視角（16 項） | 拆分 core、platform、renderer 契約、wgpu backend、player、demo；時間／輸入 actions、階層及穩定 ID、Mesh／Texture／Material、場景載入、render extraction；五種 CameraRig、平面約束；portable data 與各 host | 房間從 shader 常數改為可載入的實體與資產；同一 3D 場景可切俯視、側視、Orbit、第一／第三人稱 | 狀態不因切鏡丟失；輸入不漏按／重複；headless 可測；Player 不依賴 Editor；各 target 分別 build／run |
| M2 多用途渲染（15 項） | 共用渲染契約，預設以像素化與風格化 3D 驗證低解析度 passes、材質與色彩空間、光照、陰影、輪廓、透明／cutout、正交 snap、自由旋轉品質、PixelProfile、shader 換版；backend capability 和平台資產變體 | 可調整並保存 Pixel Diorama／Retro Horror 兩套風格；建立畫質及效能基準 | 固定鏡頭路徑比較閃爍、陰影、遮擋與輪廓；桌面／mobile 有各自預算；不承諾任意旋轉完全零抖動 |
| M3 GPUI 場景編輯（15 項） | 專案、scene schema、EditorCommand／Snapshot、Hierarchy、Inspector、選取與 gizmo、undo／redo、靜態 glTF、prefab、Play／Stop／Pause／Step；BuildProfile、builder 與裝置預覽 | 在 Windows 編輯器內建立、移動、改色、保存場景，再選擇遊戲輸出平台 | 編輯→復原→存檔→重開→Play→Stop；過期交易拒絕、Play 重播不污染作者資料；Apple 輸出交由合適的 Mac builder |
| M4 Rust Native Blueprint（15 項） | Rust node registry、typed pins、graph schema、靜態驗證、IR／source map、executor、事件／Delay／取消、圖編輯器、斷點、熱更新；平台能力與跨 ABI 語意 | 新增 Rust 節點後出現在可視化介面；以圖表控制開門、切鏡、事件；可逐節點除錯 | 錯誤指向 node／pin；超預算與刪除目標受控；Editor／Player 逐 tick 比對可定位首個差異；首版 Rust 變更重編譯，無必須 JIT／AOT 的前提 |
| M5 可玩內容／打包（16 項） | 物理、角色控制、相機避障、骨架動畫、音效、HUD、遊戲存檔；完整 Pixel Room；資產 cooking、桌面／mobile 封裝與平台服務 | 可探索、拿鑰匙、開門、切鏡、到終點並存讀檔的獨立遊戲 | 保留關鍵畫面與操作報告，乾淨環境安裝，無 Editor／Rust 工具也能遊玩；觸控／手把、背景恢復和 sandbox 存檔通過 |
| M6 穩定化／Alpha（14 項） | frame-time 儀表與熱點優化、長時間和失敗恢復、格式遷移、CI、文件、相容性矩陣與候選包 | 從指定版本可重現產出 RitaEngine 0.1 Alpha 與各已驗收 Player | 60 分鐘運作、100 次相關循環、x86／mobile 分別驗證；候選包可追溯至建置和重播結果，只對實測組合標示支援 |

PlayStation／Xbox／Switch 保留 renderer、host、平台服務與 cooker 替換邊界；真正接入依 [C0～C3 計畫](platforms.md)，需各自 SDK、開發機及平台驗收，未包含在目前已完成的 M0 內。

## 最近的實作批次

1. Windows／i686 最小可行性已有證據；其餘 M0 跨平台工作依使用者指示暫緩。可沿用 Windows 已通過的範圍開始 M1，同時保留 x86 DX12 與其他平台的待辦，不宣稱完整 M0 已結案。
2. M1-01／02 的核心組裝與 M1-13 的事件、渲染及唯讀平台服務已落地。M1-14 另提供可寫使用者槽位，完整遊戲進度存讀移交 M5-08。
3. M1-03 的時間控制、M1-04 的固定 tick 輸入，以及 M1-05 的穩定識別與階層已完成。
4. M1-06 已完成 CPU 資產與基本場景載入。M1-07 已把 ECS 物件、材質與資產版本接入 GPU 快取及網格繪製。M1-08 已完成視錐剔除與除錯檢視。
5. M1-09、M1-10 已完成五種鏡位、平面移動約束與模式切換。M1-11 的站房與多情境已就緒。M1-12 已完成[核心回歸與獨立 Player 啟停驗證](validation/M1.md#第十二批執行核心回歸)。M1-15 和 M1-16 的剩餘驗收暫緩。

每批次同步維護來源註解、逐函式說明、架構／流程與驗證證據。研習主題可跟著實作走，見 [研習與實作對照](study-plan.md)；不必等整份書單讀完才繼續開發。
