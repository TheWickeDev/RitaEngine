# RitaEngine 架構設計

狀態：長期引擎架構設計；M0 接合原型已實作，驗收狀態見 [M0 報告](validation/M0.md)，開發方式見 [development.md](development.md)。更新：2026-12-27。

M1 已建立 rita_core、rita_platform、rita_render、rita_render_wgpu、rita_demo 及 rita_player。桌面 Player 已透過可注入的 PlatformServices 提供具名資產讀取及選用的 Windows Storage；Blueprint、完整場景資產及行動 host 仍屬後續設計。實際函式與資料流見 [程式文件索引](code/README.md)。

## 1. 引擎定位與基本決策

RitaEngine 採用完整 3D 世界，為同一場景提供多種攝影機、控制與渲染設定。預設展示以俯視或側視的 2.5D 為主；第一人稱與第三人稱沿用同一組實體、資產及遊戲狀態。

跨平台需求指**製作並輸出多平台遊戲**：編輯器維持 Windows x64 GPUI，Player 目標包含 Windows x64／x86、macOS、Linux、iOS、Android。PlayStation／Xbox／Switch 預留移植接口；完整 Editor 移植到其他 OS 不列本次必要範圍。[平台與輸出計畫](platforms.md)定義各 target、建置主機及驗收。

**渲染定位為多用途。** 像素化與風格化 3D 是首批預設目標及回歸基準。場景、遊戲邏輯與攝影機不預設最終畫風。選擇自訂 renderer 後，網格上傳、材質、光源、陰影、剔除、動畫呈現及 GPU 資源生命週期都需要由 RitaEngine 負責；單獨採用 Bevy 核心模組不會自動取得其完整渲染功能。

| 決策 | 初期採用方式 | 原因 |
| --- | --- | --- |
| 世界模型 | 3D ECS、共同座標系及階層變換 | 視角切換不需要轉換場景資料 |
| 引擎核心 | 直接依賴所需 Bevy crates | 清楚管理 runtime、渲染與編輯器邊界 |
| 渲染 | 自訂 wgpu，先採簡單 forward passes；renderer 契約與 wgpu 實作分離 | 先驗證像素品質，並讓未來主機 backend 可替換 |
| 編輯器 | GPUI；獨立 viewport bridge | 將平台整合限制集中在接合層 |
| Blueprint | Rust 原生節點 + 型別化 IR + Rust executor | 先確立可擴充性、除錯及執行語意 |
| 製作端與遊戲輸出 | Windows x64 Editor；多平台 Player | 共用場景／Blueprint，各平台 host、資產與封裝獨立驗收 |
| 執行緒 | 先單一 runtime 擁有者，背景任務回傳結果 | 避免 UI、ECS 與渲染任意共享可變狀態 |

「Top-Down Side 2.5D」暫解讀為可切換的俯視與側視模式。2D 玩法以平面移動約束及正交投影實現；若未來需要專門的 2D 物理、tilemap 或獨立 2D 工具鏈，再加入對應模組。

## 2. 技術職責與版本政策

| 技術 | RitaEngine 中的責任 |
| --- | --- |
| `bevy_app` | Plugin 組合、啟動與關閉生命週期、schedule 容器 |
| `bevy_ecs` | Entity、Component、Resource、System 與明確的系統順序 |
| `bevy_reflect` | 元件 Inspector、型別 metadata、序列化轉接與節點參數檢查 |
| `bevy_math` | 向量、四元數、矩陣與幾何計算 |
| `bevy_tasks` | 資產解碼與 CPU 工作的 task pools |
| `bevy_transform` | Local／Global Transform 與階層傳播 |
| `bevy_asset` | 非同步資產載入、handles、依賴追蹤及資產變更通知 |
| `bevy_time` | 真實／遊戲時間、固定更新、暫停與時間倍率 |
| `bevy_input` | 鍵盤與滑鼠的輸入訊息、按鍵狀態；平台事件由 host 轉接 |
| `wgpu` | GPU device、buffers、textures、pipelines、command submission |
| GPUI | 桌面 UI、互動、輸入焦點、面板與圖表編輯 |

`bevy_time` 與 `bevy_input` 已確定納入必要核心依賴。初始輸入啟用 `keyboard`、`mouse` features；手把及觸控依平台需求擴充。視需要加入 `bevy_state`、`bevy_log`。桌面平台事件轉接及固定 tick 的 action mapping 已在 M1-04 接通。遊戲 UI 留待後續里程碑。

直接組裝 Bevy 模組時，要明確設定 task pools、Time／Input／Transform／Asset plugins 及所需 features；不引入整套 `DefaultPlugins`。自訂 `MeshAsset`、`TextureAsset` 與 `MaterialAsset`，避免在未察覺時依賴 Bevy renderer 的 GPU 型別。

