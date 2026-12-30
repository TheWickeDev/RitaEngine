# Pixel Room 展示空間修改指南

更新：2026-12-27。適用共用的 Pixel Room 與 tools/m0-lab 的 GPUI 預覽；正式 scene／Inspector 工作流在 M1／M3 建立。

## 四個測試情境

雙擊 [Start-RitaEngine.cmd](../Start-RitaEngine.cmd) 開啟站房。點選標題列的情境按鈕，或在預覽區取得焦點時按 **B** 循環。獨立 Player 也可按 B。選擇情境會套用預設取景，保留玩家位置、升降、移動方式、模擬時間和除錯檢視。想重看完整構圖可先按 **H** 回到起點，若角色仍升起，再按 **E** 降下。

| 情境 | 適合檢查的內容 |
| --- | --- |
| Station | 預設正交全景。工作台、貨箱、兩根同尺寸的近遠標記柱、斜坡、走廊及門。初始自轉暫停，可用左鍵拖曳或按 Space 開始自轉。 |
| Ramp | 透視近景。從地板 Y = −0.1 上升至 Y = 1.1，沿 −Z 延伸至門。切換 Normals 可比較斜坡與水平地面，Depth 可比較遠近。 |
| Pilot | 第三人稱近看橘色機器人。左鍵拖曳檢查正面、側面及背包，按 E 或 WASD 檢查 41 個零件是否一起移動。改用 First person 時隱藏角色外觀。 |
| Classic | 保留早期六物件、橘箱玩家及自動環繞，方便對照先前驗收。 |

要改變啟動情境，編輯 [valid.room](../crates/rita_demo/assets/valid.room) 後重開預覽。第一行是 0 至 4 的自轉速度，第二行填 `scenario=station`、`scenario=ramp`、`scenario=pilot` 或 `scenario=classic`。只寫速度會沿用 Classic。獨立 Player 重新建置後才會更新內嵌設定。工具列切換不會回寫檔案。

## 預覽焦點與單步檢查

預覽右下角顯示 **Input active** 時可操作場景。按 **Esc** 後會改成 **Click viewport to focus**，此時按鍵不會控制玩家。點入畫面即可恢復。失焦會清除尚未消費的按鍵與拖曳，先前按住的方向需要重新按下。

要驗證固定更新，按 K 暫停，短按 E 再按 N。角色應只升起一次，底部的 tick 與 interact 都增加一。再按 N，只有 tick 增加。按 K 恢復。

## 目前的控制

雙擊根目錄 [Start-RitaEngine.cmd](../Start-RitaEngine.cmd) 開啟 GPUI 預覽。左鍵在 viewport 內拖曳會旋轉房間；**水平拖曳已改為場景跟隨游標方向**。Space 切換自動旋轉，Escape 釋放焦點，Q 關閉。要單獨觀察手動旋轉，先確認狀態列顯示 `orbit paused`。這只暫停自動 orbit，時間與 UI 仍持續更新。

在 GPUI 點入 viewport，或讓獨立 Player 視窗取得焦點，即可使用以下模擬控制。

| 按鍵 | 效果 |
| --- | --- |
| K | 暫停或繼續整個遊戲模擬。預覽狀態列會顯示 `sim paused` 或 `sim running`。 |
| N | 暫停時前進一個 60 Hz tick。連按兩次會前進兩個 tick。 |
| 主鍵盤 1／2／3 | 設為 0.5／1／2 倍速。可在暫停時預選恢復後的速度。 |

要檢查單步，可先保持自動旋轉開啟，按 K 記下 tick，再按 N 一次。計數應只增加一，房間隨該步的結果更新。

GPUI 預覽和獨立 Player 共用以下遊戲輸入。遊戲暫停中收到的動作會等待單步或恢復。視窗失焦時會清除等待中的動作和按住狀態。

| 操作 | 效果 |
| --- | --- |
| 方向鍵 | 在 Orbit、第一或第三人稱調整水平及垂直角度。 |
| 左鍵拖曳 | 轉動 Orbit、第一或第三人稱視角。Player 內可在視窗中拖曳，GPUI 從 viewport 按下開始。 |
| E | 升起或放下玩家。每次按下讓 `interact` 計數增加一。 |
| C | 從俯視返回 Orbit，其餘鏡位進入俯視。返回時保留原環繞角度。 |

GPUI 狀態列會顯示 `view orbit`、`view overhead`、`view side`、`view first` 或 `view third`，以及 `interact` 計數。獨立 Player 在退出時輸出相同欄位。視窗大小／內部解析度不會改變房間的物件數量。

## 移動玩家與切換平面

站房機器人與 Classic 橘箱共用同一個玩家實體。雙擊 [Start-RitaEngine.cmd](../Start-RitaEngine.cmd) 後，按 **C** 進入俯視，使用 **WASD** 在地板上移動。再點選上方的 **Side** 和 **XY**，按 W 觀察玩家向上移動。右側 XYZ 是相對於父節點的位置，切換鏡位、投影或移動方式都會保留位置。

按 **M** 依序循環，也可直接點選 Move 工具列的四種模式。獨立 Player 使用相同的按鍵。

| 模式 | 操作 | 建議視角 |
| --- | --- | --- |
| XZ | WASD 沿鏡頭水平方向移動，Y 固定。預設模式。 | Top down、Third person |
| XY | A／D 左右，W／S 上下，Z 固定。 | Side |
| Slope | A／D 沿 X 平移，W 沿 45° 斜面上升並向 −Z 前進，S 反向。 | Orbit，自轉時按 Space 暫停 |
| Free 3D | WASD 與 XZ 相同，另用 U 上升、J 下降。 | Orbit、First person、Third person |

- **H** 回到場景檔中的玩家起點，保留 **E** 的升降狀態。若仍處於升起狀態，按 E 即可降下。
- **M** 立即改變控制，**R** 或 **C** 只改變鏡位，**O** 只切換投影。俯視看不到正上方的位移，側視看不到 Z 位移，可看 XYZ 數值或換鏡確認。
- 移動速度為每模擬秒 2.4 個局部單位，斜向移動不加速。按 K 暫停後，可按住移動鍵再按 N 單步觀察。兩個 tick 之間完整短按的方向會在下個 tick 生效一次，失焦會清掉待處理輸入。
- 目前只限制移動方向，沒有牆面碰撞、重力、地面接觸或房間邊界。移出畫面時可按 H 返回。Slope 只設定方向，沒有自動貼合坡道或偵測坡頂。若要對照斜坡，先用 Top down 和 XZ 移至入口 (0.6, 0.6, −3.3) 附近，切到 Ramp 和 Slope，按 W 走到 Z 約 −4.5，再回到 XZ。

## 五種相機與鏡頭控制

在上方 Camera 工具列點選 **Third person**，再按 **E**。玩家升高，鏡頭跟著上移，玩家仍在畫面中央。按 **L** 試看近遠裁切如何切開房間，再按 **F** 還原鏡頭。獨立 Player 可從初始環繞視角按四次 **R** 到達同一鏡位。

| 操作 | 效果 |
| --- | --- |
| R | 依序切換 Orbit、Top down、Side、First person、Third person，再回到環繞。 |
| O | 在透視與正交投影間切換。直接切鏡時俯視、側視預設正交，其餘預設透視。Station 預設採用正交環繞。 |
| Z／X | 縮小至目前的 0.8 倍或放大至 1.25 倍，範圍 25% 至 400%。 |
| L | 在完整裁切區間 0.1～100 與局部區間切換。第一人稱 0.8～3，第三人稱 3～5，其他 9～12。 |
| F | 還原當前鏡位的預設投影、倍率和裁切，保留觀察方向。 |

這些鏡頭操作可在 **K** 暫停時立即使用。**C**、**E** 和方向鍵／拖曳仍等到下一個固定更新。換鏡會套用新鏡位的預設鏡頭，保留各自的旋轉角度。俯視與側視固定方向。只有 Orbit 自動旋轉，離開時狀態列顯示 `orbit inactive`，左側 **Return to orbit** 可回到環繞。第一及第三人稱跟隨玩家，尚未加入牆面避讓或游標鎖定。

## 檢查座標、法線與深度

啟動後按 **K** 固定畫面，在右上角點選模式，或在預覽區有焦點時按 **V** 依序切換。獨立 Player 也能按 V。再次按 K 恢復模擬。按 **P** 切換 Pixel 和 3D preview 時會保留所選模式。

