# crates/rita_render_wgpu/src/grading.wgsl

[Renderer](render-wgpu.md) 建立 device 時編譯兩個入口，布局錯誤由初始化驗證回報。Grading 在幾何、輪廓與透明繪製完成後使用獨立 RGBA8 sRGB 來源，覆蓋最終 Color。每次啟用寫入 32 bytes uniform，第一個 vec4 為線性 RGB 增益及飽和度，第二個為階數減一、抖色旗標及兩個零。輸入由 [Grading](render.md) 驗證。來源與綁定隨附件世代釋放，管線與 uniform 隨 device 釋放。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `grade_vertex` | 覆蓋含補邊的光柵 | vertex_index 0～2 | 裁切座標 | encode_frame → GPU 頂點入口 | 無頂點緩衝，要求 draw 三點 | 兩種尺寸讀回 |
| `grade_fragment` | 飽和度、染色、量化和選用抖色 | 內部像素座標、來源紋理及 uniform | 線性 RGBA | Grading → textureLoad、dot、mix、sqrt、floor | 線性亮度混合後逐通道增益並截到 0～1，平方根域以 0.5 或固定 4×4 Bayer 門檻取整，平方回線性值，alpha 1。僅寫 Color，由 sRGB 目標編碼 | pixel_profiles_readback 比對固定圖、階數和抖色位置 |
