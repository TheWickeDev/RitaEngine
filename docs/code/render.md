# crates/rita_render/src/lib.rs

RenderTexture 的 revision 同時識別基準 RGBA8 和可選的完整 BC1 鏈，任一改變都須發佈新版本。兩者皆為不可變 Arc。[封裝與 mip 共用規則](cooked.md)

M2-14 的 [TargetProfile](target-profile.md) 與 [SafeArea](viewport.md) 是不依賴 GPU 的值。宿主決定目標類別和安全邊距，RenderOutput.pick_texel 使用同一份含偏移的全域 plan。

[viewport](viewport.md) 提供實體像素配置與預覽模式。主機先用配置決定來源及輸出，再交給 renderer，RenderFrame 維持原本的相機和場景資料。

RenderFrame 與 RenderOutput 帶有當次提交的選用 [PixelGrid](viewport.md)。啟用時矩陣及渲染輸出尺寸對應含邊界的附件。RenderFrame.grading 保存選用的 Grading，None 略過調色。RenderFrame 另存按值複製的 ShadowSettings 和選用的 OutlineView（設定、近遠裁切距離及透視旗標）。RenderFrame 持有一份獨立的 Lighting（世界指向光源的方向、線性環境光與主光 RGB、從暗至亮的 ramp）、DebugView、世界位置轉深度亮度的四個係數 depth_intensity、column-major 相機矩陣及 RenderObject 清單。各物件帶有 128 位穩定實體 ID、世界矩陣、RenderMesh 與 RenderMaterial。RenderMaterial.options 是值型別 MaterialOptions，linear_filter、smooth_minification、mipmaps、unlit、no_outline 均預設 false。smooth_minification 只開啟縮小與層間線性混合，linear_filter 額外涵蓋放大。alpha 預設 AlphaMode::Opaque，可設 Cutout(u8) 或 Blend。PickResult 保有 RenderOutput、附件座標及選用的 128 位物件 ID，背景為 None。基色為線性值，RenderTexture 保留 sRGB RGB 與直通 alpha，網格法線用於世界空間光照。資產識別與版本構成 AssetKey，貼圖另有程序內版本。頂點、索引、RGBA 使用 Arc 不可變切片，快照可在 World 關閉後繼續讀取。發佈不同內容時必須更新對應版本。RenderOutput 回傳單一 renderer 生命週期內的影格 ID、target 世代及內部尺寸。完成 GPU 工作、取得 CPU bytes 及畫面呈現各有自己的時機。介面僅依賴 Rust 標準庫，錯誤型別由實作決定。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `cycle` | 取得下一個檢視模式 | 目前的 DebugView | DebugView | Preview.key_down／Player.window_event → 依列舉循環 | 純函式。Shaded、WorldPosition、Normals、Depth 對應相機 uniform 的 0、1、2、3，預設 Shaded | views_cycle_without_simulation 與 GPU 讀回 |
| `validate_grading` | 檢查調色參數 | Grading | Result 或靜態錯誤訊息 | validate_profile、Renderer.submit → all 閉包逐通道檢查 | 純運算，增益 0～4、飽和度 0～2、階數 2～256，拒絕非有限浮點 | profile_round_trip、pixel_profiles_readback |
| `pick_texel` | 反查顯示像素 | RenderOutput、ViewportPlan、宿主實體座標 | Option<(u32,u32)> | request_pick → checked_sub、sample_axes、texel | 無副作用，閉包檢查 grid 的可見與光柵尺寸，留邊、零尺寸、錯誤模式或來源失配回 None | alpha_pick_readback 的三倍放大、補邊與位移 |
| `render` | FrameRenderer 的提交契約 | &RenderFrame | Result<RenderOutput, Self::Error> | host → 實作選定的目標 | 提交時由後端決定讀回與同步；回傳 metadata 的有效範圍限該實例 | recording 與真實 GPU 尺寸回歸 |
| `new` | 建立無視窗測試目的地 | 兩個 NonZeroU32 | RecordingRenderer | demo／render 測試 → 建立固定尺寸實例 | 初始無快照，計數從零開始，世代固定為一 | 首次提交取得 ID 1 |
| `last_frame` | 取得最近一次提交的快照 | &self | Option<&RenderFrame> | 測試 → last.as_ref | 僅借用後端保存的副本，首次提交前為 None | 變更呼叫端矩陣後檢查舊快照 |
| `render` | RecordingRenderer 的 trait 實作 | &RenderFrame | Result<RenderOutput, Infallible> | headless 呼叫者 → recording backend | 複製矩陣和物件清單、共用不可變切片並覆寫上一張快照，遞增 ID，無像素配置 | room_submits_to_recording_backend |
| `default` | 舊場景的陰影設定 | 無 | ShadowSettings | PixelProfile、錄製測試 → 常數 | 關閉陰影，中心原點，半寬 8，世界 bias 0.003，預選柔邊 | shadow_limits、舊檔測試 |
| `validate_shadow` | 限制投影範圍及偏移 | ShadowSettings 借用 | Result<(), 靜態錯誤訊息> | load_scene、Renderer.submit → all、contains | 閉包檢查中心各軸有限且絕對值不超過 100000，半寬 0.1～4096，偏移 0～半寬的 1%。即使關閉也檢查，失敗不修改狀態 | shadow_limits、錯誤提交 |
| `default` | 舊場景的 OutlineSettings | 無 | 線寬 0、深度門檻 0.12、餘弦 0.65 與深色 RGB | PixelProfile → 常數 | 省略區塊即停用 | outline_limits |
| `validate_outline` | 驗證線寬、顏色與門檻 | OutlineSettings 借用 | Result<(), 靜態錯誤訊息> | load_scene／validate_view → all、contains | 閉包逐通道檢查 0～1，線寬 0～4，深度有限且正，法線餘弦 −1～1 | outline_limits |
| `validate_view` | 驗證該幀的輪廓與投影 | OutlineView 借用 | Result<(), 靜態錯誤訊息> | Renderer.submit → validate_outline | 要求有限且 0 < near < far，失敗不提交 | 非法裁切測試 |
| `outline_limits` | 驗證輪廓參數範圍 | 預設、最大線寬與壞值 | 測試斷言 | cargo test → default、validate_view、validate_outline | 只改本地副本，接受非法輸入時失敗 | rita_render 單測 |
| `shadow_limits` | 驗證預設與異常值 | 零範圍、無限中心、負數與過量偏移 | 測試斷言 | cargo test → default、validate_shadow | 只改本地值，錯誤接受時失敗 | rita_render 單測 |
| `default` | 舊場景的連續光照 | 無 | Lighting | PixelProfile、Renderer.new、測試 → 常數與空 Vec | 無外部依賴，方向 (-0.35,0.85,0.5)，環境與主光分別為 0.52、0.54 | material_sdr_readback |
| `validate` | 檢查方向、光強與 ramp | Lighting 借用 | Result<(), 靜態錯誤訊息> | load_scene／Renderer.submit → map、all、windows | 閉包檢查方向長度平方有限且至少 1e-12、RGB 在 0～16。非空 ramp 要求 2～8 個嚴格遞增值，端點 0、1。失敗不改資料 | lighting_limits |
| `lighting_limits` | 檢查契約邊界 | 預設、極值及非法資料 | 測試斷言 | cargo test → default、validate | map 閉包生成過長階梯，檢查零向量、非有限值、負光強及無序階梯 | rita_render 單測 |
| `records_owned_camera_and_output_metadata` | 驗證快照與輸出識別 | 預設光照、檢視與零值深度係數，兩次提交、不同矩陣值 | 測試斷言 | cargo test → new／render／last_frame | 變更原矩陣後檢查舊值，核對 ID、世代與尺寸 | cargo test -p rita_render |

[passes](passes.md) 提供固定階段順序與逐幀附件驗證。兩個模組皆不引用 wgpu 或視窗系統。
