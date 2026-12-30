# crates/rita_render_wgpu/src/reload.rs

[Renderer](render-wgpu.md) 的換版入口以 ShaderCompiler 保存 device、提交版本及選用 surface 格式，交給[宿主工作執行緒](m0-renderer.md)。SHADER_FILES 與 BUILTIN 順序固定為 room、outline、grading、upscale。輸入是四份完整 WGSL。Renderer 起始版本為 0。成功的 ShaderUpdate 擁有五條場景管線、一條放大管線和放大原始碼。只保留目前管線，未採用的更新由擁有者釋放。GPU 在途命令依 wgpu 生命週期完成。

這個模組只用 wgpu、其匯出的 Naga、rita_render 和 anyhow。沒有磁碟路徑或 GPUI 相依。錯誤以 Result 回到宿主，換版前不查詢候選布局、不變更現有綁定。固定布局由 pass_layout 建立。宿主沒有 surface 時仍驗證 RGBA8 sRGB 放大管線，日後 configure_present 會使用最後成功的來源。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `compatible` | 跨 Naga 模組比較資源型別 | 兩組 Module 和 Type handle | bool | check_interface → 遞迴比較 | 純查詢，zip／all 閉包核對結構成員名稱、偏移與型別，陣列比較長度及步幅，葉節點比對 TypeInner | grading uniform 新增欄位拒絕 |
| `check_interface` | 核對每個綁定與程序內建版本 | 內建與候選 WGSL | Result | compile → naga.front.wgsl.parse_str、compatible | parse 閉包保留行號診斷，count／filter 統計資源，any 比較槽位、位址空間與型別。無效語法或布局回錯 | 語法、binding 及 uniform 測試 |
| `scene_pipelines` | 以同一組入口建立五條場景管線 | Device、依固定順序的原始碼 | ScenePipelines | Renderer.new／compile → module 閉包 create_shader_module、pipeline | 建立 room、shadow、blend、outline 和 grade，呼叫者須檢查裝置錯誤範圍 | 啟動與重複換版 |
| `upscale_pipeline` | 建立放大管線 | Device、WGSL、目標格式 | RenderPipeline | configure_present／compile → create_shader_module、pipeline | 編譯 blit 頂點與片元入口，錯誤由上層收集 | 雙後端合成及換版 |
| `compile` | 在活動設定之外驗證候選 | ShaderCompiler、四個 String | 非同步 Result<ShaderUpdate> | RenderReload.prepare → check_interface、scene_pipelines、upscale_pipeline | map 轉借字串。依序收回執行緒的 validation、internal、out-of-memory scope，任一錯誤釋放候選，舊管線不動 | 入口改名拒絕後仍可提交 |
| `shader_compiler` | 擷取當前編譯上下文 | Renderer | ShaderCompiler | start／install_shaders／測試 → clone、map | 共用 device，記住 shader_revision 和 surface_generation，map 只取格式，沒有 ECS 或附件借用 | 背景工作期間可讀回 |
| `install_shaders` | 在幀邊界發佈整批管線 | Renderer、ShaderUpdate | Result<u64> | RenderReload.apply 的提交閉包 → shader_compiler、checked_add | 拒絕舊版、異裝置、呈現世代或格式改變與溢位。替換管線及放大原始碼，取消舊拾取和待讀回，保留場景 GPU 快取與幀號 | 過期拒絕、重複切換、資源計數 |
