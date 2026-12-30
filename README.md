# RitaEngine

以完整 3D 世界為基礎，具備多用途渲染架構的遊戲引擎。像素化與風格化 3D 是預設開發和驗收基準，專案可依需要選擇其他渲染方式。

技術方向：**Rust + Bevy Modular Core + Custom wgpu Renderer + GPUI Editor + Rust Native Blueprint**。

**[M3-11 Play／Stop／Pause／Step](docs/validation/M3.md#m3-11-play)** 已通過 Windows x64 無視窗與 Vulkan／DX12 離屏驗收。可在獨立 World 試玩未儲存的編輯，暫停後逐步推進，停止時保留原稿。另提供無視窗回放比對。[操作](docs/demo-guide.md#m3-11-play) · [流程](docs/code/README.md#m3-11-play)

**[M3-10 最小 Prefab](docs/validation/M3.md#m3-10-最小-prefab)** 已通過 Windows x64 無視窗與 Vulkan／DX12 離屏驗收。可將 Gate 加入 Station，覆寫、重設或更新來源，並另存已核對的執行場景。[操作](docs/demo-guide.md#m3-10-最小-prefab) · [流程](docs/code/README.md#m3-10-最小-prefab)

**[M3-09 Assets 與靜態 glTF 匯入](docs/validation/M3.md#m3-09-assets-與靜態-gltf-匯入)** 已通過 Windows x64 無視窗與 Vulkan／DX12 離屏驗收。支援 glTF／GLB 靜態模型的瀏覽、指派、重新連結、版本替換與場景復原。[範例與限制](docs/demo-guide.md#m3-09-assets-與靜態-gltf-匯入) · [流程](docs/code/README.md#m3-09-assets-與靜態-gltf-匯入)

**[M3-08 Undo／Redo](docs/validation/M3.md#m3-08-undoredo)** 已通過 Windows x64 無視窗與離屏驗收。Ctrl+Z 復原，Ctrl+Y 或 Ctrl+Shift+Z 重做。支援整批交易、子樹引用、拖曳及 CLI 記憶體工作階段。[操作指南](docs/demo-guide.md#m3-08-undoredo) · [流程](docs/code/README.md#m3-08-undoredo)

**[M3-07 Transform gizmos](docs/validation/M3.md#m3-07-transform-gizmos)** 已通過 Windows x64 Vulkan／DX12 離屏驗收。選取節點後以 W／E／R 移動、旋轉、縮放，L 切換 Local／World，S 切換吸附。拖曳預覽子樹，放開提交一次，Esc 取消。[操作與預覽圖](docs/demo-guide.md#m3-07-transform-gizmos) · [無視窗測試](docs/development.md#無視窗驗證-viewport)

**[M3-06 Viewport 操作與 picking](docs/validation/M3.md#m3-06-viewport-操作與-picking)** 已通過 Windows x64 Vulkan／DX12 離屏驗收。中鍵平移、右鍵環繞、滾輪縮放，左鍵點選可見物件。Home 回到場景鏡頭。[操作](docs/demo-guide.md#m3-06-viewport-操作與-picking) · [無視窗測試](docs/development.md#無視窗驗證-viewport)

**[M3-05 反射式 Inspector](docs/validation/M3.md#m3-05-反射式-inspector)** 已通過 Windows x64 驗收。可編輯節點變換、相機、共享材質與已註冊元件。從 [Gate 表單範例](docs/demo-guide.md#m3-05-反射式-inspector)體驗鍵盤輸入、色票和透視切換。請用 Save copy 保存。

**[M3-04 Hierarchy](docs/validation/M3.md#m3-04-hierarchy)** 已通過 Windows x64 驗收。可選取、建立、複製、刪除子樹，並在換父時保留世界或局部變換。從 [Gate 操作範例](docs/demo-guide.md#m3-04-hierarchy)開始，重載前請按 Save copy。

**[M3-03 EditorCommand 與 Snapshot](docs/validation/M3.md#m3-03-editorcommand-與-snapshot)** 已完成 Windows x64 驗收。Inspector 可沿三軸微調位置並另存複本。命令列可讀取快照、預覽差異和批次提交。關閉或重載前請先按 Save copy。[Gate 操作與交易範例](docs/demo-guide.md#m3-03-快照與批次修改)

**[M3-02 場景 schema 與穩定引用](docs/validation/M3.md#m3-02-場景-schema-與穩定引用)** 已完成 Windows x64 驗收。Editor 可開啟 v1／v2、從原稿重建 Edit World，並透過命令列修復引用與另存新檔。[Gate 單根模板](crates/rita_demo/Gate.rita) · [操作指南](docs/demo-guide.md#m3-02-場景遷移與引用修復)

**[M3-01 專案與 Editor Shell](docs/validation/M3.md)** 已在 Windows x64 驗證。從專案根目錄執行 `.\Start-RitaEngine.cmd -Mode studio` 可開啟 Station 五面板工作區。支援讀取、切換專案和 Pixel／3D 預覽。[操作指南](docs/demo-guide.md#m3-01-專案與-editor-shell) · [實際視窗](docs/validation/evidence/m3-01/station.jpg)

目前具備開發工具、環境驗證及 M0 技術接合原型：非同步資產、實際 wgpu 3D 視窗和 GPUI 嵌入 viewport。M1 已拆出六個引擎 crates。Windows 開發 Player 和 GPUI 預覽共用 Pixel Room。核心明確納入 `bevy_time` 與 `bevy_input`。

**跨平台目標是產出多平台遊戲**：使用 Windows x64 編輯器，輸出 Windows x64／x86、macOS、Linux、iOS、Android Player；保留 PlayStation／Xbox／Switch 移植空間。完整 Editor 移植到其他 OS 不列為本次必要範圍。目前已有 Windows x64 原型，以及 x86 Player 在 WOW64／Vulkan 下的最小驗證；其他平台仍待實測。

## 產品目標

- 同一個 3D 場景支援自由旋轉，以及俯視、側視、2D 平面玩法、第一人稱與第三人稱模式。
- 以 Top-Down／Side 2.5D 為主要創作流程，同時維持完整的空間、深度與遮擋關係。
- 渲染方向保持開放。共用場景、相機、材質和深度資料，分開選擇渲染解析度、光照及後處理。
- 預設以低解析度像素化與風格化 3D 驗證穩定性、光影、輪廓與調色，保留原始解析度的 3D 預覽。
- 透過 GPUI 編輯場景、資產、元件屬性與 Blueprint。
- 讓 Rust 開發者註冊可視化節點，讓內容創作者以型別化圖表組合遊戲行為。

t3ssel8r 與《SIGNALIS》是預設風格的視覺參考；RitaEngine 的實作以自己的渲染規格與測試場景驗收。

## 文件

| 文件 | 內容 |
| --- | --- |
| [架構設計](docs/architecture.md) | 模組責任、執行流程、攝影機、渲染器、GPUI 整合、Blueprint 與資產契約 |
| [Acacia 架構研究](docs/acacia-review.md) | 原始碼依據、採用與延後的設計、Pixel Room 驗收案例 |
| [OP Nova 架構研究](docs/op-nova-review.md) | 草稿與復原、無視窗試玩、玩法驗證、離屏審核和建置回執的[分階段計畫](docs/roadmap.md#nova-plan) |
| [M0～M6 實作計畫](docs/roadmap.md) | 106 項工作、各階段交付物與跨平台遊戲輸出驗收 |
| [目前完成度與下一步](docs/current-status.md) | M0 已完成／待驗證範圍、M1～M6 成果與最近實作批次 |
| [展示空間修改指南](docs/demo-guide.md) | 房間位置／尺寸／顏色、相機、拖曳方向與重新建置 |
| [研習與實作對照](docs/study-plan.md) | 書籍、GitHub、遊戲參考對應里程碑與練習 |
| [跨平台遊戲與主機計畫](docs/platforms.md) | Player targets、builder／SDK、手機生命週期、x86 相容性及主機 C0～C3 路線 |
| [開發環境](docs/development.md) | 已安裝工具、PowerShell 開發環境、驗證命令與 GitHub 設定 |
| [逐檔／逐函式說明](docs/code/README.md) | 程式責任、每個函式的契約、呼叫關係、所有權與實際流程 |
| [M0 驗收紀錄](docs/validation/M0.md) | 實際命令、環境、畫面、效能與已知限制 |
| [M0 Windows x86 驗證](docs/validation/M0-windows-x86.md) | 無 GPUI 的 32 位元 Player、Vulkan 通過、DX12 失敗與工具基線 |
| [M1 核心與平台服務驗收](docs/validation/M1.md) | 執行核心、渲染契約、獨立 Player 與平台驗證範圍 |
| [M2 像素渲染驗收](docs/validation/M2.md) | 低解析度、整數倍率、縮圖、兩後端逐像素比對與操作 |

## 開始開發

```powershell
. .\scripts\dev-shell.ps1
cargo run --locked -p rita-env-check
```

驗證 wgpu GPU 初始化與 GPUI 依賴建置：

```powershell
cargo run --locked -p rita-env-check --all-features
```

此驗證程式不包含遊戲視窗或 GPUI viewport 整合。

## 啟動獨立 Player

在專案根目錄的 PowerShell 執行以下命令。B 切換站房全景、坡道、角色特寫與經典房間。WASD 移動玩家，M 切換移動模式，H 返回起點。方向鍵或左鍵拖曳旋轉，E 升降玩家，C 切換 Orbit／俯視，R 巡覽五種相機，O 切換投影，Z／X 縮放，L 切換裁切範圍，F 重設鏡頭。Space 切換自動旋轉，Escape 關閉。Player 與 GPUI 預覽都可用 K 暫停或繼續模擬、N 在暫停時前進一個 tick、主鍵盤 1／2／3 切換 0.5／1／2 倍速。獨立 Player 隨執行檔攜帶 Pixel Room。修改 `crates/rita_demo/assets/valid.room` 後重新建置 Player 即可套用。GPUI 預覽會在啟動時讀取該檔案。

```powershell
. .\scripts\dev-shell.ps1
cargo run --locked -p rita_player -- vulkan 320
```

## 啟動 GPUI 預覽與 M0 工具

在檔案總管雙擊專案根目錄的 **[Start-RitaEngine.cmd](Start-RitaEngine.cmd)**，即可自動載入開發環境、增量建置並開啟 GPUI 預覽。首次建置可能較久；成功啟動後拖曳 viewport 旋轉，按 Q 或關閉視窗退出。若啟動失敗，console 會保留錯誤訊息。

GPUI 左側的 **3D preview／Pixel** 可比較像素化前後，也可按 **P** 切換；Station 起始時保持固定視角，可按 Space 啟動自轉。詳見 [預覽操作](docs/demo-guide.md#查看-pixel-render-前的場景)。

預設使用 Vulkan、320×180。也可在 PowerShell 指定另一種模式：

```powershell
.\Start-RitaEngine.cmd -Mode window -Backend dx12 -Width 640
```

這是目前開發版本的啟動器，需要已安裝的 Rust／MSVC 工具。以下是手動建置與執行方式：

```powershell
cargo build --locked -p rita-m0 --all-features
.\target\debug\rita-m0.exe assets
.\target\debug\rita-m0.exe window vulkan 320
.\target\debug\rita-m0.exe editor vulkan 320
```

視窗分別啟動，關閉前一個再執行下一個。320 可改 640，vulkan 可改 dx12。GPUI 內拖曳 viewport 或按方向鍵旋轉，Space 切換自動旋轉，Escape 釋放焦點，Q 關閉。

```powershell
cargo test --locked -p rita-m0 --all-features
python scripts/check-docs.py
```

每支自有程式與每個具名函式均需同步更新說明，規則見 [AGENTS.md](AGENTS.md)。

## 目前進度

M1 未完成項目維持暫緩。2026-12-23，M2-01 至 M2-11 通過 Windows x64 本機驗收。M2-12 已建立 [Station 八組畫面與效能基準](docs/validation/M2.md#第十二批-m2-12-視覺與效能基準)，[30 秒同步影片](docs/validation/evidence/m2-12/comparison.mp4) 可比較兩種風格、解析度及投影。Vulkan 的 Player 與 GPUI 幀間隔均未達 60 FPS 預算。

[M2-13 後端能力與呈現世代](docs/validation/M2.md#第十三批-m2-13-backend-與-capability) 在 Windows x64 的 Vulkan 和 DX12 已驗證。可查看 [裝置能力報告](docs/validation/evidence/m2-13-windows.json) 或依[指南](docs/demo-guide.md#m2-13-查看後端能力並重建-surface)重跑。Metal 和行動目標尚未實機驗證。

[M2-14 桌面／mobile 像素品質](docs/validation/M2.md#第十四批-m2-14-桌面mobile-像素品質) 在 Windows x64 Vulkan／DX12 和 WOW64 Vulkan 各驗證 224 個畫面。可依[指南](docs/demo-guide.md#m2-14-安全區與目標設定)預覽安全區和 30／60 FPS 設定。WOW64 Vulkan 三輪 60 FPS 測試的 p95 均超標，WOW64 DX12 無法建立管線。行動版面使用桌面模擬，尚無手機效能結論。

[M2-15 平台 shader／texture 變體](docs/validation/M2.md#第十五批-m2-15-平台-shadertexture-變體) 已接入 Player 建置。七個目標共驗證 18 個快取鍵，x64 Vulkan／DX12 和 WOW64 Vulkan 通過離線 WGSL、RGBA8 回退與 BC1 取樣測試。WOW64 DX12 仍無法建立管線。[烘製指南](docs/demo-guide.md#m2-15-烘製平台變體) · [目標與限制](docs/platforms.md#m2-15-渲染資產)

已加入 [Pass 契約](docs/code/passes.md)與顏色、深度、世界法線、物件 ID 四張場景附件。正交 Pixel 已啟用平移補償，見 [Station 實測圖](docs/validation/evidence/m2-07-960.png)。示範場景已啟用主光源柔邊陰影和 [1 像素輪廓](docs/validation/evidence/m2-06-1.png)。按 **T** 依序切換 [Pixel Diorama](docs/validation/evidence/m2-10-diorama.png)、[Retro Horror](docs/validation/evidence/m2-10-horror.png) 和原場景。GPUI 按 **F5** 重新載入渲染設定、材質、PNG 和 Shader，失敗保留上一版。已支援 Cutout、排序透明與當幀單點拾取資料。Station 地板保留最近鄰放大，縮小時線性混合 mip，見[透視環繞圖](docs/validation/evidence/m2-08-vulkan-Perspective.png)。GPUI 和 Player 按 **P** 切換 Pixel／原始 3D，**G** 切換 320×180／640×360。按 **K** 暫停可比較示範場景的四階與連續光照。[操作與留邊說明](docs/demo-guide.md) · [驗收](docs/validation/M2.md)

原 M0-01～11 已完成 Windows x64 原型驗收。多平台遊戲輸出追加 M0-12～15，規劃已寫入，其他平台實測仍待辦；M1 已建立共用核心、renderer 契約與桌面 Player，其餘 host 依各自的建置與裝置驗收推進。既有 M0 結果不代表已具備跨平台匯出能力。

2026-10-22：M0-13／15 部分完成，x86 Player 已建置並通過 WOW64／Vulkan GPU 與視窗驗證，DX12 尚未通過；其他平台設備／實測依使用者指示暫緩。開啟 x86 最小預覽的命令見上述專項報告；根目錄啟動器仍開啟 x64 GPUI 預覽。

2026-10-23：GPUI viewport 增加原始 3D／Pixel 切換，以同場景、同相機比較不同解析度的真正渲染結果，見 [驗證紀錄](docs/validation/viewport-preview.md)。

2026-12-05 完成 M1-03 模擬時鐘。兩個桌面 host 共用暫停、單步及倍率控制，固定排程與呈現插值已通過測試。[第三批驗收](docs/validation/M1.md#第三批模擬時鐘)

2026-12-05 完成 M1-04 鍵鼠輸入。兩個桌面 host 共用固定更新的動作佇列，並能在 Orbit 和俯視之間切換。[第四批驗收](docs/validation/M1.md#第四批固定更新輸入)

2026-12-05 完成 M1-05 場景階層與識別。核心已支援用穩定 ID 操作實體，展示房間以 GUID 解析來源鍵。[第五批驗收](docs/validation/M1.md#第五批場景階層與穩定識別)

2026-12-14 完成 M1-06 CPU 資產及場景載入。狀態列的 `scene 6 | issues 0` 表示六個場景實體和依賴已載入。[場景格式](docs/code/scene-asset.md) · [第六批驗收](docs/validation/M1.md#第六批-cpu-資產與場景載入)

2026-12-14 完成 M1-07。雙擊 Start-RitaEngine.cmd 可查看場景檔繪製的方格地板及 GPU 資源數。按 E 升降橘色箱子，P 切換像素與原始 3D 檢視。[修改展示物件](docs/demo-guide.md#修改箱子並重新預覽) · [第七批驗收](docs/validation/M1.md#第七批場景抽取與-gpu-快取)

2026-12-14 完成 M1-08。啟動後按 **K** 暫停，再用右上角按鈕或 **V** 比較材質光照、世界座標、法線與深度。頂端列出送出繪製和視錐剔除的物件數。[檢視圖例](docs/demo-guide.md#檢查座標法線與深度) · [第八批驗收](docs/validation/M1.md#第八批視錐剔除與除錯檢視)

2026-12-15 完成 M1-09。雙擊 [Start-RitaEngine.cmd](Start-RitaEngine.cmd)，在 Camera 工具列選 **Third person**，按 **E** 觀察鏡頭跟著橘箱升降。[五種相機操作](docs/demo-guide.md#五種相機與鏡頭控制) · [第九批驗收](docs/validation/M1.md#第九批五種相機與投影)

2026-12-17 完成 M1-10。啟動後按 **C** 切俯視，使用 **WASD** 移動橘箱。上方 **Move** 可切換 XZ、XY、斜面和自由 3D，右側即時顯示座標。[移動操作](docs/demo-guide.md#移動玩家與切換平面) · [第十批驗收](docs/validation/M1.md#第十批平面移動與模式切換)

2026-12-18 完成 M1-11。雙擊 [Start-RitaEngine.cmd](Start-RitaEngine.cmd) 即可看到站房、走廊、坡道、門與立體機器人。點選上方 **Scene** 或按 **B** 比較四種情境。[操作與設定](docs/demo-guide.md#四個測試情境) · [第十一批驗收](docs/validation/M1.md#第十一批站房幾何與測試情境)

2026-12-20 完成 M1-12。預覽右下角會顯示鍵盤焦點，按 Esc 釋放，點回預覽區恢復。執行 `.\scripts\verify-m1.ps1` 可驗證六個引擎 crates，加上 `-Interactive` 會另建置並連續啟停獨立 Player。[回歸操作](docs/code/verify-m1.md) · [第十二批驗收](docs/validation/M1.md#第十二批執行核心回歸)

2026-12-22 完成 M1-14。Windows Player 已接入可選儲存服務，x64 與 WOW64 各通過 56 項無視窗測試。現階段可保存穩定引用，完整遊戲存檔排在 M5-08。[M1 全項複核與第十三批驗收](docs/validation/M1.md#第十三批可攜資料與儲存)

2026-12-22 M1-16 桌面驗收進行中。Windows 兩 ABI 已連結並各通過 57 項測試，WOW64 DX12 仍有管線錯誤。Linux x64、macOS Intel／Apple Silicon 已交叉建置 Rust 函式庫，未在目標 OS 執行。M1-15 暫緩。[執行方式](docs/development.md) · [第十四批結果與限制](docs/validation/M1.md#第十四批桌面跨目標建置與測試)

設計基準日：2026-10-20。開發環境更新：2026-10-21。
