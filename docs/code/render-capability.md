# crates/rita_render_wgpu/src/capability.rs

[Renderer](render-wgpu.md) 在取得 Adapter 之後、request_device 之前進行能力協商。這個模組只依賴 wgpu、anyhow、serde_json 與渲染尺寸契約，沒有 winit 或 GPUI 依賴。裝置需求和視窗格式分別驗證。裝置存活期間可以有多個呈現世代，每個世代只使用當次協商結果。見[架構說明](../architecture.md#m2-13-backend-與-capability)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `negotiate` | 驗證四種附件並決定裝置需求 | 可用 Limits、Features、計時政策、格式查詢閉包 | Result，含要求的 limits、features 與計時狀態 | new_with_timestamps → inspect、using_alignment、check_limits_with_fail_fn | inspect 逐一取得格式用途和旗標，缺少項目回報格式與差集。以 256 bytes 對齊最大讀回列，預留四個查詢。收集閉包列出所有不足上限的需求與實際值。缺少選用計時只關閉查詢，不建立 GPU 資源 | required_formats、profile_limits_and_queries |
| `surface_config` | 依目前 surface 能力選擇 SDR 設定 | SurfaceCapabilities、裝置 2D 上限、實體寬高 | Result<SurfaceConfiguration> | configure_surface → find、first | 閉包依驅動順序找 RGBA8 或 BGRA8 sRGB，採第一個 alpha 模式、AutoVsync 與延遲 2。尺寸越界、不可畫、無 FIFO、色彩或 alpha 不相容均回錯。無配置副作用 | surface_negotiation |
| `release_surface` | 退役呈現及舊幀資料 | 可變 Renderer | 無 | Host.update_surface／suspended、configure_surface／configure_present → 清除 present、slots、pick、last_output | 有狀態才推進 target_generation，重複釋放不重複計數。舊 callback 無法送到新槽，保留裝置、場景資產與 frame_id | capability_recovery_readback |
| `configure_surface` | 根據當次能力建立呈現世代 | 可變 Renderer、目前原生 surface、寬高 | Result<SurfaceConfiguration> | Host.update_surface → get_capabilities、surface_config、release_surface、Surface.configure、check_errors、configure_present | 預檢後釋放舊呈現資源，重新配置可能等待 GPU。成功才回傳新設定，失敗由宿主結束，不再次呈現舊 surface | Vulkan／DX12 視窗復原 |
| `capability_report` | 以 device.features 與 cache_stats 分別記錄 bc1_enabled 和實際累計 bc1_uploads。 區分硬體、裝置和目前呈現狀態 | Renderer 借用 | serde_json::Value | Player.run／update_surface、GPUI.drop、verify_gpu → get_info、features、limits | limits 閉包選出兩組上限，map 閉包轉換格式名稱。紀錄可用壓縮與計時、實際計時狀態、兩個世代及可選格式，無裝置變更 | verify-m0.ps1 與 M2-13 存證 |
| `required_formats` | 確認四種附件和取樣混色限制 | 預設格式保證 | 測試斷言 | cargo test → negotiate、guaranteed_format_features | 閉包逐一移除 COPY_SRC，另移除過濾或混色旗標。缺少診斷或誤接受就失敗，無硬體需求 | renderer 單元測試 |
| `profile_limits_and_queries` | 驗證降級與上限邊界 | 合成裝置上限、計時旗標 | 測試斷言 | cargo test → negotiate，inspect 閉包供標準格式 | 核對四項不足、4096 與 64 MiB 合法情形、計時開啟及兩種停用原因，無硬體需求 | renderer 單元測試 |
| `surface_negotiation` | 驗證重選格式及拒絕條件 | 合成 surface 能力 | 測試斷言 | cargo test → choose 閉包固定 1280×720 → surface_config | 測試 BGRA8 轉 RGBA8、尺寸、用途、FIFO、alpha 缺失。只改本地能力副本 | renderer 單元測試 |
