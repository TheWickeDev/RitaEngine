# crates/rita_core/src/scene_asset/document.rs

[SceneLoader](scene-asset.md) 和 [Project.stage](editor-project.md) 共用無視窗的 SceneDocument。輸入為 UTF-8 JSON，decode 回傳可重新編碼的原稿與經檢查的節點。Editor 額外透過 rebuild 讀取依賴並投影至 EditWorld。兩者生命週期獨立，丟棄 World 不影響原稿。無磁碟寫入、GPUI、wgpu 或遊戲 tick。失敗傳回 anyhow 錯誤，呼叫端丟棄候選。

M3-10 增加可選 `template_guid` 和 `prefabs`，見[單層實例契約](scene-prefab.md)。一般場景和舊模板未填時沿用原格式。v1 遷移不虛構來源身分，連結實例需透過專用命令修復。

## v2 格式

[Gate 範例](../../crates/rita_demo/assets/gate.scene)可直接開啟。頂層必填 `version` 2、`kind`（scene 或 template）、`materials`（資產根起算的 .material 鍵）與 `nodes`。選填 camera 與 material_overrides 供[反射欄位](scene-inspector.md)持久化，格式見[架構](../architecture.md#m3-05-反射式-inspector)。選填 pixel_profile 沿用 [v1](scene-asset.md)。1～1024 筆記錄，最多 64 層，scene 允許多根，template 恰好一根。每筆含唯一 id、可省略或為 null 的 parent、依原順序保存的 components。節點與材質分別使用 SceneEntityId 和 AssetGuid，均為 32 位十六進位，按數值比較。僅把已知引用套用明確替換，不以顯示名稱推測。

| type | version | data | 投影 |
| --- | --- | --- | --- |
| rita.transform | 1 | translation、scale 各三個數，scale 各軸為正。rotation_degrees 省略時為零，按 XYZ 轉弧度 | Transform 與由 Bevy 推導的 GlobalTransform |
| rita.mesh_instance | 1 | mesh 為 cube 或[模型子 GUID](scene-models.md)、material 為庫內 GUID 或載入模型的子 GUID、layers 省略時全開且不得為零 | MeshInstance 共享 Arc 幾何、材質與貼圖 |
| rita.entity_ref | 1 | data 只有 target，值為同一份原稿中的實體 ID | 作者層的強引用，隨[階層複製](scene-hierarchy.md)重映射，未加入執行時行為 |
| 其他有效鍵 | 正整數 u32 | 必須是含 data 的物件，可攜額外欄位 | 略過執行並列診斷。RawValue 從左大括號到右大括號完整保存，含精度、逸出形式及內部空白 |

前兩項各需一個，第三項選填，每節點禁止重複鍵。未知主版本、必要元件版本不符、已知結構多餘欄位皆拒絕。外層 JSON 會重新排版，未知元件內的引用無從推論。v1 限 1 MiB，v2 及編碼結果限 4 MiB。decode 檢查本檔，材質 GUID 存在性、外部檔案與紋理尺寸要經 rebuild 才能確認。儲存入口位於 Editor。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `migrate` | 把舊平坦欄位對應到兩個 v1 元件 | SceneFile | Result<File> | decode → to_raw_value | 保留順序、父鍵、材質、局部角度與 profile，缺省值沿用舊規格。只在記憶體轉換 | station_migration |
| `compile` | 解析節點、辨識未知型別並修復已知參照 | 候選 Record、修復列表、命中、實體引用及診斷緩衝 | Result<NodeFile> | decode → identifier、valid_type_key、from_str、to_raw_value | 比對原值，改動命中的 parent 或材質，更新命中位元。收集已知實體引用，待全部節點解碼後核對。缺少必要元件、重複鍵或欄位錯誤回報所屬節點 | preserve_opaque、repair_save_reopen |
| `decode` | 分派版本，建立通過結構驗證的候選 | 主檔 bytes、Repair 切片 | Result<SceneDocument> | load_scene、Project.stage → migrate、validate | 依版本拒絕超限與未知格式，保留來源版本 | reject_invalid_documents、station_migration |
| `encode` | 另存作者格式 | 借用原稿 | Result<Vec<u8>> | Project.save_as → serde_json.to_vec | 只序列化 File，不輸出 ECS handle 或衍生矩陣。結果過大失敗 | 兩次編碼及另存重開 |
| `kind` | 讀取根規則 | 原稿 | Kind | Project.summary／測試 → file.kind | 純值，不修改原稿 | Gate --check、單根測試 |
| `diagnostics` | 取得略過的元件資訊 | 借用原稿 | 字串切片 | load_scene／summary／Shell.load／run → diagnostics 欄位 | 順序同檔案，借用至原稿釋放 | Gate --check |
| `rebuild` | 按節點 GUID 取對應網格， 重新建立可捨棄的作者世界與預覽 | 原稿、依賴讀取回呼、貼圖邊長上限 | 非同步 Result<EditWorld> | project_scene → resolve_scene、check_dependencies、identity／scene.configure、spawn_entity、App.update、find_entity、render_object | 主機回呼僅讀相依資產。按父先子後建立新索引及 ChildOf，TransformPlugin 更新一次。缺依賴或 ECS 元件時放棄整份候選 | movable_project、station_migration、雙後端重載 |
| `world` | 查詢當前投影 | 借用 EditWorld | &World | summary／測試 → world 欄位 | 不給可變借用，索引僅在該 World 有效 | 比對兩個 WorldId 和逐筆穩定 ID |
| `sample` | 建立原始字串測資 | 固定的未知元件常數 | 雙根 JSON | 兩個單元測試 → format、join | 保留大數和 Unicode 逸出，避免先經 Value 正規化 | 兩個 core 測試 |
| `preserve_opaque` | 確認修復不會穿透未知元件 | 同字面的材質及未知欄位 | Result 與斷言 | cargo test → sample、decode、encode | 逐筆比對位置及原始 JSON，核對診斷和新 GUID | x64／i686 |
| `reject_invalid_documents` | 驗證模板與輸入邊界 | 單根、雙根及錯誤變體 | Result 與斷言 | cargo test → sample、decode、kind | 閉包建立重複修復，另驗證上限、鍵、欄位、版本、ID 和路徑錯誤 | x64／i686 |
| `validate` | 先以 prefab.validate 核對實例表， 共用原稿不變條件 | File、原始版本、修復清單 | Result<SceneDocument> | decode／edit_node／edit_view → CameraSettings.validate、Overrides.validate、validate_profile、source_path、compile、prepare_nodes | 閉包補節點脈絡、找未命中項和計算根數。拒絕無效修復、懸空實體引用、階層、變換或模板 | reject_invalid_documents、reject_batch_atomically |
| `with_field` | 僅套用內建節點欄位 | ID、鍵、欄位、JSON | 新原稿與前後值 | parent_modes／核心 API → Registry.builtins、edit_node | 臨時建立型別表，重驗整份原稿。Editor 透過持有的表另支援範例元件 | parent_modes |
