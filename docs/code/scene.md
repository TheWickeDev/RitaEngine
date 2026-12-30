# crates/rita_core/src/scene.rs

本模組管理當前 Bevy World 的場景實體。外部資料用 SceneEntityId 操作，內部索引指向有世代的 Entity。實體帶有私有 SceneIdentity，讓查詢能比對索引的目標，且 Bevy 移除該元件時會清理索引。執行核心初始化索引，遊戲設定閉包、exclusive system 或主機擁有 World 可變借用時呼叫。相同穩定 ID 可在不同 World 對應不同 Entity。呼叫端若要在刪除後還原物件，可明確指定舊 ID。

階層沿用 Bevy ChildOf／Children，由 Bevy 維護反向關係。新增與改掛用穩定 ID 解析父節點後才變更 ECS。改掛保留本地 Transform，世界姿態於一般或固定更新的 Transform 傳播後可讀。指定自己、自己的後代或已含循環的祖先鏈均會拒絕。刪除父節點使用 Bevy 的 linked spawn，連同其 ChildOf 子樹移除；呼叫端可先將需要保留的子節點移到別處。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `configure` | 初始化每個世界的索引 | 可變 App | 無 | CoreRuntime.start → init_resource | 索引隨 World 銷毀 | 核心啟動及跨 World 測試 |
| `spawn_entity` | 建立可由穩定 ID 查詢的場景實體 | World、ID、Transform、可選父 ID | Result<Entity> | 展示 Runtime.build／場景呼叫者 → find_entity／require_entity／World.spawn | 拒絕重複 ID 及不存在的父節點。父節點存在才加入 ChildOf，Transform 自動取得 GlobalTransform | 無父／有父、重複 ID、缺父 |
| `find_entity` | 將穩定 ID 解析為目前 World 的實體 | World、ID | Option<Entity> | spawn_entity／require_entity／展示檢查 → 索引與 World.get | 目標不存在或識別不符時回 None；無變更 | 跨 World 解析、刪除後查詢、還原 |
| `entity_id` | 查詢實體上的穩定識別 | World、Entity | Option<SceneEntityId> | 呼叫端／forget_entity → World.get | 非場景實體或已刪除回 None | 跨 World 解析、demo 根節點 |
| `reparent_entity` | 重新指定父節點或移到根層 | World、子 ID、可選父 ID | Result<()> | 場景呼叫者 → require_entity／ChildOf.parent／EntityWorldMut.insert 或 remove | 先驗證目標與祖先鏈，錯誤保留原階層。本地 Transform 保留，世界姿態由下一次傳播更新 | 循環、自我、缺父、改掛與移到根層 |
| `despawn_subtree` | 依 ID 刪除實體及其 ChildOf 後代 | World、根 ID | Result<()> | 場景呼叫者 → require_entity／World.try_despawn → Bevy linked despawn／forget_entity | 目標缺失時回錯，其他分支保留 | 三層子樹、重複刪除及無關根節點 |
| `require_entity` | 將找不到的場景 ID 轉為錯誤 | World、ID | Result<Entity> | spawn_entity／reparent_entity／despawn_subtree → find_entity | 診斷閉包只在缺失時格式化 ID | 缺父、缺根 |
| `forget_entity` | 保持索引與 Bevy 的實體生命週期同步 | DeferredWorld、HookContext | 無 | SceneIdentity.on_remove → entity_id／SceneEntities | 移除仍指向此次刪除實體的條目。直接透過 ECS 刪除也會執行 | 場景刪除、原生 ECS 刪除、還原 |
| `stable_entity_ids_resolve_within_each_world` | 驗證 ID 由各 World 自行解析 | 不同建立順序的兩個 App、重號、未知父 ID | 測試斷言 | cargo test → CoreRuntime.start／spawn_entity／find_entity／entity_id | 空設定閉包只保留內建核心。比對重號與缺父錯誤保留現有映射 | x64／i686 core |
| `reparent_preserves_local_transform_and_rejects_cycles` | 核對階層安全與世界座標 | 三層場景、另一個根與壞的改掛目標 | 測試斷言 | cargo test → start 的場景設定閉包／reparent_entity／advance／GlobalTransform | 拒絕循環且保留原父節點。改掛與拆成獨立根後，下一次傳播得到正確世界座標 | x64／i686 core |
| `despawn_removes_descendants_and_allows_explicit_restore` | 核對刪除子樹、ECS 外部刪除及還原 | 三層場景及無關根節點 | 測試斷言 | cargo test → start／spawn_entity／despawn_subtree／World.try_despawn／find_entity | 比對三層實體與索引一併消失，確認直接刪除也清索引，重建時取得新 ECS handle | x64／i686 core |
