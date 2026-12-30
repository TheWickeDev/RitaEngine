# crates/rita_editor/src/project/commands.rs

[Project](editor-project.md) 的子模組，提供 [Shell](editor-shell.md) 和 [CLI](editor-main.md) 相同的場景快照與交易。依賴 serde、serde_json、anyhow、blake3 和 [SceneDocument](scene-document.md)。不接受 GPUI 型別或可變 World。交易歷史只存在 Windows x64 Editor 的這次開啟期間，不會連入 Player 或寫進場景。

[操作與 JSON 範例](../demo-guide.md#m3-03-快照與批次修改) · [流程圖](README.md#m3-03-editorcommand-與-snapshot) · [驗收](../validation/M3.md#m3-03-editorcommand-與-snapshot)

[M3-05 表單](editor-inspector.md)與 CLI 共用[原稿型別表](scene-inspector.md)。snapshot 頂層 camera 為有效鏡頭。相機 target 固定為 scene，材質 target 為使用中的 GUID，其他欄位用節點 ID。交易不寫回外部材質庫。

[M3-04 階層操作](scene-hierarchy.md)沿用同一個命令封套。component 為 `rita.hierarchy`，field 為 create、duplicate、delete、reparent 或 assign。建立以 target 指定新 ID，複製以 value.new_id 指定複本根。子 ID 從固定字串及兩個大端序 ID 衍生。每次開啟期間保留曾使用的節點 ID 和設定中的標籤鍵，避免刪除後重新綁定。純欄位交易比較各欄位首末值，含結構操作時以完整原稿 bytes 判斷有無淨變更。已知引用只處理親子關係和 rita.entity_ref v1，未知元件的內文保持不變。

## 交易規則

- EditorSnapshot 借用原稿、診斷、revision、source、history_depth、redo_depth及預覽資料。序列化直接寫入完整 v2 scene，跳過 nodes 和 profile 兩個衍生欄位。CLI 不經 Value 轉寫整份快照，未知元件的字節仍可保留。
- Transaction 帶 transaction_id、expected_revision、source 及 1～64 個 EditorCommand。ID 為 1～64 個 ASCII 英數、句點、底線或連字號。每筆命令帶 32 位十六進位 target、持久 component、field 與 value。鍵和欄位區分大小寫。每次提交後拒用相同交易 ID，預覽與失敗不佔用 ID。
- 編輯按陣列順序生效。錯誤訊息的 command[i] 從零起算。Receipt 內 changes 逐筆列出實際前後值，expected_revision 為基準，revision 為操作後的當前值，next_revision 為候選版本。source、history_depth 和 redo_depth 都對應操作後的目前版本，預覽時維持原值。拒絕單筆值未變、整批互抵、失效目標及舊版本。
- 每次開啟 revision 從零開始。source 依排序後的輸入鍵、檔案內容摘要和編碼原稿計算。空鍵代表 .rita，其他鍵為相對資產路徑。每個歷史版本保留到當時為止已讀過的相依，即使新材質已不需要舊貼圖，也會核對舊來源。每次預覽與提交都重新驗證當次引入的依賴。跨程序不共享鎖、歷史或交易 ID，另存一律禁止覆寫。新加入的依賴若不在起始快照內，預覽和提交可能讀到不同的檔案版本。沒有跨檔案的原子快照保證。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `fingerprint` | 建立可重算的內容識別 | 來源摘要表、原稿 bytes | Result<String> | Journal.new／transact／restore → serde_json.to_vec、blake3.Hasher | 使用 BTreeMap 鍵序，忽略工作目錄與 GPU，序列化失敗向上傳遞 | 跨程序預覽與提交、reject_external_changes |
| `rebind` | 同步模型登錄版本 | source、revision、登錄摘要 | 無回傳 | Project.publish → chain、insert | 完成磁碟替換後更新 Journal 和兩棧的模型依賴，保留其他輸入、原稿和保留 ID | model_round_trip |
| `new` | 初始化 Journal | 已驗證原稿、來源表和標籤鍵迭代器 | Result<Journal> | Project.stage → encode、fingerprint | 初始化版本零、空的復原和重做棧，收集保留的實體 ID，編碼失敗不安裝 | preview_and_commit |
| `snapshot` | 取得一致的唯讀借用 | &Project | EditorSnapshot | Shell、面板、Viewport、summary、headless、respond、歷史測試 → diagnostics、歷史長度、投影欄位 | 借用存活時不能提交，不公開 World，無 I/O | snapshot_and_history、snapshot_modes |
| `verify_inputs` | 已缺失的模板必須仍無法讀取，其餘依賴比對摘要， 檢查磁碟內容 | 資產根、來源摘要 | Result<()> | transact／restore／save_as → read、asset_bytes、blake3.hash | 逐筆限量重讀，錯誤閉包帶來源鍵。刪檔或同長度修改都拒絕 | reject_external_changes |
| `transact` | 預覽或一次提交整批修改 | Transaction 借用、提交旗標 | Result<Receipt> | submit／headless／respond／測試 → [next_revision](editor-history.md)、resolve、edit_node、edit_view、with_hierarchy、derived_id、project_scene、scene_diagnostics、encode、fingerprint、verify_inputs | 模板命令先經 prefab.apply 核對摘要及展開，沿用保留 ID 檢查，成功後同步歷史的來源觀察值。閉包檢查 ID 字元、補命令位置與記錄首末值。filter 閉包找出新增 ID，候選保留集合禁止跨刪除重用。材質覆寫以 find 查當下使用的 GUID，非首筆先重建候選讀取生效值。混合批次每次建立、指派模型或材質及最後一筆重建投影，all 閉包判斷純建立批次可在最後統一核對，先完成所有可失敗步驟。預覽只回差異，提交交換原稿、投影、來源表，版本加一，清空 redo，保留最近 16 筆交易 ID、提交前原稿與當時的來源摘要。去重表保留至關案 | 交易、分支與雙後端 gizmo 回歸 |
| `headless` | 命令列共用入口 | 工作區、可選 JSON 路徑和另存名 | Result、stdout JSON | main → read、from_slice、snapshot、transact、save_as、to_string | 交易檔上限 256 KiB。只讀模式不輸出檔案。提交另存失敗則工具回錯並釋放當次工作區，不印成功收據 | CLI 複本重開與錯誤退出 |
| `moves` | 產生父子移動測資 | 專案快照 | Transaction | 交易測試 → snapshot、map、json! | 閉包擷取前兩個穩定 ID 和初始版本，不寫檔 | 交易單測 |
| `preview_and_commit` | 比對預覽、提交和重開 | 巢狀暫存專案 | Result 與斷言 | cargo test → fixture、moves、transact、save_as、open | 確認一次換 World、一次記錄、父子矩陣及複本內容 | x64 Editor |
| `reject_batch_atomically` | 確認第二筆錯誤完整回退 | 壞 ID、欄位、型別、縮放、遮罩和 GUID | Result 與斷言 | cargo test → moves、transact、snapshot | 檢查命令索引、快照 bytes、WorldId 和去重表，另拒絕舊版、重複 ID 與空批 | x64 Editor |
| `reject_external_changes` | 驗證外部改檔 | 臨時專案四種輸入 | Result 與斷言 | cargo test → fixture、transact、save_as、open | 在測資暫改相同長度的 bytes，另以新程序等價的重開流程拒絕舊 source | x64 Editor |
| `step` | 依目前版本執行一次歷史操作 | Project 與方向 | Result 與斷言 | 分支、失敗、子樹、容量、表單測試 → snapshot、restore | 成功核對回執與目前版本、來源、兩棧深度，失敗向測例回傳 | Editor 一般組 |
| `history_branch` | 驗證分支與失效版本 | Gate 多命令交易 | Result 與斷言 | cargo test → open、moves、transact、restore、step、encode | 回到相同內容後拒絕舊 revision、舊交易 ID 和錯誤 source。預覽和無效提交不換 World，新的有效提交清除 redo | Editor 一般組及 CLI |
| `history_rebuild_failure` | 兩方向重建失敗與重試 | 暫存專案、壞貼圖 | Result 與斷言 | cargo test → fixture、open、transact、step、fs.write | 只改臨時紋理。驗證拒絕時快照與 WorldId 不變，修復後可重試，重開歸零 | Editor 一般組 |
| `history_subtree` | 檢查結構操作與引用還原 | 臨時 v2 測資、四筆操作 | Result 與斷言 | cargo test → fixture、open、tree_command、transact、step、encode | find／any 閉包加入並核對內部引用，state 閉包收集原稿、來源、診斷和各節點矩陣。雙向比對，撤銷後拒絕重用新建 ID | Editor 一般組 |
| `snapshot_and_history` | 測試材質依賴、未知元件及記錄淘汰 | Gate 範例 | Result 與斷言 | cargo test → moves、transact、step、snapshot、to_string | 閉包檢查新增的 tiles.png。驗證修改互抵、重複欄位順序、貼圖清單復原、17 次交易後完整走完 16 次復原與重做、空棧拒絕和未知數字字面值。只改記憶體 | x64 Editor |
| `derived_id` | 從一對穩定 ID 產生子 ID | 複本根、來源節點 u128 | u128 | transact 傳給 with_hierarchy 的回呼／tree_action → blake3.Hasher | 以 rita.hierarchy.v1 區分用途，兩值依序寫入 16-byte 大端序，取前 16 bytes。碰撞交付上層拒絕 | CLI 預覽和提交映射、tree_round_trip |
| `tree_command` | 建立測試用 EditorCommand | ID、操作、JSON | EditorCommand | 階層測試 → format | 固定命令空間，無 I/O | 三個階層測試 |
| `tree_round_trip` | 測試五個命令只提交一次 | 巢狀測資 | Result 與斷言 | cargo test → fixture、tree_command、transact、save_as、open | 閉包組裝父子建立、查詢重開節點，驗證預覽、重映射、世界矩陣、歷史和保留 ID | Windows x64 |
| `invalid_tree_batch` | 驗證批次拒絕路徑 | Gate 模板 | Result 與斷言 | cargo test → moves、tree_command、snapshot、transact | 閉包提供重複或缺材質的建立命令，另測多根、空樹、循環及缺父欄位，比對失敗前後的快照與 WorldId | Windows x64 |
| `orphan_label_reopen` | 驗證刪除有標籤節點後可重開 | 臨時 v1 專案與另存 v2 | Result 與斷言 | cargo test → fixture、transact、save_as、open | 僅改臨時入口，核對診斷與剩餘節點數量 | Windows x64 |
| `inspector_transactions` | 驗證欄位交易的原子性 | Gate 複本與錯誤資料 | Result 及斷言 | cargo test → inspect、transact、step、snapshot | command 閉包組裝多種目標。失敗比對快照與 World ID，五筆合法變更核對前後值、投影與版本，復原鏡頭和範例元件後重做材質覆寫 | x64 Editor |
| `inspector_reopen` | 驗證材質共享與持久化 | fixture 巢狀專案 | Result 及斷言 | cargo test → fixture、transact、save_as、open | 只改暫存入口，檢查稀疏覆寫、鏡頭、所有同 GUID 物件與來源庫 bytes | x64 Editor |
