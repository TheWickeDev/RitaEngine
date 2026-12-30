# crates/rita_core/src/lib.rs

M1-16 僅於 Windows 交叉檢查 macOS ARM64 時選用 `portable-check`，讓 bevy_asset 使用的 blake3 以 pure feature 編譯，避免需要 Apple C 編譯器。預設的原生建置不指定該 feature，詳見[桌面驗收](verify-desktop.md)。

[portable](portable.md) 提供獨立的引用編解碼與可注入儲存入口。呼叫端從 HostServices 取得平台服務，核心不自行選擇檔案目錄。

[移動約束](movement.md)提供局部平面與三軸方向計算。[相機模組](camera.md)提供五種鏡位與投影取樣。CoreRuntime 由 host 執行緒持有 Bevy App。啟動時安裝 task pool、時間、輸入和 Transform，遊戲用閉包補上自己的資源與 systems。[CPU 資產](cpu-assets.md)與[場景匯入](scene-asset.md)供遊戲設定時註冊。核心接收 host 的時間差及 rita_platform 的值型事件。裝置資料同步分送至 Bevy 的原始訊息與 [固定更新動作](input.md)。設定閉包可注入唯讀資產來源、註冊可反射型別與建立場景實體。[HostServices](platform-assets.md) · [識別](identity.md) · [階層](scene.md)一般更新將時間差限制在 100 ms，固定更新為 60 Hz。OS 掛起時跳過更新，恢復後先以零時間重新對齊。World、合成輸入來源及遊戲資源的生命週期均由同一實例控制。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `start` | 組裝核心與遊戲 | 接收可變 App 的一次性設定閉包 | Result<CoreRuntime> | Demo 或測試 → add_plugins → simulation::configure／input::configure／identity::configure／scene::configure → 遊戲設定閉包 → plugins_state → finish／cleanup → spawn_empty | 設定失敗原樣回傳，未 Ready 的 plugin 回傳狀態錯誤；暫存 World 隨返回釋放 | 啟動失敗與正常 headless 測試 |
| `world` | 讀取當前世界 | 核心的唯讀借用 | &World | demo 的 camera／status／資產查詢 → App.world | 借用限於核心存活期；不執行 schedule | 相機、資產與 tick 測試 |
| `world_mut` | 同執行緒變更遊戲資料 | 核心的可變借用 | &mut World | demo 的 drag／toggle_orbit／update → App.world_mut | 呼叫者控制實際變更；Rust 檢查獨佔權 | 拖曳方向及 Orbit 測試 |
| `advance` | 依生命週期推進時間 | host elapsed Duration | 無 | Runtime.update → TimeUpdateStrategy → App.update | Suspended 直接返回，JustResumed 將首步歸零；一般步驟可有零或多次 FixedUpdate | 背景 90 秒後 tick 數保持，下一步恢復 |
| `key` | 將實體鍵轉入 Bevy 及 actions | KeyCode、pressed | 無 | 相容入口／handle_event → accepts_input → PendingInput.key／World.write_message | 使用此 World 的合成來源；方向鍵、WASD、U／J、H 及 E／C 填入 logical key。失焦或 OS 掛起時忽略 | 固定 tick 動作與 Bevy held 測試 |
| `handle_event` | 轉接鍵盤、滑鼠、焦點及生命週期 | HostEvent | 無 | Player／GPUI／測試 → key／accepts_input／PendingInput.button／motion／World.write_message／clear_input | 玩家平移與返回起點的 HostKey 和其他按鍵共用映射。原始滑鼠位移訊息保留有限的前景移動量，遊戲動作只累積按住左鍵的位移。失焦清輸入，取得焦點後才接收新輸入。OS 掛起清輸入及單步並停鐘 | 拖曳、focus、掛起與快速短按測試 |
| `accepts_input` | 判斷裝置事件是否屬於遊戲 | runtime 焦點與 OS clock | bool | key／handle_event → 檢查 input_focused 與 ClockState | 無副作用。遊戲暫停可繼續收集動作，供單步或恢復時使用 | 失焦期間送鍵及 suspend 測試 |
| `clear_input` | 清除上一個焦點的輸入 | &mut self | 無 | handle_event → ButtonInput.reset_all／Messages.clear／World.insert_resource | 清實體鍵、邏輯鍵、滑鼠按鈕、累積位移、原始訊息及動作資源。舊按下狀態就此失效 | 失焦後的第一個 tick 應為空、suspend 期間送鍵 |
| `stop` | 結束執行並釋放世界 | self 所有權 | 無 | headless 呼叫者 → drop(self) | 消耗核心，之後無法更新；host 正常 drop 有同一所有權效果 | Arc 強引用回到一份 |
| `failed_setup_releases_world` | 檢查啟動失敗的清理 | 本地引用計數探針 | 測試斷言 | cargo test → start，設定閉包插入資源後回錯 | 比對錯誤訊息及暫存 World 的釋放 | cargo test -p rita_core |
| `host_events_rebase_time_and_release_state` | 模擬輸入、背景與關閉 | 合成方向鍵與 60 Hz 步長 | 測試斷言 | cargo test → start／advance／handle_event／stop | 設定閉包註冊計數資源，FixedUpdate 閉包每 tick 遞增。確認背景無追趕、按鍵釋放與銷毀 | cargo test -p rita_core |
