# crates/rita_core/src/input.rs

CoreRuntime 收到平台事件時，將實體鍵、滑鼠按鈕及相對位移交給 PendingInput。Bevy 在每個 `FixedFirst` 發布一份 ActionInput，玩法在同一 tick 的 `FixedUpdate` 唯讀取用。一般 `PreUpdate` 的 Bevy 原始輸入資源仍可供畫面更新使用。ActionInput 會留存最近一次 tick 的快照直到下一個 tick 或清除焦點，因此遊戲邊緣應在固定系統讀取。

| 輸入 | 動作 | 本 tick 的輸出 |
| --- | --- | --- |
| WASD、U／J | WalkForward／StrafeLeft／WalkBack／StrafeRight、Ascend／Descend | 右、前、上三軸 travel。短按在兩個 tick 間完整結束時仍發布一個 tick，持續按住則每 tick 發布，反向抵消。 |
| H | ReturnHome | 按下邊緣讓展示玩家返回起點。 |
| 方向鍵 | MoveLeft／MoveRight／MoveUp／MoveDown | 按住方向形成二軸 `movement`，同軸反向按住時相抵。按下與放開分別保留為事件。 |
| 左鍵及相對位移 | Look | 左鍵變化寫入事件。拖曳的 `look_delta` 加總後在第一個可執行 tick 交付，向右、下為正。 |
| E／C | Interact／SwitchView | `edges` 依主機到達順序呈現按下與放開。重複按下、無對應按下的放開皆略過。 |

當沒有固定更新時，World 繼續保留尚未交付的邊緣與位移。長幀中的第一個 tick 交付這些資料，其後的 tick 只保留持續按住的方向。失焦與 OS 掛起會清空待處理及已發布的輸入，重新取得焦點後必須送入新的按下才會建立持續方向。兩份佇列由 World 擁有，逐 tick 交替重用配置空間。

Action 以 snake_case 序列化，ActionInput 與 ActionEdge 拒絕未知欄位。測試案例使用這組邏輯動作，核心不依賴 Editor。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `key` | 映射實體鍵至動作 | KeyCode、pressed | 無 | CoreRuntime.key → PendingInput.button | 支援方向鍵、WASD、U／J、H 及 E／C，其餘鍵可繼續轉成 Bevy 訊息 | 短按、Interact、方向與失焦測試 |
| `button` | 保留真正變化的邊緣 | Action、pressed | 無 | PendingInput.key／CoreRuntime.handle_event → 名單 insert／remove | 重複狀態略過，真正變化依序附加至佇列 | 重複按下與短按順序 |
| `motion` | 合計當前拖曳位移 | dx、dy | 無 | CoreRuntime.handle_event → 檢查 Look 是否按住及兩軸有限 | 忽略放開後、無效或會讓累加溢出的位移。已合計的拖曳保留到下個 tick | 無 tick 保留、多 tick 一次性 |
| `configure` | 安裝動作資源及發布系統 | 可變 App | 無 | CoreRuntime.start → init_resource／add_systems | 在 FixedFirst 註冊 PublishInput 集合內的 begin_tick，供試玩重播明確排序，資源與 World 同壽命 | 所有固定 tick 測試 |
| `begin_tick` | 發布持續方向並移交一次性資料 | PendingInput、ActionInput | 無 | FixedFirst → mem.take／swap，[inject](editor-replay.md) 可在發布後以整筆 ActionInput 覆蓋，FixedUpdate 讀取結果 | 清掉上一個 tick 的位移和事件，保留按住狀態。held 閉包將按住狀態轉成 0／1，active 閉包另以 any 找到本 tick 的按下，合成 travel 後再移交邊緣 | 零／多次固定更新測試 |
| `observe_ticks` | 建立 headless 觀測用 App | 無 | CoreRuntime | 四項輸入測試 → CoreRuntime.start／advance | 設定閉包註冊 FixedUpdate 消費者，該消費者逐 tick 複製 ActionInput 供比較 | 下列四項測試 |
| `travel_survives_no_tick_and_clears_on_blur` | 驗證玩家三軸 tick 消費 | 無 tick、連跑兩 tick、失焦再恢復 | 測試斷言 | cargo test → observe_ticks／handle_event／advance | 核對 D 短按、W 持續、U／J 抵消及清除按鍵和暫存邊緣 | cargo test -p rita_core |
| `edges_wait_for_a_tick_and_keep_order` | 驗證短按的兩個邊緣依序保留 | 兩個無 tick 的畫面與一個 tick | 測試斷言 | cargo test → observe_ticks／handle_event／advance | 前兩幀無觀測，第一個 tick 收到 Interact 按下、放開 | x64／i686 core 測試 |
| `interact_is_delivered_once_across_multiple_ticks` | 驗證一次按下與重複鍵事件只交付一次 | 兩個按下訊息、單幀三個 tick | 測試斷言 | cargo test → observe_ticks／handle_event／advance | 只有第一個 tick 有 Interact，其他為空 | x64／i686 core 測試 |
| `focus_loss_discards_held_and_pending_input` | 驗證清除失焦前及失焦期間的資料 | 方向、待消費切換與拖曳、焦點事件 | 測試斷言 | cargo test → observe_ticks／handle_event／advance | 恢復後的第一個 tick 無動作，再按一次方向才移動 | x64／i686 core 測試 |
| `relative_motion_is_single_tick_input` | 驗證拖曳的取樣區間與交付次數 | 按住前、中、後三段位移與 NaN | 測試斷言 | cargo test → observe_ticks／handle_event／advance | 僅加總按住期間的有效位移。第二個 tick 無殘留 | x64／i686 core 測試 |
