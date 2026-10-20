# RitaEngine 分階段實作計畫

日期：2026-10-20；更新：2026-10-21。此為依賴與驗收導向的計畫，開發環境的實際狀態見 [development.md](development.md)。

## 1. 第一個可玩範例

建立一個小型 3D 房間：包含牆壁、門、階差、可移動角色、主要光源與數個可互動物件。

同一場景可以旋轉觀察，從俯視切換側視、第一人稱與第三人稱；門的 Blueprint 可觸發開門與切換鏡位。使用者能在 GPUI 修改屬性、儲存場景、啟動 Play，再以獨立 player 執行相同內容。

這個範例貫穿所有里程碑，避免 renderer、editor、Blueprint 各自成功卻無法組合。

## 2. 階段依賴與交付

```mermaid
flowchart LR
    M0["M0 技術驗證"] --> M1["M1 3D runtime"]
    M1 --> M2["M2 像素渲染"]
    M2 --> M3["M3 編輯器閉環"]
    M3 --> M4["M4 Blueprint"]
    M4 --> M5["M5 可玩範例與打包"]
    M5 --> M6["M6 品質與擴充"]
```

順序代表主要依賴；例如 M0 必須提早驗證 GPUI bridge，不能直到 M3 才發現畫面無法整合。每個階段通過驗收再擴大範圍，工期待 M0 的建置與整合結果出來後估算。

| 階段 | 交付物 | 完成條件 |
| --- | --- | --- |
| **M0 技術驗證** | 最小 Bevy host、wgpu 測試視窗、GPUI 測試面板、版本紀錄 | Windows 能建置；資產非同步任務可完成；viewport 接合有實測與決策 |
| **M1 3D runtime** | core／render／player、完整 3D 房間、多種相機 rig | 同一世界切換視角；深度與階層變換正確；player 獨立運作 |
| **M2 像素渲染** | 低解析度目標、光影、輪廓、像素與相機策略 | 通過移動、旋轉、透視、縮放與遮擋的畫面驗收 |
| **M3 編輯器閉環** | GPUI viewport、Hierarchy、Inspector、Assets、儲存與 Play | 編輯→存檔→重開→執行可往返；undo／redo 與選取正確 |
| **M4 Blueprint** | Rust node registry、型別化圖表、IR、executor、graph editor | 視覺化門互動可執行；錯誤可定位；graph 可熱更新 |
| **M5 可玩範例** | 角色碰撞、基本動畫音效、HUD、內容打包 | 以獨立程式從乾淨輸出目錄啟動並完成互動流程 |
| **M6 品質與擴充** | profiling、更多平台驗證、工具與選用 AOT | 每個擴充由量測或已確認的製作需求驅動 |

## 3. M0：先消除整合不確定性

2026-10-20 的初始目錄為空；2026-10-21 已補齊 Rust 與 Windows 開發工具，建立環境驗證 workspace，並正式納入 `bevy_time`、`bevy_input`。這是 M0 的工具準備；渲染視窗、非同步資產載入與 GPUI viewport 仍需後續驗收。

工作順序：

1. 確認 Rust stable、MSVC linker／Windows SDK、GPU driver 與建置工具；記錄版本。
2. 建立最小 workspace 及固定 toolchain。先實測所選 Bevy 模組與 GPUI 的編譯需求，再鎖定依賴。
3. 建立 headless Bevy App：測試固定 tick、父子 transform、非同步載入及正常關閉。
4. 用 wgpu 畫出有深度的立方體或房間，先輸出低解析度 texture，再放大到獨立視窗。
5. 用 GPUI 建立小型 viewport 測試程式，優先驗證選定 revision 可行的 GPU 接合；必要時用非同步 CPU image 路徑作為比較基準。
6. 記錄兩條路徑的 CPU／GPU 時間、額外延遲、resize、DPI、滑鼠焦點、最小化及關閉行為。

M0 驗收：

- 核心 app 初始化、更新、關閉皆可重複進行，沒有未完成任務阻塞關閉。
- 低解析度 3D 畫面可呈現，持續旋轉時深度正確。
- 對外宣告的 viewport 路徑有執行證據；清楚記載是否需要 GPUI patch，以及可維護的 patch 範圍。
- 若嵌入路徑未成功，可用獨立預覽繼續 M1／M2，但 M0 的「嵌入整合」保留為未通過，M3 不得宣告完成。
- 產出依賴清單、建置方式與 viewport 技術決策；不把「兩個框架都能開視窗」當成整合完成。

## 4. M1–M2：先驗證世界與畫面

M1 先加入靜態 meshes、CPU 資產資料、最小材質、transform extraction 與正交／透視相機。編輯器尚未完成時，使用設定檔和快捷鍵調整參數。

M2 增加簡單陰影、光照階梯、depth／normal／ID 輪廓與 profile 切換。正交相機的平移補償和自由旋轉分開驗收；透視模式以畫面品質與噪點控制驗收。

固定測試場景至少包含：

- 一面斜牆、細欄杆、近遠兩組物件，用來觀察邊緣閃爍與透視取樣。
- 斜向平移與 360° orbit 的攝影機路徑。
- 物件互相遮擋、移動物體穿過陰影、alpha-cutout 素材。
- 320×180／640×360，以及不同視窗尺寸與 DPI。

驗收要比較靜態截圖和動態影片。檢查輪廓厚度、陰影跳動、snap 補償邊緣、subpixel 平移與模式切換；自由旋轉不得以「所有像素完全不變」作為不合理目標。

