# crates/rita_core/src/scene_asset/document/inspector.rs

[原稿](scene-document.md)的無視窗反射層。Project 建立時註冊版本化型別，結案釋放。Registry 用 Bevy Typed 的 TypeInfo 探索原稿結構，Serde 往返具體型別。表單及命令都使用同一份規則。Group 和 Field 是短期值，沒有 ECS 寫入權。失敗向上回傳 anyhow，候選隨即丟棄。見[架構與限制](../architecture.md#m3-05-反射式-inspector)。

擴充時以 Reflect、Serialize、Deserialize 及 deny_unknown_fields 宣告作者 struct。欄位名和 unit enum 變體須與 JSON 同名，使用一般具名欄位。註冊時提供完整葉路徑及 Rule。元件 envelope 只接受 type、version、data，結構不符時保留原文。只在 Editor 登錄的範例沒有遊戲執行語意。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `validate` | CameraSettings 共用鏡頭檢查 | target、yaw、pitch、zoom | Result<()> | stage／SceneDocument.validate → abs、is_finite、contains | 迭代三軸，超過十萬、非有限、俯仰或倍率超限即拒絕 | inspector_transactions、reject_invalid_inputs |
| `validate` | Overrides 的顏色檢查 | 可選線性 RGBA | Result<()> | 原稿 validate → is_none_or、all | 只檢查存在的值，任一通道超界即拒絕 | inspector_transactions |
| `surface` | 收集材質可寫值 | RenderMaterial 借用 | Surface | inspect／edit_view → 複製基色和兩個旗標 | 無紋理複製或 I/O | inspector_reopen |
| `walk` | 遞迴探索具名 struct | Schema、TypeInfo、JSON、前綴和緩衝 | 欄位列表或錯誤 | fields → StructInfo.iter、type_info、walk、variant_names | 依宣告順序追加，閉包比對規則、列舉種類與數值陣列。超長路徑、無 metadata 或載荷列舉拒絕 | registered_struct |
| `fields` | 產生具限制的欄位 | 正規化值 | Result<Vec<Field>> | inspect／diagnostics／replace → walk、identifier | valid 閉包對純量及每個數值軸檢查含端點範圍，GUID 驗證格式 | inspector_transactions |
| `replace` | 葉欄位授權及回讀 | 候選 JSON、點路徑與新值 | 前後值 | edit_node／edit_view → fields、pointer_mut、normalize | find 僅允許列出的葉。拒絕唯讀、錯型、無變更。候選局部修改失敗即丟棄 | registered_struct、inspector_transactions |
| `builtins` | 建立內建表 | 無 | Result<Registry> | Project.stage／with_field → register | 註冊 TRS、Mesh、Link、Camera、Surface 和各自的限制，失敗不發布 | Gate 表單 |
| `register` | 加入明確版本作者型別 | Typed 與 Serde 型別、鍵、版本、規則 | Result<()> | builtins／stage／測試 → type_info、field、insert | 逐段查欄位，中間閉包取子型別，拒絕重號、錯路徑、反向區間。保存單一具體型別的反序列化及重編閉包 | registered_struct |
| `data` | 還原原稿欄位 | 元件鍵、版本、RawValue | Schema 借用及值 | inspect／diagnostics／edit_node → from_str、normalize、identifier | 缺 layers 使用全開，GUID 正規化，未知或保留鍵拒絕 | registered_struct |
| `diagnostics` | 區分編輯器認得的作者資料 | 原稿 | 訊息陣列 | scene_diagnostics → data、fields | 略過已由核心驗證的 v1。閉包檢查自訂型別，未知或不符列為唯讀 | Gate 開啟、registered_struct |
| `inspect` | 建立節點和場景表單 | 原稿、ID、已解材質、相機預設 | Result<Vec<Group>> | Project.inspect → data、fields、surface、camera | find 比對 ID，閉包取欄位。未登錄或不相容的節點元件僅留標頭。附共享材質及鏡頭 | inspector_transactions |
| `apply_override` | 在映射後的記錄回放單欄差異 | 可寫候選記錄、場景 ID、來源 Patch | Result<()> | with_prefab → data、fields、replace、to_raw_value | 依 ID 和 TypeKey 查找，閉包匹配葉欄位，要求同版本、可寫。來源與覆寫同值仍保留顯式差異，缺欄或轉型失敗中止整批 | prefab_refresh、prefab_schema_change |
| `edit_node` | 實例欄位另呼叫 Prefab.record 保存來源節點與版本， 編輯登錄的節點元件 | 原稿、目標、鍵、路徑、值 | 新原稿及前後值 | transact／with_field → data、replace、to_raw_value、validate | find 比對實體 ID，僅重編命中元件，保留其餘 RawValue。拒絕缺件、保留空間、懸空引用 | registered_struct、tree_round_trip |
| `edit_view` | 套用場景級鏡頭或材質 | 原稿、預設、選填投影材質、欄位及值 | 新原稿及前後值 | transact → camera、surface、replace、validate | 材質僅寫當欄，鏡頭寫有效設定。失敗不寫檔 | inspector_reopen |
| `camera` | 決定有效預覽相機 | 原稿及預設借用 | 同生命週期鏡頭借用 | snapshot／inspect／edit_view／面板 → unwrap_or | 無覆寫時用入口設定，無複製 | snapshot_modes |
| `registered_struct` | 巢狀型別擴充測試 | 自建小場景與 Stats | Result 及斷言 | cargo test → register、decode、edit_node、diagnostics | 驗證重複註冊、上限、唯讀、父物件旁路、未知元件、缺省遮罩，無磁碟寫入 | 核心測試 |
