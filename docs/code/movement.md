# crates/rita_core/src/movement.rs

本模組提供父節點局部空間的移動約束。遊戲在固定更新把輸入和水平角交給 MovementConstraint::direction，再乘速度和時間差。基底由 bevy_math 的 Vec3 表示，驗證錯誤透過 anyhow 回傳。設定是可複製的值，沒有視窗、ECS 參照或裝置資源。切換平面時保留原位置，只約束後續位移。重力、接地、碰撞及移動邊界由後續玩法層處理。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `new` | 建立 MovementPlane 正交基底 | 局部平面法線、右方向提示 | Result<MovementPlane> | MovementMode.constraint／測試 → try_normalize、cross、normalize | 以叉積求前方向，再求落在平面上的右方向。兩個錯誤閉包分別說明無效法線及右軸，近乎平行也拒絕 | custom_plane_is_orthonormal |
| `direction` | 取得移動方向 | MovementConstraint、右前上三軸、水平角弧度 | Vec3 | move_player／測試 → sin_cos、clamp_length_max | all 閉包檢查有限值。異常輸入回零。XZ、Free3D 使用相機水平角，只有 Free3D 允許垂直軸。XY 與 Plane 用固定基底。限制合成長度最多 1 | 鎖軸、斜向及斜面測試 |
| `axes_and_speed_obey_constraint` | 驗證方向與速度上限 | 已知水平角、類比與多鍵輸入 | 測試斷言 | cargo test → direction | 比對旋轉、垂直軸、零值、斜向長度，不建立世界 | cargo test -p rita_core |
| `custom_plane_is_orthonormal` | 驗證任意法線與錯誤輸入 | 非軸對齊法線、無效軸與平行軸 | 測試斷言 | cargo test → new／direction／dot | 核對兩軸垂直、合成方向落在平面且為單位長度。錯誤設定需被拒絕 | cargo test -p rita_core |
