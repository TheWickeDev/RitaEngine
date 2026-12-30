# crates/rita_render_wgpu/src/cache.rs

SceneCache 隨 Renderer 的 device 建立和釋放。相機在每次提交時寫入，場景資源依 RenderFrame 的穩定識別與版本重用。網格使用 AssetKey，材質使用 AssetKey、貼圖鍵和 MaterialOptions，貼圖鍵包含程序內唯一版本和 mipmaps，物件矩陣使用實體 ID。沒有貼圖的材質共用一張白色單像素貼圖。CacheStats 的駐留數會隨刪除減少，累計上傳次數只會增加。

同一版本代表相同內容。只改矩陣時沿用繪製清單並只寫入有移動的物件。版本或清單變動時先暫存新網格和貼圖，驗證失敗則保留舊快取。成功後移除本幀無引用的項目。wgpu 會為已提交的工作保留使用中的底層資源，視窗 resize 只換畫面目標。裝置重建會連同快取一起重建。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `outside` | 保守測試局部 AABB 與視錐 | 包圍盒、相機投影視圖乘模型矩陣 | bool | encode → Mat4.row／dot | map 取四列，any 閉包檢查 w±x、w±y、z、w−z 六面。中心帶入平面方程後加上法線絕對值與半尺寸的內積，結果低於負容差才剔除。純 CPU 計算 | 六面貼邊、旋轉縮放、背後和大盒測試 |
| `from_object` | 取得一次繪製用到的資產識別 | RenderObject | Draw | prepare → 取實體 ID、網格與材質鍵及可選貼圖版本 | 純資料轉換，閉包結合貼圖版本與 mip 開關 | 相同清單、換版與刪除測試 |
| `floats` | 封裝 GPU 浮點資料 | f32 切片 | Vec<u8> | encode_frame／prepare／update_transforms → to_ne_bytes | 逐值展開原生 bytes，避免依賴結構對齊 | 雙後端讀回及矩陣變更 |
| `upload_mesh` | 建立交錯頂點和 u32 索引緩衝 | device、RenderMesh | Result<Geometry> | prepare → limits、create_buffer_init | 配置前檢查頂點及索引位元組數，不得超過 device 的 max_buffer_size 或主機 isize 上限。每頂點 32 bytes。封裝時累計局部最小及最大座標，中心與半尺寸存入 Geometry。空索引、非三角形、超出頂點範圍或非有限位置會回錯 | 壞索引後重試、版本更新 |
| `upload_texture` | 依裝置與素材建立 sRGB 紋理 | device、queue、可選 RenderTexture、mipmaps | Result<TextureView> | prepare → texture／[bc1_len、next_mip](cooked.md)／write_texture／create_view | 檢查尺寸和長度。and_then、filter 閉包只在裝置啟用 BC 時選 BC1，all 檢查不透明，驗證全鏈後按實體區塊範圍逐層寫入。無貼圖使用白色像素。RGBA8 開啟 mip 時從借用原圖開始，逐級計算並寫至 1×1，釋放暫存 | 地板 PNG、換版及共用白圖 |
| `new` | 建立各 device 專屬快取 | device、場景 pipeline | SceneCache | Renderer.new → get_bind_group_layout／create_sampler | 保存三條幾何管線共用的模型及材質布局，map 閉包分別建立 全最近鄰、放大最近鄰且縮小線性、全線性三個 repeat 取樣器，層間跟隨縮小策略 | Vulkan／DX12 初始化 |
| `prepare` | 建立或重用本幀的繪製清單 | device、queue、RenderFrame | Result<()> | Renderer.submit → from_object／upload_mesh／upload_texture／update_transforms | 拒絕物件數達 u32::MAX 或重複實體。版本相同時只核對矩陣。缺少項目時閉包建立材質及物件綁定，linear_filter 優先選全線性，其次 smooth_minification 選混合模式，預設全最近鄰。切換 sampler 只換材質綁定，將 unlit 寫到 uniform byte 24，no_outline 寫到 byte 28，byte 32 寫入 Cutout 門檻除以 255，其他模式為 0，bind_model 閉包建立共用矩陣綁定。filter 閉包依實際 GPU 格式累計新上傳的 BC1 筆數。retain 閉包移除無引用資源，重建清單時清零剔除數並更新統計 | GPU 增量更新及清空測試 |
| `update_transforms` | 更新有移動的物件 | queue、已準備的 RenderFrame | 無 | prepare → floats／write_buffer | 比對 16 個矩陣元素，只對差異寫入 64 bytes。索引需與清單一致 | E 升降時只增加一次矩陣上傳 |
| `object_id` | 查詢繪製清單 | 從 1 起算的物件索引 | Option<u128> | Renderer.object_id → checked_sub、get、map 閉包取 object | 零或超界無結果，沿用當幀快取 | 背景、物件重排 |
| `has_blend` | 判斷是否需透明階段 | 當前 draws | bool | draw、encode_frame → any 閉包檢查 AlphaMode | 唯讀，空場景回 false | 無透明回歸與雙層混色 |
| `encode` | 依階段剔除及排序 | pass、投影矩陣、Pass | 無 | encode_frame → Bounds.outside、sort_unstable_by、encode_object | 陰影跳過 Blend。相機重設剔除統計及透明暫存，保留可見透明物件的原索引。透明階段比較閉包按中心 z/w 遞減，同深度依實體 ID 遞增 | alpha_pick_readback 反轉順序與視錐回歸 |
| `encode_object` | 綁定單一實例並繪製 | pass、有效快照索引 | 無 | encode → set_bind_group、set_vertex_buffer、set_index_buffer、draw_indexed | 寫入繪製命令，依賴 prepare 產生的網格與綁定，first_instance 固定為快照序號加一 | 重排與拾取 |
| `clip_planes_keep_touching_bounds` | 驗證六個裁切面與容差 | 單位裁切空間、平移包圍盒 | 測試斷言 | cargo test → Bounds.outside | 分別檢查接觸與超出 0.01，近平面在 z = 0 | cargo test -p rita_render_wgpu |
| `transformed_boxes_cross_frustum` | 驗證模型變換及透視視錐 | 偏心盒、旋轉、縮放、相機 | 測試斷言 | cargo test → proj.perspective／Bounds.outside | 保留接觸與包含相機的大盒，剔除完全離開和相機後方的小盒 | cargo test -p rita_render_wgpu |
