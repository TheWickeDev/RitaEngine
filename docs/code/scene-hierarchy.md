# crates/rita_core/src/scene_asset/document/hierarchy.rs

[SceneDocument](scene-document.md) 的原稿階層操作。呼叫端是 [Project.transact](editor-commands.md)。輸入為穩定 128 位 ID 和 JSON 參數，輸出為新原稿與差異。只在候選上執行，原稿、磁碟和 ECS 均不修改。依賴 anyhow、serde_json、bevy_math 及既有場景驗證。成功後由 Editor 驗證材質並建立新的 Edit World，失敗丟棄候選。詳見[操作](../demo-guide.md#m3-04-hierarchy)與[實測](../validation/M3.md#m3-04-hierarchy)。

## 語意

- create 建立具 transform 和網格（預設 cube，可給 mesh 子 GUID、rotation_degrees）的節點。target 是新 ID，parent 為 null 或既有節點 ID。沿用 1～1024 節點、64 層及單根模板規則。成長操作也會檢查 v2 編碼上限。
- duplicate 依原作者順序追加整棵子樹。複本根沿用來源的外部父節點與局部變換。先建立完整對照表，內部 parent 及 `rita.entity_ref` v1 的 target 改指複本。外部引用、材質 GUID 和未知元件保持原文，已存在的其他記錄仍指向來源。傳回 after.ids 對照表。
- delete 只接受 null，刪除選取節點和全部後代，before.ids 列出移除的 ID。仍有已知引用指入子樹則拒絕。最後一個根不可刪除。
- reparent 要求 parent 和 keep_world。false 保留原始局部資料，true 計算 `inverse(newParentWorld) × oldWorld`，轉為正縮放、XYZ 歐拉角與平移。檢查正規化基底兩兩內積絕對值不超過 1e-5，換父後整棵子樹每個世界矩陣元素偏差不超過 `1e-4 × max(1, abs(old))`。遇到奇異、鏡射、剪切或精度不足，整批拒絕。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `parent_key` | 解析新父節點 | JSON null 或字串 | Result<Option<u128>> | move_subtree／with_hierarchy → identifier | null 明確表示根，拒絕其他型別及不合法 hex | parent_modes、invalid_tree_batch |
| `local_pose` | 將可表示的仿射矩陣轉成作者 TRS | 局部 Mat4 | Result<Pose> | move_subtree → determinant、normalize、dot、Quat.from_mat3、to_euler | map 與 all 閉包驗證軸長及正交性，拒絕非有限或不可表示變換 | parent_modes 剪切拒絕及世界矩陣 |
| `world_matrices` | 計算世界座標 | 排序後的 Node 切片 | ID 到 Mat4 對照 | move_subtree／測試 → Transform.to_matrix、矩陣乘法 | map_or 從已解算父節點或單位矩陣起算，只建立暫存表 | parent_modes |
| `copy_record` | 修復複本內部引用 | 來源記錄及完整 ID 表 | Result<Record> | with_hierarchy、with_prefab → identifier、from_str、to_raw_value | 只重編已知內部關係；不修改未知元件、外部目標或資產 ID。格式錯誤回傳失敗 | duplicate_links |
| `entity_ids` | 列舉已驗證 ID | 原稿借用 | u128 迭代器 | Journal.new、transact、scene_diagnostics → iter.map | 閉包以大端序轉換，無配置的借用迭代 | tree_round_trip、orphan_label_reopen |
| `subtree` | 找出目標及後代 | 根 ID | Result<BTreeSet<u128>> | move_subtree、with_hierarchy、tree_controls、exercise → is_some_and、insert | 父先子後掃描，閉包判斷父 ID 是否已收錄。目標不存在回錯 | duplicate_links、13 步視窗測試 |
| `move_subtree` | 依模式換父 | 穩定 ID、新父與模式 | 新原稿及前後父 ID | with_hierarchy → subtree、world_matrices、local_pose、validate | find 找原記錄，map 轉換父鍵，all 比對全部世界矩陣。禁止不變、缺父、循環與非法根數 | parent_modes、tree_round_trip |
| `with_hierarchy` | 分派五種樹操作 | target、field、value、子 ID 衍生回呼 | Result 含新原稿及前後 JSON | transact → parent_key、move_subtree、subtree、copy_record、validate、encode | 連結實例只接受完整刪除及複製。Prefab.duplicate 以新根和來源 ID 重算映射，同步 EntityRef 覆寫值。assign 以 find 依穩定 ID 及元件鍵定位，替換 mesh 與 material 並保留 layers。map 生成新舊 ID 表，retain 移除子樹。重號、未知命令、超限、非法模板及懸空引用拒絕，子 ID 回呼不得依賴列序 | CLI 五命令批次及 core／Editor 測試 |
| `graph` | 建立亂序雙根測資 | 內建四筆節點 | Result<SceneDocument> | 核心測試 → json!、decode | map 序列化父 ID，配置非均勻縮放和旋轉，無磁碟存取 | 三項階層測試 |
| `duplicate_links` | 核對內外引用與強引用刪除 | graph | Result 與斷言 | cargo test → with_hierarchy、subtree、encode | 閉包衍生 ID、找記錄、模擬碰撞和刪除，檢查未知欄位及同字面材質 GUID | x64／i686 |
| `copy_size_limit` | 防止複本突破單檔上限 | 附大型未知元件的 graph | Result 與斷言 | cargo test → decode、with_hierarchy | 在記憶體建立大型字串，單節點複製無需呼叫子 ID 閉包 | 核心測試 |
| `parent_modes` | 比對局部與世界模式 | 雙根、旋轉父、剪切案例 | Result 與斷言 | cargo test → world_matrices、with_field、with_hierarchy、decode | 閉包找局部姿態，檢查重開矩陣、自身和後代循環、缺父、剪切失敗。衍生回呼不參與換父 | x64／i686 |
