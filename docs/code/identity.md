# crates/rita_core/src/identity.rs

場景與資產各自有 16 bytes 的識別空間。呼叫端從場景資料或固定來源指派 `SceneEntityId`／`AssetGuid`，以 big-endian 編碼固定的數字。兩者獨立於 Bevy `Entity`、資產 handle、路徑及 CPU 架構。核心建立每個 App 的 AssetCatalog 與 SceneTypeRegistry，隨 World 銷毀。[v2 原稿](scene-document.md)沿用相同鍵語法。

AssetCatalog 以 GUID 解析目前的具名 UTF-8 來源鍵。路徑採 `/`，大小寫視為鍵的一部分，移動同一資產時沿用 GUID。此目錄只更新對照，呼叫端或工具負責實際移動檔案。展示房間以 `AssetPath::from_path` 建立 Bevy 路徑，實際讀取仍由原本的磁碟或主機來源處理。

型別的持久鍵由註冊端明確命名。鍵由點號分隔的非空英數小寫／底線組成。同一 App 的 `TypeId` 只供查詢 `AppTypeRegistry` 使用。Transform 有持久鍵，GlobalTransform 由排程重新推導並可經 Reflect 查詢。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `from_u128` | 把指定的 SceneEntityId 正規化為固定寬度 | u128 數值 | SceneEntityId | 場景設定及測試 → u128.to_be_bytes | 純轉換，可在編譯時執行 | 固定 byte fixture、跨 World 解析 |
| `from_u128` | 把指定的 AssetGuid 正規化為固定寬度 | u128 數值 | AssetGuid | 展示 ROOM_GUID 及測試 → u128.to_be_bytes | 純轉換，可在編譯時執行 | 固定 byte fixture、改名 |
| `set_path` | 登錄資產來源或讓原 GUID 改指新鍵 | GUID、具名路徑 | Result<()> | Runtime.build／測試 → platform_assets.asset_key／雙向索引 | 檢查可攜性及原樣拼寫，拒絕他 GUID 已佔用的鍵。重複相同繫結可安全執行；改鍵時釋放舊路徑 | 鍵衝突、非法路徑、改名及重複呼叫 |
| `path` | 解析資產目前的來源鍵 | GUID | Option<&str> | Runtime.build／測試 → GUID 對照 | 缺失回 None；回傳借用由目錄管理 | 替身資產正常載入及改名測試 |
| `resolve` | 將持久鍵解析為當前程序的型別識別 | 字串鍵 | Option<TypeId> | register_scene_type／呼叫端 → 型別對照 | 未註冊回 None。呼叫端以 TypeId 查 Reflect 資訊 | core 型別註冊測試 |
| `valid_type_key` | 檢查持久型別鍵 | 字串 | bool | register_scene_type、Record.compile → split、all | 兩層閉包檢查非空分段與 ASCII 字元，無修改 | reject_invalid_documents、註冊測試 |
| `register_scene_type` | 註冊持久鍵與 Bevy Reflect 型別 | 具 GetTypeRegistration 的 T、App、靜態鍵 | Result<()> | identity.configure／遊戲設定閉包 → valid_type_key、SceneTypeRegistry.resolve → App.register_type | 鍵檢查閉包拒絕空片段及不符合格式的字元。禁止鍵重複指向另一型別或同型別有別名；同配對可重複註冊 | alias、重複鍵、格式錯誤、遊戲型別及 ReflectComponent |
| `configure` | 在執行核心安裝識別目錄與內建場景型別 | 可變 App | Result<()> | CoreRuntime.start → init_resource／App.register_type／register_scene_type | 初始化資產、型別資源及兩種 ID 的 Reflect。若型別註冊回錯，核心啟動失敗 | 啟動與型別註冊測試 |
| `asset_moves_keep_the_guid_and_failed_changes_keep_the_old_path` | 核對編碼、移動及目錄一致性 | 明確的識別 bytes、Unicode 鍵、衝突及非法鍵 | 測試斷言 | cargo test → 兩種 from_u128／set_path／path | 檢查失敗保留舊值、改名後他 GUID 能取得釋放的舊鍵 | x64／i686 core |
| `stable_type_keys_resolve_reflected_types` | 核對場景鍵與反射的連結 | 既有型別、衝突鍵、自訂型別及錯誤格式 | 測試斷言 | cargo test → CoreRuntime.start 的測試閉包／register_scene_type／resolve／ReflectComponent | 比對內建鍵、衝突處理及遊戲延伸型別。GlobalTransform 在 Reflect 表中可讀 | x64／i686 core |
