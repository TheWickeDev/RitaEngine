# crates/rita_render_wgpu/src/room.wgsl

場景管線從索引網格取位置、法線與 UV。相機、模型矩陣、材質分別在 group 0、1、2。每個材質含線性基色、UV 重複倍率、sRGB 貼圖及可選全最近鄰、僅縮小線性或全線性的 repeat 取樣器。48 bytes uniform 依序為基色 16、UV 倍率 8、unlit 浮點旗標 4、no_outline 浮點旗標 4、cutoff 4、對齊補零 12。shader 隨後端建置，場景檔由 runtime 載入。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `room_vertex` | 輸出裁切座標、世界位置、法線與 UV | instance_index（flat 傳送）、位置、法線、UV、相機及世界矩陣 | VertexOut | SceneCache.encode → draw_indexed → GPU vertex stage | 用矩陣餘因子轉換正縮放下的法線，支援不同軸縮放。管線啟用背面剔除 | 物件升降、俯視及深度遮擋 |
| `room_fragment` | 產生同一片元的三個輸出 | VertexOut | RoomOut | GPU → surface_texel、shade_color、normalize | 深度通過時寫入顏色、世界單位法線乘 0.5 加 0.5（alpha 一般為 1，no_outline 為 0.5，量化後 128）和未插值的 u32 ID，格式錯誤由管線驗證回報 | scene_attachment_contract |
| `shadow_vertex` | 光源投影 | 位置、UV、模型、光源矩陣 | ShadowOut | Shadow → 矩陣乘法 → shadow_fragment | 傳遞 UV 和裁切座標 | 陰影及裁切讀回 |
| `surface_texel` | 共用取樣與門檻 | UV、基色 alpha、cutoff、貼圖與 sampler | RGB 和有效 alpha | room_fragment、shadow_fragment、blend_fragment → textureSample | 依縮放 UV 取樣，基色與紋理 alpha 相乘，低於門檻 discard，無附件寫入 | 127／128 邊界 |
| `shadow_fragment` | 遮罩光源深度 | ShadowOut | 無色彩輸出 | Shadow → 正門檻時 surface_texel | 通過才保留固定功能深度寫入，透明物件在 CPU 排除 | ShadowDepth 孔洞 |
| `blend_fragment` | 輸出直通 alpha | VertexOut | 線性 RGBA | Transparency → surface_texel、shade_color | 經 Less 測試後由硬體混色，只寫 Color | 前後兩層半透明 |
| `visibility` | 比對接收點與遮蔽深度 | 世界位置、單位法線、入射餘弦 | 0～1 可見比例 | illumination → textureDimensions、textureLoad、dot | 投影 Y 反向，光域外或停用回 1。以世界法線在光源基底的分量估算每個取樣中心的接收平面深度，餘弦下限 0.01。減去歸一化偏移後與影圖比較。邊緣略過越界 tap，依有效數平均 | 偏移、斜面、邊界與 PCF 讀回 |
| `illumination` | 計算線性 RGB 光強 | 世界位置、世界法線、相機 uniform 的方向、光色與階梯 | vec3 線性乘數 | shade_color → normalize、dot、clamp、min、visibility | 連續採餘弦，階梯採等寬區間，索引上限為階數減一。用兩列 vec4 讀權重，背光只留環境光，正面為環境加可見主光 | lighting_ramp_readback |
| `shade_color` | 依相機模式輸出材質或除錯色 | VertexOut 插值、相機模式、材質與紋理 | 不透明線性 RGBA | room_fragment、blend_fragment → clamp／normalize 或 illumination | 模式 1 將世界 XYZ 的 −4 至 4 映射至 RGB。模式 2 將單位法線的 −1 至 1 映射至 RGB。模式 3 以插值世界位置與相機 depth_intensity 內積取得亮度，跟隨鏡位為 0 到 8，其他 5 到 17 由白轉黑，超限截斷。一般模式由硬體解碼 sRGB 並按 UV 導數選 LOD，層間過濾跟隨縮小策略，線性 RGB 乘基色。unlit 直接輸出，受光時另乘世界法線與光向量算出的亮度。sRGB target 編碼一次 | 在 Vulkan 及 DX12 比對俯視地板中心像素 |

深度檢視採用相機的前向距離，透視與正交共用同一算法。四種模式的深度目標使用 Depth32Float，清除值 1，比較方式 Less。場景檔修改方式見[展示空間指南](../demo-guide.md)。
