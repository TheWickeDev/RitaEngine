# RitaEngine 架構設計

狀態：引擎架構提案；開發工具與模組驗證狀態另見 [development.md](development.md)。更新：2026-10-21。

本文中的模組、型別與接口名稱均為 RitaEngine 的設計名稱，並非已存在的 API。

## 1. 引擎定位與基本決策

RitaEngine 採用完整 3D 世界，為同一場景提供多種攝影機、控制與渲染設定。主要體驗是俯視或側視的 2.5D；第一人稱與第三人稱沿用同一組實體、資產及遊戲狀態。

這條技術路線適合需要細緻控制像素表現的專用引擎。選擇自訂 renderer 後，網格上傳、材質、光源、陰影、剔除、動畫呈現及 GPU 資源生命週期都需要由 RitaEngine 負責；單獨採用 Bevy 核心模組不會自動取得其完整渲染功能。

| 決策 | 初期採用方式 | 原因 |
| --- | --- | --- |
| 世界模型 | 3D ECS、共同座標系及階層變換 | 視角切換不需要轉換場景資料 |
| 引擎核心 | 直接依賴所需 Bevy crates | 清楚管理 runtime、渲染與編輯器邊界 |
| 渲染 | 自訂 wgpu，先採簡單 forward passes | 先驗證像素品質，依實測再評估 deferred／clustered lighting |
| 編輯器 | GPUI；獨立 viewport bridge | 將平台整合限制集中在接合層 |
| Blueprint | Rust 原生節點 + 型別化 IR + Rust executor | 先確立可擴充性、除錯及執行語意 |
| 第一個平台 | Windows 桌面 | 依目前開發環境提出；跨平台另行驗收 |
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

`bevy_time` 與 `bevy_input` 已確定納入必要核心依賴。初始輸入啟用 `keyboard`、`mouse` features；手把及觸控依平台需求擴充。視需要加入 `bevy_state`、`bevy_log`。輸入模組之外仍需平台事件轉接、input action mapping 與遊戲 UI。

直接組裝 Bevy 模組時，要明確設定 task pools、Time／Input／Transform／Asset plugins 及所需 features；不引入整套 `DefaultPlugins`。自訂 `MeshAsset`、`TextureAsset` 與 `MaterialAsset`，避免在未察覺時依賴 Bevy renderer 的 GPU 型別。

