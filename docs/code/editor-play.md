# crates/rita_editor/src/project/play.rs

[Shell](editor-play-shell.md) 與[無視窗案例](editor-replay.md) 共用的 Windows Editor 試玩宿主。入口 Play.start 核對目前工作階段，擷取未儲存的作者場景及實體。新局獨佔 CoreRuntime、Bevy World、成員表、時鐘和輸入。網格和材質可共用不可變 CPU 資產。Stop 或錯誤離開時釋放整局。依賴 Bevy、rita_core、rita_platform 與 rita_render，無 GPUI／GPU 物件。見[測試](editor-play-tests.md)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `simulate` | 執行最小試玩行為 | 固定時間、ActionInput、Driver、Transform 查詢 | 無 | FixedUpdate → delta_secs、get_mut、rotate_y、rotate_local_x | 只移動目標的局部位置，按拖曳量旋轉。依序處理 H 重設與 E 計數，目標消失則僅推進 tick | focused_steps、replay_equivalence |
| `start` | 開局並固定作者資料 | Project、目標穩定 ID | Result<Play> | start_play、example、Case.run → verify_prefabs、verify_inputs、flattened、CoreRuntime.start、spawn_entity、advance | App 設定閉包依父先子後重建階層、複製 MeshInstance、排序成員與安裝系統。零時間暖機，原子計數閉包拒絕溢位。來源衝突、找不到目標或資產則不發布 | isolated_sessions、play_prefab_gate |
| `session` | 查詢本程序唯一局號 | 借用 Play | u64 | game_screen、update_source、Case.run → 欄位 | 不持久化，與場景 revision 分開 | offscreen_play |
| `tick` | 取得已完成固定更新數 | 借用 Play | u64 | step、game_screen、Case.run、update_source → World.resource | 不含暖機或零步影格 | replay_equivalence |
| `interactions` | 讀取互動次數 | 借用 Play | u64 | game_screen → Driver | E 按下才加一，無寫入 | focused_steps |
| `paused` | 讀取時間控制狀態 | 借用 Play | bool | Game.advance、game_control、Case.run → 欄位 | 與 OS 焦點獨立 | focused_steps |
| `focused` | 查詢裝置歸屬 | 借用 Play | bool | game_screen → 欄位 | 初始為 false | 視窗接線及 focused_steps |
| `focus` | 切換裝置焦點 | active | 無 | Game.release、game_screen → contains_resource、handle_event | Tape 存在時不能取得焦點。狀態改變才派送事件，失焦清除所有輸入 | focused_steps |
| `event` | 篩選遊戲事件 | 局號、HostEvent | 無 | Game.key、game_screen → CoreRuntime.handle_event | 僅同局且已聚焦時轉送按鍵、滑鼠按放和位移。舊回呼忽略 | isolated_sessions、focused_steps |
| `pause` | 設定暫停狀態 | paused | Result<()> | game_control、Case.run → control_time | 拒絕重複切換，不重設固定時間餘額 | focused_steps |
| `step` | 暫停中執行一步 | 可寫 Play | Result<()> | game_control、Case.run → control_time、advance、tick | 發出一次 Step 並以零牆鐘時間更新，非暫停或差值非一回錯 | focused_steps、replay_rejections |
| `advance` | 交付影格時間 | Duration | 無 | Game.advance、step、Case.run → CoreRuntime.advance | Core 控制追趕上限，零步不消費輸入 | replay_equivalence |
| `objects` | 取出試玩畫面 | 可見層遮罩 | RenderObject 陣列 | snapshot_source → World.get、GlobalTransform.to_matrix、render_object | filter_map 依穩定 ID 順序忽略缺件或不可見者，不回寫原稿 | offscreen_play |
| `stop` | 結束本局 | Play 所有權 | 無 | game_control、Case.run、example → CoreRuntime.stop | 釋放 App、原稿副本與遊戲狀態，待回傳畫面由視口依局號過濾 | isolated_sessions、offscreen_play |