| 模式 | 觀察方式 |
| --- | --- |
| Shaded | 預設材質、方格地板與方向光。 |
| World XYZ | 世界 X、Y、Z 分別控制紅、綠、藍。各軸從 −4 到 4，超出後飽和。 |
| Normals | 同樣以 RGB 顯示世界法線的三個分量，範圍 −1 到 1。朝上的地板和箱頂應同色。 |
| Depth | 依正交或透視相機的前向距離顯示線性灰階。第一及第三人稱 0 至 8 由白變黑，其他鏡位 5 至 17，超出範圍會截斷。 |

頂端 **Drawn** 顯示送出繪製的數量與當前層的物件數，**Culled** 是包圍盒完全落在視錐外而略過的數量。Station 初始全景為 229 of 229，切到 Pilot 可觀察剔除。第一人稱在站房情境只抽取 188 件環境物件。Classic 只抽取六件。被遮住的物件仍可能在視錐內。

## 查看 pixel render 前的場景

在 Pixel 模式按 **T** 循環風格，按 **G** 的手動解析度會在下一次切換風格時清除。GPUI 與獨立 Player 都可按 **P** 切換 Pixel／3D，按 **G** 切換 320×180／640×360。GPUI 請先點入預覽區，也可以直接點左側模式按鈕。面板以「來源 → 顯示」列出實體像素，例如 320×180 → 640×360。

- **Pixel** 使用能完整放入的最大整數倍率。可用區域為 960×600 時，320×180 放大三倍到 960×540，640×360 則以一倍顯示，所以按 G 可能讓畫面變小。視窗放不下一倍時會等比縮小，細節可能消失。
- **3D preview** 在同一顯示矩形用較高解析度重畫，最高 3840×2160。若剛好一倍，兩種模式可能相同。

按 **K** 暫停後以 **P** 觀察斜坡、欄杆和角色邊緣，確認鏡位及畫面位置保持一致。再次按 K 繼續。M2-04 起，Pixel 預覽同時套用場景的明暗階梯，3D 預覽則保留連續光照。M2-06 起，Pixel 一般著色也會顯示輪廓，調色留到後續。

程式流程與驗證見 [editor](code/m0-editor.md)、[renderer](code/render-wgpu.md)、[預覽驗證](validation/viewport-preview.md)。

## 查看場景及 GPU 資源

GPUI 從開發目錄讀取 [pixel.scene](../crates/rita_demo/assets/pixel.scene)、[pixel.material](../crates/rita_demo/assets/pixel.material) 和 [tiles.png](../crates/rita_demo/assets/tiles.png)。Player 在建置時內嵌這三份檔案和啟動情境設定。正常啟動後，狀態列或結束報告會顯示 `scene 235 | issues 0`，代表全層 235 個節點已安裝且載入過程沒有診斷。

場景主檔有問題時，CPU 世界會建立一個替代立方體。若只有材質庫或 PNG 缺檔，既有物件會使用替代材質或棋盤貼圖，主控台會印出來源鍵和原因。可在開發環境執行 `cargo run --locked -p rita-m0 -- assets` 核對全場景節點與完整依賴。

預覽上方顯示繪圖端當前使用的物件、網格、材質與貼圖數量。所有節點共享一個立方體網格。兩張 GPU 貼圖分別為地板圖樣與純色材質共用的白色像素。地板上的 2×2 貼圖沿兩軸各重複五次，形成 10×10 方格。[格式與限制](code/scene-asset.md)

## 改什麼、改哪裡

| 目標 | 檔案／位置 | 目前設定與作用 |
| --- | --- | --- |
| 物件位置 | [pixel.scene](../crates/rita_demo/assets/pixel.scene) 的 `translation` | 相對於父節點的座標，Y 向上 |
| 旋轉與分層 | 同檔案的 `rotation_degrees` 與 `layers` | 角度採 XYZ，省略為零。可見層位元 1 為 Classic、2 為站房、4 為角色，預設全層。父節點隱藏時子節點仍獨立判斷 |
| 物件尺寸 | 同檔案的 `scale` | cube 頂點是 -1～1，因此完整尺寸為各軸倍率的兩倍 |
| 物件顏色 | [pixel.material](../crates/rita_demo/assets/pixel.material) 的 `base_color` | 透過 material ID 對應節點，使用線性 RGBA，預設採不透明繪製 |
| 貼圖 | 同材質的 `texture` 和 `uv_scale` | PNG 從資產根目錄讀取，兩軸重複倍率均須為正，預設各一次 |
| 物件數量 | pixel.scene 的 `nodes` | 每個節點使用不同的 32 位十六進位 ID，場景載入後自動抽取和繪製 |
| 背景顏色 | wgpu backend → `color_attachment` | opaque clear color `(0.018,0.025,0.04,1)`；同時用於此函式的背景／letterbox 清除 |
| 初始視角 | [runtime.rs](../crates/rita_demo/src/runtime.rs) → `Runtime::select_scenario` | Station 的 yaw 為 0.84、pitch 為 0.52 rad，預設停止自轉 |
| 視距／視野 | runtime.rs → `camera_matrix` | orbit 半徑 `11`、垂直 FOV `50°`、near `0.1`、far `100`，注視點依情境而異 |
| 拖曳手感 | runtime.rs → `apply_look` | 水平 `yaw -= dx * 0.008`；垂直增量相同敏感度，pitch 限 0.12～1.4 rad |
| 材質取樣 | `linear_filter` | true 讓放大、縮小和可用的 mip 層間都線性混合，優先於下一項。UV 重複 |
| 縮小平滑 | `smooth_minification` | true 時縮小與層間線性混合，放大保留最近鄰。兩個過濾開關都關閉時全程最近鄰 |
| 遠處縮圖 | `mipmaps` | true 建立完整 mip 鏈，由 GPU 依 UV 變化選層。配合 linear_filter 或 smooth_minification 時也會在相鄰層間混合 |
| 停用輪廓 | `no_outline` | true 時不在這個材質上畫線，預設 false |
| 不受光材質 | `unlit` | true 只顯示貼圖乘基色。物件仍參與深度、法線與 ID 輸出 |
| 內部像素解析度 | 啟動器 `-Width` | `320` 對應 320×180，`640` 對應 640×360；畫面再 nearest 放大 |
| 像素化前的預覽 | 左側 `3D preview` 或 `P` | 依 viewport 顯示尺寸重新渲染；不需修改 room shader 或重啟 |

例如較細緻的內部解析度：

```powershell
.\Start-RitaEngine.cmd -Width 640
```

## 幾何與角色的資料位置

節點 ID 首位為 3 的 88 件組成站房、工作台和地面標線。4 開頭的 45 件構成斜坡和走廊，5 開頭的 19 件構成門框、門板與把手，6 開頭的 36 件構成近遠標記和貨箱，7 開頭的 41 件組成角色。這些編號方便對照資產。實際顯示由 layers 控制。

## Classic 六個物件

以下索引為 pixel.scene 的前六個節點。橘箱是站房角色零件的父節點，改變它的變換也會影響角色。材質由 GUID 對應，移動資料列時請保留 ID。

| 索引 | 物件 | translation | scale（半尺寸） |
| --- | --- | --- | --- |
| 0 | 地板 | `(0,-0.3,0)` | `(3.3,0.2,3.3)` |
| 1 | X 負側牆 | `(-3,1,0)` | `(0.15,1.3,3.3)` |
| 2 | Z 負側牆 | `(0,1,-3)` | `(3.3,1.3,0.15)` |
| 3 | 橘紅箱體 | `(-1,0.6,0)` | `(0.65,0.8,0.65)` |
| 4 | 綠色箱體 | `(1.3,1,0.7)` | `(0.65,1.2,0.65)` |
| 5 | 黃褐箱體 | `(1.4,0.2,-1.3)` | `(0.8,0.4,0.7)` |

## 修改箱子並重新預覽

1. 關閉預覽，在 pixel.scene 找到 ID 為 `10000000000000000000000000000004` 的橘色箱子。
2. 將 `translation` 設為 `[0, 0.9, 0]`、`scale` 設為 `[0.65, 1, 0.65]`，讓高度改為 2 並把底面對齊地板頂面。
3. 保存後雙擊 [Start-RitaEngine.cmd](../Start-RitaEngine.cmd)。選擇 Classic，按 Space 暫停旋轉，按 E 檢查箱子從新高度升起 1.25，再按 E 回到原位。
4. 要新增箱子，可複製一筆節點並給予新 ID 和位置。沿用原材質 ID 會共用材質。全場景與各層的物件數是驗收基準，若永久調整數量或資料，請同步更新測試 fixture 和預期值。

GPUI 每次啟動重新讀取磁碟。Player 會將資料編入執行檔，修改後要重新建置。新增獨立 PNG 時，Player 也要在 DesktopServices 登記相應的內建鍵。`valid.room` 同時保存啟動情境和旋轉速度，預設為 0.35 rad/s。編輯器選取、移動和保存留給 M3。

