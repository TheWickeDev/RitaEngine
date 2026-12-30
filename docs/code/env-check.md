# tools/env-check/src/main.rs

用途：最小工具鏈及 Bevy 模組 smoke check。沿用初始環境驗證，與真正 M0 視窗分開；20 ms 的測試步長不是正式遊戲 60 Hz 設定。資料 `TickCount` 是可反射的 ECS Resource。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `main` | 依 feature 排程環境驗證 | gpu／gpui-check features | Result 與 PASS 訊息 | 程序入口 → check_bevy → 可選 check_gpu；GPUI 僅引用 constructor | assertion 或 GPU 初始化失敗時非零退出 | default 與 all-features 執行 |
| `check_bevy` | 驗證模組組裝、按鍵狀態及父子變換 | 無 | assertion 通過 | main → Bevy App、send_key；FixedUpdate 閉包增加 TickCount | 建立短生命週期 World 和全域 task pools | tick 0→1→3、Space press/hold/release、子世界座標 (3,2,3) |
| `send_key` | 注入合成 Space 訊息 | App、來源 entity、Pressed／Released | KeyboardInput message | check_bevy → World.write_message | 改變下一次 InputPlugin 更新的輸入；不送 OS 按鍵 | check_bevy 的三種按鍵狀態 |
| `check_gpu` | 驗證 device 與空 WGSL compute pipeline | 無 | async Result、adapter 名稱 | main → pollster → request_adapter/device → validation scope | 可能無可用 GPU；不 dispatch、不呈現 | all-features 本機執行 |

停止時 App／device 由 Rust drop 管理。這個檔案無資產 loader、GUI 或遊戲 renderer，不能以它的 PASS 宣稱 viewport 已完成。
