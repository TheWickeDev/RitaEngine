# crates/rita_core/src/simulation.rs

本模組將 host 的時間控制命令接到 Bevy 的 TimePlugin。CoreRuntime 持有時鐘與單步佇列，兩個桌面 host 只在新的按下事件送出 SimulationCommand。遊戲暫停期間 App 仍會更新輸入、資產與 UI。OS 掛起則停止更新並丟棄未執行的單步，恢復後的第一幀採零時差。

每 tick 約 16.667 ms。CoreRuntime 先把單次 host 時差限制在 100 ms，Virtual 套用倍率後再限制於六個固定步長。超過預算的實時間不留到後續幀追趕。暫停中的 N 累加單步，單次更新至多消耗六個請求，其餘留在佇列。手動步進時 Virtual 和 Fixed 的 elapsed 一起前進，零碎的 overstep 保留。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `configure` | 安裝模擬的時鐘、追趕預算與排程 | 已安裝 TimePlugin、TransformPlugin 的可變 App | 無 | CoreRuntime.start → Time.from_hz、Time.from_max_delta、add_systems | 建立 60 Hz Fixed 和暫停單步佇列。於 FixedPostUpdate 的 TransformSystems::Propagate 依序標記、傳播父子與同步簡單變換 | 三種呈現頻率、deferred 父子測試 |
| `control_time` | 接受一次遊戲時間操作 | SimulationCommand | 無 | GPUI key_down／Player window_event → Time<Virtual> 或 PendingSteps | 切換暫停會清除積存請求。單步只在遊戲暫停時入列，三種倍率可在暫停時預選。OS 掛起時忽略命令 | 佇列及掛起測試、GPUI 快捷鍵 |
| `apply_paused_steps` | 在 First 階段按請求推進遊戲時間 | PendingSteps、Fixed 步長、Virtual 與一般 Time | 無 | First 在 TimeSystems 後 → advance_by → Bevy 固定迴圈 | 一次最多六步，更新一般 Time，保持暫停狀態與固定餘數，步長獨立於目前倍率 | 連續八次單步分兩幀消耗 |
| `fixed_time_is_independent_of_render_frequency` | 檢查固定更新不受 host 呈現頻率影響 | 合計 60 個固定步長，分成 30／60／144 次更新 | 測試斷言 | cargo test → CoreRuntime.start／advance → Time<Fixed> | 空設定閉包只裝核心，在三種分割法各自比對 elapsed 與零餘數 | x64／i686 core 測試 |
| `scaled_time_and_steps_share_a_bounded_fixed_loop` | 檢查時間控制與明確的追趕上限 | 合成 elapsed、倍率、暫停、單步及生命週期命令 | 測試斷言 | cargo test → 核心空設定閉包、control_time／advance／handle_event | 涵蓋慢速、加速、長幀、暫停餘數、多個請求、掛起後清除及運行時略過單步 | x64／i686 core 測試 |
| `each_fixed_tick_propagates_deferred_parent_transforms` | 檢查每 tick 都能取得最新世界座標 | 父子實體與單幀三個 tick | 測試斷言 | 設定閉包建立實體；FixedUpdate 閉包以 Commands 插入父 Transform；FixedLast 閉包記錄子 GlobalTransform | 預期 x 依序為 3、4、5。若只有每幀末尾傳播便會失敗 | x64／i686 core 測試 |
