# crates/rita_editor/src/viewport/navigation.rs

[Viewport](editor-viewport.md) 的工作階段相機和座標轉換。Stage 在 GPUI prepaint 由同一次量測建立，供顯示與輸入共用。Orbit 取自生效的 CameraSettings，使用 bevy_math 和核心 Camera，只保留值。改原稿鏡頭或換案時重建，Home 可捨棄暫時視角。沒有平台輸入、GPU、檔案或 ECS 寫入。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `measure` | 記錄舞台幾何 | 邏輯起點、尺寸、DPI、視窗尺寸 | Stage | canvas／測試 → is_finite、floor | 無效倍率或座標傳回空舞台，實體尺寸向下取整 | dpi_edges |
| `offset` | 計算 img 相對位置 | Stage、ViewportPlan | 邏輯 Vec2 | canvas／edge → round | 同一實體起點加整數留邊後轉回邏輯距離，只在有顯示矩形時呼叫 | dpi_edges、offscreen_picking |
| `point` | 將事件轉回實體取樣點 | 邏輯視窗位置 | 可選 stage 像素 | inside → map、round、floor | 每軸閉包修正整數經 DPI 往返的浮點誤差，先拒絕負值和右下界外，保留 letterbox 給 pick_texel 判斷 | dpi_edges、edge |
| `from` | 由作者相機建工作副本 | CameraSettings 借用 | Orbit | new／update／測試 → Lens 對應 Projection | 複製目標、角度、倍率，不保留原稿借用 | snapshot_modes、offscreen_picking |
| `sample` | 取景與投影 | Orbit | Camera 和 CameraView | snapshot／drag／edge → Camera.new、zoom_by、sample | 兩種投影都用 16 比 9，未套 Pixel 補償。無狀態修改 | orbit_controls |
| `drag` | 在目標平面平移或環繞 | 手勢、占畫面寬高的相對位移 | 更新本機視角 | motion → sample、row、clamp | axis 閉包利用目標點 clip.w 與投影列求世界位移。限制目標、俯仰及偏航週期，忽略無效輸入 | orbit_controls、offscreen_picking |
| `wheel` | 相對縮放 | 滾輪行數 | 更新倍率 | zoom → powf、clamp | 每行乘 1.125，範圍 0.25～4，忽略非有限值 | orbit_controls |
| `dpi_edges` | 檢查分數 DPI 與整數往返 | 五種倍率、非整數原點 | 斷言 | cargo test → measure、plan、offset、point | 首末像素、每一橫向整數、右界、負座標、空舞台和 NaN | Windows x64 無視窗 |
| `orbit_controls` | 驗證兩種投影平移手感 | 兩個鏡頭與固定增量 | 斷言 | cargo test → drag、sample、project_point3、wheel | 將舊目標投回 NDC 核對位移，檢查角度、縮放上下限及非有限輸入 | Windows x64 無視窗 |
