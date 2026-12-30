# crates/rita_editor/src/shell/play.rs

[Shell](editor-shell.md) 在 Windows x64 試玩期間只掛載遊戲控制列和視口。Game 持有 [Play](editor-play.md)、Instant 及左鍵拖曳位置。依賴 GPUI、rita_platform 及 [Viewport](editor-viewport.md)。回呼攜帶局號。結束時移除 Game，攝影機與編輯歷史保留。控制與畫面由無視窗和離屏測試覆蓋，原生視窗事件未實測。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `release` | 釋放裝置焦點 | 可寫 Game | 無 | advance、activation、game_screen → Play.focus | 清空拖曳和待處理裝置事件 | focused_steps |
| `advance` | 依視窗狀態驅動遊戲 | Window | 無 | Shell.advance → Instant.now、Play.advance、request_animation_frame、release | 前景且未暫停才推進並要求下一幀。背景時釋放輸入 | 固定時間測試，原生時序未測 |
| `key` | 轉送鍵盤按放 | 局號、鍵名、按下狀態 | 無 | game_screen → Play.event | 方向鍵、WASD、U、J、H、E 映射為 HostKey。其餘忽略 | 編譯及事件測試 |
| `start_play` | 從目前選取或可見節點開始 | Context | 無 | toolbar、Shell.key → history_ready、Play.start、cancel_input、bind | find 閉包在檔案選取時找可見目標。成功推進世代並關閉 gizmo，失敗只寫 Console | isolated_sessions、play_prefab_gate |
| `game_control` | 切換時間或結束試玩 | 局號、命令、Context | 無 | game_screen → pause、step、stop、cancel_input | filter 排除過期事件。恢復時重設牆鐘，停止移除 Game，失敗記錄訊息 | focused_steps、offscreen_play |
| `activation` | 處理視窗前景變動 | Window、Context | 無 | run 內 observe_window_activation → release、notify | 重設牆鐘錨點，失焦清理裝置，重新啟用不自動取得鍵盤控制 | GPUI 建置 |
| `game_screen` | 呈現控制列及試玩影像 | Window、Context | Div | Shell.render → game_control、Stage.measure、offset、Game.key、event | button 閉包綁定局號，canvas 回呼量測區域，點入取得焦點、移出點擊和 Esc 釋放。鍵盤回呼抑制重複按下及編輯快捷鍵，滑鼠回呼累計左鍵位移。F6～F8 控制試玩 | 建置、離屏影像和舊局拒收 |
