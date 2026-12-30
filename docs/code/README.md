# 程式、函式與流程說明

本目錄是已實作程式的說明；產品長期設計在 [architecture.md](../architecture.md)。每份文件對應一個自有程式／腳本／shader，函式表涵蓋私有函式、trait 實作與測試。事件閉包在所屬函式列描述。新增來源檔需同步更新 [coverage.json](coverage.json)，並執行 `python scripts/check-docs.py`。

後續設計見[交易、重播與審核流程圖](../architecture.md#nova-contracts)，研究依據見 [Acacia](../acacia-review.md) 和 [OP Nova](../op-nova-review.md)。下圖記錄執行期路徑。Editor 的交易、階層、反射表單、選取與變換工具見下方 M3 各節。模板覆寫及隔離試玩也已接入，Blueprint 留待 M4。

## M1 執行時的所有權與資料流

```mermaid
flowchart TD
    DoubleClick["Start-RitaEngine.cmd：雙擊入口"] --> Launcher["start-rita.ps1：載入環境與增量建置"]
    Launcher --> CLI
    CLI["main.rs：選擇驗證模式"] --> Assets["assets.rs：真實非同步 loader 驗證"]
    CLI --> GPU["renderer.rs：無視窗 GPU 驗證"]
    CLI --> Player["rita_player：winit event loop"]
    Direct["rita_player.exe"] --> Player
    Player --> Events["rita_platform：HostEvent"]
    Events --> Core["rita_core：App、輸入、模擬時鐘"]
    Editor --> Events
    Core --> Pending["PendingInput：玩家三軸、鏡頭方向、一次性邊緣與拖曳位移"]
    CLI --> Editor["editor.rs：GPUI event loop"]
    Player --> Runtime["rita_demo：Orbit 與資產 handle"]
    Runtime --> Core
    Editor --> Runtime
    Editor --> Mode["Pixel／3D preview：按鈕或 P"]
    Mode --> Size["pixel profile／顯示像素，上限 1280×720"]
    Size --> Render
    Player --> Service["DesktopServices：能力查詢、內建房間"]
    Service --> Bridge["HostServices：非同步 AssetReader"]
    Bridge --> Loader
    Editor --> Files["專案 assets 目錄"]
    Assets --> Files
    Files --> Loader
    Runtime --> Catalog["AssetGuid → AssetCatalog → 資產來源鍵"]
    Catalog --> Loader["AssetServer → RoomLoader → CPU RoomAsset"]
    Catalog --> SceneLoader["SceneLoader → .scene、.material、PNG 或 RTX1"]
    Bridge --> SceneLoader
    Files --> SceneLoader
    SceneLoader --> SceneAsset["SceneAsset：已驗證階層、共用 CPU 資產、診斷"]
    SceneAsset --> SceneIndex
    SceneIndex --> Mesh["MeshInstance：網格、材質和貼圖"]
    Runtime --> SceneIndex["SceneEntityId → World 內的 Entity 索引"]
    SceneIndex --> Local["Transform／ChildOf"]
    Core --> TypeKeys["持久 TypeKey → Bevy AppTypeRegistry"]
    Core --> Clock["Time&lt;Virtual&gt;：倍率、暫停、單步"]
    Clock --> Tick["每個 host frame 執行 0～6 個固定 tick"]
    Tick --> Transform["FixedPostUpdate 傳播階層 → FixedLast 取得世界座標"]
    Local --> Transform
    Tick --> Actions["FixedFirst：發布本 tick 的 ActionInput"]
    Pending --> Actions
    Actions --> Orbit["FixedUpdate 消費動作並更新鏡位與 Orbit"]
    Orbit --> Travel["move_player：移動約束、起點及升降偏移"]
    Actions --> Travel
    Travel --> Transform
    Setting["valid.room、B 與預覽按鈕"] --> Preset["Scenario：取景和可見層"]
    Preset --> Rig
    Preset --> Extract
    Orbit --> Rig["CameraRig：活動角度、世界跟隨目標與鏡頭設定"]
    Transform --> Rig
    Rig --> Camera["rita_render：按固定步長餘數插值後的 RenderFrame"]
    Runtime --> Camera
    View["Player 與 GPUI 的 V、預覽工具列 → DebugView"] --> Camera
    Mesh --> Extract["extract_objects：穩定 ID、世界矩陣、資產版本"]
    Transform --> Extract
    Extract --> Camera
    Camera --> Cache["SceneCache：依版本更新和釋放 GPU 資源"]
    Cache --> Cull["局部 AABB 與六個裁切面 → 每幀剔除統計"]
    Cull --> Render["rita_render_wgpu：材質光照、世界座標、法線或深度"]
    Camera --> Recording["RecordingRenderer：記錄測試快照"]
    Render --> Output["RenderOutput：內部尺寸、提交 ID 與世代"]
    Render --> Surface["upscale.wgsl → winit surface"]
    Render --> Ring["3 個 staging slots → 非阻塞 poll"]
    Ring --> Frame["owned RGBA Frame、ID、世代與量測"]
    Frame --> Image["editor.make_image：BGRA + physical-pixel nearest"]
    Image --> GPUI["GPUI image／D3D11 atlas"]
    Editor --> Metrics["metrics.rs：有容量上限的測量"]
    Player --> Metrics
```

一次程序只啟動一個原生 UI event loop。GPUI entity 和 Bevy entity 沒有共用 identity。背景 loader 不取得 World；主執行緒更新 `App` 後才取用資產結果。GPU readback callback 只送出完成訊號；UI 以 `Poll` 查詢，不呼叫阻塞的 GPU wait。

每個固定 tick 在 `FixedFirst` 取得輸入快照，再由 `FixedUpdate` 更新遊戲並套用該階段的延遲命令，再於 `FixedPostUpdate` 傳播 Transform。`FixedLast` 可讀取本 tick 的 GlobalTransform。一般 `PostUpdate` 仍會同步每幀變更。呈現使用固定時鐘累積的餘數插值，即使該幀沒有 tick 也可取得相機快照。

場景實體透過穩定 ID 查詢與改掛，刪除時由 ChildOf 關係移除整棵子樹，Bevy 的元件移除 hook 同步清理索引。AssetCatalog 將 GUID 解析成來源鍵，型別表將持久鍵解析成當前程序的 Reflect 項目。

建置邊界：`player → gpu + winit`；`editor → gpu + GPUI + image`；相容 feature `desktop → player + editor`。Windows x86 使用 player，不解析進其 active dependency tree 的 GPUI；原 x64 啟動器沿用 all-features。驗收流程為 `platform-inventory → dev-shell -TargetArch x86 → cargo --target i686 --features player → verify-m0 -Target i686-pc-windows-msvc → PE 架構／GPU／視窗證據`。

Pixel 可見來源固定為命令列選定的 320×180 或 640×360；GPUI 的 3D preview 以同一場景／相機重新渲染到顯示像素尺寸，上限 3840×2160。兩模式共用相同顯示矩形，便於對照。每張圖是完整不透明、sRGB 編碼的 RGBA8，附單調 frame ID；跨 Renderer 不保留 handle。切換尺寸時同時替換 Color／Depth／Normal／ObjectId／最多三槽 readback，舊 receiver 與 CPU Frame 丟棄，不會將舊尺寸畫面解碼為新尺寸。讀回後的 `Frame` 擁有 CPU bytes，生命週期不依賴 mapped GPU buffer。GPUI 接收 BGRA；已替換的 image 在下一幀移出 atlas，避免每幀永久累積。

## M1-14 可攜引用與槽位

Player 啟動會組裝可選的 Windows 儲存。下圖的寫讀操作由暫存目錄整合測試驅動，遊戲自動存檔尚未接入。

```mermaid
flowchart LR
    Host["DesktopServices"] -->|read_asset| Input["v1 場景 bytes"]
    Input -->|測試擷取節點 ID| Refs["SceneRefs"]
    Host -->|storage| Store["Storage"]
    Refs -->|encode / replace| Store
    Store -->|worker| Tmp["同目錄暫存檔"]
    Tmp -->|sync_all + persist| Save["使用者槽位"]
    Save -->|read / decode| Reload["重建引用清單"]
```

## M2-01 原始 3D 與 Pixel

```mermaid
flowchart TD
    Window["winit surface 尺寸"] --> Plan["PreviewMode.plan"]
    Panel["GPUI canvas 實際 bounds × DPI"] --> Plan
    Plan -->|零面積| Skip["不送幀"]
    Plan -->|Pixel| Low["320×180 或 640×360"]
    Plan -->|Scene| High["以顯示尺寸重畫，最多 3840×2160"]
    Low --> Target["resize_targets 按需換代"]
    High --> Target
    Frame["同一世界與相機的 RenderFrame"] --> Draw["繪製幾何和深度"]
    Target --> Draw
    Draw -->|Player| Surface["rect uniform 與 textureLoad"]
    Draw -->|GPUI| Read["非同步讀回、CPU nearest 轉 BGRA"]
    Read --> Image["以 origin 放置實體像素影像"]
```

## M2-02 附件資料流

[Pass 讀寫表與錯誤](passes.md)列出全部七個階段。下圖只畫已接入 [wgpu](render-wgpu.md) 的路徑。重新配置會丟棄舊讀回槽及索引查詢資格，已取得的 CPU 影像自行持有資料。

```mermaid
flowchart TD
    Plan["ViewportPlan"] --> Size{"來源改變？"}
    Size -->|是| New["替換四張附件、更新世代與合成綁定"]
    Size -->|否| Check["validate_passes → passes.validate"]
    New --> Check
    Check -->|失敗| Stop["回報錯誤，停止提交"]
    Check -->|啟用影圖| Shadow["Shadow → ShadowDepth"] --> Room
    Check -->|略過影圖| Room["OpaqueCutout 不透明與裁切，深度測試及三色輸出"]
    Room --> Color["Color"]
    Room --> Aux["Depth / Normal / ObjectId"]
    Color -->|Pixel 可選輪廓| Ink["Outline：Load／Store"]
    Aux --> Ink
    Ink --> Up
    Ink --> CPU
    Color -->|Player| Up["Upscale → Surface"]
    Color -->|請求讀回| CPU["staging → Frame → GPUI 或測試"]
    Aux --> Query["當幀 RenderOutput → attachment / object_id"]
```

## M2-03 材質與色彩

[材質庫](scene-asset.md)透過 [RenderMaterial](render.md) 傳值。[SceneCache](render-cache.md) 按貼圖版本和 mip 選項重用 GPU 紋理，材質綁定另含取樣與受光選項。見 [shader](m0-room-shader.md) 與[驗收](../validation/M2.md)。

```mermaid
flowchart LR
    File["pixel.material"] --> CPU["MaterialAsset → RenderMaterial"]
    CPU --> Choice["repeat sampler 與材質 uniform"]
    CPU --> Upload["RGBA8 sRGB 或烘製 BC1"]
    Upload -->|mipmaps| Filter["解碼 → 線性面積平均 → sRGB 各層"]
    Filter --> Sample["textureSample"]
    Upload -->|僅原圖| Sample
    Choice --> Sample
    Sample --> Tint["線性 RGB × 基色"]
    Tint -->|unlit| Store["Color sRGB"]
    Tint -->|受光| Light["世界法線與方向光"] --> Store
    Store --> Present["Player 合成或 GPUI 讀回"]
```

## M2-04 光照參數與預覽

[場景載入](scene-asset.md)只在成功安裝後替換 Runtime 的 profile。每幀抽取獨立的 [Lighting](render.md)，[wgpu](render-wgpu.md) 只保留最近一次準備的光照 bytes 供相機重畫。[片元計算](m0-room-shader.md)和[驗收](../validation/M2.md)分別記錄公式與實測。

```mermaid
flowchart TD
    Source["pixel.scene → PixelProfile.lighting"] --> Load["load_scene → Lighting.validate"]
    Load -->|通過| Runtime["Runtime.update → render_preview"]
    Load -->|失敗| Error["診斷與替代場景"]
    Runtime -->|Pixel| Pixel["複製場景 ramp"]
    Runtime -->|Scene| Scene["快照使用空 ramp"]
    Pixel --> Frame["RenderFrame.lighting"]
    Scene --> Frame
    Frame --> Check["Renderer.submit → Lighting.validate"]
    Check -->|通過| Pack["pack_lighting → camera uniform"]
    Check -->|失敗| Reject["拒絕提交，保留上一幀"]
    Pack --> Shade["shade_color"]
    Shade -->|受光| Light["illumination → 環境光加方向光"]
    Light --> Color["Color sRGB"]
    Shade -->|unlit 或除錯| Color
```

## M2-05 主要光源陰影

[場景設定](scene-asset.md)的 ShadowSettings 隨同一份 RenderFrame 傳入 [wgpu](render-wgpu.md)。[快取](render-cache.md)共用模型矩陣與網格，各自剔除。影圖不隨視窗尺寸重建，生命週期與裝置一致。見 [shader](m0-room-shader.md) 與[驗收圖](../validation/M2.md)。

```mermaid
flowchart TD
    Frame["RenderFrame → 驗證光照、陰影與 Pass"] --> Cache["SceneCache.prepare"]
    Cache --> Enable{"啟用陰影？"}
    Enable -->|是| Matrix["light_matrix → 以光源視錐剔除"]
    Matrix --> Shadow["shadow_vertex → shadow_fragment → ShadowDepth"]
    Shadow --> Camera["以相機視錐剔除 → room_vertex"]
    Enable -->|否| Camera
    Camera --> Light["受光材質 → illumination"]
    Shadow --> Visibility["visibility：硬邊或 3×3 PCF"]
    Visibility --> Light
    Light --> Color["環境光 + 主光 × ramp 權重 × 可見率"]
```

## M2-06 輪廓

[Runtime](demo-runtime.md) 把鏡頭投影與近遠面附在 Pixel 快照上。[後端](render-wgpu.md) 驗證後決定是否執行[輪廓 shader](outline-shader.md)。無效設定在提交前回報。材質遮罩由 [room_fragment](m0-room-shader.md) 寫入，跨尺寸時 bind_outline 重新綁定。見[測試](m0-renderer.md)與[實測圖](../validation/M2.md)。

```mermaid
flowchart TD
    Room["OpaqueCutout"] --> Check{"Pixel、一般著色且線寬大於零？"}
    Check -->|否| Output["Color → 放大或讀回"]
    Check -->|是| Pass["Outline 載入 Color"]
    Room --> Aux["Depth、Normal 與遮罩、ObjectId"]
    Aux --> Edge["視距還原與四向邊緣判斷"]
    Pass --> Edge
    Edge -->|命中| Paint["寫入線性輪廓色"] --> Output
    Edge -->|停用或未命中| Keep["丟棄片元，保留原色"] --> Output
```

<a id="m3-11-play"></a>

## M3-11 Play／Stop／Pause／Step

[Editor 操作](editor-play-shell.md)和 [CLI 回放](editor-replay.md)共用 [Play](editor-play.md)。開局時先核對目前原稿依賴，驗證失敗留在編輯畫面。每次開局分配新局號，Stop 只銷毀該局，保留原稿、選取和 Undo／Redo。

```mermaid
flowchart TD
    Shell["Play 或 F6"] --> Check["核對模板及輸入摘要"]
    CLI["--play-case"] --> Check
    Check --> Copy["展平快照並建立獨立 CoreRuntime"]
    Copy --> Clock["固定時鐘 / Pause / Step"]
    Focus["同局且已取得焦點的裝置事件"] --> Publish
    Clock --> Publish["FixedFirst / PublishInput"]
    Publish --> Inject["僅回放時注入該 tick 的 ActionInput"]
    Inject --> Sim["FixedUpdate / simulate"]
    Sim --> Pose["傳播變換"]
    Pose --> Observe["FixedLast / 記錄動作、互動和變換"]
    Observe --> Compare["依穩定 ID 比對兩種排程"]
    Pose --> View["Viewport / 核對局號、版本及輸出世代"]
    Copy --> Stop["Stop / 丟棄該局"]
    Stop --> Edit["恢復編輯視口，拒收舊局回覆"]
```

[核心輸入](input.md)每步只移交一次邊緣事件。[測試](editor-play-tests.md)覆蓋焦點、暫停餘額和開局後的來源變動。[視口](editor-viewport.md)以局號區分編輯與試玩，以 tick 決定是否更新同局影像。[離屏測試](editor-pick-tests.md)刻意將讀回延至下一局。見[驗收與案例](../validation/M3.md#m3-11-play)。

## M3-10 最小 Prefab

[場景格式](scene-document.md)沿用 v2。模板用 `template_guid` 保存身分，場景中每份實例把來源版本、穩定對照、作者差異及最後成功的節點一起保存。[Core 展開](scene-prefab.md)不讀檔案。[Editor 提案](editor-prefab.md)負責來源讀取、版本比對與輸出把關。

```mermaid
flowchart TD
    UI["Assets 或 CLI"] --> Request["EditorCommand + source + revision + 模板摘要"]
    Request --> Check{"來源與提案吻合？"}
    Check -->|否| Keep["保留舊展開、差異和歷史"]
    Check -->|是| Map["依來源 ID 建立完整映射"]
    Map --> Ref["重映射 parent 和 EntityRef"]
    Ref --> Patch["按 TypeKey、版本和欄位套用差異"]
    Patch --> Verify{"結構獲准且引用、欄位、容量有效？"}
    Verify -->|否| Keep
    Verify -->|是| Edit["重建候選 Edit World，重查依賴"]
    Edit --> Preview["預覽回傳差異"]
    Edit --> Commit["提交一筆歷史"]
    Commit --> Author["Save copy 保留連結及覆寫"]
    Author --> Audit{"重讀來源後與快照相符？"}
    Audit -->|否| Keep
    Audit -->|是| Flat["flatten-as 移除實例表，交給 Runtime"]
    Keep --> Repair["檢查來源、修復或明示重設"]
    Repair --> Request
```

[Inspector](scene-inspector.md) 寫入實例差異。[階層](scene-hierarchy.md) 在複製時換根並重算對照。[測試](editor-prefab-tests.md) · [離屏測試](editor-pick-tests.md) · [操作](../demo-guide.md#m3-10-最小-prefab) · [驗收](../validation/M3.md#m3-10-最小-prefab)

## M3-09 Assets 與靜態 glTF 匯入

[CLI](editor-main.md) 與 [Assets 面板](editor-panels.md) 透過 [Shell](editor-shell.md) 或直接呼叫 [Project](editor-assets.md)。只有 Windows Editor 讀取 GLB、glTF 與外部 buffer。Core 和 Player 使用 [版本化模型資料](scene-models.md)，網格及材質沿用既有 renderer 契約。

```mermaid
flowchart TD
    UI["Import glTF 或 CLI 匯入與重連"] --> Ticket["Project 核對相對鍵，配置工作票和來源 GUID"]
    Ticket --> Worker["Job.run 解析來源、依賴、階層、網格和基色"]
    Worker --> Gate{"目前票據且子項、版本和投影有效？"}
    Gate -->|否| Keep["丟棄候選，保留上版"]
    Gate -->|是| Temp["同目錄暫存及同步"]
    Temp --> Lock{"取得協作鎖，登錄檔及來源摘要一致？"}
    Lock -->|否| Keep
    Lock -->|是| Catalog["原子發布 rita.assets.json"]
    Catalog --> Bind["交換投影、版本與歷史的模型依賴"]
    Catalog --> Browser["模型與子項 GUID 清單"]
    Browser --> Edit["Add 或 Assign 產生單筆交易"]
    Edit --> Doc["SceneDocument 保存子 GUID 與作者 TRS"]
    Doc --> Scene["resolve_scene 驗證引用並建立共用 CPU 網格"]
    Catalog --> Scene
    Scene --> Frame["Edit World 或 Runtime → RenderFrame"]
```

[解析及限制](editor-gltf.md) · [匯入測試](editor-asset-tests.md) · [拾取與換版](editor-pick-tests.md) · [指令](../demo-guide.md#m3-09-assets-與靜態-gltf-匯入) · [驗收](../validation/M3.md#m3-09-assets-與靜態-gltf-匯入)

## M3-08 Undo／Redo

[工具列](editor-panels.md)和[快捷鍵](editor-shell.md)使用同一 [Project](editor-project.md)。[JSONL session](editor-session.md) 在另一個程序持有自己的 Project。兩者共用[交易](editor-commands.md)和[歷史](editor-history.md)。圖中候選投影與目前 World 分開，失敗不消耗原稿。

```mermaid
flowchart TD
    A["GPUI 或 session"] --> B["比對 source、revision"]
    B --> C{"操作"}
    C -->|預覽或提交| D["逐筆驗證與重建候選"]
    C -->|Undo 或 Redo| E["借用對應棧頂，重建 Edit World"]
    D -->|預覽通過| P["回傳差異，保留兩棧"]
    D -->|提交通過| F["存前一份原稿，清 redo，限 16 筆"]
    E -->|相依核對通過| G["交換原稿與來源表，紀錄移到另一棧"]
    B -->|過期| X["回錯，保留版本與投影"]
    D -->|非法或無淨變更| X
    E -->|空棧或重建失敗| X
    F --> H["發布新版本、投影、診斷與回執"]
    G --> H
    H --> I["視窗重選有效節點，淘汰舊畫面與拾取"]
```

## M3-07 Transform gizmos

[面板](editor-panels.md)與 [Shell](editor-shell.md) 接收事件。[把手](editor-handles.md)以同一組線段繪製及命中。[工具](editor-gizmo.md)擷取左鍵後，只把草稿交給本次 [Viewport](editor-viewport.md) 的 RenderFrame。[離屏測試](editor-gizmo-tests.md)直接驗證同一套手勢與交易。

```mermaid
flowchart TD
    Selection["節點選取 + Stage + 工具"] --> Bind["Tools.bind"]
    Bind --> Frame["ImageFrame 鏡頭、版本、疊圖"]
    Frame --> Grab{"按下命中當幀把手？"}
    Grab -->|否| Pick["沿用 ObjectId 拾取"]
    Grab -->|是| Drag["固定原始 TRS、父矩陣、軸和起點"]
    Drag --> Sample["移動時重算總量與吸附"]
    Sample --> Preview["臨時 RenderFrame 重算子樹"]
    Preview --> Read["GPU 讀回 → 放大 → BGRA 疊圖"]
    Read -->|繼續拖曳| Sample
    Drag -->|Esc 或失效| Cancel["清除草稿，必要時重送彩圖和 ID"]
    Sample -->|舞台內放開| Finish{"最終取樣有效且有變化？"}
    Finish -->|否| Cancel
    Finish -->|是| Tx["只送一筆 Transaction"]
    Tx -->|通過驗證| Publish["發布快照、revision 和歷史"]
    Tx -->|拒絕| Cancel
```

## M3-06 Viewport 操作與 picking

[畫面與拾取](editor-viewport.md) · [手勢與座標](editor-navigation.md) · [事件](editor-panels.md) · [選取](editor-tree.md) · [離屏測試](editor-pick-tests.md)

```mermaid
flowchart TD
    Stage["GPUI prepaint · 視窗、原點、DPI、尺寸"] --> Plan["ViewportPlan"]
    Camera["場景鏡頭"] --> Orbit["工作視角"]
    Drag["中鍵、右鍵、滾輪、Home"] --> Orbit
    Orbit --> Submit["Renderer.submit"]
    Plan --> Submit
    Submit --> Read["核對幀號、附件世代、grid、尺寸和 revision"]
    Read --> Frame["已顯示影像與對應 RenderOutput"]
    Frame --> Click["左鍵 · 邏輯點轉實體像素"]
    Stage --> Click
    Click --> Texel{"當幀且在畫面內？"}
    Texel -->|是| GPU["request_pick · 4 bytes"]
    GPU --> Poll{"take_pick · 最新意圖與畫面仍相符？"}
    Poll -->|是| Select{"瀏覽模式且命中可見節點？"}
    Select -->|是| Reveal["展開父鏈、捲動 Hierarchy、更新 Inspector"]
    Texel -->|否| Keep["維持選取"]
    Poll -->|否| Keep
    Select -->|否| Keep
```

## M3-05 反射式 Inspector

[原稿型別表](scene-inspector.md) · [表單和 widget](editor-inspector.md) · [命令與測試](editor-commands.md) · [操作](../demo-guide.md#m3-05-反射式-inspector)

```mermaid
flowchart LR
    Project["Project.stage · 內建與 sample.gate v3"] --> Registry["Registry · Reflect + Serde + Rule"]
    Snapshot["原稿 + 有效鏡頭 + 投影材質"] --> Inspect["inspect"]
    Registry --> Inspect
    Inspect --> Form["GPUI · 欄位、草稿、色票"]
    Form --> Tx["EditorCommand"]
    CLI["CLI"] --> Tx
    Tx --> Edit["edit_node / edit_view"]
    Registry --> Edit
    Edit --> Validate{"欄位及候選原稿有效？"}
    Validate -->|否| Reject["保留原版本與畫面"]
    Validate -->|是| Build["project_scene · 檢查相依"]
    Build -->|失敗| Reject
    Build -->|預覽| Receipt["回傳差異"]
    Build -->|提交| Snapshot
    Snapshot --> Save["Save copy · 新場景檔"]
```

## M3-04 Hierarchy

[面板](editor-panels.md)以穩定 ID 保存選取和展開項目，[視窗操作](editor-tree.md)與 CLI 透過[共用交易](editor-commands.md)呼叫[作者樹操作](scene-hierarchy.md)。[使用方式](../demo-guide.md#m3-04-hierarchy) · [實測](../validation/M3.md#m3-04-hierarchy)

```mermaid
flowchart TD
    Tree["Hierarchy · 選取、展開與模式"] --> Command["rita.hierarchy"]
    CLI["CLI 交易檔"] --> Command
    Command --> Create["create · 新 ID 和父 ID"]
    Command --> Copy["duplicate · 先建立完整 ID 對照"]
    Copy --> Remap["重映射內部 parent 與實體引用"]
    Command --> Move["reparent · 保留世界或局部"]
    Move -->|世界| Mat["反算局部 TRS，驗證後代矩陣"]
    Command --> Remove["delete · 整棵子樹"]
    Create & Remap & Mat & Remove --> Check{"原稿、引用、容量及資產有效？"}
    Move -->|局部| Check
    Check -->|否| Abort["保留舊原稿、投影、選取與歷史"]
    Check -->|是| Stage["重建候選 Edit World"]
    Stage -->|預覽| Changes["差異與 ID 對照"]
    Stage -->|提交| Swap["發布一次 · 更新選取並展開祖先"]
```

## M3-03 EditorCommand 與 Snapshot

[共用交易處理器](editor-commands.md) 由 [Project](editor-project.md) 持有，提供 [GPUI](editor-shell.md) 和 [CLI](editor-main.md) 相同的預期版本、內容指紋和欄位規則。兩條路徑都不取得可變 World。[操作](../demo-guide.md#m3-03-快照與批次修改) · [驗收](../validation/M3.md#m3-03-editorcommand-與-snapshot)

```mermaid
flowchart TD
    Workspace["已驗證的 Project"] --> Snapshot["EditorSnapshot · source 與 revision"]
    Snapshot --> Inspector["Inspector · 登錄欄位"]
    Snapshot --> Tool["CLI · --snapshot"]
    Inspector --> Batch["Transaction + EditorCommand 陣列"]
    Tool --> Batch
    Batch --> Guard{"版本、指紋、交易 ID 正確？"}
    Guard -->|否| Failure["Console 或 stderr · 保留原稿、投影和歷史"]
    Guard -->|是| Candidate["依序編輯候選 · 累積前後差異"]
    Candidate --> Check{"結構、資產及外部檔案驗證成功？"}
    Check -->|否| Failure
    Check -->|是| Mode{"提交？"}
    Mode -->|預覽| Diff["只回傳差異，丟棄候選"]
    Mode -->|提交| Commit["換入新原稿與 Edit World · 版本加一 · 記錄一次"]
    Commit --> Snapshot
    Commit --> Frame["Viewport 丟棄舊版讀回"]
    Commit -->|明確另存| Copy["Save copy 或 --apply --save-as"]
```

## M3-02 場景 schema 與穩定引用

[CLI](editor-main.md) 與視窗共用 [Project.stage](editor-project.md)，由 [SceneDocument](scene-document.md) 保存原稿，經 [共用匯入器](scene-asset.md) 驗證材質與貼圖。檢查和開啟都不回寫，只有 CLI 明列另存才發布新檔。[使用方式](../demo-guide.md#m3-02-場景遷移與引用修復) · [驗收](../validation/M3.md#m3-02-場景-schema-與穩定引用)

```mermaid
flowchart TD
    V1["v1 嚴格解析"] --> Migrate["保留 ID 和作者順序"]
    Migrate --> File["v2 scene 或單根 template"]
    V2["v2 檔案"] --> File
    File --> Compile["辨識元件，依明列映射修復已知引用"]
    Compile --> Raw["保留未知元件原文與診斷"]
    Compile --> Validate["檢查 ID、階層、數值與模板根"]
    Raw --> Doc["SceneDocument"]
    Validate --> Doc
    Doc --> Resolve["resolve_scene · 材質和貼圖"]
    Resolve --> Strict{"相依完整？"}
    Strict -->|否| Abort["錯誤，不換案、不寫檔"]
    Strict -->|是| ECS["新 Edit World · 本地 ID 索引與 ChildOf"]
    ECS --> Preview["GlobalTransform → 預覽與檢查摘要"]
    Preview -->|CLI 另存| Save["原稿編碼 → 同目錄暫存 → 新檔"]
    Doc -->|保留未知元件| Save
```

## M3-01 專案與 Editor Shell

[入口](editor-main.md) → [專案讀取](editor-project.md) → [GPUI 工作區](editor-shell.md) → [固定面板](editor-panels.md)及[靜態預覽](editor-viewport.md)。[視窗驗收](../validation/M3.md)。開啟與重載均從檔案重建，無場景回寫或遊戲 tick。

```mermaid
flowchart TD
    Start["CLI 或啟動器"] --> Open["Project.open · Station.rita 或指定檔"]
    Open --> Paths["逐段核對資產根、場景、材質與貼圖"]
    Paths --> Scene["SceneDocument.decode 與 rebuild"]
    Scene --> Nodes["EditWorld.nodes · 父先子後"]
    Nodes --> Check{"僅檢查？"}
    Check -->|是| Report["PROJECT JSON"]
    Check -->|否| Device["Viewport.new"]
    Device --> Shell["GPUI Shell"]
    Shell --> Panels["Hierarchy · Inspector · Assets · Console"]
    Shell --> Plan["Viewport 量測與 PreviewMode.plan"]
    Plan --> Frame["snapshot → submit → take_frame"]
    Frame --> Match{"提交編號與顯示計畫仍有效？"}
    Match -->|是| Image["Frame.bgra → RenderImage"]
    Match -->|已換尺寸| Plan
    Shell --> Worker["開啟或重載 · 背景工作"]
    Worker -->|驗證完成| Swap["替換專案與裝置，清除舊選取"]
    Swap --> Shell
    Worker -->|失敗| Keep["舊畫面保留，Console 診斷"]
```

## M2-15 平台 shader／texture 變體

[命令列](cook-cli.md)和 [Player 建置](player-build.md)共用 [cooker](cook.md)。[貼圖編碼](cook-texture.md)與 [RTX1 解包](cooked.md)共用線性色彩縮圖。產物經 [bundle](player-bundle.md) 進入 [Player](player.md)，[變體測試](m0-variants.md)獨立驗證兩種上傳。

```mermaid
flowchart TD
    Host["建置主機 CLI 或 Cargo build.rs"] --> Cook["目標、後端、壓縮、編譯器"]
    Cook --> WGSL["四份 WGSL 驗證與輸出"]
    Cook --> Tex["PNG → RGBA8，符合條件才附 BC1"]
    WGSL --> Key["manifest 和 SHA-256 目錄"]
    Tex --> Key
    Key --> Check{"寫入後逐檔一致？"}
    Check -->|否| Stop["中止建置，保留其他鍵"]
    Check -->|是| Embed["依編入 backend 選包"]
    Embed --> Pipelines["wgpu 建立場景與呈現管線"]
    Embed --> Scene["平台服務 → TextureAsset → RenderTexture"]
    Scene --> BC{"帶 BC1 且 device 已啟用？"}
    BC -->|是| Blocks["按區塊上傳 mip"]
    BC -->|否| Raw["RGBA8，按需縮圖"]
```

## M2-14 桌面／mobile 像素品質

[TargetProfile](target-profile.md) 固定 Station 的幀率與預算。[安全區](viewport.md)接受目前方向的邏輯邊距。[GPU 讀回測試](m0-quality.md)重播 Station，與[效能量測](m2-baseline.md)分開執行。

```mermaid
flowchart TD
    Host["Player 啟動"] --> Policy["選定 TargetProfile v1"]
    Policy --> Wake["30 或 60 FPS 重繪，60 Hz 固定模擬"]
    Wake --> Area["實體 surface、當前倍率、四邊邊距"]
    Layout["離屏測試的七種配置"] --> Area
    Area --> Fit{"SafeArea 有可用尺寸？"}
    Fit -->|否| Skip["略過本幀並清除最後的呈現資訊"]
    Fit -->|是| Plan["建立 surface 全域座標 ViewportPlan"]
    Plan --> Present["合成與拾取共用 origin 和 sample_axes"]
    Present -->|視窗| Report["記錄最後矩形和 Pixel 資源峰值"]
    Present -->|離屏| Compare["比較色彩、深度、輪廓、邊界與中心拾取"]
```

## M2-13 Backend 與 capability

[Player](player.md) 管視窗與原生 surface 存活時間，[wgpu](render-wgpu.md) 管[能力協商](render-capability.md)與呈現世代。GPUI 走離屏路徑。能力摘要隨執行報告輸出，驗收由 [verify-m0](verify-m0.md) 和[GPU 測試](m0-renderer.md)核對。

```mermaid
flowchart TD
    Target["target 專屬 features 與 BACKENDS"] --> Adapter["取得相容 Adapter"]
    Adapter --> Check{"四種格式與 limits 足夠？"}
    Check -->|否| Error["報告失敗，停止提交"]
    Check -->|是| Optional["決定時間戳狀態，建立 Device"]
    Optional -->|離屏| Off["GPUI 或 GPU 測試"]
    Optional -->|Player| Surface["讀取本次 surface capabilities"]
    Surface -->|不相容| Error
    Surface -->|可用| Active["退役舊幀、設定 surface、建立放大管線並遞增世代"]
    Active --> Frame["取得畫面並呈現"]
    Frame -->|尺寸變動、Outdated 或呈現後 Suboptimal| Surface
    Frame -->|Lost| Drop["釋放 surface、讀回、拾取與舊幀參照"]
    Frame -->|暫停或零尺寸| Drop
    Drop -->|可用且非零尺寸| New["以原視窗和裝置建立新 surface"]
    New --> Surface
    Frame -->|正常| Frame
```

## M2-12 視覺與效能基準

[Station 路徑](demo-runtime.md) 只依時間選鏡位。[實際視窗](verify-m0.md) 與[離屏輸出](m0-renderer.md) 分開跑，避免同步讀圖和編碼干擾計時。可再[合成同步對照影片](m2-comparison.md)，並用[基準腳本](m2-baseline.md)核對分位數。[重跑方式](../demo-guide.md) · [實測紀錄](../validation/M2.md)

```mermaid
flowchart TD
    Tick["Player.redraw 或 GPUI.update_frame"] --> Gate["Metrics.begin_sample 等場景與設定"]
    Gate --> Time["暖機 30 秒，再量 120 秒"]
    Time --> Path["Runtime.sample_baseline 選八組 Station 鏡位"]
    Film["visual_baseline_readback 固定 24 fps"] --> Path
    Path --> Frame["render_viewport → wgpu"]
    Frame -->|視窗非阻塞讀回| Stats["CPU、GPU、bridge、可見與駐留量"]
    Stats --> Logs["每個宿主三輪 JSON 與程序記憶體"]
    Frame -->|離屏逐幀讀回| Compare["Vulkan 和 DX12 比較 RGBA"]
    Compare --> Evidence["PNG 回歸、MP4 和 CSV"]
    Logs --> Report["m2-baseline.py 分輪驗收"]
    Evidence --> Report
```

## M2-11 渲染參數與 Shader 換版

[GPUI](m0-editor.md) 的 F5 透過 [RenderReload](m0-renderer.md) 串接 [Runtime](demo-runtime.md) 與 [ShaderCompiler](render-reload.md)。候選不持有 World 借用。每個預覽只有一個工作，成功時更新同一個 Renderer，失敗沿用原版本。詳見[版本邊界](../architecture.md)與[雙後端紀錄](../validation/M2.md)。

```mermaid
flowchart TD
    F["F5，無待處理任務"] --> Job["工作執行緒讀場景、材質、PNG、兩份預設"]
    Job --> Assets{"驗證資產和裝置限制"}
    Assets -->|成功| S["Naga 介面比對和 wgpu 候選編譯"]
    S -->|成功| Main["update_frame 檢查節點、裝置、版本與格式"]
    Main -->|成功| Commit["更換管線、材質與設定，丟棄舊讀回"]
    Commit --> Render["擷取新快照，依版本更新快取"]
    Assets -->|錯誤| Keep["保留上一版，顯示原因"]
    S -->|錯誤| Keep
    Main -->|錯誤| Keep
```

## M2-10 兩種 PixelProfile

[示範 Runtime](demo-runtime.md) 以相同的 [PixelProfile](scene-asset.md) 格式載入原場景和兩份內嵌預設。兩宿主共用解析度優先順序與 [RenderFrame](render.md)。[調色 shader](grading-shader.md) 僅處理場景顏色，[測試](m0-renderer.md) 比對呈現、讀回及物件索引。

```mermaid
flowchart TD
    Style["T 選擇 Scene / Pixel Diorama / Retro Horror"] --> Plan["pixel_size → ViewportPlan"]
    G["G 手動覆寫"] --> Plan
    Plan --> Snap["render_viewport → RenderFrame"]
    Snap --> Grade{"一般著色 Pixel 且有 grading？"}
    Grade -->|是| Temp["先畫到暫存色彩，含輪廓與透明"]
    Temp --> Shader["grade_fragment → 最終 Color"]
    Grade -->|否| Direct["直接寫最終 Color"]
    Shader --> Out["Upscale 或 GPUI 讀回"]
    Direct --> Out
```

## M2-09 材質遮罩、混色與拾取

[材質解析](scene-asset.md)決定 AlphaMode。[快取](render-cache.md)保留原始清單索引，另排透明物件。[shader](m0-room-shader.md)共用遮罩門檻。[後端](render-wgpu.md)持有待讀槽位，[RenderOutput](render.md)負責座標轉換。

```mermaid
flowchart TD
    A["Opaque / Cutout"] --> S["可選陰影與遮罩"]
    S --> M["OpaqueCutout 寫入四附件"]
    M --> O["可選 Outline"]
    O --> B["可選 Transparency，唯讀 Depth"]
    T["Blend 由遠至近"] --> B
    B --> U["放大或讀回顏色"]
    M --> I["ObjectId"]
    P["當幀 ViewportPlan + RenderOutput"] --> Q["pick_texel → request_pick"]
    I --> Q
    Q --> R{"take_pick 完成且仍為當幀？"}
    R -->|是| H["PickResult，背景為空"]
    R -->|否| N["尚未完成或取消"]
```

## M2-08 自由旋轉與透視品質

[場景解析](scene-asset.md)與[快照](render.md)保留每份材質的縮小策略。[讀回測試](m0-renderer.md)分別檢查透視圖板幀差與 Station 雙投影環繞。[驗收紀錄](../validation/M2.md)列出重跑方式。

```mermaid
flowchart LR
    M["MaterialOptions"] --> S["SceneCache 選放大、縮小與層間過濾"]
    M --> T["依貼圖版本和 mipmaps 共用紋理"]
    S --> F["room.wgsl textureSample"]
    T --> F
    U["場景 UV 導數"] --> F
    F --> P["場景光照及輪廓"] --> B["最終最近鄰合成"]
```

## M2-07 正交平移與最終裁切

[Runtime](demo-runtime.md) 的 render_viewport 將當幀[像素對齊資訊](viewport.md)與矩陣副本一起交給 [Renderer](render-wgpu.md)。兩個 host 共用取樣規則。RenderOutput 與非同步 Frame 各保有自己提交時的 grid，讓視窗改尺寸後仍可用顯示幀對應正確紋理位置。

```mermaid
flowchart TD
    Plan["ViewportPlan 可見矩形"] --> Frame["render_preview：連續相機快照"]
    Frame --> Gate{"正交 Pixel 且可容納補邊？"}
    Gate -->|是| Snap["stabilize：投影格線對齊、保留位移、四邊各加 5"]
    Gate -->|否| Plain["保留原矩陣與來源尺寸"]
    Snap --> Draw["按實際尺寸建立附件並繪製"]
    Plain --> Draw
    Draw --> Player["Player：sample_axes → blit_fragment"]
    Draw --> Slot["Pending：id + grid → take_frame"]
    Slot --> Editor["GPUI：sample_axes → texel → BGRA"]
    Player --> Rect["相同顯示矩形和留邊"]
    Editor --> Rect
```

## 文件索引

| 範圍 | 文件 |
| --- | --- |
| 核心與平台事件 | [CoreRuntime](core.md)、[固定 tick 輸入與動作](input.md)、[模擬時鐘與固定排程](simulation.md)、[HostEvent、PlatformServices](platform.md)、[HostServices 與資產 reader](platform-assets.md) |
| CPU 資產與場景匯入 | [網格、材質與貼圖](cpu-assets.md)、[場景載入與實體建立](scene-asset.md) |
| 場景階層與識別 | [階層與實體索引](scene.md)、[資產 GUID 與型別鍵](identity.md) |
| 渲染契約與實作 | [移動約束](movement.md)、[五種相機及投影](camera.md)、[FrameRenderer、RecordingRenderer](render.md)、[wgpu backend](render-wgpu.md)、[GPU 快取](render-cache.md) |
| 共享展示內容 | [demo 模組](demo.md)、[模擬與攝影機](demo-runtime.md)、[RoomLoader](demo-assets.md)、[量測](demo-metrics.md) |
| 獨立 Player | [命令列](player-main.md)、[桌面 host](player.md) |
| M2 顯示 | [Pass 與附件](passes.md)、[ViewportPlan 與中心取樣](viewport.md)、[合成 shader](m0-upscale-shader.md)、[逐像素驗收](../validation/M2.md) |
| 可攜資料與儲存 | [SceneRefs](portable.md)、[Storage 介面](platform.md)、[Windows 槽位](player-storage.md) |
| 雙擊啟動器 | [CMD 入口](start-rita-cmd.md)、[PowerShell 啟動流程](start-rita.md) |
| Shell／驗收／文件檢查 | [dev-shell](dev-shell.md)、[platform-inventory](platform-inventory.md)、[verify-m0](verify-m0.md)、[M1 回歸](verify-m1.md)、[check-docs](check-docs.md)、[桌面跨目標驗收](verify-desktop.md)、[CI](ci.md) |
| 原始工具驗證 | [env-check](env-check.md)、[compute shader](env-shader.md) |
| M0 入口 | [library](m0-lib.md)、[CLI](m0-main.md) |
| 世界與資產 | [runtime](m0-runtime.md)、[assets](m0-assets.md) |
| GPU | [renderer](m0-renderer.md)、[room shader](m0-room-shader.md)、[grading shader](grading-shader.md)、[upscale shader](m0-upscale-shader.md) |
| 原生視窗 | [standalone](m0-standalone.md)、[GPUI editor](m0-editor.md) |
| 量測 | [metrics](m0-metrics.md) |

## M1 執行核心回歸

```mermaid
flowchart LR
    Suite["verify-m1.ps1"] --> Headless["六個 crates 無視窗測試"]
    Headless -->|Interactive| Build["建置 rita_player"]
    Build --> Loop["verify-m0.ps1 的 player 模式"]
    Loop --> Evidence["逐輪 stdout、stderr 與 results.json"]
    Evidence --> Check["定時退出、有效場景幀、固定 tick、資產與玩家"]
```

## M1-16 桌面驗收分流

```mermaid
flowchart TD
    Start["verify-desktop.py：host、target、mode"] --> Tree["五份正常依賴樹與 wgpu features"]
    Tree --> Check["check：六個 crates 含測試的編譯檢查"]
    Tree --> Lib["lib：六個 rlib"]
    Tree --> Build["build 或 test：連結 Player"]
    Build -->|test 限原生或 WOW64| Test["六個 crates 測試與 CLI help"]
    Test -.另行實機驗證.-> Window["verify-m0.ps1：PE、呈現與退出"]
```

## 文件維護規格

函式表每列說明用途、輸入、輸出、呼叫關係、副作用／失敗與驗證。原始碼也保留就近註解。函式改名、拆分或新增時同步更改表格；腳本頂層程序沒有具名函式時，用逐步流程說明。Cargo manifest、lockfile 和 toolchain 屬建置設定，責任見開發環境文件；第三方 crate 與生成碼不複製到此目錄。

覆蓋檢查是命名／檔案完整性的守門，不是語意正確性的證明。Rust／WGSL 使用符合目前原始碼風格的宣告掃描，Python 使用 AST；巨集產生的函式不算自有具名函式。若引入新的宣告風格，必須同步擴充掃描器或改用語法解析器。人工 review 仍需確認說明與行為一致。
