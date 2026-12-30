# crates/rita_render_wgpu/src/outline.wgsl

M2-06 在 OpaqueCutout 之後、放大或 CPU 讀回之前執行。由 [wgpu 後端](render-wgpu.md) 隨 device 建立管線，改尺寸時重新綁定 Depth32Float、RGBA8 Unorm 世界法線與 R32Uint 物件索引。48 bytes 的 Ink uniform 依次為線性 RGB 與內部線寬、近遠面與透視旗標及視距門檻、法線餘弦與三個補零值。每次繪製重寫，輸入值先經 [OutlineView](render.md) 檢查。

輸出為原 Color 附件上的不透明線條。Load 保留既有顏色，未著墨的片元 discard。此 pass 不讀取 Color 紋理，也不改寫幾何附件。無效布局或 shader 由 Renderer.new 回報，超出視窗的鄰點不參與比較。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `outline_vertex` | 產生覆蓋內部畫面的三角形 | vertex_index 0～2 | 裁切位置 | encode_outline → GPU vertex | 無頂點緩衝，要求 draw 3 點 | 改尺寸後讀回 |
| `distance_at` | 還原相機前向距離 | 有效整數座標、近遠面與投影類型 | 世界單位距離 | outline_fragment／boundary → textureLoad、mix | 正交線性插值，透視先插值倒數再取倒數。要求 0 < near < far | 兩投影、視距 2／40 |
| `boundary` | 決定是否在中心像素著墨 | 位置、位移、中心 ID、視距、單位法線 | bool | outline_fragment → distance_at、textureLoad、normalize、dot | 忽略越界。背景形成內輪廓。異物件畫較近側，等深取較小索引。同一物件用反向鄰點排除連續深度斜率，或取法線點積低於閾值的一側，等深折線只採正向位移 | 分離 ID、深度、法線的合成平面 |
| `outline_fragment` | 按材質遮罩與厚度描線 | 片元位置、三張附件、Ink | 線性 RGBA 或丟棄 | GPU fragment → distance_at、boundary | Normal alpha 小於 0.75 略過。逐層檢查上下左右，命中提早結束。非邊緣 discard 後保留明確回傳路徑以相容 DXC | 0～4 像素、遮罩、雙後端比圖 |
