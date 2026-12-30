# crates/rita_core/src/scene_asset.rs

重新載入時必須連同 BC1 鏈相同才能共用舊貼圖。SceneLoader 是 Bevy 的非同步場景入口。AssetServer 讀取主檔，LoadContext 從相同的預設來源讀取材質庫及邏輯貼圖鍵（開發 PNG 或 Player RTX1）。背景工作產生 SceneAsset。主執行緒在已存在的根節點下建立子樹，元件透過 Arc 保留幾何及材質。此時可釋放載入 handle。[資產契約](cpu-assets.md) · [場景實體](scene.md)

[v2 格式與 Edit World](scene-document.md) 共用此處的階層檢查及依賴讀取。主檔先解為原稿，執行期完成匯入後可釋放原稿。Editor 保存原稿供另存。

## v1 檔案格式

選填 `resolution` 為可見像素寬高，省略時使用 host 啟動值。選填 `grading` 透過透明包裝 ProfileGrade 與 GradeFile 序列化，提供時必填 gain、saturation、levels，dither 預設 false。省略調色時不建立該 pass。兩個示範預設與場景設定共用相同的 JSON 格式和驗證。

選填 `pixel_profile.outline` 由 OutlineFile 對應 OutlineSettings，width、color、depth_threshold、normal_cosine 皆必填。省略整個區塊時寬度為零。材質可選填布林 no_outline，預設 false。

選填 `pixel_profile.shadow` 由 ShadowFile 在 Serde 與 ShadowSettings 之間對應。提供區塊時 enabled、center、extent、bias、soft 都必填。省略時關閉陰影。詳見[完整參數](../demo-guide.md)。

選填 `pixel_profile.lighting` 由 PixelProfile 透過 Serde 的 LightingFile 對應到 [Lighting](render.md)。支援 JSON 讀寫，缺少整個 profile 或 lighting 時沿用舊光照。提供 lighting 時必須含 direction、ambient、direct 三組 RGB 或 XYZ 向量。ramp 省略時採連續模式。反序列化只處理型別及欄位，load_scene 匯入時另外驗證值域。未通過時沿用主檔載入失敗診斷與替代物件流程。[參數範例](../demo-guide.md)

主檔與材質庫為 UTF-8 JSON，讀入後各檢查 1 MiB 上限。兩者皆要求 `version` 為 1，未知欄位視為格式錯誤。ID 用 32 個十六進位字元，依 16-byte big-endian 解析。所有來源鍵從資產根目錄起算，使用斜線，保留大小寫。