目前工具驗證 workspace 固定使用 [Bevy 0.20.0](https://bevy.org/news/bevy-0-20/)、[wgpu 30.0.1](https://docs.rs/wgpu/30.0.1/wgpu/) 與 [GPUI 0.2.2](https://docs.rs/gpui/0.2.2/gpui/)。2026-10-21 已完成本機編譯、Bevy 核心驗證與 wgpu device／WGSL pipeline 驗證；GPUI 視窗與 viewport 接合仍待實測。

版本鎖定規則：

1. 所有 Bevy 模組使用同一 release line，在 workspace 統一宣告並提交 `Cargo.lock`。
2. GPUI 以實際 Windows 建置與 viewport 驗證通過的版本或精確 Git revision 固定；避免追蹤移動中的 `main`。
3. wgpu 版本依 renderer 與 bridge 的驗證結果決定。若 bridge 直接交換 wgpu 型別，必須核對 crate 來源、版本與 GPU device 身分。
4. 鎖定已驗證的 Rust toolchain；以所有依賴的 MSRV 及建置需求為準。
5. 以 `cargo tree` 檢查重複 Bevy／math／wgpu 版本與意外引入的 renderer、window runner。

## 3. 模組與資料流

以下是執行時資料流；箭頭不代表所有模組都互相依賴。

```mermaid
flowchart LR
    Editor["GPUI Editor"] -->|EditorCommand| Runtime["Bevy Runtime / World"]
    Runtime -->|EditorSnapshot| Editor
    Assets["Asset loading"] --> Runtime
    Graph["Blueprint IR + native nodes"] -->|在 schedule 中執行| Runtime
    Runtime -->|RenderFrame| Renderer["Custom wgpu Renderer"]
    Renderer -->|Offscreen output| Bridge["Viewport bridge"]
    Bridge -->|顯示| Editor
    Renderer -->|呈現| Player["Standalone Player"]
```

建議先建立六個 crates，避免一開始把每個子系統都拆成獨立 package：

| crate | 責任與依賴邊界 |
| --- | --- |
| `rita_core` | Bevy 組裝、場景與資產資料、攝影機、穩定 ID、遊戲輸入；不依賴 GPUI 或 wgpu |
| `rita_render` | wgpu renderer、GPU cache、渲染 pass、接受抽取好的 `RenderFrame`；可依賴 core 的資料契約 |
| `rita_blueprint` | graph schema、node registry、驗證器、IR 與 executor；依賴 core，不依賴 editor |
| `rita_editor` | GPUI UI、Inspector、graph canvas、undo／redo、viewport bridge；組合前三者 |
| `rita_player` | 獨立遊戲 runner；組合 core、render、blueprint，不依賴 editor |
| `rita_demo` | 小型遊戲邏輯與測試場景，供 editor 和 player 共用 |

`rita_core` 定義擴充 hook，由 editor／player 安裝 Blueprint plugin，避免 core 與 blueprint 形成循環依賴。程序巨集、獨立 asset pipeline、scene、physics、audio crates 可在責任穩定後拆出。

### 狀態與所有權

- **Edit World** 保存作者編輯的場景；**Play World** 在 Play 時由場景資料建立。停止 Play 後釋放遊戲狀態，避免 runtime 行為直接改壞作者資料。
- GPUI entity 管理 UI 狀態；Bevy entity 管理遊戲世界。兩者不共用 entity identity。
- Editor 透過 `EditorCommand` 更改世界，取得只讀 `EditorSnapshot`。命令含 transaction ID、目標的穩定 ID 與預期 revision。
- Render extraction 複製本幀所需的 transform、camera、mesh／material handles、lights 與 picking ID；renderer 不持有跨幀的 ECS borrow。
- GPU cache 由 renderer 擁有，以資產 ID 加 revision 判斷更新，追蹤提交中的 GPU 資源生命週期。
- 在真正需要多執行緒前，先讓這些邊界在單執行緒運作；之後可把 snapshot／command 改為 bounded channels。

場景持久化使用 `SceneEntityId`、`AssetGuid`、`TypeKey`、`NodeTypeKey` 等穩定識別。ECS `Entity`、Rust `TypeId`、記憶體位址與 GPU handle 皆不作為磁碟上的永久 ID。載入時建立對照並修復引用；未知型別保留原始資料並回報。

## 4. 主迴圈、輸入與背景工作

編輯器模式由 GPUI 擁有原生 UI event loop。Runtime 提供受控的初始化、更新與關閉接口；完成 plugin readiness、`finish`／`cleanup` 後，由 host 驅動 `App::update()`。這是 [bevy_app 提供的整合方式](https://docs.rs/bevy_app/latest/bevy_app/struct.App.html)，但每個 plugin 的初始化需求仍需實測。

獨立 player 使用自己的平台 runner，初期可採 winit。GPUI 與 player runner 不在同一條主執行緒各自啟動阻塞事件迴圈。早期獨立預覽可使用獨立 process；若需連動，再以版本化 IPC 傳遞場景命令與狀態。

建議的邏輯順序如下；實作要對應到選定 Bevy 版本的 schedules／system sets：

1. 收取平台輸入、Editor commands、背景資產與節點工作的完成結果。
2. 更新時間；執行零到多次固定模擬 tick：action input → 遊戲／Blueprint → 移動或物理 → 後續事件。
3. 明確 flush deferred commands；執行本幀的動畫、攝影機追蹤及必要的 transform propagation。
4. 在最新 GlobalTransform 可用後，抽取 render 與 editor snapshots。
5. 上傳變更、提交 GPU 工作與呈現；UI 更新不等待 GPU readback 完成。

固定 tick 初始值建議 60 Hz，並設單幀追趕次數上限。相機與畫面可用 interpolation；它只改變抽取後的呈現 transform，不改動模擬狀態。需要在固定 tick 讀 GlobalTransform 的系統，須有該 schedule 內的傳播時點，不能假設每幀末尾更新已足夠。

GPUI 控制面板焦點與文字輸入；只有 viewport 取得遊戲操作焦點時，才把對應輸入轉成遊戲 actions。第一人稱需實測滑鼠捕捉、相對位移、失焦釋放及 Escape 返回。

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

俯視模式預設正交或窄視角透視；側視模式限制移動平面；第一／第三人稱預設透視並加入攝影機遮擋處理。模式切換保留玩家、世界、事件與存檔狀態，只改相機 rig、投影與控制設定。

初期允許明確切換投影。後續過渡時插值位置、方向、視野與跟隨距離；正交與透視的投影切換應以對焦平面的視野範圍匹配設計，不直接逐元素插值兩個投影矩陣。

自由旋轉會看到物件側面與背面；內容製作需提供完整幾何、合適的多方向 sprites 或 billboards。只為固定鏡位製作的平面素材，不能自動滿足任意第一人稱視角。

## 6. Custom wgpu Pixel Renderer

### Render passes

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

初期 renderer 具備靜態 mesh、一個主要光源、簡單陰影與不透明／alpha-cutout 材質。輪廓用 depth、normal 與 object ID 判斷，不要求先做完整 deferred shading。透明物件初期不寫入輪廓用深度，另行排序及合成；選取透明物件的規則也要獨立定義。

遊戲 HUD 可依設計在低解析度層或放大後繪製；editor widgets 維持螢幕解析度。GPUI 是編輯器 UI，遊戲 HUD 的 renderer／layout 是另外的 runtime 功能。

### 像素品質的核心契約

| 項目 | 設計 |
| --- | --- |
| 內部解析度 | 初始測試 320×180 與 640×360，可由 profile 選擇 |
| 最終放大 | 預設 nearest + 整數倍率 + letterbox；非整數縮放另列選項 |
| 小於內部解析度的視窗 | 明確選擇縮小內部目標或非整數縮圖，避免算出 0 倍縮放 |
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

縮放與拾取共用 viewport rect、letterbox、DPI、snap 補償和相機矩陣。非同步 object-ID readback 必須帶 frame ID 與當幀 ID 對照，避免移動／刪除物件後選到其他 entity。

## 7. GPUI Editor 與 viewport 整合

編輯器第一批面板為 Hierarchy、Inspector、Assets、Viewport、Console；之後加入 Blueprint Graph。Undo／redo 以資料命令為單位，一次 gizmo 拖曳合成一個 transaction。

**Viewport 是最高優先級的技術驗證項。** 調研時，上游 `PaintSurface` 的 image payload 仍有 Apple 平台條件；目前讀到的接口不足以認定存在通用的外部 `wgpu::TextureView` 輸入。此結論是根據[官方原始碼](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/scene.rs)作出的整合判斷，須對選定 revision 實測。

| 路徑 | 用途 | 通過條件與成本 |
| --- | --- | --- |
| 共享 GPU 資源／合成 hook | 期望的正式整合 | backend、device、格式與同步可控；可能需要小範圍 GPUI patch |
| 原生 child surface | 平台專用候選 | 需處理裁切、遮蓋、DPI、焦點與 popup；不可假設跨平台一致 |
| GPU readback → CPU image | 低解析度原型與相容性備援 | 非同步 staging、限制更新率並量測延遲；不能只看傳輸量判斷成本 |
| 獨立預覽視窗／process | 開發階段替代路徑 | 先驗證 renderer；與 editor 的狀態連動另用明確 IPC |

即使兩端都使用 wgpu，相同 GPU 或相同 crate 版本也不等於同一 device。正式 bridge 要驗證資源共享、提交順序、fences／同步、resize、裝置失效、視窗最小化及關閉。

CPU readback 路徑仍可能是低解析度編輯器可接受的選項，但必須由實測決定。獨立預覽可解除 renderer 的開發阻塞，卻不能算完成「嵌入 GPUI 的 viewport」里程碑。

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

Rust 節點程式碼更新與 graph 資料更新分開處理：前者初期採重編譯與重啟預覽，後者可熱載入。若未來要求原生動態外掛，需要獨立設計版本化 ABI 與卸載生命週期。

第一個示範圖：`OnInteract → 檢查門鎖 → Branch → 開門 → SetCameraMode`。同一份圖能在 editor Play 與 standalone player 執行。

## 9. 資產、場景與後續系統

`bevy_asset` 管理載入、handles 與變更；RitaEngine 的 importer 把檔案轉成 CPU 資產，再由 renderer 準備 GPU 資源。需要自行註冊 loaders，不能把 AssetServer 視為現成的所有格式 importer。[Bevy 資產系統](https://docs.rs/bevy_asset/0.20.0/bevy_asset/)

初期支援程序化 mesh、PNG、Rita scene／material／graph 檔；接著實作 glTF 靜態網格與材質的明確子集，再逐步加入骨架與動畫。每項 importer 公布支援範圍與未支援欄位的診斷。

專案資料建議分為 `assets/` 原始資產、`scenes/`、`graphs/`、`settings/` 及可重建的 `cache/`。序列化格式含 schema version 與穩定 ID；資產移動保留 GUID。Prefab 必須定義 instance overrides 與引用修復，不只複製一串 entities。

熱載入流程：檔案變更 → 背景解析與驗證 → 發布新 revision → 主執行緒套用 → GPU cache 更新。失敗時保留上一個有效版本並顯示錯誤；shader 換版亦需驗證 bind-group／pipeline layout。

可玩引擎後續還需要角色碰撞、物理、動畫、音效、遊戲 HUD、存讀檔與發行打包。物理採維護中的 Rust 生態方案並於導入時核對版本；不在第一個像素渲染驗證中自製完整物理引擎。多人同步、完整材質圖與動態原生程式碼熱更新列為後續擴充。