[場景匯入](code/scene-asset.md) · [GPU 快取](code/render-cache.md) · [場景 shader](code/m0-room-shader.md)

### 材質範例

linear_filter、smooth_minification、mipmaps、unlit 與 no_outline 都可省略，預設為 false。以下可替換 `pixel.material` 第一筆地板材質。示範檔已開啟該材質的 mipmaps。近處保留方塊邊界，遠處可取預先縮小的紋理。要觀察平滑取樣可把 linear_filter 改為 true。修改後在 GPUI 按 **F5**，Player 需重新建置。

```json
{"id":"20000000000000000000000000000001","base_color":[0.21,0.27,0.32,1],"texture":"tiles.png","uv_scale":[5,5],"linear_filter":false,"mipmaps":true,"unlit":false}
```

基色填線性值，例如 sRGB 128 的中灰對應約 0.216。PNG 使用 sRGB 顏色。填入字串 `"true"` 會造成整份材質庫解析失敗並啟用替代材質。

### 調整風格化光照

在 [pixel.scene](../crates/rita_demo/assets/pixel.scene) 頂層修改 `pixel_profile`。以下是示範場景使用的值。修改後在 GPUI 按 **F5**，內嵌資產的 Player 需重新建置。按 **K** 暫停，在一般材質檢視按 **P** 比較 Pixel 與原始 3D 的牆面和地板。

```json
{
  "pixel_profile": {
    "lighting": {
      "direction": [-0.35, 0.85, 0.5],
      "ambient": [0.52, 0.52, 0.52],
      "direct": [0.54, 0.54, 0.54],
      "ramp": [0, 0.38, 0.72, 1]
    }
  }
}
```

- `direction` 以世界座標指向光源，Y 正值表示光源在上方。方向會正規化，不能填零向量。
- `ambient` 決定背光面的線性 RGB，`direct` 是正對光源時額外增加的 RGB。各通道可填 0～16，太亮會在 SDR 輸出飽和。要做冷色暗部，可先試 `[0.22, 0.28, 0.40]` 的 ambient。
- `ramp` 是每一階的主光強度倍率。示範值在入射餘弦 0.25、0.5、0.75 切階。`[0, 1]` 產生明暗兩階，`[]` 或省略 ramp 使用連續光照。非空時限 2～8 階，從 0 嚴格遞增到 1。
- 舊場景可省略整個 profile，沿用原有連續光照。若提供 lighting，須同時填寫方向和兩組光色。格式或值域錯誤會觸發場景載入診斷及替代立方體。`unlit` 材質和除錯檢視不受這些參數影響。

### 調整主要光源陰影

在 [pixel.scene](../crates/rita_demo/assets/pixel.scene) 的 `pixel_profile` 內，將 `shadow` 與 `lighting` 放在同一層。以下只列出陰影欄位。儲存後在 GPUI 按 **F5**，Player 需重新建置。Pixel 和 3D 會使用同一張光源投影。可在一般材質檢視移動角色觀察地上的影子。

```json
{
  "shadow": {
    "enabled": true,
    "center": [0, 1, 0],
    "extent": 8,
    "bias": 0.003,
    "soft": true
  }
}
```

| 欄位 | 調整效果 |
| --- | --- |
| enabled | false 略過陰影。舊場景省略整個 shadow 區塊也會關閉 |
| center | 世界空間投影中心，三軸各限 ±100000。陰影在場景一側消失時先確認覆蓋位置 |
| extent | 光源投影半寬 0.1～4096。值 8 覆蓋 16×16，深度跨度 32。範圍越大，每個影圖像素覆蓋的世界面積越大 |
| bias | 世界單位，介於 0 和 extent 的 1%。斜面有自遮蔽雜點可小幅增加，薄物件漏光或陰影脫離物件時則調低 |
| soft | false 使用單點硬邊，true 以 3×3 深度比較比例平滑邊界 |

提供 shadow 時需填齊五項，錯誤設定會觸發場景載入診斷。查看同一鏡位的[關閉](validation/evidence/m2-05-off.png)、[硬邊](validation/evidence/m2-05-hard.png)與[柔邊](validation/evidence/m2-05-soft.png)實測圖。

### 調整輪廓

修改 [pixel.scene](../crates/rita_demo/assets/pixel.scene) 內的 `pixel_profile.outline`。以下顯示示範場景的設定，與 lighting、shadow 同層。

```json
{
  "outline": {
    "width": 1,
    "color": [0.012, 0.018, 0.032],
    "depth_threshold": 0.12,
    "normal_cosine": 0.65
  }
}
```

| 欄位 | 調整方式 |
| --- | --- |
| width | 0 停用，1～4 為內部像素。320×180 整數放大三倍時，水平或垂直的 1 像素線會佔 3 個顯示像素 |
| color | 0～1 的線性 RGB，輸出不透明 |
| depth_threshold | 正的世界距離，調低會更容易標出同一物件的前後落差 |
| normal_cosine | −1～1，法線點積低於這個值才觸發。調高會顯示較小的折角 |

省略區塊會停用，提供時須填齊四項。想保留小物件的原色，可在 [pixel.material](../crates/rita_demo/assets/pixel.material) 目標材質加入 `"no_outline": true`。所有使用該材質的表面都不著墨。修改後在 GPUI 按 **F5**，Player 需重新建置。按 **K** 暫停、**P** 切換檢視。原始 3D 與除錯檢視會略過輪廓。

同一個 640×360 場景可比較[無輪廓](validation/evidence/m2-06-0.png)、[一像素](validation/evidence/m2-06-1.png)和[兩像素](validation/evidence/m2-06-2.png)。

### 正交平移與可見尺寸

Station 的預設正交鏡頭會在 Pixel 模式自動啟用格線對齊。按 **P** 比較原始 3D，按 **O** 切換投影。透視和原始 3D 都保留連續相機。要觀察跟隨平移，可用 **R** 切到第三人稱，確認 **O** 切到正交，移動角色觀察固定場景邊緣。拖曳環繞是在改角度，不屬於純平移。

| G 切換的可見基準 | 正交 Pixel 附件 | 範例 |
| --- | --- | --- |
| 320×180 | 330×190 | [三倍顯示](validation/evidence/m2-07-960.png) |
| 640×360 | 650×370 | [兩倍顯示](validation/evidence/m2-07-1280.png)／[小視窗](validation/evidence/m2-07-319.png) |

畫面四邊多畫的區域用於位移和輪廓計算，不會放大可見範圍。GPUI 工具列顯示可見尺寸，報告的 resolution 為附件尺寸，pixel_resolution 為基準。Player 報告的 resolution 為基準，render_size 為附件尺寸。整數放大四倍時，每軸可按 ¼ 個來源像素的步幅呈現。1 倍或縮小時仍受顯示像素限制。

### 自由旋轉與透視

選 Station，在 Pixel 模式拖曳環繞，按 **O** 比較兩種投影，**Z／X** 拉遠、拉近。觀察近處地磚邊界和遠處斜視區。Station 地板（材質 ID 尾碼 14）已開啟 `smooth_minification` 與 `mipmaps`。若要明顯放大差異，可把該材質的 `uv_scale` 暫改為 `[128,128]`，分別比較兩項都關閉、只開 mip、兩項都開的結果。完成後還原 `[5,5]`。每次改檔需在 GPUI 按 **F5**，Player 需重建。遠處細紋逐漸融合屬預期，欄杆等幾何邊緣仍可能跳格。參見[固定路徑實測](validation/M2.md)。

### 裁切與簡單透明

在 `pixel.material` 的單筆材質加入下列其中一種設定，儲存後在 GPUI 按 **F5**。Player 需重建。

- 網格、樹葉等有鏤空區域的 PNG 可加入 `"alpha_cutoff": 128`。值為 0～255 整數，取樣後的 alpha 乘基色 alpha，達到 128/255 才保留。白色替代貼圖的 alpha 為 1，測試孔洞請使用有透明通道的圖。
- 玻璃可加入 `"transparent": true` 並將 `base_color` 設為 `[0.3,0.7,1,0.5]`。此時能看到後方物件，透明表面不投影、不產生自身輪廓，拾取資料指向後方。避免交叉或自重疊表面。
- 兩者省略時維持不透明。`transparent=true` 和 `alpha_cutoff` 同時出現會使整份材質庫驗證失敗。