目前 workspace 固定使用 [Bevy 0.20.0](https://bevy.org/news/bevy-0-20/)、[wgpu 30.0.1](https://docs.rs/wgpu/30.0.1/wgpu/) 與 [GPUI 0.2.2](https://docs.rs/gpui/0.2.2/gpui/)。2026-10-21 已在 Windows 實際執行 Bevy 資產載入、wgpu color/depth 視窗和 GPUI 嵌入 viewport；固定 crates.io 版本與 Cargo.lock，沒有 GPUI patch。實測矩陣及限制見 M0 報告。

版本鎖定規則：

1. 所有 Bevy 模組使用同一 release line，在 workspace 統一宣告並提交 `Cargo.lock`。
2. GPUI 以實際 Windows 建置與 viewport 驗證通過的版本或精確 Git revision 固定；僅供 Editor 使用，避免進入各平台 Player 的依賴圖。
3. wgpu 版本依 renderer 與 bridge 的驗證結果決定。若 bridge 直接交換 wgpu 型別，必須核對 crate 來源、版本與 GPU device 身分。
4. 鎖定已驗證的 Rust toolchain；以所有依賴的 MSRV 及建置需求為準。
5. 以 `cargo tree` 檢查重複 Bevy／math／wgpu 版本與意外引入的 renderer、window runner。
6. 每個遊戲 target 固定相容的 linker／SDK／原生依賴。workspace 的 wgpu 僅共用 std、parking_lot 與 wgsl，rita_render_wgpu 按 target 加入 Windows Vulkan／DX12、Linux Vulkan、macOS Metal。Windows 的 env-check 工具自行宣告原有後端。Player 命令列和 instance 共用 BACKENDS，預設取首項，拒絕未編入的選項。編入功能無法證明驅動可用。

M1-16 的[桌面驗收](code/verify-desktop.md)分開檢查正常依賴樹、測試程式編譯、函式庫產出、連結和原生執行。Windows 交叉編譯 macOS ARM64 僅在 check／lib 使用 portable-check，原生 CI 保留預設實作。Windows Player 僅在取得有效 surface 設定後呈現，忽略失敗後殘留的視窗事件，保留 GPU 錯誤鏈。[實測結果](validation/M1.md#第十四批桌面跨目標建置與測試)

## 3. 模組與資料流

以下是執行時資料流；箭頭不代表所有模組都互相依賴。

```mermaid
flowchart LR
    Editor["GPUI Editor"] -->|EditorCommand| Commands["編輯交易與驗證"]
    Tools["無視窗編輯工具"] -->|EditorCommand| Commands
    Commands --> Source["版本化場景與 Blueprint 原稿"]
    Source -->|建立 Edit World 或獨立 Play World| Runtime["Bevy Runtime / World"]
    Commands -->|EditorSnapshot| Editor
    Source -->|驗證相依並按 target 建置| Packed["Player 資料包"]
    Packed -->|建立遊戲 World| Runtime
    Assets["Asset loading"] --> Runtime
    Graph["Blueprint IR + native nodes"] -->|在 schedule 中執行| Runtime
    Runtime -->|RenderFrame| RenderAPI["Renderer contract"]
    RenderAPI --> Renderer["Custom wgpu Renderer"]
    RenderAPI -.-> Native["未來主機 renderer"]
    Renderer -->|Offscreen output| Bridge["Windows viewport bridge"]
    Bridge -->|顯示| Editor
    Renderer -->|呈現| Player["各平台 Standalone Player"]
```

依跨平台遊戲輸出需求，規劃八個主要 crates；平台私有 adapters 與封裝 host 按需要接入，不提前把每個服務拆成 crate：

| crate | 責任與依賴邊界 |
| --- | --- |
| `rita_core` | Bevy 組裝、場景與資產資料、攝影機、穩定 ID、遊戲輸入；不依賴 GPUI 或 wgpu |
| `rita_platform` | 與 OS 無關的 HostEvent、服務 traits／Capabilities；無原生 SDK 實作，供 runtime 與 host adapters 使用 |
| `rita_render` | RenderFrame／PixelProfile／opaque engine IDs、renderer 與輸出契約；不公開 wgpu 型別、不依賴 GPUI |
| `rita_render_wgpu` | 主要 GPU 實作、GPU cache、passes、DX12／Vulkan／Metal features、capability 與同步；實作 render 契約 |
| `rita_blueprint` | graph schema、node registry、驗證器、IR 與 executor；依賴 core，不依賴 editor |
| `rita_editor` | Windows GPUI UI、Inspector、graph canvas、undo／redo、viewport bridge、遊戲輸出介面；組合必要 runtime／renderer |
| `rita_player` | 獨立遊戲 runtime 組裝及各 target host；組合 core、renderer、blueprint 與平台 adapters，不依賴 editor／GPUI |
| `rita_demo` | 小型遊戲邏輯與測試場景，供 editor 和 player 共用 |

`rita_core` 定義擴充 hook，由 editor／player 安裝 Blueprint plugin，避免 core 與 blueprint 形成循環依賴。程序巨集、獨立 asset pipeline、scene、physics、audio crates 可在責任穩定後拆出。

### 狀態與所有權

- **場景原稿**保存可編輯內容及尚未儲存的交易。**Edit World** 是該版本的 ECS 投影。**Play World** 從指定版本重新建立，停止後釋放。兩者各自擁有 Entity 索引。
- GPUI entity 管理 UI 狀態；Bevy entity 管理遊戲世界。兩者不共用 entity identity。
- Editor 透過 `EditorCommand` 修改原稿，取得只讀 `EditorSnapshot`。命令含 transaction ID、目標的穩定 ID 與預期 revision。執行中遊戲的觀察資料另帶 session ID。
- Render extraction 複製本幀所需的 transform、camera、mesh／material handles、lights 與 picking ID；renderer 不持有跨幀的 ECS borrow。
- GPU cache 由 renderer 擁有，以資產 ID 加 revision 判斷更新，追蹤提交中的 GPU 資源生命週期。
- 在真正需要多執行緒前，先讓這些邊界在單執行緒運作；之後可把 snapshot／command 改為 bounded channels。

場景持久化使用 `SceneEntityId`、`AssetGuid`、`TypeKey`、`NodeTypeKey` 等穩定識別。ECS `Entity`、Rust `TypeId`、記憶體位址與 GPU handle 皆不作為磁碟上的永久 ID。M1-05 已建立 SceneEntityId／AssetGuid 的 16-byte 表示、World 專屬的實體索引與持久 TypeKey。核心以 ChildOf 管理父子階層，改掛保留本地 Transform，環狀關係會被拒絕；刪除父節點會移除子樹。展示房間從 GUID 解析來源鍵。場景檔案載入與未知型別保留由後續里程碑接入。[階層](code/scene.md) · [識別](code/identity.md)

## 4. 主迴圈、輸入與背景工作

編輯器模式由 GPUI 擁有原生 UI event loop。Runtime 提供受控的初始化、更新與關閉接口；完成 plugin readiness、`finish`／`cleanup` 後，由 host 驅動 `App::update()`。這是 [bevy_app 提供的整合方式](https://docs.rs/bevy_app/latest/bevy_app/struct.App.html)，但每個 plugin 的初始化需求仍需實測。

獨立 player 使用自己的平台 runner，初期可採 winit。GPUI 與 player runner 不在同一條主執行緒各自啟動阻塞事件迴圈。早期獨立預覽可使用獨立 process；若需連動，再以版本化 IPC 傳遞場景命令與狀態。

建議的邏輯順序如下；實作要對應到選定 Bevy 版本的 schedules／system sets：

1. 收取平台輸入、Editor commands、背景資產與節點工作的完成結果。
2. 更新時間；執行零到多次固定模擬 tick：action input → 遊戲／Blueprint → 移動或物理 → 後續事件。
3. 明確 flush deferred commands；執行本幀的動畫、攝影機追蹤及必要的 transform propagation。
4. 在最新 GlobalTransform 可用後，抽取 render 與 editor snapshots。
5. 上傳變更、提交 GPU 工作與呈現；UI 更新不等待 GPU readback 完成。

M1 的模擬以 60 Hz 固定更新，每個 host frame 最多執行六個 tick。暫停時資產與 UI 繼續更新，單步讓模擬前進一個固定步長。兩個桌面 host 共用 0.5、1、2 倍速。Orbit 相機依前後兩個 tick 的角度及固定時鐘的餘數產生呈現矩陣。FixedUpdate 的延遲命令在該階段結束時生效，FixedPostUpdate 傳播 Transform，FixedLast 和下一個 tick 可讀到最新的 GlobalTransform。[模擬時鐘與排程](code/simulation.md)

GPUI 在活動視窗的 viewport 取得焦點時轉送遊戲輸入，Player 則使用原生視窗焦點。Core 在 FixedFirst 將持續方向、累積相對位移與有序按下／放開發布給 FixedUpdate。沒有執行 tick 的影格會保留待處理輸入，長幀的後續 tick 只看到持續方向。失焦會清除按住狀態及待處理輸入。桌面展示使用左鍵拖曳，第一人稱目前也使用拖曳，尚未實作游標捕捉。[固定 tick 輸入](code/input.md)

`bevy_tasks` 工作只接收可傳送的資料快照，完成後由 world owner 套用結果。GPUI 的 UI 工作留在其 executor。若後續把 runtime 放到其他執行緒，須在該執行緒建立與持有 `App`，不假設整個 `App` 可跨執行緒移動。

## 5. 攝影機與玩法模式

攝影機拆為四個獨立概念，避免把透視、操控、像素風格綁成一個龐大的 enum：

| 概念 | 候選資料 |
| --- | --- |
| `ProjectionMode` | Orthographic、Perspective |
| `CameraRig` | TopDown、Side、Orbit、FirstPerson、ThirdPerson |
| `MovementConstraint` | 自由 3D、XZ 平面、XY 平面、指定局部平面 |
| `PixelProfile` | 內部解析度、放大方式、輪廓、光照階梯、取樣與穩定策略 |

初始世界座標約定：右手座標、Y 向上、攝影機局部前方為 -Z；自訂投影需符合 wgpu 的 [0, 1] 深度範圍。[wgpu 座標文件](https://docs.rs/wgpu/latest/wgpu/)

M1-09 由 [Camera](code/camera.md) 取樣鏡位及投影。俯視與側視預設正交，其餘預設透視。Pixel Room 從 GlobalTransform 提供玩家的世界位置供第一及第三人稱跟隨。兩種投影以相同的視圖矩陣計算前向距離，深度檢視由 RenderFrame 傳入亮度係數。攝影機遮擋處理排在 M5。模式切換保留玩家、世界、事件與存檔狀態，只改相機 rig、投影與控制設定。

M1-10 使用 [MovementConstraint](code/movement.md) 限制父節點局部空間的位移。任意指定平面由法線和右方向提示建立基底，通過切換瞬間的玩家位置。Pixel Room 的 MovementMode 與 CameraRig 各自保存。FixedFirst 發布玩家的 travel 與既有鏡頭方向。FixedUpdate 依序執行 advance_orbit、move_player。後者以當前水平角與平面基底計算位移，最後疊加互動高度。FixedPostUpdate 傳播變換後，跟隨鏡位與繪製都取同一實體的世界座標。現階段不做碰撞修正。

M1-11 以 [Scenario](code/demo-assets.md) 選取可見層及鏡頭預設。場景檔的 235 個節點只建立一次，舊房間、站房與角色零件以 layers 遮罩篩選。橘箱仍是玩家錨點，它的 41 個子節點共用階層傳播。第一人稱在抽取時略過外觀，不移除 ECS 元件。切換情境時重設角度與投影，保留模擬、移動及互動。底層 renderer 只處理已抽取的物件和視錐剔除。

初期允許明確切換投影。後續過渡時插值位置、方向、視野與跟隨距離；正交與透視的投影切換應以對焦平面的視野範圍匹配設計，不直接逐元素插值兩個投影矩陣。

自由旋轉會看到物件側面與背面；內容製作需提供完整幾何、合適的多方向 sprites 或 billboards。只為固定鏡位製作的平面素材，不能自動滿足任意第一人稱視角。

## 6. 多用途渲染架構與預設風格基準

**共用與可選的部分**　共用場景抽取、幾何、變換、相機、材質輸入、深度和輸出契約。低解析度、格點穩定、階梯光照、輪廓與調色屬渲染策略。新增風格時先定義所需 pass、附件、能力和測試場景，允許以原生解析度渲染或略過像素效果。製作資料可保留既有 PixelProfile 設定，其他路徑毋須模仿該效果。

**目前範圍**　M2 的數值、場景與影像容差仍是 Pixel 和風格化 3D 的預設基準。現有 Pixel 與 3D preview 已共用同一原稿，3D preview 可跳過像素專用流程。完整 PBR、其他光照模型及任意自訂管線仍需各自設計、實作與量測。Renderer 契約不依賴特定 wgpu 型別，保留其他 backend 實作空間。

### M2-01 來源解析度與輸出矩形

[ViewportPlan](code/viewport.md) 是 rita_render 的無裝置資料。GPUI 從 canvas 實際面積和 DPI 取得實體像素，獨立 Player 讀取有效 surface 尺寸。兩者先用相同的 16:9 Pixel 基準求可見區，保留相機和場景快照。正規尺寸使用可容納的最大整數倍，奇數餘量多留在右或下。任一方向不足一倍時，維持來源、等比縮小、向下取整至最少 1×1。空區域略過提交。縮小可能遺失細線。

Pixel 的可見範圍為 320×180 或 640×360。Scene 在同一矩形按顯示尺寸重新繪製，來源預算最高 3840×2160，超出後才等比限制。兩者共用材質、深度、基礎照明和除錯檢視。Pixel 輪廓和正交平移對齊只套用於 Pixel 分支。P 只切模式，G 改基準，兩者不寫場景或存檔。

Player 清除整個 surface，將矩形和取樣參數寫入 32-byte uniform，用整數 textureLoad 合成。GPUI 依相同的目的像素中心規則取得來源 BGRA 並定位影像。來源尺寸變更會替換目標並更新 binding 和世代，退役呈現資源也會使舊世代失效，舊讀回無法回流。讀回 staging 按需建立，最多三槽。Player 的 Scene 不要求讀回。[Windows 驗收](validation/M2.md)

### M2-02 Pass 與 Attachment 契約

[逐階段讀寫表](code/passes.md)由 rita_render 定義。每幀檢查階段嚴格遞增、同一角色只有一份描述、格式與尺寸相容。讀取必須來自當幀前序寫入或明確匯入。後端以預設單層 view 和單採樣紋理執行，提交前驗證實際配置。外部 surface 先由 Upscale 清除並寫入，Overlay 才可載入。

目前離屏先依設定選用 Shadow，再走 OpaqueCutout、選用的 Outline 和 Transparency，Player 再走 Upscale。深度比較 Less，清 1。三個色彩輸出依序為 RGBA8 sRGB 顏色、RGBA8 Unorm 世界法線和 R32Uint 物件索引。法線 RGB 解碼為 2×RGB−1，背景 alpha 0，允許輪廓的幾何 alpha 1，停用輪廓時約 0.5。ID 0 是背景，其他值對應剔除前 RenderFrame.objects 的一基序號，保留原本 128 位身分。查詢須限定同一 Renderer 最新提交的 frame ID、世代和尺寸，跨 Renderer 不共享。此規則讓過期結果失效，後續非同步點選仍需保留與顯示幀吻合的資料。

四個場景附件等大、每像素合計 16 bytes，3840×2160 約 126.6 MiB，未計對齊、讀回、surface 及在途資源。尺寸不變時重用，每幀清除。改尺寸時整組替換，舊資源由 wgpu 在工作完成後回收。GPUI 沿用 Color 讀回，不複製其餘三張到 CPU。

### 後續效果的完整順序

先使用明確的 pass 順序與資源讀寫宣告；資源需求增加後再抽出通用 render graph。

```mermaid
flowchart TD
    Extract["RenderFrame / visibility"] --> Upload["GPU asset upload"]
    Upload --> Shadow["Shadow pass"]
    Shadow --> Opaque["Low-resolution opaque + cutout"]
    Opaque --> Buffers["Color / Depth / Normal / Object ID"]
    Buffers --> Outline["Outline composite"]
    Outline --> Transparent["Sorted transparency / particles"]
    Transparent --> Grade["Color grading / optional dither"]
    Grade --> Upscale["Nearest upscale / camera offset"]
    Upscale --> Overlay["Display-resolution overlays"]
```

支援靜態 mesh、主要方向光、陰影、不透明、Cutout 與簡單透明材質。輪廓依深度、法線及物件 ID 判定，透明表面沿用背後物件的選取結果。

遊戲 HUD 可依設計在低解析度層或放大後繪製；editor widgets 維持螢幕解析度。GPUI 是編輯器 UI，遊戲 HUD 的 renderer／layout 是另外的 runtime 功能。

### M2-03 材質與色彩空間

[材質設定](demo-guide.md)在 v1 材質庫新增三個可省略的布林欄位。linear_filter 決定放大、縮小及層間的取樣方式。mipmaps 決定 GPU 紋理只含原圖，或按最大邊一路減半至 1×1。unlit 可略過光照，保留除錯模式與世界法線輸出。這些設定獨立於最終畫面的 nearest 放大。

基色為線性 RGBA，PNG RGB 視為 sRGB。wgpu 快取首次上傳時依需要在 CPU 解碼 RGB，按覆蓋面積縮圖並重新編碼，alpha 直接平均。取樣後的線性 RGB 乘基色，受光時再乘以世界法線算出的亮度。背景不透明，Blend 完成後畫面 alpha 保持 1。Color 附件自動編碼 sRGB。Player 讀取時由硬體解碼，再寫入 sRGB surface。GPUI 直接排列已編碼的 bytes。法線和物件索引維持資料格式，不套用 sRGB 曲線。

[實際資料流](code/README.md)保留兩個限制。同一張貼圖若同時啟用與停用 mip，會產生兩份 GPU 儲存。大型貼圖首次建立 mip 的 CPU 成本尚未量測。

### M2-04 風格化光照

[場景 JSON](demo-guide.md) 的 PixelProfile 可保存 resolution、lighting、shadow、outline 和 grading。主機共用 Runtime.render_preview，Pixel 帶入設定的 ramp，Scene 清空快照中的 ramp。原始設定不變。無設定時使用原有方向、環境光 0.52、主光 0.54 和連續曲線。兩份示範預設也使用同一格式。

令 N 為世界單位法線，L 為指向主光的單位向量，`t = clamp(dot(N,L), 0, 1)`。連續模式以 t 作為權重。若有 n 階，取 `w = ramp[min(floor(t × n), n − 1)]`。各階依餘弦等寬分段，分界點歸入較亮一階，最暗為 0，最亮為 1。受光片元的線性 RGB 逐通道計算 `albedo × base_color × (ambient + direct × w)`。背光面只取環境光，正對光源時收到兩者總和。亮度超出 SDR 範圍時由色彩附件截斷。unlit 和除錯檢視繞過光照。深度、法線與物件索引維持原路徑。

[Lighting](code/render.md) 在場景匯入與 wgpu 提交前各驗證一次，拒絕不合法方向、光色或階梯。wgpu 在既有相機 uniform 增加五列 vec4，至此為 176 bytes。光照屬每幀資料，不參與材質或網格快取鍵。

### M2-05 主要光源陰影

[ShadowSettings](code/render.md) 在 Pixel 與原始 3D 間共用。影圖由世界中心、正交半寬 r 和主光方向決定，覆蓋光源座標 X、Y 各 ±r，深度方向 ±2r。相機移動、旋轉與內部解析度改變都不會重新定位影圖。接近垂直時以 Z 取代 Y 作參照軸。固定範圍適用目前的房間場景，光域外按無遮蔽處理。

[wgpu](code/render-wgpu.md) 每裝置預留一張 1024×1024、Depth32Float 影圖，約 4 MiB。相機 uniform 擴充至 256 bytes，包含光源矩陣與偏移參數。啟用時先執行僅寫深度的 Shadow pass，每幀清除重畫。[模型快取](code/render-cache.md)共用同一變換和幾何，按光源與相機分別剔除，讓鏡頭外物件仍能投影。停用時略過該 pass 和取樣。

[片元](code/m0-room-shader.md)將世界位置轉到光源紋理座標，依接收平面斜率換算到每個 texel 中心的比較深度，再扣掉 `bias / (4r)`。硬邊比較一次，柔邊使用 3×3 PCF，取有效樣本的通過比例。主光乘此可見率，環境光不衰減。unlit 材質仍遮擋光線，自身和除錯畫面不套接收陰影。詳見[測試影像和邊界](validation/M2.md)。

### M2-06 內部像素輪廓

場景的 [OutlineSettings](code/render.md) 決定線寬、線性顏色、深度門檻與法線夾角。Pixel 的一般著色在不透明繪製之後、放大和讀回之前執行。原始 3D、除錯、零寬度及無設定的舊場景略過。材質 no_outline 使用法線 alpha 的中間值，保留完整物件索引及 RGB 法線。

[輪廓 shader](code/outline-shader.md) 在視窗內向四個方向逐像素檢查。遇背景沿物件內側畫線。不同物件優先畫較近側，等深時由較小的當幀索引取得邊界。同物件以深度跳變或法線差異辨識折線。深度向遠處的落差超過門檻時，若反方向也有同一物件，會扣掉該側的距離變化以減少連續斜面誤判。法線相異且等深時只在正向位移命中。停用材質本身不著墨，仍可作為其他物件的邊界。

令 WebGPU 深度為 z，近遠面為 n、f。正交視距為 `(1−z)n + zf`，透視視距為 `1 / ((1−z)/n + z/f)`。兩者還原為相機前向世界距離，再與 depth_threshold 比較。這些公式適用目前的 0～1 正向深度，與深度除錯檢視的亮度範圍分離。

後端把 Color 當作 Load／Store 目標，未命中的片元丟棄，只取樣深度、世界法線與 ID。這使後續放大、GPUI 讀回與附件查詢都取得同一份結果，無須額外全尺寸紋理。改尺寸時重新綁定幾何附件。詳見[驗收影像](validation/M2.md)。

### M2-07 正交平移穩定

[render_viewport](code/demo-runtime.md) 在抽取連續相機資料之後，依 [ViewportPlan](code/viewport.md) 對齊正交 Pixel 的投影副本。世界、鏡頭姿態、時間插值、深度平面、物件矩陣和光源投影不變。render_preview 與 render_frame 仍可取得無補邊的原始快照。透視、原始 3D 或加邊後超過 3840×2160 時略過對齊。

對目前置中的右手正交投影，矩陣前兩列已把世界向量投到相機 right／up。以畫面右、下為正，世界原點相對畫面中心的位移 t 為 `(m[12] × W/2, −m[13] × H/2)`。每軸取 `k = floor(t + 0.5)`，將剩餘 `r = t − k` 以 Q16 內部像素記入 PixelGrid。將該列的基底係數乘上可見長與補邊後長度之比，並以 k 回寫平移。Z、W 列不變。這使固定角度與倍率下的場景光柵只隨相機平移跨整格變動。

每側向外繪製 5 像素，1 像素供裁切偏移、4 像素供最大輪廓鄰域。兩種附件尺寸變為 330×190 與 650×370。ViewportPlan.source 保留可見長，顯示矩形、整數倍率與留邊不變。四張附件相較原尺寸分別多 5100、10100 個像素，未計列對齊約多 79.7、157.8 KiB。

對單軸目的座標 p、可見來源長 S、顯示長 D，反查 `floor((p + 0.5) × S / D + 5 − r)`。sample_axes 預算整數偏移，Player 用 textureLoad，GPUI 在轉為 BGRA 時用同一公式。未補邊時沿用原中心取樣。RenderOutput 與 Pending／Frame 綁定各幀的 grid，避免讀回延遲時套到新相機偏移。M3-06 的點選扣除矩形原點並用顯示幀的 grid 反查附件。詳見[實測](validation/M2.md)。

### M2-08 自由旋轉與透視品質

鏡頭角度與倍率連續更新，正交 Pixel 只對齊平移分量。透視保留原投影。相同的旋轉角度在不同深度可能跨過不同數量的像素，材質使用場景附件上每個片段的 UV 導數估算紋理覆蓋範圍。最終顯示倍率不參與 LOD 選擇。

| 材質用途 | linear_filter | smooth_minification | mipmaps | 放大／縮小／層間 |
| --- | --- | --- | --- | --- |
| 固定比例圖案、需要離散色塊 | false | false | false | 最近鄰／最近鄰／僅原圖 |
| 保留硬切層級的 Classic 地板 | false | false | true | 最近鄰／最近鄰／最近層 |
| 跨距離重複圖案、Station 地板 | false | true | true | 最近鄰／雙線性／線性 |
| 近距離也要平滑的表面 | true | 任意 | true | 雙線性／雙線性／線性 |

`smooth_minification` 預設關閉。兩種線性策略若關閉 mipmaps，只在第 0 層過濾。使用硬體隱式 LOD，無手動距離切換或額外偏移。沿用線性空間產生的 mip 鏈，切換 sampler 不重傳紋理。這裡只選紋理 LOD，網格維持原精度。斜視、幾何細邊、陰影與螢幕輪廓仍可能跳動。小於像素的重複線條會趨近平均色。[固定路徑與量測限制](validation/M2.md)

### M2-09 Cutout、簡單透明與拾取資料

材質庫解析為後端中立的 `AlphaMode`。Opaque 忽略 alpha。Cutout 對基色 alpha × 貼圖 alpha 套用含等號的下限，通過後如不透明物件寫入四張場景附件，光源使用同一門檻。低於門檻時捨棄片元，背後物件可見且可被拾取。兩個投影的 UV 導數可能選擇不同 mip，遠處小孔仍可能合併。

Blend 物件不投射陰影，可受光與接收陰影。相機剔除後將可見物件的局部包圍盒中心投影至 NDC，按 z/w 遞減排序，深度相同時按 128 位實體 ID 遞增。輪廓完成後載入 Color，以 Less 測試既有深度，使用直通 alpha 在線性空間做 source-over。只寫顏色，沒有自己的輪廓，包含 alpha 為 1 的 Blend 都可點穿。維持背面剔除。此策略適用分離的玻璃板等單層表面，交叉網格、同一物件內的重疊三角形和跨越近平面的大片表面可能排序錯誤。

宿主保留同一 renderer 當幀的 RenderOutput 及呈現時的 ViewportPlan。`pick_texel` 扣除留邊，沿用顯示時的整數取樣與 PixelGrid 補償。`request_pick` 從最新 ObjectId 複製單一 R32Uint 到 4 bytes staging，每個 renderer 同時最多一筆。`take_pick` 非阻塞回傳含完整輸出識別、座標和選用實體 ID 的 PickResult。背景命中為空 ID。舊幀或已更換的附件不能索取，新提交與換尺寸取消未取結果。宿主須在下次提交前輪詢，使用已取結果時仍要核對顯示幀。M3-06 已接上 GPUI 單點選取和 DPI 轉換。沒有多幀 ID 歷史，尚未實作框選。

### M2-10 兩種 PixelProfile

[Runtime](code/demo-runtime.md) 保存場景設定及 [Pixel Diorama](../crates/rita_demo/assets/pixel-diorama.json)、[Retro Horror](../crates/rita_demo/assets/retro-horror.json) 兩份內嵌 JSON。三者共用 [PixelProfile.validate_profile](code/scene-asset.md)。這些名稱只在示範層使用，後端依 [RenderFrame](code/render.md) 值決定階段。切換不修改場景檔或相機，原始 3D 保留目前光源與陰影，略過階梯、輪廓、調色和抖色。除錯輸出也略過調色。

宿主在抽取前依手動覆寫、profile 指定尺寸、啟動值的順序求出 Pixel 基準。這是可見尺寸，沿用 ViewportPlan、正交補邊與最近鄰放大。切換 profile 清除手動覆寫。內嵌設定在建立 Runtime 時解析，錯誤會阻止初始化，場景檔錯誤則走既有載入診斷。GPUI 執行中可按 F5 換版。

[Grading](code/grading-shader.md) 位於透明合成之後、放大和讀回之前。首次需要時配置與光柵等大的 RGBA8 sRGB 暫存，接收幾何、輪廓與透明顏色。640×360 正交含補邊時額外使用 962000 bytes，320×180 透視使用 230400 bytes，未計對齊和驅動。相同附件世代重用，換尺寸釋放。完整畫面以 textureLoad 解碼，先按線性亮度混合飽和度及 RGB 增益，再以平方根域量化。每通道輸出為 `(floor(sqrt(clamp(c,0,1)) × (levels−1) + t) / (levels−1))²`，最後由 Color 編碼 sRGB。

關閉抖色時 t 為 0.5，啟用時使用固定 4×4 Bayer 的 (rank + 0.5) / 16。座標採含補邊的內部光柵左上角，沒有時間種子。相同快照可重現，移動時紋理仍會穿過此圖案。最終 Color 與暫存分離，幾何附件及選取身分不變。詳見[驗收與限制](validation/M2.md)。

### M2-11 渲染參數與 Shader 換版

[GPUI](code/m0-editor.md) 以 F5 明確要求換版。每個 Preview 至多一個工作。背景執行緒讀取編譯時工作樹的 `crates`，重新解析場景、兩份預設、材質庫及引用的 PNG。主程式仍可使用既有 World 和管線。讀取只針對已儲存的檔案，讀取期間未鎖住其他編輯器，建議先存完所有相依檔。

[核心](code/scene-asset.md) 初載與換版共用相依解析和貼圖預算。換版嚴格拒絕診斷替代材質、無效參照及超出裝置尺寸的貼圖。候選只更新三份 profile、現有節點的材質指派、材質內容與貼圖。新舊節點數與身分必須相同。階層、變換、層遮罩、幾何、房間啟動設定與模擬狀態維持現況。內容相同的材質和貼圖會按 GUID 比較，沿用原有 Arc 與版本。更新後下一次 prepare 只補足變更的 GPU 資源，再移除無引用項。

[wgpu](code/render-reload.md) 從同一 device 擷取版本和呈現格式。Naga 比對四份 WGSL 與內建資源介面，包含 group、binding、位址空間、結構成員名稱、偏移、型別與陣列步幅。所有階段都採顯式 pipeline layout。候選建立五條場景管線及一條放大管線，透過執行緒內的 error scope 收集錯誤。GPUI 使用 CPU 橋接，仍以 RGBA8 sRGB 驗證放大入口。

回到宿主的下一次 update_frame，先檢查所有實體與元件，再由提交閉包核對 device、呈現格式及版本。通過後在同一段排他存取內替換管線、材質及 profiles，取消舊拾取與待讀回。每次成功版本加一，即使內容相同也會重建候選管線。失敗時丟棄候選，保留目前版本和輸出，狀態列顯示摘要，完整診斷輸出到 stderr。既有 GPU 命令由 wgpu 管理到完成。引擎沒有保存歷代管線的清單。

這項回退涵蓋發佈前的檔案、資料與管線驗證。貼圖實際上傳仍在下一幀，裝置遺失、驅動崩潰及發佈後的資源耗盡不在回退保證內。Player 保持內嵌來源，沒有磁碟監看或 GPUI 依賴。[雙後端測試](validation/M2.md)

### M2-12 視覺與效能基準

[Runtime](code/demo-runtime.md) 擁有唯一的測試路徑。以秒數對 120 取正餘數，每組 15 秒，組內角度 a 從 0 到 2π，yaw = 0.84 + a，pitch = 0.52 + 0.1 sin(a)，zoom 倍率為 1 + 0.2 cos(a)。每次選 Station，清除前一鏡位和自動旋轉。每四組切換 Pixel Diorama／Retro Horror，每兩組切換正交／透視，每組交替 320×180／640×360。正交四邊各多畫五像素。固定輸出為 1280×720。

- [兩個宿主](code/README.md) 用單調時間驅動同一路徑。場景和啟動設定就緒後先四倍速暖機 30 秒，再以正常速度量 120 秒。遊戲照常更新。首次載入與退出緩衝不進樣本，組間切換及附件重建計入。禁止將三輪合併平均來判斷達標。
- [Metrics](code/demo-metrics.md) 在回呼收件時分組。GPU 與讀回樣本可能來自較早提交，滿槽時略過讀回，重建時作廢，完成多張時只留最新。每項分開報樣本數與 nearest-rank 分位數。host_interval_ms 是兩次更新起點的間隔，含排程。CPU 記回呼內經過時間，包含等待。兩者均無法表示實際掃描輸出時刻。
- [wgpu](code/render-wgpu.md) 保留不透明階段計時。陰影和調色同時啟用時另量影圖開始至最後渲染 pass 結束，Player 包含最近鄰合成，GPUI 到調色為止。無查詢能力就缺值。CPU bridge 另報從提交讀回到取回 RGBA、轉 BGRA 與放大、兩者合計及取回時較該幀多提交的幀數。GPUI 在提交下一幀前 Poll，幀齡 0 仍可能已過一個更新週期。這些欄位部分重疊，不能加總為端到端延遲。
- [離屏重播](code/m0-renderer.md) 固定世界，用同一份快照分別在兩後端合成。每秒 24 個固定取樣點，先比對 RGBA，再寫無損 PNG 和 H.264 影片。影片方便檢視動態，量化比較使用未壓縮的讀回資料。FFmpeg 僅用於錄製，Player、core 和渲染契約均不依賴它。

### M2-13 Backend 與 capability

**後端選擇。** `rita_render_wgpu` 的 Cargo features 與 BACKENDS 依 target 選用 Windows Vulkan／DX12、Linux／Android Vulkan、macOS／iOS Metal。僅請求指定的後端。未列入或未編入時顯式失敗，沒有靜默切換或 GLES 路徑。行動 renderer 程式庫的組態獨立於原生 Player host。[平台狀態](platforms.md)

**裝置預檢。** [能力模組](code/render-capability.md) 只存在於 wgpu 實作內。Renderer 取得與 surface 相容的 adapter 之後，逐一檢查 Rgba8UnormSrgb、Rgba8Unorm、R32Uint、Depth32Float 的 RENDER_ATTACHMENT、TEXTURE_BINDING、COPY_SRC。sRGB 色彩還需材質上傳的 COPY_DST、FILTERABLE 及透明混色的 BLENDABLE。缺必要能力會列出格式或所需與可用的上限，停止建立裝置。

使用 wgpu 的 downlevel_webgl2_defaults 作為不要求 compute 或 storage 的限制起點，對齊沿用 adapter，全部欄位經 check_limits_with_fail_fn 核對。2D 邊長至少容納 3840，最多要求 8192。最大單一 buffer 至少可容納 3840×2160 對齊讀回與四個時間戳，共 33,177,632 bytes，最多要求 256 MiB。網格另於上傳前檢查實際大小。三個色彩輸出的 wgpu 每樣本計費是 8 + 8 + 4 = 20 bytes，與含深度的四附件實際儲存量不同。

**可選能力。** 實際支援且宿主允許才要求 TIMESTAMP_QUERY。`enabled`、`unsupported_by_adapter`、`disabled_by_host` 區分三種狀態。沒有查詢時保留 CPU 時間、影像與拾取，GPU 欄缺值。報告區分 adapter 與 device limits，列出 BC、ETC2、ASTC 硬體能力。M2-15 加入 BC1 的選用與回退。

**呈現生命週期。** [Player](code/player.md) 在首次啟動、非零 resize、Outdated、Suboptimal 呈現後及恢復時重新查詢能力。要求可繪製、支援 FIFO、具有 alpha 模式及 RGBA8／BGRA8 sRGB 格式，選取驅動排序第一個相容格式和 alpha 模式。Lost 會先放掉舊 surface 再重建。零尺寸或暫停時放掉引用，直到視窗可用才配置。Timeout／Occluded 略過當幀。配置失敗退出，沒有自動重建整個 device。

每次成功建立放大輸出時 `surface_generation` 遞增。退役有狀態的輸出或更換內部尺寸會遞增 `target_generation`，移除待讀回、拾取和舊 RenderOutput。兩個計數器各自單調，不要求相等。場景快取與 device 可重用，幀號不回捲。Shader 候選必須符合原裝置、版本、呈現世代與格式，即使重建前後的格式相同也不可沿用舊候選。[流程圖](code/README.md#m2-13-backend-與-capability)

### M2-14 桌面／mobile 像素品質

**像素與安全區。** Host 提供目前方向的實體 surface 尺寸、邏輯單位到像素的倍率，以及左、上、右、下四個邏輯邊距。[SafeArea](code/viewport.md) 只縮放邊距，各邊獨立向上取整，防止畫面侵入保留區。實體寬高不可再乘倍率。若平台已給實體邊距，傳入倍率 1。倍率無效、存在負值或相減後無空間時略過。零邊距維持原設定。方向轉換後需由 adapter 重新提供該方向數值，不能只對調寬高或推測瀏海方向。桌面診斷以環境變數提供固定邊距，尚未接上 iOS／Android 的系統通知。

在安全區內依原有整數倍規則置中，尺寸不足仍使用中心取樣縮小。ViewportPlan.origin 加上安全區左上偏移，成為實體 surface 全域座標。放大、補邊位移、留邊與 RenderOutput.pick_texel 共用同一份計畫，拾取先扣 origin，安全區外或留邊一律無命中。投影比例取自原始 Pixel 尺寸，手機直向配置維持橫向構圖，可能出現較大上下留邊。GPUI 面板繼續使用其已量測的實體可用尺寸。

**畫質證據。** [Station 測試](code/m0-quality.md) 先取未加輪廓的色彩與深度，再對同鏡位啟用輪廓，以可見差異建立遮罩。八組各取 0、3.75、7.5、11.25 秒，涵蓋四種環繞角度、俯仰和縮放變化。每個鏡位依序經過桌面 100%／150%／200%、3 倍手機橫向／直向／反向橫向及小視窗。離屏測試使用合成的螢幕資料。它能找出方向改變時的錯誤偏移、取樣或投影變化，實體螢幕的面板色彩、OS 合成與觸控仍需裝置測試。

同一裝置同一鏡位的深度須逐位元相同，合成與 CPU 參考取樣的 RGBA 每通道容差 1，包含整個未使用區域。跨後端或 ABI 按每一鏡位、放大前完整光柵計算，不用全程平均。RGBA 任一通道差大於 1 的像素比例與可見輪廓遮罩不一致比例各不得超過 0.2%。深度絕對差超過 0.00001 的比例，以及背景／前景覆蓋不一致比例各不得超過 0.1%。深度須有限且在 [0,1]，1 代表清除值。這些是 v1 工程容差，用於記錄少量光柵邊界差異，不能取代原有的陰影、取樣與閃爍測試。

**目標設定。** [TargetProfile](platforms.md#m2-14-targetprofile-v1) 管呈現頻率及驗收預算，與美術風格 PixelProfile 分離。Player 在開窗前選定，about_to_wait 使用其幀間隔，模擬仍為 60 Hz。每幀呈現後讀取 [target_bytes](code/render-wgpu.md)，只累計 Pixel 模式當代邏輯負載峰值。以選定設定、實際 ABI 和原始測量作判定，避免把 30 FPS 測試當成 60 FPS 通過。

### M2-15 平台 shader／texture 變體

[建置流程](code/README.md#m2-15-平台-shadertexture-變體)由 Cargo 的 HOST 執行，使用 TARGET 選擇 renderer。每一個支援的組合各有獨立目錄。Station 的烘製範圍是四份 shader 和 tiles.png。場景與材質仍沿用原本的 ID 和邏輯鍵。M5 再擴充分包、完整相依圖與發行簽署。

**快取與版本。** [cook](code/cook.md) 的 v1 清單記錄 triple、renderer、請求壓縮、實際貼圖格式、編譯器識別、貼圖配方及各檔輸入和輸出的 SHA-256。以序列化清單的 SHA-256 為鍵。在同一根目錄寫完暫存資料再改名，既有目錄逐檔核對，壞檔直接報錯。每次叫用都重算內容以驗證鍵，沒有跳過編譯的增量索引。Cargo 透過來源、環境和 build-dependency 追蹤是否需要再次叫用。摘要用於內容識別，發行簽章另計。

**Shader。** 編譯回呼取得目標、後端、檔名與來源，回傳 bytes，實作和版本 ID 成對更換。預設以 Naga 30.0.1 解析、驗證並重新輸出 WGSL。Player 只嵌入已選後端集合對應的包。三個場景模組建立在初始 device，第四個供呈現及 surface 重建。驅動仍需建立管線，原生 binary 會需要相應的 renderer loader。編輯器保持 M2-11 的開發來源和 F5 換版。

**貼圖。** [RTX1](code/cooked.md) 保留完整 sRGB RGBA8 和直通 alpha。可選 BC1 適用於寬高皆為四的倍數且完全不透明的像素圖。每個 mip 的每個 4×4 區塊至多容許兩個 RGB565 端點，尾端複製邊界。端點量化會有色差。任一層不符時只發佈基準。RGBA8 和 BC1 的縮圖都從未壓縮色彩在線性空間產生。兩種表示共用 revision，128 MiB 場景預算同時計入兩者。後端只在包內有 BC1 且裝置支援時才要求 BC feature；未啟用時使用 RGBA8。可從裝置報告分辨硬體支援、實際啟用與壓縮上傳次數。

獨立 Player 的正常依賴不含 image 或 rita-cook。開發環境以 png-source 功能開啟來源解碼。合併建置工作區會合併 Cargo features，發行依賴以單獨的 `-p rita_player` 檢查。[平台矩陣](platforms.md#m2-15-渲染資產) · [驗收](validation/M2.md#第十五批-m2-15-平台-shadertexture-變體)

### 像素品質的核心契約

| 項目 | 設計 |
| --- | --- |
| 內部解析度 | 初始測試 320×180 與 640×360，可由 profile 選擇 |
| 最終放大 | 預設 nearest + 整數倍率 + letterbox；非整數縮放另列選項 |
| 小於內部解析度的視窗 | 保留 Pixel 基準，nearest 等比縮小。無面積時不送幀 |
| 世界與像素 | 模擬保留連續精度；snap 僅作用在 rendering camera／presentation |
| 正交穩定 | 依 camera right／up 的投影格線對齊平移，保留未對齊相機 |
| 平滑平移 | 記錄 snap 差值，於最終合成補償；預留 overscan，驗證邊緣無空洞 |
| 自由旋轉與透視 | 以受控 aliasing 為目標；平移 snap 無法保證任意旋轉、縮放、深度都完全穩定 |
| 材質取樣 | 最終 nearest 不代表所有材質禁用 mipmaps；依風格與距離選擇取樣，降低遠景閃爍 |
| 抗鋸齒 | 起始基準不使用 TAA／FXAA；需要時以 profile 實驗並驗證邊緣與殘影 |
| 光影與調色 | 分開控制明暗階梯、材質 ramp、陰影和選用的 palette／dither |

正交且固定方向、固定縮放時，垂直世界範圍 `S` 與內部高度 `H` 對應 `world_units_per_pixel = S / H`。像素對齊應在相機的 right／up 軸上計算，不能直接對世界 X／Z 座標四捨五入。透視模式中，不同深度對應不同世界像素尺寸。

t3ssel8r 公開介紹過低解析度渲染、相機 snap 與放大時位移補償；這支持先驗證正交平移的設計方向，但不構成任意視角零抖動的保證。[作者的 Subpixel Camera 說明](https://www.youtube.com/watch?v=NutO1jzuVXU)

每項效果要指定座標空間：輪廓厚度以內部像素計；dither 明確選擇畫面或表面座標；陰影穩定使用光源空間策略。輪廓深度比較需考慮正交／透視的深度還原，不能對兩種投影共用未解釋的 raw-depth threshold。

先定義兩種可組合的研究 profile：

- **Pixel Diorama**：檢驗偏 t3ssel8r 方向的分階光照、清楚輪廓、正交構圖與旋轉時的表現。
- **Retro Horror**：檢驗偏《SIGNALIS》方向的低解析度、低多邊形、暗部氣氛與近距離透視。

這兩項是 RitaEngine 對美術方向的設計拆分，並非對參考作品內部技術的描述；《SIGNALIS》的比較依據可取自[官方畫面與 press kit](https://rose-engine.org/signalis/)。

### GPU 與輸出的契約

光照在 linear space 計算，最終 SDR 輸出只做一次正確的 sRGB 編碼；profile 需定義色階與 palette 所在的色彩空間。GPU buffer layout 明確指定對齊，避免直接把一般 Rust struct 當 WGSL buffer。

Renderer 接受可更新的 offscreen target 尺寸；Surface／window 是 host 的責任。Viewport output 描述至少包含尺寸、格式、色彩空間、alpha 慣例、frame ID、resource generation 及有效期。

正式輸出契約不要求每個 backend 交換 `wgpu::TextureView`。CPU image、同 device GPU image 或平台原生輸出透過 adapter 協商；原生 handle 留在 host／backend。遊戲的材質、scene、Blueprint 不保存 device handle 或平台 API 型別。

縮放與拾取共用 viewport rect、letterbox、DPI、snap 補償和相機矩陣。非同步 object-ID readback 必須帶 frame ID 與當幀 ID 對照，避免移動／刪除物件後選到其他 entity。

## 7. GPUI Editor 與 viewport 整合

### M3-01 專案與 Editor Shell

[rita_editor](code/editor-main.md) 為 Windows x64 獨立 GPUI 程式，直接依賴核心、渲染契約和 wgpu 後端。M0 的實驗介面仍留在 rita-m0，Player 不連結兩者。M3-02 接入 v1／v2 原稿與獨立 Edit World。M3-03 由 Inspector 透過共用交易微調位置，M3-04 以同一入口編輯階層。

**來源與生命週期。** [Project.open](code/editor-project.md) 由 .rita 所在資料夾解析 assets，入口 scene 與其資源鍵一律相對於該資產根。逐段核對存在性和大小寫，檢查正規化後仍在對應根內。透過 SceneDocument.decode 和 rebuild 檢查原稿及完整相依集合，失敗不安裝替代資料。這是受信任的本機開發目錄，沒有對並行換檔提供檔案系統快照或沙箱保證。啟動若失敗會輸出原因並結束。視窗中重新開啟時只允許一項候選工作，背景讀取與裝置建立都成功才替換。失敗由 Console 回報並沿用舊專案。每次成功替換都遞增視窗內的專案世代，與持久版本及 M2 shader revision 分開。

**預覽資料。** [Edit World](code/scene-document.md) 按父先子後順序建立實體，以 TransformPlugin 傳播世界變換，保留局部變換、父 ID 和 layers。執行期與工具共用 MeshInstance.render_object，頂點與貼圖以不可變 Arc 共用。Hierarchy 保留隱藏的父節點，Viewport 依遮罩選擇物件。面板借用唯讀快照，修改由命令處理器建立新投影。只有明列另存才輸出複本。Inspector 色塊是由線性基色作 1/2.2 次方得到的近似顯示值，未含貼圖和光照。

**按需呈現。** 每個專案有獨立的 Renderer。以 GPUI 量得的實體區域產生 [ViewportPlan](code/viewport.md)，Pixel 和 3D 都取自同一個正交鏡頭。顯示計畫改變才提交，最多等候一張讀回。舊計畫的結果不顯示。共用 Frame.bgra 執行補邊取樣與色序轉換，舊圖延至下一次繪製釋放。靜態工作區無持續重繪要求。詳見[流程圖](code/README.md#m3-01-專案與-editor-shell)及[驗收](validation/M3.md)。

### M3-02 場景 schema 與穩定引用

[SceneDocument](code/scene-document.md) 持有作者排列、局部 TRS、顯式父 ID、材質 GUID、材質庫鍵和 PixelProfile。v1 先嚴格解析，再於記憶體轉成 `rita.transform` 和 `rita.mesh_instance` 兩種元件。v2 按鍵和元件版本辨認，鍵語法與 SceneTypeRegistry 相同。原稿不依賴 Rust 型別名稱、Bevy Entity、資產 handle 或 GPU revision。場景允許多根，[Gate](../crates/rita_demo/assets/gate.scene) 以同一格式表示單根模板。M3-10 已接入實例與覆寫。

原稿中的未知元件按原文留在原位置。Editor 顯示診斷，投影略過該元件。必要元件版本不支援時拒絕開啟。每次重建配置新的 World、穩定 ID 索引和 ChildOf 關係，更新一次 TransformPlugin 後抽取渲染物件，不建立遊戲排程。共用載入器允許執行期初載使用替代材質，Editor 的候選必須有完整相依。原稿和預覽的生命週期分離，另存只編碼原稿。

[CLI 修復](demo-guide.md#m3-02-場景遷移與引用修復) 逐項比對原始引用，替換所有命中的已知父節點或材質引用，材質庫可明列新鍵。映射不連鎖，不改節點身分或未知元件。編碼前驗證結構、資源及專案標籤。僅能在來源旁建立新檔，不改 .rita。專案登錄表、一般編輯交易和覆寫既有場景分屬 M3-09、M3-03、M3-12。[流程](code/README.md#m3-02-場景-schema-與穩定引用) · [驗收](validation/M3.md#m3-02-場景-schema-與穩定引用)

### M3-03 EditorCommand 與 Snapshot

[命令處理器](code/editor-commands.md) 在 rita_editor 的 Project 內，不依賴 GPUI 型別。原稿、Edit World 和 Journal 由 Project 私有管理。EditorSnapshot 在同一個不可變借用內提供原稿、診斷、預覽、source 和 revision。CLI 輸出作者資料、版本資訊、診斷與目前生效的相機。Inspector 和 Viewport 使用同一快照介面。GPUI 按鍵捕捉建立當時的目標及版本，跨專案事件另檢查視窗世代。

每個 Transaction 包含交易 ID、預期 revision、source 與有序命令。source 由設定、入口、已讀相依的內容摘要及 v2 原稿計算。重開從 revision 0 開始，工具可在不同程序預覽、再提交同一檔案。相同 revision 但內容不同時拒絕，提交與另存還會重讀磁碟檢查已知來源。這項檢查沒有鎖定檔案系統。

每筆 EditorCommand 指向實體 ID、元件鍵和欄位。core 在候選複本檢查欄位型別與完整階層，Editor 對每筆材質更換及最終候選重建投影。預覽只回傳逐筆差異。提交一次安裝候選並保留一筆提交前原稿，最多保留 16 筆。任何一筆失敗都丟棄整批。commit 後 Viewport 將版本不同的在途讀回作廢，即使畫面尺寸和模式不變也會重繪。交易在呼叫執行緒同步驗證和重建，適用目前的小型場景，未驗證大場景延遲。

M3-03 開放 TRS、圖層和材質欄位，GPUI 提供位置微調與另存。M3-05 擴展至反射表單，M3-08 已接入 Undo／Redo，dirty 提示留待 M3-12。[流程圖](code/README.md#m3-03-editorcommand-與-snapshot) · [操作](demo-guide.md#m3-03-快照與批次修改) · [驗收](validation/M3.md#m3-03-editorcommand-與-snapshot)

### M3-04 Hierarchy

[作者樹](code/scene-hierarchy.md)操作對象為 SceneDocument 的節點，順序保留在原稿。Edit World 仍按父先子後重建。GPU ID、ECS Entity 和陣列索引都不參與關係持久化。GPUI 用穩定實體 ID 記住選取與展開項目，明確提交交易後才切換至新節點。刪除後優先回到原父節點，否則依遮罩選擇第一個可見節點。

**複製及引用**　共用交易使用 `rita.hierarchy` 命令空間。複本根指定新 ID，子 ID 為 BLAKE3 對 `rita.hierarchy.v1` 的 ASCII bytes、複本根和來源節點兩個大端序 16-byte ID 計算所得的前 16 bytes。先產生完整對照再複製作者資料，來源子樹外的父 ID 和實體目標保持原值。`rita.entity_ref` v1 為選填、單一同場景強引用，僅作作者資料校驗，刪除仍被外部引用的節點會失敗。材質 GUID 和未知元件原文不參與實體替換。重號一律拒絕，當次開啟用過的 ID 和入口標籤鍵不再分配。v2 另存後若 .rita 有已刪節點的標籤，列出診斷並略過，原專案不改寫。

**換父**　使用者明選保留局部或世界變換，預設世界。保留世界時，以新父世界矩陣的逆乘原世界矩陣，轉回局部 TRS。正交性、有限性、正縮放及子樹完整矩陣都要通過檢查，不能表達的剪切回報錯誤，使用者可自行改選局部模式。兩者都拒絕自己、後代、缺失目標以及違反模板單根限制的操作。[流程](code/README.md#m3-04-hierarchy) · [驗收](validation/M3.md#m3-04-hierarchy)

### M3-05 反射式 Inspector

**反射邊界**　每個 Project 持有一份[作者型別表](code/scene-inspector.md)。用穩定元件鍵和版本連結到 Bevy Reflect 的 TypeInfo、具體 Serde 轉換與欄位規則。作者資料與 ECS 分開登錄，例如原稿的 XYZ 歐拉角可以保留超過一圈的數值。只註冊執行期元件不會自動授權寫入。sample.gate v3 示範額外作者元件，opening 有範圍限制，label 唯讀。編輯器外的核心仍把它當不透明資料。

**授權及輸入**　inspect 從原稿取得位置、旋轉、比例及元件，從同一版本的投影取有效材質。遞迴展開具名 struct，命令只接受登錄的葉路徑，例如 stats.hp。數字、布林、字串、1 至 4 個數字的向量和無載荷 enum 有預設控制項。其他版本或不符的原稿留在唯讀群組，不重編。可在 [WIDGETS](code/editor-inspector.md) 依元件和欄位登錄 GPUI 函式。視窗及 CLI 共用 Schema.replace 的欄位規則和候選驗證，唯讀與範圍限制也適用批次命令。候選不通過就保留原稿和畫面。

**場景 v2 選填擴充**　未使用欄位時沿用原格式。舊版讀取器嚴格拒絕陌生頂層鍵，含新欄位的複本請用新版開啟。

- `camera` 保存 Editor 預覽相機。未指定時用 .rita 的 camera，未指定 projection 時為 Orthographic。首次編輯寫入整份有效鏡頭，其後獨立於入口設定。Pixel 在正交時保留格線穩定，Perspective 略過 snap，輪廓帶入透視深度旗標。遊戲相機控制器由 runtime 管理。
- `material_overrides` 以 32 位小寫十六進位材質 GUID 作鍵，每筆僅寫被修改的 base_color、unlit 或 no_outline。resolve_scene 在解析共用材質時套用，場景內相同 GUID 一起變更，其餘欄位仍讀外部庫。未使用的覆寫留存，日後再次引用同一 GUID 才會生效。此功能沒有改寫庫、跨場景同步或 Prefab 實例繼承。
- `rita.camera` 和 `rita.material` 是命令使用的場景級空間。前者 target 固定為 scene，後者須為當下投影中使用的材質 GUID。節點欄位以實體 ID 定位。每筆檢查後回讀實際型別值，完整批次只提交一個版本。

[流程圖](code/README.md#m3-05-反射式-inspector) · [操作](demo-guide.md#m3-05-反射式-inspector) · [驗收](validation/M3.md#m3-05-反射式-inspector)

### M3-06 Viewport 操作與 picking

**工作視角**　[Orbit](code/editor-navigation.md) 從快照有效相機取值，保留一份基準和目前視角。Pixel 與 3D 共用目標、角度、倍率和投影。平移依目前鏡頭目標的 clip.w 與投影矩陣的水平、垂直基向量，將位移比例還原成世界距離。拖曳與縮放不增加 revision，不建立歷史。修改生效鏡頭、換案或 Home 會還原基準。M3-07 把手採用顯示幀的工作視角。

**座標**　GPUI 在 prepaint 記下 Stage 的邏輯起點、視窗大小、DPI 和實體寬高。顯示影像與游標共用取整後的實體起點。事件點乘 DPI，修正整數像素往返誤差後向下取整，減去舞台起點。只交付舞台內座標，含留邊。`RenderOutput.pick_texel` 再扣 `ViewportPlan.origin`、拒絕留邊並依當幀 grid 反查 ObjectId，和 BGRA 放大取樣一致。正交 Pixel 有補邊和 snap，透視與 3D 無補償。

**讀回生命週期**　[Viewport](code/editor-viewport.md) 將送出的計畫、工作視角、原稿版本及 RenderOutput 綁在一起。影像讀回核對 frame ID、附件世代、尺寸和 grid 後才能顯示。連續拖動時可顯示已完成的中間幀，下一幀還在讀回時不接受點選，以免向新附件索取舊畫面的 ID。

**選取規則**　左鍵凍結當時的場景版本、畫面和 Stage。GPU 同時只讀一個 R32Uint，連點只保留最後一個意圖。新提交使舊附件失效。GPUI 回呼檢查專案世代，換案銷毀舊 renderer。視窗尺寸或 DPI 失效、切換計畫、拖曳、失焦或其他面板操作會使先前結果失效。只有命中目前可見的穩定 ID 才清除輸入草稿，展開階層、定位該列並顯示 Inspector。背景、留邊、刪除確認或選父模式維持原選取。Cutout 按可見片元，Blend 可點穿，沿用 M2-09。

[流程圖](code/README.md#m3-06-viewport-操作與-picking) · [控制方式](demo-guide.md#m3-06-viewport-操作與-picking) · [驗收](validation/M3.md#m3-06-viewport-操作與-picking)

### M3-07 Transform gizmos

**擷取與投影**　Windows Editor 的 Tools 在 Browse 模式綁定單一可見節點。Select 為預設。左鍵先比對原稿版本、顯示幀、工作相機、Stage 和工具。把手命中優先，未命中才走 M3-06。以已補償 Pixel 偏移的畫面和未量化工作鏡頭為基準，扣除舞台原點與留邊，以邏輯像素計算投影軸及環，繪製和命中共用線段。透視移動以齊次 w 的變化反算，超出消失點拒絕。彩圖放大後才疊工具，保留場景 ObjectId。core、Player 與 renderer 契約無新增 UI 依賴。

**局部與世界**　按下鎖定父世界矩陣 P、原局部矩陣 L 與投影。Local 移動沿原局部旋轉後的軸、旋轉後乘四元數、縮放乘指定分量。World 移動以 P 的逆轉回局部向量。世界旋轉及縮放 D 取 `P⁻¹ D P L` 的線性部分並保留原局部位置，使選取樞紐不移動。要求正行列式、正規化軸間內積絕對值不超過 1e-5、TRS 重組逐元素誤差不超過 `1e-4 × max(1, abs(value))`。拒絕無法表示的剪切，提供 Local 提示。吸附按起點算總量，World 移動對齊絕對格點，Local 移動依相對距離。

**交易邊界**　拖曳只改 Tools 的候選姿態。從快照父先子後遍歷，包含隱藏中介，在臨時 RenderFrame 更新可見子樹。GPU 讀回只接受相符疊圖或相同目標、工具及活動軸的中間預覽。取消後丟棄未發布的預覽並在需要時重送原稿，讓彩圖與 ID 一致。放鍵重算一次，沿原 source、revision 只送有變的 TRS 欄位，四元數轉回 XYZ 角度。成功遞增一次版本與歷史。空操作、取消、換版及非法結果不提交。

[流程圖](code/README.md#m3-07-transform-gizmos) · [控制方式](demo-guide.md#m3-07-transform-gizmos) · [驗收](validation/M3.md#m3-07-transform-gizmos)

### M3-08 Undo／Redo

**歷史與版本**　[Journal](code/editor-history.md) 以兩個方向共用最多 16 筆交易。每筆保存原交易 ID、原稿和當時的來源摘要表，不複製舊 ECS World 或 GPU 資源。預覽、取消和失敗不移動歷史。新提交清除 redo，第 17 筆有效編輯淘汰最舊一筆。容量按筆數限制，歷史保存完整原稿，另有整個工作階段的交易與實體 ID 保留集合，尚未量測大型場景的記憶體成本。

**原子切換**　復原和重做先核對 source、revision、版本溢位及棧頂。Project 借用候選版本重建 Edit World、檔案清單與診斷，再核對目前與目標版本已知的依賴。成功才交換原稿與摘要表，將原交易紀錄移入另一棧並增加一次 revision。還原保留元件原文、子樹 ID 和引用，即使 source 回到舊值，先前的請求仍會過期。檔案檢查沒有跨程序鎖。

**入口**　GPUI 工具列顯示兩棧深度。成功後依 ID 恢復選取，失效時回到預設節點，取消舊拾取。CLI 的 `--session` 讀寫逐行 JSON，支援 snapshot、preview、commit 和 history。兩個入口共用驗證函式，各自持有工作階段。關閉或成功換案／重載即丟棄歷史，目前仍以 Save copy 保存內容。

[流程圖](code/README.md#m3-08-undoredo) · [操作指南](demo-guide.md#m3-08-undoredo) · [驗收](validation/M3.md#m3-08-undoredo)

### M3-09 Assets 與靜態 glTF 匯入

**資料界線**　Windows x64 [Editor 匯入器](code/editor-gltf.md) 將 glTF 2.0 靜態子集轉為版本 1 的 [CPU 模型登錄表](code/scene-models.md)。資產根的 `rita.assets.json` 同時保存來源映射和網格快照，方便以單檔替換維持一致性。上限 32 MiB，適合目前的小型專案。原有場景入口、材質庫與 PNG 繼續使用既有相對路徑。glTF 解析器沒有進入 Core 或 Player，宿主需提供登錄檔。此批沒有新增 Player 打包或平台支援。

**身分與實例**　來源和每個可繪子項有獨立的持久 GUID。子項依同來源下的唯一名稱配對，網格與預設材質使用同一子 GUID，在各自資產空間內解析。`rita.mesh_instance.mesh` 接受 `cube` 或子 GUID。Core 由共同依賴介面解出 Arc 幾何、基礎材質和場景 override，為 GPU 產生程序內 revision，不依賴特定渲染風格。Add 為可繪節點配置新 SceneEntityId，折入空群組矩陣。Assign 保留實體和 TRS，兩者均走整筆場景歷史。模型換版刷新幾何與材質，保留作者已建立的結構與姿態。Prefab 的繼承規則見 M3-10。

**一致性**　每個 Project 一張有效工作票，新工作取代舊票。背景解析只使用自有資料。發布先驗證完整快照並以候選重建 Edit World，再同步暫存檔。在同資產根的協作鎖下核對先前登錄表、專案輸入、來源與外部依賴摘要，成功替換才推進版本，更新兩棧的登錄表摘要。匯入不占用原稿歷史。鎖僅協調本引擎的發布者，無法阻止外部工具在最後一次檢查後寫入。重開時列出缺失或過期來源與引用，沿用已發布的資料。無法驗證登錄表或解析場景指定的網格時拒絕候選。

[流程](code/README.md#m3-09-assets-與靜態-gltf-匯入) · [格式和操作](demo-guide.md#m3-09-assets-與靜態-gltf-匯入) · [驗收](validation/M3.md#m3-09-assets-與靜態-gltf-匯入)

### M3-10 最小 Prefab

**來源和實例**　單根 `kind: template` 使用 v2 場景格式，另存新模板會取得 `template_guid`。同一場景以來源鍵和 GUID 雙向核對，兩者都必須吻合。來源和宿主使用同一材質庫，模板不繼承場景級材質覆寫、相機或渲染設定。來源可使用已登錄模型。首版不允許模板含實例，也不支援跨庫或自動尋找搬移的來源。

**資料與修復**　`prefabs` 每筆含版本 1、來源相對鍵、GUID、原始 bytes 的 BLAKE3 摘要、來源根、實例根、成員對照與 overrides。場景 `nodes` 同時保存上次成功展開的記錄，受同一份 4 MiB、1024 節點和 64 層限制。缺檔或來源變動時，仍可開啟上次的展開結果，另存作者檔並診斷差異。更新由 Refresh 明確提交。換版不按陣列索引配對，新增、刪除或改掛節點需明示接受結構變動，換根或替換來源身分直接拒絕。未覆寫值在成功更新時跟隨來源。

**差異與交易**　根沿用實例 ID，子 ID 用 `rita.hierarchy.v1` 和兩個固定寬度大端 ID（實例根、來源節點）求 BLAKE3 前 16 bytes。先重映射 parent 與已知 EntityRef，再回放實例差異。反射欄位命令記錄來源節點、TypeKey、元件版本、欄位鍵與目的場景中的值。明確等值覆寫仍保留，只有 Revert 刪除差異。現有型別未開放 null 欄位。複製整份實例重算內部引用，外部目標不變。實例內不接受局部增刪、換父或整組網格替換。一般材質 GUID 欄位仍可透過 Inspector 覆寫。

**發布界線**　交易在預覽和提交時都要驗證來源摘要、場景版本與候選依賴。Refresh、Revert、複製和刪除可以整筆復原，復原不寫回模板。若還原到舊來源，會提示重新核對。`--flatten-as` 逐實例重讀來源並比對重建結果，任何衝突都不能產生執行用場景。Runtime 拒絕仍帶連結的作者原稿。M3-11 建立 Play World 時共用相同的核對流程，M5 再接入正式 Builder。

[流程](code/README.md#m3-10-最小-prefab) · [操作](demo-guide.md#m3-10-最小-prefab) · [驗收](validation/M3.md#m3-10-最小-prefab)

<a id="m3-11-play"></a>

### M3-11 Play／Stop／Pause／Step

**生命週期**　[Play](code/editor-play.md) 在同一程序中為每局建立獨立 CoreRuntime。開局核對 Prefab 和專案輸入，展平包含未儲存交易、EntityRef 與自訂元件的 SceneDocument。由同一版本的 Edit World 依父子順序重建 Transform、MeshInstance 和穩定 ID 索引，僅共享不可變的 CPU 資產。自訂欄位保存在快照中，尚未安裝的遊戲系統不會執行。試玩時關閉作者交易及拾取。Stop 釋放局內狀態，不回填原稿或改變歷史。

**時鐘與焦點**　[Shell](code/editor-play-shell.md) 控制前景計時、裝置焦點與視窗事件。遊戲需點入才接收動作。釋放焦點會清空按鍵、邊緣與拖曳，背景時間不補跑。沿用 M1 固定時間，Pause 保留不足一步的餘額，暫停中 Step 發放一步並以零牆鐘時間立即執行。試玩行為只移動或旋轉目標、重設姿態與計數互動，Blueprint 規劃在 M4。

**回覆與回放**　回呼及 GPU 讀回使用程序內不重用的局號。編輯影格沒有局號，跨局影格即使場景版本相同也必須丟棄。同局允許前一張完成的影像先呈現，再送最新 tick，避免渲染較慢時一直沒有畫面。[案例 v1](code/editor-replay.md) 在 FixedFirst 的 PublishInput 後覆蓋完整 ActionInput，停用裝置焦點，在 FixedLast 按穩定 ID 觀測。比較兩套排程的逐 tick 動作、互動次數、局部位置與全域矩陣，浮點姿態依案例絕對誤差判定。這項檢查只涵蓋同一版本的排程一致性，跨版本玩法基準和跨平台比對留待後續。

### 編輯器與視窗後續規格

編輯器第一批面板為 Hierarchy、Inspector、Assets、Viewport、Console；之後加入 Blueprint Graph。Undo／redo 以完整交易為單位，一次 gizmo 拖曳合成一個 transaction。

Viewport 保留 **3D preview／Pixel** 兩種檢視，共用同一份場景抽取資料、相機姿態與顯示矩形。M0 已實作解析度切換：Pixel 使用固定低解析度，3D preview 依顯示像素重新渲染、當時暫限 1280×720。M2-01 已將檢視模式納入共用渲染契約，3D 來源上限為 3840×2160；原始 3D 檢視略過像素專用的 snap、輪廓、光照階梯、量化／dither 與 pixel grading，保留基礎材質、深度與照明及正確輸出色彩轉換。切換只改預覽設定，不修改資產／PixelProfile、不重設模擬。M3 的拾取與 gizmo 必須使用目前檢視的矩陣與 frame ID。

**Viewport 是最高優先級的技術驗證項。** 調研時，上游 `PaintSurface` 的 image payload 仍有 Apple 平台條件；目前讀到的接口不足以認定存在通用的外部 `wgpu::TextureView` 輸入。此結論是根據[官方原始碼](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/scene.rs)作出的整合判斷，須對選定 revision 實測。

| 路徑 | 用途 | 通過條件與成本 |
| --- | --- | --- |
| 共享 GPU 資源／合成 hook | 期望的正式整合 | backend、device、格式與同步可控；可能需要小範圍 GPUI patch |
| 原生 child surface | 平台專用候選 | 需處理裁切、遮蓋、DPI、焦點與 popup；不可假設跨平台一致 |
| GPU readback → CPU image | 低解析度原型與相容性備援 | 非同步 staging、限制更新率並量測延遲；不能只看傳輸量判斷成本 |
| 獨立預覽視窗／process | 開發階段替代路徑 | 先驗證 renderer；與 editor 的狀態連動另用明確 IPC |

即使兩端都使用 wgpu，相同 GPU 或相同 crate 版本也不等於同一 device。正式 bridge 要驗證資源共享、提交順序、fences／同步、resize、裝置失效、視窗最小化及關閉。

CPU readback 路徑仍可能是低解析度編輯器可接受的選項，但必須由實測決定。獨立預覽可解除 renderer 的開發阻塞，卻不能算完成「嵌入 GPUI 的 viewport」里程碑。

### M0 的實作決策

固定的 GPUI 0.2.2 Windows renderer 使用 D3D11；此版公開 `paint_surface` 路徑有 macOS 條件，沒有可直接使用的 Windows 外部 wgpu texture 接口。因此先採已實測的 **三個 staging buffer 非同步 readback → owned RGBA → BGRA nearest image → GPUI atlas**。不假設 wgpu 的 Vulkan／DX12 device 能與 GPUI D3D11 device 共用 handle。

Windows 首要開發 backend 為 Vulkan，DX12 保留並驗證。兩者都沿用相同 renderer 和 CPU bridge；獨立 player 直接向平台 surface 呈現。預覽以 60 Hz 為目標，M0 的量測預算是 bridge-to-image p95 ≤ 33.33 ms、CPU UI update p95 ≤ 8 ms，結果見驗收報告。CPU bridge 只供 Windows Editor，不是 mobile 遊戲呈現管線；macOS／iOS Player 規劃 Metal，Linux／Android 規劃 Vulkan，各自實測。

## 8. Rust Native Blueprint

此提案將「Rust Native」分為兩個明確階段：

- 第一階段：節點實作、驗證器與執行器均由 Rust 撰寫；圖表作為可序列化資產，由 Rust executor 執行。
- 後續選項：把相同 IR 產生為 Rust code，在發行建置時 AOT 編譯。此時才宣稱圖表本身編譯為原生程式碼。

`bevy_reflect` 的型別與函式反射可用於註冊、Inspector 及函式包裝，但完整 Blueprint 仍需要控制流程、型別檢查、狀態、除錯、圖表格式與遷移規則。函式反射需啟用對應 feature，泛型亦需具體化。[反射功能與限制](https://docs.rs/bevy_reflect/latest/bevy_reflect/)

```mermaid
flowchart LR
    Rust["Rust node registration"] --> Registry["NodeRegistry"]
    UI["GPUI Graph Editor"] --> Graph["Versioned graph asset"]
    Graph --> Validate["Type / flow validation"]
    Registry --> Validate
    Validate --> IR["Typed IR + source map"]
    IR --> VM["Rust executor"]
    IR -. 後續選項 .-> AOT["Rust code generation"]
```

### 節點與資料契約

`NodeDescriptor` 包含穩定 type key、版本、分類、顯示名稱、pin 定義、預設值、讀寫效果、是否可暫停與實作入口。先用手動註冊驗證設計，再提供程序巨集減少樣板程式。

資料 pin 支援 bool、整數、浮點數、Vec2／Vec3、Quat、Color、String、enum、struct、EntityRef 與 AssetRef。控制 pin 與資料 pin 分開；轉型以明確節點表示。圖中只保存 owned values 與受驗證的 handles，不保存跨 tick 的 Rust borrow。

### 執行語意

1. 將圖表編譯成簡單的型別化 IR；保留每個 instruction 對應的 node ID 與 pin。
2. Pure nodes 只計算資料；有副作用的節點依 execution pins 順序執行。
3. 拒絕沒有顯式 loop／delay 的非法循環；合法 loop 受每 tick 指令預算限制。
4. 第一版有世界副作用的圖表在明確的 exclusive 階段執行。先保證結果可理解，再依已驗證的存取集合細分並行工作。
5. World adapter 的即時寫入與延後結構命令分開定義；spawn／despawn 等命令在規定邊界套用。需要讀到結果的節點使用明確 commit 或下一 tick 的結果。
6. Delay／非同步節點保存 continuation；entity 移除、停止 Play 或圖表換版時可取消。背景工作無權直接修改 World。
7. 錯誤附帶 graph、node、entity 與 tick 資訊；斷點、單步、watch values 透過 editor debug protocol 顯示。

節點宣告存取效果不會自動讓 ECS 理解任意原生函式的副作用；executor 必須限制可用的 world adapter，或將呼叫包在可驗證的系統存取模型內。指令預算能中止圖表迴圈，但無法強制中斷已阻塞的原生函式；節點作者需遵守不阻塞的執行契約。

每個 graph instance 分離共用程式、實體狀態與暫停狀態。圖表熱更新先驗證新版本，再在 tick 邊界替換；第一版明確重設該 graph 的執行狀態，後續才做相容狀態遷移。

### M4 執行預算與驗證規劃

驗證器分三步。M4-03 從事件入口檢查連線、型別、循環與不可達節點，未連接的編輯片段可報警告。M4-05／07 在測試 World 以固定輸入觸發事件和取消。M4-13 對 Editor Play 和 Player 實際執行相同案例，核對每個實例的事件與副作用。只靠靜態遍歷無法判斷門有沒有真的打開。

| 計量單位 | 檢查時機 | 超限處理 |
| --- | --- | --- |
| 每實例每 tick 的 IR 指令、呼叫深度 | 取指、呼叫及同 tick 再入前，共享同一份當 tick 配額 | 停止該執行路徑。其他實例仍可前進 |
| 每實例的持有資料位元組、事件與 continuation 數 | 配置、複製或排隊之前使用受檢的大小運算，跨 tick 仍計入未釋放量 | 拒絕該次配置或排隊。完成、取消、換版及 Stop 釋放相應計數 |
| 各類上限的版本與實際用量 | M4-05 固定測試設定，M4-10 送出結構化診斷，M4-13／15 比對不同 host | 附 graph、instance、entity、node／pin、tick、預算類別、上限和請求量。測剛好達上限及多一單位 |

限制以型別化資料與 IR 操作計算，避免依據平台指標大小或排程時間決定玩法。即時寫入的既有副作用沿用 M4-06 的時序，錯誤不會回滾整個遊戲世界。原生節點耗時另行量測，這些預算不提供原生程式隔離。

Rust 節點程式碼更新與 graph 資料更新分開處理：前者初期採重編譯與重啟預覽，後者可熱載入。若未來要求原生動態外掛，需要獨立設計版本化 ABI 與卸載生命週期。

第一個示範圖：`OnInteract → 檢查門鎖 → Branch → 開門 → SetCameraMode`。同一份圖能在 editor Play 與 standalone player 執行。

## 9. 資產、場景與後續系統

`bevy_asset` 管理載入、handles 與變更；RitaEngine 的 importer 把檔案轉成 CPU 資產，再由 renderer 準備 GPU 資源。需要自行註冊 loaders，不能把 AssetServer 視為現成的所有格式 importer。[Bevy 資產系統](https://docs.rs/bevy_asset/0.20.0/bevy_asset/)

M1-06 已接入 v1 場景與材質庫。背景 SceneLoader 解析穩定 ID、父子關係、程序化立方體、線性材質及 PNG。主執行緒在房間根節點下安裝共用 MeshInstance，更新後可讀取世界座標。缺少貼圖或材質時提供替代內容與診斷。M1-07 已從 ECS 抽取模型矩陣、資產版本與不可變的頂點、索引及紋理切片。wgpu 每個 device 保有自己的快取，依版本更新資源並移除無引用項目。M1-08 的 RenderFrame 攜帶 DebugView，宿主能在模擬暫停期間切換檢視。每個網格版本共用局部包圍盒，wgpu 以相機與實體矩陣逐幀剔除完全在視錐外的物件，保留其快取。M3-09 已接入靜態網格，後續再加入 graph、骨架與動畫。[CPU 資產](code/cpu-assets.md) · [匯入格式](code/scene-asset.md)

專案資料建議分為 `assets/` 原始資產、`scenes/`、`graphs/`、`settings/` 及可重建的 `cache/`。序列化格式含 schema version 與穩定 ID；資產移動保留 GUID。Prefab 必須定義 instance overrides 與引用修復，不只複製一串 entities。

熱載入流程：檔案變更 → 背景解析與驗證 → 發布新 revision → 主執行緒套用 → GPU cache 更新。失敗時保留上一個有效版本並顯示錯誤；shader 換版亦需驗證 bind-group／pipeline layout。

可玩引擎後續還需要角色碰撞、物理、動畫、音效、遊戲 HUD、存讀檔與發行打包。物理採維護中的 Rust 生態方案並於導入時核對版本；不在第一個像素渲染驗證中自製完整物理引擎。多人同步、完整材質圖與動態原生程式碼熱更新列為後續擴充。

### 9.1 內容製作與執行的分界

以下是 M1-14 至 M6 的設計決策，實作進度另見[目前狀態](current-status.md)。[Acacia 研究紀錄](acacia-review.md)列出採用理由及差異。以 Pixel Room 的兩扇門驗證同一份內容能由人與工具接續編輯，並由 Player 獨立執行。

持久的擺放、初始值、資產引用及事件綁定存入可編輯原稿。Rust 定義元件、系統和 Blueprint 節點，也可在遊戲中生成臨時物件。正式關卡不得靠啟動程式偷偷補上 Editor 看不到的門或重設作者參數。M1 展示程式繼續作為回歸基準，隨 M3／M4 將示範內容與互動逐步移入原稿。

| 資料 | 擁有者與寫入時機 | 重建與失敗規則 |
| --- | --- | --- |
| 場景、圖表、資產登錄表 | 場景和圖表由 Save 保存，模型登錄表在明示匯入或重連成功時發布 | 納入版控，保留 schema 版本與未知資料。無法無損讀寫時唯讀開啟並診斷 |
| Edit World、匯入快取、IR | 從指定原稿版本衍生 | 可刪除重建。失敗保留上一個可用版本並標示過期，禁止以舊結果冒充新建置 |
| Play World、Player World | runtime 在 tick 邊界修改遊戲狀態 | Stop 不回寫原稿。遊戲進度另由 Storage 保存，以場景及實例穩定 ID 恢復 |

### 9.2 來源路徑、身分與匯入

1. M1-14 沿用 [v1 JSON](code/scene-asset.md) 的根目錄相對鍵、正斜線、大小寫與 16-byte ID。保留 v1 嚴格解析，新增欄位用新版讀取器和顯式遷移。持久格式明訂編碼、位元組序與大小上限，配置前檢查長度、乘法和平台轉型。唯讀資產與可寫存檔分開注入。

   本批已實作 [RRF1 引用清單](code/portable.md)，包含場景 GUID 與有序實體 ID。遊戲透過 PlatformServices.storage() 查詢選用能力，無服務回 Unsupported。Windows Player 使用 [DesktopStorage](code/player-storage.md) 在背景將一個數字槽寫入同目錄暫存檔，同步成功才替換。每槽最多 1 MiB，取消等待不代表提交已撤回。遊戲進度尚未接入。
2. M3-09 已將模型的 `AssetCatalog` GUID 到路徑對照持久化，增加反向唯一性檢查。專案資產首次登錄配置 `AssetGuid`，搬移只改映射及路徑提示，複製配置新 GUID。舊檔的路徑引用遷移時解析一次。找不到來源時列出受影響的引用，由使用者確認重新連結，禁止依同名猜測。跨平台大小寫碰撞在匯出前報錯。
3. 子資產按父 GUID 和穩定的來源識別配對，禁止依匯入列序重新綁定。找不到唯一對應時保留失效引用。GPU 的 `rita_render::AssetKey` 與 revision 只管理繪製快取，不作為專案路徑或存檔鍵。
4. M3 匯入在暫存區驗證，M5 cooker 追蹤入口的完整相依集合。快取鍵涵蓋來源及相依內容摘要、匯入器版本、設定與 target。驗證清單與輸出後才原子切換版本，取消或中斷時沿用上一版。Editor 可顯示替代資產，正式包遇到缺件、過期或不支援的必要功能必須停止並列出引用鏈。

### 9.3 場景和 Prefab 共用節點格式

場景可有多個頂層節點，Prefab 是同一 schema 中可引用的單根子樹。場景節點使用 `SceneEntityId`，Blueprint 圖節點另有圖內 ID。兩者透過明確的 EntityRef 綁定，禁止依名稱、陣列位置或執行時 Entity 查找。Alpha 只接受一層實例及屬性覆寫。

1. 實例保存來源 GUID、來源版本、實例根 ID、覆寫表版本與差異。差異鍵為來源節點 ID、元件 TypeKey、穩定欄位鍵。未覆寫值跟隨來源，Revert 刪除差異。區分未覆寫與顯式空值。
2. 展開前驗證引用、階層、容量及型別。根沿用實例 ID，子節點以版本固定的規則由實例根 ID 和來源節點 ID 推導。先建立完整映射，再修復內部父子與 EntityRef。外部引用維持原目標。複製實例時換根並重算，重開同一實例時結果必須相同。
3. 重複 ID、循環或巢狀實例拒絕展開。來源刪欄、改型或刪除被引用節點時保留原差異、標出衝突，允許明確重綁或捨棄，解決前阻擋 Play 和匯出。禁止局部寫入 World。結構覆寫與自動三方合併留待後續。

### 9.4 編輯交易、試玩與打包

GPUI 和無視窗工具共用不含 UI 型別的命令處理器。場景驗證由 core 提供，圖表驗證由 Blueprint 提供，Editor 組合兩者。工具讀取快照後可先預覽差異，再以相同預期版本提交。驗證目標、型別、引用及 revision 後一次套用整批命令，成功只遞增一次版本並建立一筆可復原紀錄。任一失敗回報命令位置與原因，原稿、歷史及 Edit World 均保持原樣。Undo／Redo 也產生新版本，避免舊命令誤用。外部檔案變更需重新核對版本。

M3 先用同程序、不同 World 的 Play 工作階段。Play 固定原稿快照，Pause／Step／Stop 經同一控制介面，Stop 取消待辦並捨棄遲到回覆。M4 圖表熱更新是顯式換版，驗證失敗保留舊圖。程序崩潰仍可能影響 Editor，若實測需要隔離，再以相同控制測試驗證子程序實作。

M5 由 Builder 依 BuildProfile 選擇 target 和能力，將實例展開結果、已驗證 IR、資產清單與版本寫入資料包。Player 只需要讀取執行資料，排除 GPUI、編輯歷史、匯入器與原始專案路徑。核心及 Blueprint 維持平台中立，平台服務由 host 提供。M6 比對同一輸入下的事件、門鎖狀態及存檔恢復結果。

<a id="nova-contracts"></a>

### 9.5 從修改提案到可重現驗收

[OP Nova 研究](op-nova-review.md)後的規劃中，M3-08 交易歷史、M3-09 靜態模型匯入、M3-10 最小 Prefab 與 M3-11 隔離試玩已落地，可靠保存與建置仍待實作。[里程碑](roadmap.md#nova-plan)分批交付，現況以[程式流程](code/README.md)和各批驗收為準。圖中的資料名稱描述契約，尚未固定檔名或公開 API。

```mermaid
flowchart TD
    UI["GPUI 或 CLI"] --> Preview["核對 source、revision，預覽有序差異"]
    Client["選用的外部工具"] -.-> Preview
    Preview -->|取消或衝突| Keep["保留目前原稿與歷史"]
    Preview -->|提交時再次驗證| Owner["Project 發布一筆交易"]
    Owner -->|Undo 或 Redo| Owner
    Owner -->|固定目前快照| Play["隔離的 Play World"]
    Owner -->|明確保存| Saved["已保存的場景與依賴"]
    Saved --> Build["Builder 封裝並產生回執"]
    Build --> Player["獨立 Player"]
    Inputs["相同案例與固定 tick 輸入"] --> Play
    Inputs --> Player
    Play --> Compare["按案例、內容版本和 tick 比對"]
    Player --> Compare
    Compare --> Report["事件差異、關鍵畫面、人工結論與環境紀錄"]
```

**M3-08～12 的寫入規則**

1. **預覽與提交**　修改提案沿用 Transaction，保留原始 source、expected_revision、transaction_id 和有序命令。預覽回傳 Receipt 的欄位差異，不能寫檔、消耗 ID 或移動歷史。提交重驗相同輸入，若修改命令或換版須重新預覽才能沿用審核結果。直接操作和 gizmo 仍可一次提交。CLI 可重新開檔驗證已保存版本，不能因此取得另一程序內的未存歷史。
2. **復原與重做**　先看棧頂，重建候選原稿、引用和 Edit World，確認來源及依賴仍有效才一起發布、移動紀錄並遞增 revision。復原可還原原 ID，已使用的交易 ID 與保留的實體 ID 不重新發給新操作。沿用 16 筆上限，新的有效編輯才清掉 redo 分支。失敗、空操作和取消不消耗歷史。首次重開按既有規格建立新工作階段，歷史不跨程序持久化。
3. **匯入與 Prefab**　worker 只接收不可變輸入，帶工作 ID、來源 GUID、內容及依賴摘要、匯入器版本。暫存區與正式登錄表分開。Project 收件時再核對版本、必要子資產和引用，逐個匯入單位完整發布。遲到、取消、失敗均有明確結果。來源變更使 override 失效時保留差異供人修復。
4. **保存與試玩**　dirty 比較目前與上次保存的原稿內容，撤銷回已存內容可以清除 dirty，即使 revision 已前進。保存前重讀磁碟基準，遇外部變更保留本機修改供另存或重新載入。先寫同目錄暫存、驗證再原子替換，失敗保留可回復版本。Play 可固定未存快照，正式建置只取明確保存的來源。若有未存變更，顯示兩份版本差異，讓使用者選擇先保存、沿用已存版本或取消。缺少指定版本時報錯，禁止以其他範例代替。

### 9.6 固定 tick 重播與審核資料

**輸入與觀測點**　M3-11 的測試驅動器先在無視窗 Play 重用 M1-03／04。每個案例保存格式版本、案例 ID、起始場景和相依內容摘要、初始狀態或存檔、固定步長，使用隨機時另記種子與演算法版本。M4 加入 graph／IR 及預算設定版本。跨 target 用相同邏輯來源識別比對，各自另記 cooked 變體與執行檔版本。

- 在 FixedFirst 記錄或注入 [ActionInput](code/input.md) 的 movement、travel、look_delta 及有序 edges。同一 tick 不混用真人輸入。按模擬 tick 消費，零步不取、追趕逐步取，Pause／Step／Stop 以獨立有序控制紀錄驅動。每次開局分配新 session，停止後舊回覆作廢。涉及非同步服務的可重現測例以平台替身在指定 tick 交回結果，實機服務另驗。
- FixedLast 在結構命令和 Transform 傳播後按穩定 ID 記錄觀測值。事件保留先後次序，離散值精確比對，浮點欄位由測例預先定容差。正常比對先核對案例與輸入摘要。故障注入測例另標刻意改動的 tick，與原基準並列，排除在正式通過結果之外。首次分歧回報 tick、目標、欄位、預期與實際，圖表再附 source map。輸入缺步、版本不相容或來源不同，標為不可比較並指出原因。
- M5-09／12 由驗收工具要求指定 tick 的渲染快照。取圖時固定相機及插值條件，核對 session、tick、frame ID 和 target generation。延遲讀回可以等待，禁止用下一幀冒充。使用 M2 的 renderer 契約，額外資料由 host 對照，不把 GPUI 或 wgpu 物件放進核心。量效能時關閉額外擷取。

**最小報告**　M5 由工具彙整下表，M6 在乾淨環境重跑。機器可讀 JSON 為原始紀錄，離線 HTML 以相對路徑連結 PNG 與差異。審查意見另存，保留原始結果。報告不隨 Player 出貨。

| 資料 | 必要內容與判讀 |
| --- | --- |
| 案例與執行 | 輸入版本、場景、動作、tick、狀態斷言、首個差異、結束原因。超時或超預算記錄「未完成」，不能推論關卡無解 |
| 關鍵畫面 | 拒絕開門、取得鑰匙、門開、切鏡、讀檔後的指定快照。記錄 profile、尺寸、backend、基準、差異量和容差。缺圖列缺件，人工逐張標記待審、通過或返工 |
| 建置與執行環境 | M3-14 起記錄 request ID、來源、target／ABI、BuildProfile、builder、工具版本、結果與產物摘要。M5 加入 manifest，裝機前核對回執。M6 再附 commit、lockfile、設備、OS、driver 和實測範圍 |

**取捨**　玩法斷言、畫面比對、人工審核、原生輸入和實機資格分欄記錄。快照更新後舊報告可供追查，不能自動轉成新版本的通過證據。即時與離屏測試走同一套邏輯，測試驅動器和報告工具不成為發行版依賴。模型調度、MCP、完整狀態搜尋和商店發布均依[後續決策](roadmap.md#10-後續擴充與決策時點)另議。

## 10. 多平台遊戲輸出與主機擴充

### 製作主機、建置主機、遊戲設備

三者分開：Windows Editor 保存共同專案並選擇 BuildProfile；builder 在適當 OS／SDK 環境建置及封裝；Player 在目標設備執行。Apple 遊戲的建置／簽章由 Mac builder 完成，不要求完整 Editor 搬到 Mac，也不承諾 Windows 本機直接完成所有平台工具步驟。

```mermaid
flowchart LR
    Author["Windows x64 GPUI Editor"] --> Project["共用 scene / Blueprint / source assets"]
    Project --> Request["BuildProfile + commit / content hash"]
    Request --> Win["Windows builder：x64 / x86"]
    Request --> Apple["Mac builder：macOS / iOS"]
    Request --> Linux["Linux builder：Linux Player"]
    Request --> Android["NDK / Gradle builder：Android Player"]
    Request -.-> Console["未來私有主機 builder"]
    Win --> Artifacts["target package + diagnostics + manifest"]
    Apple --> Artifacts
    Linux --> Artifacts
    Android --> Artifacts
    Artifacts --> Author
```

BuildProfile 區分 target triple／SDK／最低 OS、renderer／資產品質、builder、簽章參照；不在作者專案內存私密金鑰。輸出 manifest 包含版本、target、內容 hash、native dependencies 和 notices。相同 source assets 可有不同的 texture compression／shader package，cache key 必須包含 target 與 renderer。

### Runtime 可移植契約

1. Host 擁有平台生命週期；Running／Suspended 與 surface Available／Unavailable 分開。恢復重設 elapsed 基準並清輸入，不補跑所有背景時間；surface generation 失效時拒絕舊 readback。
2. CPU 資產透過可注入 reader 載入，存檔走可寫 Storage 服務；區分 bundle、sandbox、使用者與容量限制，不從 repository 絕對路徑讀取發行內容。
3. Touch、gamepad、鍵鼠都映射 actions；UI safe area、方向改變、控制器斷接及音訊中斷可轉成 runtime 事件。遊戲 HUD 不使用 GPUI。
4. 序列化／Blueprint 採固定寬度數值與明確編碼，尺寸轉換和配置檢查溢位；i686 有獨立記憶體 profile。跨架構比對事件語意，浮點結果以明確容差處理。
5. 平台服務用 capabilities 及可取消的非同步結果表達。未支援功能必須可診斷，不以成功的空實作掩蓋缺少存檔或平台服務。

### PlayStation／Xbox／Switch 的替換範圍

先以 backend-neutral RenderFrame、recording renderer 和平台服務替身驗證邊界；取得官方 SDK 後，才定案 Rust target／linker、圖形 API、shader compiler 和 native glue。保留以原生 renderer 替換 `rita_render_wgpu` 的路徑；Windows DX12 成功不代表 Xbox 已可運作，Vulkan 成功也不代表其他主機已支援。

主機 adapters 置於獨立私有 workspace，由其依賴共用引擎接口；一般 checkout 解析依賴時不需要 SDK 或私有 crate。可能的 FFI 限於 adapter，核心維持 safe Rust。詳細服務、官方接入前置條件及 C0～C3 驗收見 [跨平台與主機計畫](platforms.md)。
