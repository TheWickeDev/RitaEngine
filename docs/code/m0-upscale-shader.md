# crates/rita_render_wgpu/src/upscale.wgsl

用途：由 Renderer.configure_present 建立合成管線，resize_targets 更換來源 view。每次 encode_frame 清除整面，再依 [ViewportPlan](viewport.md) 的實體像素矩形設定 viewport，留下不透明深色邊。GPUI 用 CPU 的 sample_axes 與 texel 實作相同規則。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `blit_vertex` | 單三角形覆蓋矩形 | vertex_index 0～2 | clip position | composite draw → vertex stage | 固定三頂點，超出部分被裁切，無 UV 插值 | 兩後端離屏合成 |
| `blit_fragment` | 像素中心 nearest | position、binding 0 紋理、binding 1 的兩列 vec4（x/y/w/h、可見寬高與兩軸 bias） | RGBA | composite fragment → 整數乘加除、textureLoad | 轉為矩形內整數座標，用可見寬高與當幀偏移計算含 overscan 的來源索引，不取樣邊界外；sRGB 解碼後寫 sRGB 目標 | composite_pixels_match_viewport、orthographic_pan_readback |

沒有 sampler 或 bilinear 取樣。整數放大時一個內部像素對應固定顯示像素區塊；小視窗使用明確的縮小策略，其取樣會丟失部分像素，這是已知 fallback。
