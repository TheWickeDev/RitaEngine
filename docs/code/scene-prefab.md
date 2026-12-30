# crates/rita_core/src/scene_asset/document/prefab.rs

[SceneDocument](scene-document.md) 的單層模板契約。Core 只接收已解碼原稿、[反射型別表](scene-inspector.md)、來源資訊和 ID 推導回呼。檔案解析與版本比對由 [Editor](editor-prefab.md) 負責。所有修改先在副本完成，交回新文件及交易差異。實例資料保存到 v2 作者場景，執行期只讀已經宿主驗證的展開資料。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `mapping` | 建立模板到場景的 ID 表 | 已驗證單根來源、實例根、推導回呼 | 來源根與排序映射 | with_prefab → identifier、derive | 根沿用實例 ID，其他節點用根和來源 ID 推導。來源順序不影響結果，缺根失敗 | prefab_identity、prefab_refresh |
| `validate` | 檢查實例和整份原稿的相容性 | File 借用 | Result<()> | SceneDocument.validate → source_path、identifier、HashMap、HashSet | 比對 GUID 和來源雙向唯一、版本、摘要格式、成員歸屬和差異鍵。父 ID 查找閉包拒絕跨實例、局部刪除及巢狀，無磁碟存取 | prefab_identity、prefab_invalid_sources |
| `origin` | 依展開後 ID 找來源 | 節點 ID | 可選來源 ID 借用 | prefab_controls、with_hierarchy、record → find、map | 閉包忽略輸入字母大小寫，非成員回空 | offscreen_prefab |
| `record` | 寫入一個屬性差異 | 目標、TypeKey、元件版本、欄位、正規值 | 無回傳 | Registry.edit_node → origin、retain、push | 只在命中成員時按來源 ID 與欄位替換，明確覆寫保留至重設 | prefab_refresh、prefab_schema_change |
| `duplicate` | 依新根重算所有後代 | 可寫子樹對照、推導回呼 | Result<Prefab> | with_hierarchy → identifier、derive | 更新本次複製的對照表，保留來源與覆寫鍵，部分複本失敗。引用值由呼叫端在整張表完成後重映射 | prefab_identity |
| `prefabs` | 借用作者實例 | 文件 | 實例切片 | load_scene、track、apply、狀態與 UI → File.prefabs | 與原稿共用生命週期，無配置 | CLI --prefabs |
| `check_mapping` | 核對儲存後的實例 ID | 推導回呼 | Result<()> | track → identifier、derived_id | 重新計算每個子節點，竄改或重算不一致時拒絕投影 | prefab_identity 跨重開 |
| `as_template` | 建立新來源 | 原稿和新 GUID | Result<SceneDocument> | save_prefab_output → validate | 修改候選 kind，拒絕多根、巢狀和場景級材質覆寫 | pair、prefab_invalid_sources |
| `flattened` | 產生執行用資料 | 宿主已核對的原稿 | Result<SceneDocument> | save_prefab_output → validate | 只從複本清除實例表，保留展開的節點、引用與值。本函式不讀磁碟，呼叫者須先核對來源 | prefab_identity 的 runtime 載入 |
| `with_prefab` | 一次建立、更新或重設實例 | 根 ID、動作、Request、來源文件、Registry、推導回呼 | 新原稿及前後中繼資料或錯誤 | apply → mapping、copy_record、apply_override、validate、encode | 閉包依穩定 ID 比對父子和成員集合，保留根外部父 ID。先映射所有內部引用再按鍵回放差異。結構變更需明示接受，遺失欄位或型別變動停止，不寫原檔 | prefab_refresh、prefab_conflicts、prefab_schema_change |
