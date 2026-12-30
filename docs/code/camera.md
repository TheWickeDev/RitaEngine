# crates/rita_core/src/camera.rs

Camera 是遊戲持有的值型設定。入口為 Camera::new 和 sample，使用 bevy_math、bevy_transform 及 anyhow，無視窗、GPU 或 ECS 相依的生命週期。遊戲每次提供有限的世界座標、弧度角與畫面比例，取得 CameraView 後即可釋放輸入。右手座標 Y 朝上，相機看向局部 −Z，深度範圍 0 到 1。depth_plane 為負的視圖矩陣第三列，與齊次世界位置內積後是前向距離，兩種投影都適用。

Orbit 以目標為中心，基準半徑 11，另加 0.3 的垂直偏移。TopDown 沿 −Y 看向目標，取 −Z 作上方。Side 沿 −Z 觀察 XY 平面。FirstPerson 以目標為眼位，ThirdPerson 在目標後方 4.5 單位跟隨。每種鏡位的基準視野及正交半高由 sample 設定，位置與角度由遊戲提供，未執行碰撞查詢。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `new` | 建立鏡頭預設值 | CameraRig | Camera | RoomActions.default／control_camera／advance_orbit → 選定投影 | 俯視、側視預設正交，其他透視。倍率 1，裁切 0.1 到 100 | 五鏡位及重設測試 |
| `set_clip` | 原子設定裁切區間 | near、far | Result<()> | control_camera／測試 → ensure | 需有限且 0 < near < far，失敗保留舊值 | 無效值及深度端點測試 |
| `clip` | 讀取裁切區間 | Camera 借用 | 兩個距離 | UI／control_camera → clip 欄位 | 回傳副本 | 裁切切換與錯誤保留 |
| `zoom_by` | 依倍率縮放 | 正倍率 | 無 | control_camera → clamp | 修改 zoom，限制 0.25 到 4，忽略非正或非有限倍率 | 兩種投影的放大與上下限 |
| `zoom` | 讀取放大倍率 | Camera 借用 | f32 | UI／測試 → zoom 欄位 | 無 | 工具列百分比 |
| `sample` | 建立鏡位與投影 | 目標、yaw／pitch、寬高比 | CameraView | camera_matrix → looking_to／inverse／proj.orthographic 或 perspective | 純計算。限制 pitch 避免極點，無效寬高比改用 1。縮放改變正交半高或透視半視角的正切 | 360 度、裁切、GPU 讀回 |
| `lens_preserves_depth_and_zoom` | 檢查鏡頭數學及錯誤處理 | 已知眼位及深度點 | 測試斷言 | cargo test → new／set_clip／clip／sample／zoom_by／zoom | 比較近遠面、寬高比、線性距離與倍率，無外部狀態 | cargo test -p rita_core camera:: |
| `orbit_completes_full_turn` | 檢查整圈環繞 | 非原點目標及 360 個角度 | 測試斷言 | cargo test → new／sample／project_point3 | 逐度確認中心在畫面中央，整圈矩陣回復 | cargo test -p rita_core camera:: |