- [pixel.scene](../../crates/rita_demo/assets/pixel.scene) 的 `materials` 是材質庫鍵。1～1024 個 `nodes` 各自具備唯一 `id`、選填的同場景 `parent`、`mesh`（`cube` 或 [模型子 GUID](scene-models.md)）、`material` GUID、三軸 `translation` 與正值 `scale`。省略 parent 的節點掛在呼叫端指定的場景根。
- 選填 `rotation_degrees` 為三軸角度，預設 [0, 0, 0]，使用 EulerRot::XYZ。局部矩陣為平移乘旋轉乘縮放。驗證沿父子鏈相乘完整矩陣，保留非均勻縮放搭配旋轉時的剪切。
- 選填 `layers` 為非零 u32 位元遮罩，未指定時全層可見。各節點獨立設定，父子變換仍會傳播。Pixel Room 用 1 表示經典物件、2 表示站房、4 表示角色外觀，抽取策略見 [demo runtime](demo-runtime.md)。
- [pixel.material](../../crates/rita_demo/assets/pixel.material) 的 `materials` 陣列使用唯一 `id`、0～1 線性 `base_color` 四通道、選填的 `texture` PNG 鍵與 `uv_scale`。UV 倍率為兩個正有限數，省略時為 [1, 1]。相同鍵只解碼一次。單場景成功解碼並保留的 RGBA 與可選 BC1 合計資料上限 128 MiB。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `identifier` | 解析識別字 | 32 字元 hex | Result<u128> | Record.compile／prepare_nodes／parse_library → from_str_radix | 檢查長度及每個字元，無效值回錯 | 壞 ID、場景實體反查 |
| `source_path` | 限制依賴鍵 | 邏輯鍵與副檔名 | Result<AssetPath> | SceneDocument.decode／resolve_scene／parse_library → asset_key／AssetPath.from_path | 檢查相對路徑及一致的原始拼寫，阻止上層、絕對鍵及錯誤類型 | 非法路徑測試 |
| `prepare_nodes` | 驗證階層與本地變換 | NodeFile 陣列 | Result<Vec<Node>> | SceneDocument.decode → identifier、Transform、HashSet | cube 內部使用 1，其他 mesh 解析為大於 1 的十六進位 ID。用 Quat.from_euler 建立姿態，拒絕空遮罩及無效旋轉。逐輪將父節點已就緒的項目加入結果，檢查累積仿射矩陣有限，all 閉包檢查三條基底均非零。無進度時回報循環，超過 64 層、缺父、重號、無效數字及未知幾何回錯 | 子先於父、缺父、循環、重號、零縮放 |
| `parse_library` | 解析材質庫 | JSON bytes | 帶 GUID 的材質清單或錯誤 | resolve_scene → serde_json、identifier、source_path | 版本、重號、非布林的 transparent／linear_filter／smooth_minification／mipmaps／unlit／no_outline、alpha_cutoff 非 u8 整數或和 transparent=true 並用、色彩越界、非法 UV 倍率及無效鍵會拒絕整份材質庫 | 版本及無效色彩測例 |
| `dependency` | 讀取已通過鍵檢查的相依資料 | DependencySource、相對鍵 | Result<Vec<u8>> | resolve_scene → LoadContext.read_asset_bytes 或 ReloadReader 回呼 | 初載使用 Bevy，換版使用宿主提供的讀取器，I/O 失敗交給上層診斷 | 磁碟與缺檔替身 |
| `stage_render_assets` | 建立無替代資產的候選 | 場景 bytes、讀取器、GPU 尺寸上限 | 非同步 Result<SceneAsset> | RenderAssets.stage → load_scene、check_dependencies | 有任一診斷或紋理超出上限即拒絕整批，未接觸 World | 無效 PNG 及有效更新 |
| `install_materials` | 先檢查節點，再換幾何及材質 | World、節點數、提交回呼 | Result<u64> | Runtime.install_render_assets → find_entity、Arc.make_mut、commit、World.get_mut | 檢查身分與元件，用 HashSet 每個材質只比較一次。map 閉包讀貼圖版本，相同內容沿用舊 Arc。提交閉包失敗不改世界，成功才按節點取幾何表並更新網格、材質 ID 與參照 | 身分錯誤、舊版及快取統計 |
| `validate_profile` | 驗證可重現的像素設定 | PixelProfile | anyhow Result | SceneDocument.decode、Runtime.build → validate_grading、Lighting.validate、validate_shadow、validate_outline | 不改設定，解析度可省略或指定 320×180、640×360，錯誤標出設定區塊 | profile_round_trip |
| `load_scene` | 解析主檔並收集執行期診斷 | v1 或 v2 bytes、DependencySource | Result<SceneAsset> | SceneLoader.load／stage_render_assets → SceneDocument.decode、resolve_scene | 帶有未展平 Prefab 時拒絕進入執行期。失敗不發布。未知元件只附診斷，執行期熱換版仍拒絕帶診斷的候選 | 場景載入回歸 |
| `resolve_scene` | 組裝場景與共用資產 | SceneDocument、DependencySource | Result<SceneAsset> | load_scene／rebuild → parse_library／dependency／TextureAsset.decode／MeshAsset.cube、Catalog.decode／resolve | any 閉包發現非 cube 才讀模型登錄表，缺子資產拒絕。布林選項預設 false，transparent 對應 Blend，alpha_cutoff 對應 Cutout，兩者省略時為 Opaque，複製到 MaterialOptions。and_then 閉包解碼並以 map_or 計入可選壓縮資料，檢查總預算。只處理有引用的材質，先按 GUID 套用場景覆寫的基色、unlit、no_outline，未覆寫欄位沿用庫值，以 next_revision 發佈版本。錯誤閉包保存依賴鍵與原因，貼圖錯誤提供棋盤格，材質庫失敗或缺少 GUID 補上替代材質。主檔結構錯誤向上傳遞 | 正常與部分來源的整合測試 |
| `missing_material` | 產生替代材質 | 無 | Arc<MaterialAsset> | resolve_scene／placeholder → TextureAsset.missing | 以 next_revision 登記白色基底搭配棋盤格 | 缺材質庫測試 |
| `load` | Bevy 非同步匯入入口 | Reader、空設定、LoadContext | io::Result<SceneAsset> | AssetServer → take → read_to_end／load_scene | 主檔最多複製 4 MiB 加一個超限偵測 byte，錯誤進入 LoadState。此限制不涵蓋上游 adapter 已持有的 bytes 或 LoadContext 依賴 | 兩個桌面來源及測試替身 |
| `extensions` | 宣告場景副檔名 | loader 借用 | 靜態字串清單 | AssetServer 註冊 loader 時查詢 | 無副作用 | pixel.scene 正常載入 |
| `placeholder` | 場景主檔失敗時提供基本物件 | 錯誤原因 | SceneAsset | Runtime.update → cube／missing_material | 帶預設 PixelProfile，建立一個 ID 為零、全層可見的替代節點並保留診斷 | 缺場景的注入來源測試 |
| `check_dependencies` | 驗證候選場景相依 | 借用 SceneAsset、紋理尺寸上限 | Result<()> | stage_render_assets／rebuild → diagnostics.join、materials.values | 任何已附診斷或超限貼圖都失敗。Editor 將未知元件訊息單獨留在原稿 | 斷鏈修復與缺 PNG |
| `instantiate` | 將已驗證場景安裝至 World | World、場景根 ID | Result<usize> | Runtime.update → find_entity／spawn_entity／insert | 預檢根與 ID 碰撞。若建立途中失敗，逆序刪除本次新增項目。成功的節點帶有包含 layers 的 MeshInstance | 既有 ID 衝突與正常階層安裝 |
| `cube_node` | 建立測試節點 | ID 與可選父 ID | NodeFile | 場景測例 → 格式化 ID | 產生本地 x 為 1、無旋轉、不指定層的節點 | 階層測試 |
| `profile_round_trip` | 驗證舊版相容與 JSON 保存 | 無設定的 SceneFile、三階彩色主光、硬邊陰影及輪廓設定，含 no_outline 的材質 | 測試斷言 | cargo test → serde_json 讀寫、validate_profile、validate_shadow、parse_library | 記憶體內往返，檢查調色與解析度、非法階數、預設不透明、衝突與越界門檻、缺省 smooth_minification，比對全部欄位與非法鍵拒絕 | rita_core 單測 |
| `unordered_nodes_install_atomically` | 檢查順序與衝突 | 子先於父、已佔用的子 ID | 測試斷言 | cargo test → prepare_nodes／instantiate／advance | 檢查失敗時沒有多餘父節點，釋放 ID 後重試得到世界 x 為 2 的子節點 | x64／i686 core |
| `node_rotation_and_layers` | 驗證新舊變換格式 | 無旋轉、斜坡、空遮罩、NaN | 測試斷言 | cargo test → cube_node／prepare_nodes | 檢查預設值與 45 度上坡方向，錯誤資料須拒絕 | cargo test -p rita_core scene_asset:: |
| `invalid_scene_data_is_rejected` | 核對格式與參照錯誤 | 非法 ID、路徑、節點、材質、字串 smooth_minification、mipmaps 及 PNG | 測試斷言 | cargo test → identifier／source_path／prepare_nodes／parse_library／TextureAsset.decode | 各項都應回錯 | M2-03 x64 core |
