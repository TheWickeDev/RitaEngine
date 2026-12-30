# crates/rita_render/src/viewport.rs

M2-01、M2-07、M2-14 的後端中立尺寸與取樣契約。只依賴標準庫。每幀由 [Player](player.md) 或 [GPUI](m0-editor.md) 傳入 Pixel 基準和可用實體像素。ViewportPlan 是該幀的值，包含模式、可見來源尺寸 source、顯示矩形左上角 origin 和大小 display。尺寸變更後重新計算，沒有持有 World、相機、資產或 GPU handle。

兩個方向都放得下時，倍率取兩個整數商的最小值。剩下的像素平均分配，單數多的一個在右／下。放不下時不改 Pixel 來源，等比縮至視窗內，向下取整且每軸至少一個像素。3D 按相同矩形重畫，超過 MAX_SOURCE 3840×2160 才縮減來源。例：1001×601 放置 320×180，倍率 3，左上 (20,30)，右／下餘量 21、31。零尺寸不提交。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `from_insets` | 在實體 surface 中取得安全矩形 | 實體寬高、倍率、左上右下邏輯邊距 | Option<SafeArea> | Player.redraw／station_display_quality → is_finite、ceil、checked_sub | any 閉包拒絕負值與非有限邊距。map 閉包將各邊獨立乘倍率後向上取整。非正或非有限倍率、空區域及相減溢位回 None | safe_area_is_physical |
| `plan` | 將局部呈現位置轉回 surface 座標 | SafeArea、PreviewMode、Pixel 尺寸 | Option<ViewportPlan> | Player.redraw／station_display_quality → PreviewMode.plan | 只增加安全矩形左上偏移，保留原始取樣與全域拾取慣例。沿用空來源拒絕 | 七種離屏配置及對調左右邊距 |
| `safe_area_is_physical` | 驗證不重複套用 DPI，並檢查極端邊界 | 1、1.5、2、3 倍率及空、不合法、小尺寸 | 測試斷言 | cargo test → from_insets、兩個 plan | 不分配 GPU。對照零邊距、分數邊距與奇數餘量，結果不符即失敗 | rita_render 單元測試 |
| `visible_size` | 取得不含邊界的來源尺寸 | 當幀 PixelGrid | (寬, 高) | validate_passes → 欄位 | 只讀，用於比對 plan | 兩種基準合成 |
| `raster_size` | 計算附件配置 | 當幀 PixelGrid | 可見尺寸各加 10 | Player／GPUI／validate_passes → BORDER | 純運算，僅對已驗證尺寸建立 | 330×190、650×370 |
| `stabilize` | 在相機 right／up 投影軸上對齊平移 | plan、可寫矩陣副本、正交旗標 | Option<PixelGrid> | render_viewport → floor、round | 僅改正交 Pixel 的 X/Y 列，擴大取景並保留 Q16 差值。透視、Scene、零面積、超過附件預算原樣返回 None | diagonal_crop_and_bounds、viewport_snap_is_local |
| `sample_axes` | 產生兩軸整數取樣參數 | 附件尺寸、正值目的尺寸、該幀 grid | 兩個 SampleAxis | make_image／encode_frame → map_or、map | 閉包解出可見尺寸及殘差，按目的尺寸重算偏移。無 grid 時回到中心取樣，不碰 GPU | CPU 和 GPU 逐像素比對 |
| `texel` | 反查裁切後的來源座標 | 目的矩形內的單軸位置 | 含邊界的 texel 索引 | make_image／測試 → u64 乘加除 | 前提為 display 非零且位置在矩形內，不進行裁切修補 | 各軸首尾與斜移 |
| `diagonal_crop_and_bounds` | 掃描正負殘差與邊界 | 旋轉基底、兩種基準、五組視窗 | 測試斷言 | cargo test → plan、stabilize、sample_axes、texel | 修改本地矩陣，檢查深度保持、對齊與逆算誤差、輪廓餘量 | 每組 65 個位置 |
| `bypass_and_center_sampling` | 檢查略過條件 | 透視、原始 3D、預算上限 | 測試斷言 | cargo test → stabilize、sample_axes、nearest_index | 比對矩陣不變與每個目的像素的中心取樣 | rita_render 單測 |
| `toggle` | 切換 Pixel 和 Scene | 目前模式 | 新模式 | P 鍵 → toggle | 純值運算，不修改 profile | 往返同一 plan |
| `label` | 共用操作與量測名稱 | 模式 | 靜態字串 | Player、GPUI → label | 不分配資源 | PREVIEW log |
| `plan` | 統一兩種視圖的矩形 | 非負基準和可用大小 | Option<ViewportPlan> | 兩個 host／fit_viewport → shrink | 任一軸為零回 None，其餘只計算尺寸，場景來源受 4K 預算約束 | 奇數邊、極窄、兩種 profile、模式往返 |
| `shrink` | 保持比例限制尺寸 | 正值來源與大小上限 | 整數寬高 | plan → u64 交叉乘法 | 不放大，不裁切，取整時可能偏差不足一像素 | 319×179、1×1、超大輸出 |
| `nearest_index` | 目的像素中心對應來源 texel | 區域內座標、正值來源與顯示長 | u32 索引 | 未補償的 GPU 比對 → 整數除法 | 呼叫端須先排除零尺寸；恰在交界取右或下 | 1～8 倍、半尺寸及 GPU 全圖 |
| `physical_rectangles_and_modes` | 驗證幾何與切換 | 固定測資 | 測試斷言 | cargo test → plan、toggle | 僅計算，核對留邊與來源尺寸 | rita_render 單元測試 |
| `nearest_blocks_and_shrink` | 檢查每一個色塊的覆蓋 | 640 像素列及縮小測資 | 測試斷言 | cargo test → nearest_index | 不讀裝置 | 整數重複次數、首尾 texel |

每軸可見長 S、顯示長 D，補邊 b=5。以整數定點數保存連續影像相對對齊影像的位移 r（內部像素，正向為右、下）。bias = floor(S/2 + (b − r) × D)。將矩形內座標 p 映射至 floor((p × S + bias) / D)。無 grid 時 b、r 皆為零。SampleAxis 只用於本次輸出，當幀 PixelGrid 可在視窗改尺寸時重新計算。