## 5. M3：形成可用的編輯迴圈

先實作穩定 ID、scene schema 與 command history，再接 GPUI 面板。

必要功能：

- Hierarchy 能選取、建立、刪除與重新指定父節點；reparent 明確提供保留世界座標的行為。
- Inspector 編輯 transform、camera 與 material 參數，提供範圍檢查與錯誤回報。
- Viewport 能選取與操作 gizmo；DPI、letterbox、相機補償及 picking 對應一致。
- Undo／redo 支援元件修改與場景結構變更；拖曳只建立一個編輯交易。
- Scene save／load 保存穩定引用；未知元件或遺失資產有診斷與保留策略。
- Play 使用獨立遊戲狀態；Stop 後回到編輯資料，Pause／Step 有明確語意。

驗收流程：建立物件 → 改父節點 → 修改參數 → undo／redo → 存檔 → 關閉並重開 → Play → Stop。檢查資料、引用與畫面一致。

## 6. M4：Blueprint 先語意，後畫布

先以檔案或程式建立小圖表來驗證 runtime，再讓 GPUI graph editor 產生同樣格式。

第一批節點建議為常數、算術、比較、Branch、Get／Set variable、Get／Set transform、Send event、Delay、OnInteract、SetCameraMode。

實作順序：

1. NodeDescriptor、型別／pin 模型、穩定 IDs 與 schema version。
2. 驗證器：不相容 pin、缺少節點實作、非法循環、無效預設值與版本不合。
3. IR executor：事件入口、指令預算、instance state、deferred world commands。
4. Delay／取消、錯誤位置、斷點與 watch values。
5. GPUI 節點建立、連線、搜尋、群選、平移縮放、undo／redo 與存檔。
6. 加入一個新的 Rust 節點，確認不需要修改 graph editor 的核心程式。

驗收：

- 「互動開門並切換相機」圖表在 editor 與 player 產生相同行為。
- 錯誤能指出 node／pin；非法圖無法進入 executor。
- 超過圖表指令預算會中止該次執行；Delay 在 entity 刪除或 Stop 時取消。
- 有效 graph 更新於 tick 邊界生效；無效更新保留前一個可執行版本。
- 第一版熱更新重設 instance state 的行為有清楚提示；Rust 節點改碼採重編譯。

## 7. M5–M6：完成製作與發行能力

M5 導入角色碰撞與移動、基本骨架／動畫或經確認的替代角色呈現、音效與簡單 HUD。glTF importer、資產打包與相對路徑查找需有明確的支援範圍。

發行驗收：不經 GPUI 啟動 player，從獨立輸出目錄讀取打包資產，完成移動、互動、視角切換和重新載入場景。輸出不依賴開發機的絕對路徑；適用的執行時元件及第三方授權資訊隨包提供。

M6 再依量測決定 batching、instancing、剔除、更多光源、材質圖、地形、水面及其他平台。AOT 只在 Blueprint 語意穩定、source map 可用，且 profiling 顯示執行成本有改善價值後加入；以相同測例對比 IR 與 AOT 行為。

## 8. 品質與效能驗收方法

以 60 FPS 作為初始互動目標，但尚無指定基準硬體，因此不宣稱已可達成。M0 記錄 GPU／CPU、driver、OS、電源模式、視窗與內部解析度；M2 起固定場景內容與 camera path。

| 項目 | 驗證方式 |
| --- | --- |
| 編譯與邊界 | 各 crate checks；確認 standalone player 不依賴 GPUI |
| 座標與數學 | 投影往返、camera snap、DPI／viewport 到 picking 的映射 |
| 世界與存檔 | scene round trip、穩定 ID、刪除與 reparent、失效引用 |
| Blueprint | 型別錯誤、循環、指令預算、取消、世界修改順序、版本升級 |
| GPU 正確性 | wgpu validation、resize／minimize／restore、資產換版 |
| 視覺品質 | 固定截圖與影片，檢查輪廓、遮擋、色彩、旋轉與平移 |
| 效能 | CPU 各階段、可用時的 GPU timestamps、frame-time p50／p95／p99、bridge 延遲 |
| 編輯器生命週期 | 重複 Play／Stop、換場景及 resize，觀察任務與資源是否持續增加 |

GPU 圖像比較需考慮 backend 差異；精確相等只用於固定環境且確定性的測項。背景編譯、資產首次載入與穩態互動分開量測，避免平均 FPS 掩蓋卡頓。

## 9. 待實測決策

| 問題 | 目前預設 | 決定時點 |
| --- | --- | --- |
| Bevy／wgpu／GPUI 精確版本 | 依架構文件的候選與鎖版政策 | M0 建置完成 |
| GPUI viewport 路徑 | 優先 GPU 合成，保留 CPU image 與獨立預覽 | M0 實測 |
| 主要 PixelProfile | 兩種風格小樣共用 renderer | M2 畫面比較 |
| 角色呈現 | 優先能承受自由視角的完整 3D 資料 | M1 內容樣本、M5 完整驗收 |
| 物理／音效套件 | 尚未指定 | M5 導入前 |
| 跨平台支援 | Windows 先行 | 核心閉環通過後 |
| 圖表 AOT | 保留擴充接口 | M6 profiling 與製作需求 |

首批實作應從 M0 的三個小程式開始：Bevy host、wgpu 房間、GPUI viewport。得到建置與畫面證據後，再建立正式 crate 組合。