[驗收圖](validation/evidence/m2-09-alpha.png)左半穿過遮罩，可看到後方綠色透明層與藍色底板，右半受白色遮罩阻擋。前方紅色半透明層覆蓋兩側。這是 GPU 測試場景，預設 Station 維持既有外觀。[M3-06](#m3-06-viewport-操作與-picking) 已在 Editor 接入當幀點選。

### 比較 Pixel Diorama 與 Retro Horror

啟動時使用場景自己的設定，介面標示為 Scene。點入 GPUI 預覽區或讓 Player 取得焦點。按 **K** 暫停，在 Pixel 模式按 **T** 依下表順序切換，再按一次回到場景。GPUI 標頭和 Player 視窗標題會顯示選擇。**P** 獨立切換原始 3D 和 Pixel，不會重設風格。

| 風格 | 可見尺寸 | 光照／輪廓 | 陰影 | 調色 |
| --- | --- | --- | --- | --- |
| [Pixel Diorama](../crates/rita_demo/assets/pixel-diorama.json) | 640×360 | 四階、2 px | 柔邊 | 暖色增益，飽和度 1.22，每通道 48 階，不抖色 |
| [Retro Horror](../crates/rita_demo/assets/retro-horror.json) | 320×180 | 三階、1 px | 硬邊 | 冷色增益，飽和度 0.64，每通道 16 階，4×4 有序抖色 |

**T** 會保留原鏡位。比較同一角度時只按 T。若要重現[第一張實測圖](validation/evidence/m2-10-diorama.png)，使用 Station 初始正交環繞與 Pixel Diorama。再按 **O** 改為透視、**X** 放大一次並按 **T** 切換 Retro Horror，可對照[第二張實測圖](validation/evidence/m2-10-horror.png)。兩張成圖的顯示區都是 640×360。

想自訂風格，可將任一份 JSON 的整個物件複製到 `pixel.scene` 的 `pixel_profile`。`resolution` 可填 `[320,180]`、`[640,360]` 或省略沿用啟動尺寸。`grading` 可省略以略過整個調色階段。提供時 `gain` 為三個 0～4 的線性增益，`saturation` 為 0～2，`levels` 為 2～256 的整數，`dither` 可省略且預設 false。用 **T** 回到 Scene 檢查自訂值。修改場景後在 GPUI 按 **F5**，Player 需重新建置。改動兩份內嵌預設後也可按 **F5** 預覽，重新建置才會更新執行檔內的版本。

### F5 重新載入渲染設定與 Shader

1. 在 Windows GPUI 預覽點入 viewport，等候場景載入。可按 **K** 暫停以便比較。
2. 按 **T** 選 Retro Horror，例如將 [retro-horror.json](../crates/rita_demo/assets/retro-horror.json) 的 `grading.dither` 改為 false，存檔後按 **F5**。狀態列顯示 `Render revision 1 loaded` 時檢查暗部網紋。還原設定後再按 **F5**。按 **G** 的手動尺寸仍優先，若要查看新的 profile 尺寸，按 **T** 循環回該風格。
3. 若顯示 `Kept revision`，代表整批未套用。依後面的檔名與錯誤摘要修正，存檔再按 F5。完整訊息可在啟動終端或驗收腳本的 stderr 查看。背景工作進行中重按會略過。
4. 同一批也會讀取 [pixel.scene](../crates/rita_demo/assets/pixel.scene)、它引用的材質庫與 PNG、[pixel-diorama.json](../crates/rita_demo/assets/pixel-diorama.json)，以及 [room](../crates/rita_render_wgpu/src/room.wgsl)、[outline](../crates/rita_render_wgpu/src/outline.wgsl)、[grading](../crates/rita_render_wgpu/src/grading.wgsl)、[upscale](../crates/rita_render_wgpu/src/upscale.wgsl)。修改 Shader 時請保留入口與綁定布局。GPUI 使用 CPU 放大，upscale 在此只驗證管線。

F5 只套用渲染相關內容。要變更節點、階層、變換、可見層或 `valid.room`，請重開預覽。F5 使用建置時的專案路徑，移動工作樹後需重建。獨立 Player 仍使用內嵌版本。

### 重跑 M2-12 Station 基準

在專案根目錄的 PowerShell 執行。完整數據見[Windows x64 紀錄](validation/M2.md)，[固定路徑](architecture.md)分八段，依序為 Pixel Diorama 和 Retro Horror 各四段，每種風格先正交再透視，每種投影先 320×180 再 640×360。

**先檢查靜態畫面。** 下列測試在兩個後端分別讀回八組，每組四個方向，與該後端保留的 PNG 逐像素比較。確認使用相同驅動和資產，若有預期的風格改動，先檢視差異並保留舊基準。

```powershell
. ./scripts/dev-shell.ps1
$ref = 'docs/validation/evidence/m2-12'
$env:RITA_REFERENCE_DIR = (Resolve-Path $ref).Path
try {
    foreach ($backend in 'vulkan','dx12') {
        $env:RITA_TEST_BACKEND = $backend
        cargo test --offline --locked -p rita-m0 --all-features visual_baseline_readback -- --ignored --nocapture --test-threads=1
        if ($LASTEXITCODE) { throw "image mismatch or GPU error on $backend" }
    }
} finally { $env:RITA_REFERENCE_DIR = $null; $env:RITA_TEST_BACKEND = $null }
```

**另錄完整影片。** 備妥含 libx264 的 FFmpeg，將 RITA_FFMPEG 指向執行檔。以下結果在全新目錄，每個後端一支 120 秒影片及 32 張原始 PNG，另有一份共同的 comparison.csv。錄製需要兩個後端，測試會自行選擇。一般建置、單後端回歸和效能測試都不需 FFmpeg。

```powershell
$env:RITA_FFMPEG = (Get-Command ffmpeg.exe -ErrorAction Stop).Source
$film = Join-Path (Get-Location) ('logs/station-' + (Get-Date -Format yyyyMMdd-HHmmss))
New-Item -ItemType Directory -Force logs | Out-Null
$env:RITA_CAPTURE_DIR = $film
try {
    cargo test --offline --locked -p rita-m0 --all-features visual_baseline_readback -- --ignored --nocapture --test-threads=1
    if ($LASTEXITCODE) { throw 'capture failed' }
} finally { $env:RITA_CAPTURE_DIR = $null; $env:RITA_FFMPEG = $null }
```

如需同時觀看四種組合，在錄製成功後執行 `./scripts/m2-comparison.ps1 -Directory $film`。需使用含 drawtext、xstack 的 FFmpeg。可選 `-Encoder` 指定路徑。產生的 [30 秒對照影片](https://github.com/TheWickeDev/RitaEngine/blob/dd0ed711d50f2c094753b6b4322de7513ee19e88/docs/validation/evidence/m2-12/comparison.mp4) 前半正交、後半透視。

**獨立量測效能。** 保持可見桌面、1920×1080、60 Hz、100% 縮放，量測期間不移動視窗、不操作場景、不錄影。先建置再依序執行，兩個宿主合計約 16 分鐘。每輪參數 155 秒包含啟動和結束餘裕。檢查 stdout 的 display 為 1280×720。

```powershell
cargo build --offline --locked -p rita_player -p rita-m0 --all-features
if ($LASTEXITCODE) { throw 'build failed' }
$env:RITA_M2_BASELINE = '1'
try {
    foreach ($mode in 'player','editor') {
        ./scripts/verify-m0.ps1 -Mode $mode -Backend vulkan -Width 320 -Seconds 155 -Cycles 3 -Interactive
    }
} finally { $env:RITA_M2_BASELINE = $null }
```

把兩次輸出的 Evidence 目錄分別設為 `$player` 和 `$editor`，依序讀入 results.json。省略 `--visual` 可只檢查效能，省略 `--reference` 可只報當次。可直接用第二行核對保存的基準。

```powershell
python scripts/m2-baseline.py "$player/results.json" "$editor/results.json" --reference $ref --visual "$film/comparison.csv"
python scripts/m2-baseline.py "$ref/player.json" "$ref/editor.json" --visual "$ref/comparison.csv" --require-budget
```

預設退出碼代表資料完整性。`--require-budget` 使任一輪幀間隔、幀齡、GPUI bridge 或 CPU UI 超標時回傳 1。三輪 p95 中位數的差值只供比較，正值表示成本增加。兩個宿主的 GPU 計時終點不同，請對照各自的舊結果。

### M2-13 查看後端能力並重建 surface

Windows x64 在專案根目錄開啟 PowerShell。使用 [verify-m0](code/verify-m0.md) 的 Evidence 路徑查看 results.json 的 report.capabilities 與各輪 stdout。可將 vulkan 換成 dx12。一般啟動會自動檢查可用的時間戳。

```powershell
. ./scripts/dev-shell.ps1
cargo build --locked -p rita_player -p rita-m0 --all-features
if ($LASTEXITCODE) { throw 'build failed' }
./scripts/verify-m0.ps1 -Mode gpu -Backend vulkan -Width 320
./scripts/verify-m0.ps1 -Mode player -Backend vulkan -Width 640 -Seconds 4 -Interactive
$env:RITA_DISABLE_TIMESTAMPS = '1'
$env:RITA_RECREATE_SURFACE = '1'
try {
    ./scripts/verify-m0.ps1 -Mode player -Backend vulkan -Width 320 -Seconds 4 -Interactive
} finally {
    $env:RITA_DISABLE_TIMESTAMPS = $null
    $env:RITA_RECREATE_SURFACE = $null
}
```

最後一次只對 Player 關閉 GPU 時間戳。首次成功呈現場景後，程式會主動釋放原生 surface，走與 Lost 相同的重建流程。stdout 每次配置成功都會印出 SURFACE、實際尺寸和當次能力。核對 `timestamps=disabled_by_host`、`surface_generation` 至少 2、`scene_frames_after_recreation` 大於 0，且 metrics 不含 GPU 時間。GPUI 和 gpu 使用離屏目標，未設定放大輸出時世代為 0。這兩個環境變數僅供診斷，重跑 M2-12 前應清除。[驗收結果](validation/M2.md#第十三批-m2-13-backend-與-capability)

### M2-14 安全區與目標設定

在 PowerShell 由專案根目錄啟動。下例使用桌面視窗檢視 30 FPS 行動配置。邊距為左、上、右、下，單位為邏輯點。改變視窗大小會重新計算安全矩形。要檢視反向橫向，把左、右兩個值交換後重開。若可用空間為零，Player 會等候新的尺寸，限時驗收不接受全程沒有場景的視窗。

```powershell
. ./scripts/dev-shell.ps1
cargo build --locked -p rita_player
$env:RITA_TARGET_PROFILE='mobile-30'
$env:RITA_SAFE_INSETS='[47,0,0,21]'
try {
    ./scripts/verify-m0.ps1 -Mode player -Backend vulkan -Width 320 -Seconds 5 -Interactive
} finally {
    $env:RITA_TARGET_PROFILE=$null
    $env:RITA_SAFE_INSETS=$null
}
```

檢查 results.json 的 `report.viewport`，比對 surface 尺寸、scale、logical_insets、origin 和 display。`report.target_profile` 記錄設定版本、要求的 FPS 與 Pixel 資源峰值。跨類別預覽會顯示 native_class=false。可用名稱見[平台預算表](platforms.md#m2-14-targetprofile-v1)。不設定時使用本機類別的 60 FPS。

如要重跑畫質檢查，依[第十四批驗收](validation/M2.md#第十四批-m2-14-桌面mobile-像素品質)先在全新目錄產生 x64 Vulkan 參考，再將 RITA_QUALITY_REFERENCE 指到同一份完整輸出。每個待測後端使用不同的全新 RITA_QUALITY_DIR。未給參考時只判定同裝置一致性。M2-12 的 RITA_REFERENCE_DIR 用於 PNG 回歸，與這組未壓縮色彩、深度及輪廓測試各自獨立。

### M2-15 烘製平台變體

在專案根目錄使用獨立工具。輸出路徑最後一段是快取鍵，manifest.json 內含 target、renderer、請求壓縮、實際格式與逐檔摘要。更換設定或來源會得到不同的目錄。壞快取會明確報錯，診斷時可改用新的輸出根目錄。

```powershell
. ./scripts/dev-shell.ps1
cargo run --locked -p rita-cook -- x86_64-pc-windows-msvc vulkan rgba8 logs/render-cache
cargo run --locked -p rita-cook -- aarch64-apple-ios metal rgba8 logs/render-cache
cargo run --locked -p rita-cook -- aarch64-linux-android vulkan bc1 logs/render-cache
```

Player 建置使用自己的 OUT_DIR。下例要求 BC1，恢復預設只需在清除環境變數後重新建置。測試時從 results.json 的 `report.render_package` 查鍵與清單。若實際為 rgba8，查原圖寬高、透明度和每個 mip 的 RGB565 區塊色數。`report.capabilities` 的 compression_supported.bc 表示硬體支援，bc1_enabled 是裝置開關，bc1_uploads 才是實際上傳筆數。

```powershell
$env:RITA_COOK_COMPRESSION='bc1'
try {
    cargo build --locked -p rita_player
    if ($LASTEXITCODE) { throw 'Player build failed' }
    ./scripts/verify-m0.ps1 -Mode player -Backend vulkan -Width 320 -Seconds 5 -Interactive
} finally {
    $env:RITA_COOK_COMPRESSION=$null
}
```

Station 的 2×2 地磚預期只產生 RGBA8。要驗證實際壓縮，執行 `cargo test --locked -p rita-m0 --features gpu cooked_variants_readback -- --ignored --nocapture`。測試使用 8×8 紅綠圖。其他目標可用組合見[平台表](platforms.md#m2-15-渲染資產)，測試範圍見[驗收紀錄](validation/M2.md#第十五批-m2-15-平台-shadertexture-變體)。

### M3-01 專案與 Editor Shell

在 Windows x64 從工作區根目錄執行下列任一啟動方式。第一行開啟隨附的 [Station.rita](../crates/rita_demo/Station.rita)，第二行明列專案並覆寫本次後端。若從其他目錄執行，請調整啟動器和專案的相對路徑。空格路徑用引號包住。

```powershell
.\Start-RitaEngine.cmd -Mode studio
.\Start-RitaEngine.cmd -Project .\crates\rita_demo\Station.rita -Backend dx12
```

要只驗證專案，可在已載入開發環境的 PowerShell 執行 `cargo run --locked -p rita_editor -- crates/rita_demo/Station.rita --check`。成功印出 PROJECT 摘要，失敗會給原因和非零退出碼。直接執行已建置的 `.\target\debug\rita_editor.exe` 也可開範例。原有啟動器不帶參數仍開 M0 GPUI 預覽。

![Station 的五面板編輯器](validation/evidence/m3-01/station.jpg)

| 操作 | 結果 |
| --- | --- |
| Open project 或 Ctrl+O | 選取另一個 .rita。取消不換案，失敗保留原專案並顯示 Console 診斷 |
| Reload 或 F5 | 重新讀取專案及相依資料，成功後以原始設定重建預覽，重設選取與展開狀態 |
| Hierarchy | 按節點查看局部變換與材質，父節點可展開／收合。遮罩外的節點仍列出 |
| Assets | 選取場景、材質庫或貼圖，在 Inspector 查看相對鍵、檔案大小和專案設定 |
| Pixel／3D 或 P | 同一鏡頭切換像素渲染與原始預覽 |
| 解析度按鈕或 G | 切換 320×180／640×360，僅影響目前工作階段 |

**設定檔。** .rita 為最多 64 KiB 的 UTF-8 JSON，使用 version 1。可複製範例與同層 assets 資料夾，在外部文字編輯器調整設定並按 F5。未知欄位會報錯。Shell 不會覆寫專案或場景。

| 欄位 | 規則 |
| --- | --- |
| name、labels | name 必填，labels 是可省略的節點名稱對照表，鍵為 32 位小寫十六進位 ID。v1 要求目標存在，v2 允許另存後殘留的標籤並列診斷。名稱不可空白、含控制字元或超過 64 個字元 |
| assets、scene | assets 相對於 .rita，scene 和材質／貼圖鍵相對於 assets。用正斜線，保留大小寫，不接受上層、絕對路徑、空段及解析後跨出根目錄的連結 |
| backend、resolution、layers | vulkan 或 dx12，解析度 [320,180] 或 [640,360]，非零 u32 可見層遮罩。Station 用 6 顯示站房與角色 |
| camera | target 為三個世界座標，各軸絕對值 ≤ 100000。yaw、pitch 用弧度，pitch 在 −1.55～1.55，zoom 為 0.25～4。預覽採正交投影 |

每次明列的 --backend 會持續套用至同一視窗後續開啟的專案。專案中的 backend 本身仍須有效。位置微調與另存複本見 [M3-03](#m3-03-快照與批次修改)。目前沒有遊戲控制和匯出。詳見[驗收紀錄](validation/M3.md)。

### M3-02 場景遷移與引用修復

在 Windows x64 從根目錄啟動。Station 的 .scene 為 v1，Gate 是 [v2 單根模板](../crates/rita_demo/assets/gate.scene)。兩個 .rita 專案設定都是 v1。開啟與檢查僅在記憶體轉換。

```powershell
. ./scripts/dev-shell.ps1
cargo build --locked -p rita_editor
./target/debug/rita_editor.exe crates/rita_demo/Gate.rita --check
./target/debug/rita_editor.exe crates/rita_demo/Gate.rita
./target/debug/rita_editor.exe crates/rita_demo/Station.rita --save-as station-v2.scene
```

Gate 顯示五個節點。M3-05 起 Editor 已登錄 sample.gate v3，這筆作者資料可編輯，尚未接上門的遊戲行為。Console 每次開啟最多追加前 60 筆元件診斷，`--check` 列出全部。`source_version` 是讀入的場景版本，`schema` 是記憶體原稿版本，`edit_entities` 統計能用穩定 ID 找回的預覽節點。

最後一行會建立 `crates/rita_demo/assets/station-v2.scene`。只接受同目錄的新檔名，既有檔案、目錄分隔符和磁碟代號均拒絕。要重開新檔，可複製 Station.rita 到同一目錄，將複本的 `scene` 設為 `station-v2.scene`，再以複本執行 `--check`。預期 235 個節點、229 個符合遮罩。另存不更動入口。不要與 `--check`、`--smoke` 或計時視窗合用。

| 配合 `--save-as 新檔.scene` 的參數 | 作用 |
| --- | --- |
| `--repair-parent OLD NEW` | 把所有指向 OLD 的 parent 改為既有節點 NEW，保留局部變換。循環或仍缺父節點會失敗 |
| `--repair-material OLD NEW` | 更新所有相符的材質 GUID，NEW 必須在選定的材質庫內 |
| `--relink-library KEY.material` | 指定以專案資產根起算的新材質庫鍵，沿用原有材質 GUID |

OLD 與 NEW 都是 32 個十六進位字元。修復可併用，依原始引用同時比對，不串接替換。無命中、來源重複、相同新舊值或依賴仍有錯誤都不發布。未知元件內容不會被搜尋替換。詳見[實際修復命令與結果](validation/M3.md#m3-02-場景-schema-與穩定引用)及[格式](code/scene-document.md)。

### M3-03 快照與批次修改

**視窗操作**　在 Windows x64 執行 `.\Start-RitaEngine.cmd -Project .\crates\rita_demo\Gate.rita`。從 Hierarchy 選取 Gate panel，按 Inspector 的 X+。局部 X 從 0.00 變成 0.25，子節點隨父節點移動，狀態列 Revision 由 0 變成 1。三個軸每次增減 0.25。Project 數字代表這扇視窗開啟成功的世代。

**保留修改**　按工具列 Save copy 在來源旁建立 `gate-r1.scene`。已有同名檔案就拒絕覆寫。要重開複本，複製 .rita 並指定新的 scene 鍵。**重新載入、切換專案或關閉會捨棄未另存的工作階段，尚無保存提示，Undo 僅限目前工作階段。**

**命令列**　以下 PowerShell 範例由已建置的 Editor 取得快照，將兩個欄位變更放入同一筆交易。預覽只回傳差異，確認後可執行最後一行，在 Gate 旁產生新檔。交易 JSON 使用 UTF-8 無 BOM，這份範例只含 ASCII。

```powershell
$editor='./target/debug/rita_editor.exe'
$file='crates/rita_demo/Gate.rita'
$snapshot=& $editor $file --snapshot | ConvertFrom-Json
if($LASTEXITCODE){throw 'snapshot failed'}
$tx=@{
    transaction_id='gate-01'
    expected_revision=$snapshot.revision
    source=$snapshot.source
    commands=@(
        @{target=$snapshot.scene.nodes[0].id;component='rita.transform';field='translation';value=@(0.25,1.5,0)}
        @{target=$snapshot.scene.nodes[4].id;component='rita.mesh_instance';field='material';value='20000000000000000000000000000001'}
    )
}
$tx | ConvertTo-Json -Depth 6 | Set-Content ./gate-01.json -Encoding ascii
& $editor $file --preview ./gate-01.json
if($LASTEXITCODE){throw 'preview failed'}
& $editor $file --apply ./gate-01.json --save-as gate-edited.scene
```

範例只在讀取快照時依 Gate 的排列取出 ID。命令以穩定 ID 指向目標，實際工具應依選取或明列 ID 尋找節點。可編輯欄位如下。

| component | field | value |
| --- | --- | --- |
| rita.transform | translation、rotation_degrees、scale | 三個有限數字，旋轉為 XYZ 角度，縮放每軸須為正 |
| rita.mesh_instance | layers | 非零 u32 遮罩 |
| rita.mesh_instance | material | 材質庫內 32 位十六進位 GUID，貼圖也必須可用 |

`--snapshot`、`--preview`、`--apply` 都輸出單一 JSON。命令檔最多 256 KiB，每批 1～64 筆。前後值在 changes，command[1] 指第二筆。過期版本或來源被拒絕時，重新讀取快照並核對差異。每次 CLI 啟動從檔案開新工作階段，無法讀取視窗中尚未另存的變更。另見[交易規則](code/editor-commands.md)與[驗收](validation/M3.md#m3-03-editorcommand-與-snapshot)。

### M3-04 Hierarchy

從根目錄執行 `.\Start-RitaEngine.cmd -Project .\crates\rita_demo\Gate.rita`。點列名選取節點，點箭頭展開或收合。選取和展開都不產生新 revision。

| 操作 | 行為 |
| --- | --- |
| + Child | 在所選節點的局部 X 1.5 建立立方體並自動展開祖先、選取新節點。使用父節點材質、專案 layers、各軸縮放 0.25 |
| + Root | 多根場景可在 [0, 0.5, 0] 建立根，沿用目前選取的材質。可用 Station 試用 |
| Copy | 複製整棵子樹，選取新根。複本與原件位置重疊，可按 Inspector 的 X+ 分開。顯示名稱缺省時用 ID 末八位識別 |
| Reparent | 預設 Keep world。點另一個節點作為新父，或在一般場景按 To root。選 Keep local 則保留局部數值，世界位置可能改變。可先點箭頭展開父鏈 |
| Delete | 顯示將移除的節點數，按 Confirm 才移除整棵子樹。選取回到父節點或預設節點。不可刪光場景，外部強引用仍存在時會被拒絕 |
| Cancel／Esc | 離開換父或刪除確認，不改原稿 |

Gate 是單根模板，根只可新增子節點。選取 Gate panel 後按 + Child，立方體出現在右側。按 Reparent，維持 Keep world，再選 Left post。樹與 Inspector 改變，物件仍在原位置。若保留世界矩陣會產生無法以正縮放 TRS 表示的剪切，Console 會回報失敗。可取消或重新選 Keep local。

**保留變更**　用 Save copy 另存新檔，例如 `gate-r2.scene`。原 .rita 和 .scene 不變，需將 .rita 複本的 scene 指向新檔才會從該版本開始。重載或關閉會丟棄未另存內容及復原歷史。

#### 無視窗工具

沿用 [M3-03 的交易](#m3-03-快照與批次修改)，component 固定為 `rita.hierarchy`。ID 均為 32 位十六進位字串，parent 明列 null 表示根。下列每一行為一筆獨立命令的參數規格。

| field | target | value |
| --- | --- | --- |
| create | 新 ID | 物件必填 parent、material GUID、非零 layers。選填 translation 預設 [0,0,0]，scale 預設 [1,1,1] |
| duplicate | 來源子樹根 | 物件必填 new_id，回傳 after.ids 新舊 ID 表。新舊 ID 不可碰撞 |
| reparent | 被移動的 ID | 物件必填 parent 和布林 keep_world |
| delete | 要刪的子樹根 | null |

既有 `rita.entity_ref` v1 可用一般欄位命令改寫 target，value 為同場景另一個 ID。複製時若目標也在子樹內，引用改指複本。未知元件內的字串不會被改寫。參考[實際五筆命令與重開檢查](validation/M3.md#m3-04-hierarchy)及[格式與數值限制](code/scene-hierarchy.md)。

### M3-05 反射式 Inspector

在 Windows x64 執行 `.\Start-RitaEngine.cmd -Project .\crates\rita_demo\Gate.rita`。選 Gate panel，捲動右側 Inspector。

1. 點 Rotation ° 的 Y 格，輸入 `35` 並按 Enter，檢查門框和子節點一起轉動。Esc 取消輸入，Ctrl+A 後可重打，Ctrl+V 可貼入數值或 GUID。請用 JSON 數字，例如 `0.5`。切換選取會取消未提交的文字。
2. 在 sample.gate v3 輸入 opening。`2` 應被拒絕，Console 顯示欄位和範圍，版本不變。再輸入 `1` 確認。label 與 mesh 標為 locked。opening 是示範作者資料，沒有開門動畫。
3. 在 Material · shared in scene 點選色票，或編輯線性 RGBA。色票保留 alpha。按 unlit 或 No outline 切換旗標。同一場景共用此材質 GUID 的物件會一起改變。改用另一材質請編輯 Mesh renderer 的 material。
4. 在 Scene camera 點 projection 來回切換正交與透視。調整 zoom 後比較預覽。底欄顯示目前的投影。Pixel 和 3D 共用同一鏡頭。
5. 按 **Save copy**。若要重開，複製原本的 .rita 到同一目錄，將副本的 scene 改成 Console 顯示的新檔相對鍵，再用 Open project 開啟副本。直接按 Reload 會重載目前入口，丟棄未另存的修改。

| 命令 component | target | 欄位與限制 |
| --- | --- | --- |
| rita.transform | 節點 ID | translation、rotation_degrees、scale 皆為三軸，比例必須全正 |
| rita.mesh_instance、rita.entity_ref | 節點 ID | layers 為非零 u32，material 為庫中 GUID。既有強引用的 target 須指向場景節點 |
| sample.gate | 節點 ID | v3 的 opening 介於 0 與 1，label 唯讀 |
| rita.camera | scene | target 三軸絕對值至多 100000，yaw 和 pitch 為弧度，pitch 為 ±1.55，zoom 為 0.25～4，projection 為 Orthographic 或 Perspective |
| rita.material | 已使用的材質 GUID | base_color 四個 0～1 通道，unlit、no_outline 為布林 |

CLI 沿用 [M3-03 交易](#m3-03-快照與批次修改)。例如在 commands 內加入 `{"target":"scene","component":"rita.camera","field":"projection","value":"Perspective"}`。`--snapshot` 頂層 camera 是有效設定，scene.camera 只在場景已有覆寫時出現。[完整實測](validation/M3.md#m3-05-反射式-inspector)

### M3-06 Viewport 操作與 picking

開啟 Gate.rita 後，在 Viewport 的場景畫面內操作。僅想驗證程式時，可用[無視窗測試](development.md#無視窗驗證-viewport)。

| 操作 | 效果 |
| --- | --- |
| 左鍵點一下 | 選取可見表面，展開 Hierarchy 父鏈並定位該列，Inspector 顯示該節點 |
| 中鍵拖曳 | 沿畫面平面平移，場景跟隨游標 |
| 右鍵拖曳 | 繞目前目標旋轉，限制上下俯仰 |
| 滾輪 | 以目標為中心縮放，倍率 0.25～4 |
| Home 按鍵或視口標題的 Home | 回到場景鏡頭，取消未完成的拾取。輸入欄位編輯中可先按 Esc |
| P、G | 分別切換 Pixel／3D 及來源解析度，保留工作視角 |

**操作範例**　點左側立柱，預期選取 Left post。空白背景和畫面外的留邊都保留目前選取。右鍵和中鍵調整角度、位置，再用滾輪放大，按 Home 還原。若要保存鏡頭，請直接編輯 Inspector 的 Scene camera。導覽、選取和 Home 都不寫入場景。切換物件會放棄未確認的 Inspector 草稿。

這一版採單點選取。鏡頭或場景正在更新、畫面與附件尚未對齊時會略過點擊。連點以最後一筆為準。透明混色可點穿，裁切材質僅可點中通過門檻的區域。選父或確認刪除期間，請先結束階層操作再點選物件。

### M3-07 Transform gizmos

開啟 Gate.rita，在 Hierarchy 選 Gate panel，或直接點門板。結束 Inspector 文字輸入後，使用 Viewport 工具列或快捷鍵。初始為 Select、World、Snap off。X 紅、Y 綠、Z 藍，拖曳中的軸顯示金色，底欄顯示軸、變動量或拒絕原因。

| 按鍵 | 操作 | 開啟 Snap 時 |
| --- | --- | --- |
| Q | 回到 Select，隱藏把手 | 保留設定 |
| W | 用左鍵沿箭頭移動 | World 對齊 0.25 的格點，Local 每 0.25 單位一格 |
| E | 沿圓環旋轉，側視環可沿長軸拖動 | 每 15° 一格 |
| R | 沿方形端點方向縮放，往外 80 邏輯像素增加一倍原尺寸 | 比例每 0.1 一格 |
| L | 在 World 世界軸和 Local 物件軸間切換 | 不改物件 |
| S | 開啟或關閉 Snap | 工具列顯示目前設定 |
| Esc | 取消本次拖曳 | 不寫入歷史 |

**試一次移動**　按 W、S，拖曳紅色 X 軸。門板和子節點一起預覽，在視口舞台內放開一次，確認 Inspector 和版本只更新一次。再拖一次按 Esc，物件會回到上次提交的位置。在舞台外放開也會取消。未按到把手時仍可點選其他物件。修改留在目前工作階段，需要保留請另存複本。

![Gate 移動時 X 軸高亮](validation/evidence/m3-07/Move-100.png)

[縮放預覽](validation/evidence/m3-07/Scale-150.png) · [旋轉預覽](validation/evidence/m3-07/Rotate-200.png) · [離屏驗收](validation/M3.md#m3-07-transform-gizmos)

目前一次調整一個物件的一條軸。投影太短的移動或縮放軸會隱藏，可用右鍵調整視角。一般旋轉環按起點到目前位置的有號角取樣，不累積整圈。縮放必須為正。若非等比父節點使世界變換需要剪切，請改用 Local。

### M3-08 Undo／Redo

在 Windows Editor 開啟 Gate.rita，選 Gate panel，按 W 拖曳紅軸，放開。工具列 Undo 旁的數字增加一筆。按 Ctrl+Z 看門板和子節點一起回到原位，再按 Ctrl+Y 或 Ctrl+Shift+Z 重做。也可點工具列上的 Undo 和 Redo。

- 一次操作以整筆交易為單位，包含 Inspector 欄位、建立、複製、換父、刪除和 gizmo 拖曳。保留最近 16 筆。先復原再提交不同修改，原來的重做分支就會消失。
- 正在輸入 Inspector、拖曳、選父、確認刪除或載入時，歷史操作暫停。按 Esc 取消未完成操作後再試。預覽和拒絕的交易不消耗歷史。
- 刪除後復原會恢復原節點 ID、元件和引用。仍存在的選取節點會保持選取。目標不存在時回到預設節點。來源檔變更或重建失敗時請查看 Console。
- **歷史只在目前的工作階段有效。** 重新載入、換案和關閉前，請用 Save copy 保留需要的版本。復原不會刪掉之前另存的檔案。

**無視窗工具**　從工作區執行 `./target/debug/rita_editor.exe crates/rita_demo/Gate.rita --session`，同一程序的標準輸入每行送一個 JSON 物件，每行回覆一個 JSON 物件。先送 `{"op":"snapshot"}`，再把[交易範例](#m3-03-快照與批次修改)放入 `transaction`。從最近的成功回覆取 `source` 與 `revision`，填到下一次請求。下例中的來源字串是佔位文字。

```json
{"op":"history","direction":"undo","source":"貼上目前的 source","expected_revision":1}
```

`op` 可用 snapshot、preview、commit、history。preview 與 commit 都需要完整的 transaction。重做時改用 `direction: redo` 並更新版本和來源。發生錯誤時看 error，再取快照確認狀態。每行輸入最多 256 KiB。EOF 結束並捨棄所有記憶體修改。工作階段不連動其他 Editor 視窗，另存交易仍可用既有 `--apply … --save-as …`。[完整可執行範例與驗收](validation/M3.md#m3-08-undoredo)

### M3-09 Assets 與靜態 glTF 匯入

先把 [fin.gltf](../crates/rita_demo/assets/fin.gltf) 或自己的模型放入 `.rita` 指定的資產根。模型登錄表 `rita.assets.json` 與來源一起納入版控，`.rita-import.lock` 是程序協調用的本機檔。初次匯入會新增登錄表，再次匯入會取代整份登錄表，請先保留專案備份。原始模型和場景不會被匯入器覆寫。

- **Import glTF** 選取資產根內的 `.gltf` 或 `.glb`。使用相同路徑即重新匯入，複本用新路徑匯入會取得新 GUID。
- **Add** 將模型的可繪節點與局部姿態整批加入場景。在單根模板裡，模型頂層會成為模板根的子節點。**Assign** 會把點選的子網格和基礎材質指派給 Hierarchy 的選取節點，保留圖層與變換。兩者都能整筆復原或重做，透過 Save copy 保存場景。
- **換版** 會立即保存登錄表。已建立的節點保留自己的父子關係、TRS 及材質覆寫，下次 Add 才會使用新的階層和初始姿態。復原只回復場景編輯，仍使用最新發布的網格。
- **缺檔** 重開時檢查 glTF 及外部 buffer。帶 `(!)` 的模型仍可使用已發布資料。Console 或 `--assets` 列出來源、GUID 和受影響節點。移動後請用 `--relink` 指明來源 GUID 和新路徑。若其他程序已更新登錄表，保留目前工作階段，先處理未另存的變更再重開。CLI 與視窗沒有共用記憶體。

在專案副本中執行下列命令。`--instantiate` 僅建立新場景檔，若要重開，將副本的 `scene` 改指新檔。CLI 使用資產根相對路徑及正斜線。

```powershell
. ./scripts/dev-shell.ps1
cargo build --locked --offline -p rita_editor
$editor = "target/debug/rita_editor.exe"
$project = "crates/rita_demo/Station.rita"
& $editor $project --import fin.gltf
$list = & $editor $project --assets | ConvertFrom-Json
$model = $list.models | Where-Object path -eq 'fin.gltf'
& $editor $project --instantiate $model.guid --save-as with-fin.scene
# 手動搬移來源後才執行，例如移到 assets/models/fin.gltf
# & $editor $project --relink $model.guid models/fin.gltf
```

用 [M3-03 請求格式](#m3-03-快照與批次修改) 指派時，單筆命令的 `component` 為 `rita.hierarchy`、`field` 為 `assign`，`target` 是既有場景節點 ID，`value` 的 `mesh` 和 `material` 都填 `--assets` 回傳的同一個 **part GUID**。若改回 `cube`，一併填入有效的材質庫 GUID。

**匯入範圍**

| 項目 | 首版契約 |
| --- | --- |
| 檔案 | glTF 2.0 單場景，GLB、base64 或同層／下層相對 `.bin`。主檔與所有 buffer 合計各限 16 MiB，整份 JSON 登錄表限 32 MiB。禁止上層、遠端、百分比編碼 URI 和越界存取。 |
| 階層 | 最多 1024 節點、64 個可繪節點，單節點一個 TRIANGLES primitive。空群組累乘到下一個可繪節點。不可達節點、循環、多父、鏡射和不可表達的剪切拒絕。 |
| 子資產 | 以來源 GUID 下的唯一節點名配對，無名才取 mesh 名，只有一個網格節點時可用 `#single`。舊名稱消失、重名或改名會拒絕換版，請保留原名，或改用新檔建立獨立模型。 |
| 網格 | POSITION、NORMAL、TEXCOORD_0、可選索引。缺法線時依繞序生成面法線，缺 UV 補零。位置數加索引數每份模型上限 500,000。拒絕 sparse、額外屬性、線段及 morph。 |
| 材質 | 線性 baseColorFactor、OPAQUE、單面和 KHR_materials_unlit。一般光照材質只接受預設金屬度和粗糙度，交給引擎光照。未實作完整 PBR、貼圖、透明、相機、動畫、骨架與其他擴充。 |

[架構](architecture.md#m3-09-assets-與靜態-gltf-匯入) · [驗收](validation/M3.md#m3-09-assets-與靜態-gltf-匯入)

### M3-10 最小 Prefab

**使用既有模板**　在 Station 的 Assets 按 **+ Prefab / glTF**，選取資產根內的 [gate.scene](../crates/rita_demo/assets/gate.scene)。每次新增都會建立一份有獨立 ID 的 Gate。選取成員後用 Inspector 或 gizmo 修改。Assets 顯示 **Refresh**、**Revert all** 與目前成員的 **Revert · 元件.欄位**。重設、複製或刪除整份實例都可用 Undo／Redo 還原。Save copy 另存連結和差異。

**無視窗試用**　下列命令在 Station 旁建立新檔，不覆寫原入口。重跑請使用新檔名。`--template-as` 可將單根作者文件另存成新模板，會配置新 GUID。更新原模板請保留 `template_guid`、根及成員 ID。新舊來源須在同一資產根、共用相同材質庫，且模板不能含其他實例或場景材質差異。

```powershell
. ./scripts/dev-shell.ps1
cargo build --locked --offline -p rita_editor
$editor = "target/debug/rita_editor.exe"
$demo = "crates/rita_demo"
& $editor "$demo/Station.rita" --add-prefab gate.scene --save-as linked.scene
& $editor "$demo/Gate.rita" --template-as new-gate.scene
# 建立獨立入口，保留原 Station 設定
$config = Get-Content "$demo/Station.rita" -Raw | ConvertFrom-Json
$config.scene = "linked.scene"
$config | ConvertTo-Json -Depth 10 | Out-File "$demo/Linked.rita" -Encoding utf8NoBOM -NoClobber
& $editor "$demo/Linked.rita" --prefabs
& $editor "$demo/Linked.rita" --flatten-as runtime.scene
```

上例寫入無 BOM 的步驟使用 PowerShell 7。`--prefabs` 回傳實例清單，含 `instance`、目前來源的 `current_digest` 和 `issue`。`issue` 為 null 表示與重建結果相符。重開時來源若已變動，會保留上次展開畫面和覆寫。先比對來源，再執行 Refresh。來源遺失時請恢復到既有鍵，避免誤連同名模板。

**進階調整**　沿用 [M3-03 的交易封套](#m3-03-快照與批次修改)，`component` 填 `rita.prefab`。`target` 填實例根 ID，新建時填未用過的 32 位十六進位 ID。`value.source` 填資產根相對路徑，`value.digest` 填此次檢視的模板 BLAKE3 摘要。這兩項與封套的場景 `source`、`expected_revision` 分開核對。

| field | 行為 |
| --- | --- |
| instantiate | 新建實例，可加 `value.parent` 指定一般節點。CLI 捷徑為 `--add-prefab`。 |
| refresh | 重新展開並回放差異，保留根與來源子 ID 的對應。 |
| revert | 另外給 `value.revert`，內含 `node`（**來源**節點 ID）、`component`、`field`。重設指定差異。 |
| revert_all | 捨棄整份實例的差異並重新展開。 |

模板新增、移除或改掛節點時，先檢查差異，再於 refresh 或重設命令加入 `"accept_structure": true`。若覆寫目標已消失，接受結構也不會自動丟棄差異。可恢復來源，或清楚指定要重設的差異。先用 `--preview` 核對，再用相同請求 `--apply ... --save-as ...`。預覽後再改來源會使請求失效，請重讀快照和來源版本。執行期只接受已完成核對的展開場景，`--flatten-as` 不能代替作者檔保存。

[架構](architecture.md#m3-10-最小-prefab) · [驗收](validation/M3.md#m3-10-最小-prefab)

<a id="m3-11-play"></a>

### M3-11 Play／Stop／Pause／Step

在 Windows x64 Editor 開啟 Gate，選取要操作的節點。可先用 Inspector 改位置並提交，無需另存。完成文字編輯、拖曳與選父等操作後，按工具列 **Play** 或 **F6**。若 Prefab 或依賴有變動，請查看 Console，核對變更後再試玩。F5 仍是重讀。

| 操作 | 效果 |
| --- | --- |
| 點入遊戲視口 | 取得遊戲輸入。按 Esc、點到視口外或切換視窗會釋放輸入，回來後需重新點入 |
| WASD、U／J、方向鍵、左鍵拖曳 | 移動或旋轉試玩目標。選檔案時優先採用第一個可見節點 |
| H、E | H 回復開局時的局部姿態。E 增加控制列的互動計數 |
| Pause／Resume 或 F6 | 暫停或繼續。釋放輸入焦點本身不會暫停前景模擬 |
| Step 或 F7 | 僅暫停時有效。點入視口並快速按放 E，再按 F7，Tick 與 E 各增加一次。再按 F7 只有 Tick 增加 |
| Stop 或 F8 | 丟棄本局，保留進入前的原稿與復原歷史。再按 Play 從原稿重新開始 |

這些動作用來測試階層、輸入與時間。自訂欄位可隨快照保留，Blueprint 玩法留待 M4。上述原生操作尚未人工驗收。

#### 無視窗比較兩種影格排程

在專案根目錄以 PowerShell 7 執行下列命令。CLI 從磁碟開案，使用第一個可見目標。

```powershell
. ./scripts/dev-shell.ps1
cargo build --locked --offline -p rita_editor
$editor="target/debug/rita_editor.exe"
$project="crates/rita_demo/Gate.rita"
New-Item -ItemType Directory -Force logs | Out-Null
& $editor $project --play-example | Out-File logs/gate.case.json -Encoding utf8NoBOM
& $editor $project --play-case logs/gate.case.json
```

`matching: true` 表示兩局在不同影格分組下的逐步觀測相同。`progress` 記錄每個控制動作後的累計 tick。範例兩局都跑四步。若場景、換行或資產登錄變動造成摘要不符，先核對差異，再產生適用於新版本的案例，保留舊案例供追查。[範例](validation/evidence/m3-11/gate.case.json) · [輸出](validation/evidence/m3-11/gate.result.json) · [驗收](validation/M3.md#m3-11-play)
