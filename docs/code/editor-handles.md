# crates/rita_editor/src/viewport/gizmo/handles.rs

[操控器](editor-gizmo.md)持有一次拖曳的投影。由顯示幀的相機、物件和 DPI 建立，繪製時依預覽重算，命中與取樣使用按下時的基準。依賴 bevy_math、anyhow 與 Editor 快照，無 GPU 資源。線段採影像內的邏輯像素，最後繪製才換成實體像素。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `distance` | 求點到有限線段的最短距離 | 游標、端點 | 距離 | hit、stroke → dot、clamp、distance | 限制投影在線段內，零長度可畫圓點 | 中心點與軸命中 |
| `stroke` | 混合圓端線段和邊緣覆蓋率 | BGRA、實體尺寸、線段、半徑、RGB | 原地繪圖 | paint → distance、round | 限制遍歷範圍，顏色按 BGR 寫入，保留 alpha | capture 三倍率 PNG |
| `new` | 將節點樞紐和空間軸投到畫面 | Project、ImageFrame、Overlay | 可選 Handles | grab、Overlay.paint、fixture、gesture → target、matrix、sample | map 與 map_or_else 閉包取預覽或已提交矩陣，依座標系換算基底、齊次導數及環半徑。樞紐出界或非有限投影時無把手 | 正交與透視 gesture |
| `direction` | 取軸的單位畫面向量 | 軸索引 | Vec2 | segments、sample、fixture、測試 → normalize_or_zero | 零長度回零向量，無寫入 | coordinate_spaces |
| `translation` | 依透視深度修正沿軸位移 | 軸、邏輯像素差 | Result 距離 | sample → dot、length_squared | 越過消失點或無效分母拒絕 | Move 三組投影 |
| `plane` | 循環取兩基向量組成旋轉環 | 軸 | Mat2 | angle、segments、測試 → from_cols | 側視時允許退化，交 angle 處理 | 旋轉測例 |
| `angle` | 反投影橢圓取得有號角 | 軸、影像內起終點 | 弧度 | sample → plane、inverse、atan2 | 面積小於半徑平方的 8% 時改按長軸位移換算，不對退化矩陣求逆 | coordinate_spaces、Rotate |
| `segments` | 共用外觀與命中幾何 | 工具、軸、visit 回呼 | 逐段傳出兩端與半徑 | hit、paint → direction、plane、visit | 環分 80 段，箭頭和方塊由短線構成。移動與縮放的投影過短時略過，副作用由回呼決定 | gesture 命中目標軸 |
| `hit` | 找最近的可操作軸 | 工具、影像內位置 | 可選軸 | grab → segments、distance | 閉包比較扣除線寬後的距離，額外容差 5 邏輯像素，未命中交給拾取 | gesture |
| `paint` | 畫外框、軸色、作用中金色與白色樞紐 | Overlay、尺寸、BGRA | 就地疊圖 | Overlay.paint → segments、stroke | 線段閉包以 DPI 縮放位置與半徑，先描邊後上色，不更動 ObjectId | 兩後端 capture |
