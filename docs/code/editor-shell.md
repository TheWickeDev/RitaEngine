# crates/rita_editor/src/shell.rs

GPUI 擁有事件迴圈。Shell 持有單一活動 [Project](editor-project.md)、[Viewport](editor-viewport.md)、本機選取、焦點、訊息和 RenderImage。每次專案切換建立新裝置，僅提交已完成的候選。Rc<Cell> 在 UI 執行緒交換量測，Arc<Mutex> 保存驗收報告。選取及展開鍵使用穩定 ID，模式與提交見[階層操作](editor-tree.md)。閉窗不寫設定與場景。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `initial` | 選擇預設項 | 已驗證非空專案 | Selection | run／reveal → snapshot、find | 閉包選第一個符合遮罩的節點，沒有則顯示第一個節點的屬性 | Station 預設 Platform tiles |
| `message` | 寫入 Console | 嚴重性、訊息 | 無 | choose／load／submit／save_copy → eprintln、Vec | 錯誤另寫 stderr，超過 64 筆先移除最舊一筆 | smoke 故意開錯副檔名 |
| `load` | 非同步重開或切換 | 入口路徑、GPUI Context | 無 | 工具列／key／exercise → background_executor.spawn、Project.open、Viewport.new、reveal、update | 試玩中直接返回。先以 cancel_input 丟棄舊請求，busy 阻止重入，成功後重建捲動控制。背景閉包完成檔案與 GPU 初始化，UI 弱引用回呼成功才替換、重設選取和樹、遞增世代，透過 message 顯示前 60 筆原稿診斷。錯誤保留目前專案；視窗關閉後忽略結果 | 失敗保持世代 1，再開成功世代 2 |
| `use_prefab` | 提交模板操作 | 相對鍵、實例根、操作、可選重設鍵、Context | 無回傳 | import_model、prefab_controls → prefab_transaction、submit、cancel_input、reveal | 僅瀏覽狀態可提交，成功才撤銷過期拾取並聚焦實例根，錯誤寫入 Console | 交易與建置，原生點擊未測 |
| `import_model` | 選模型或模板，.scene 交給 use_prefab，其餘提交模型工作 | GPUI Context | 無回傳 | Assets 按鈕 → history_ready、prompt_for_paths、begin_import、Job.run、publish | 選檔回呼核對世代與資產根，取消無效果。背景任務解析後 UI 回呼重驗票據，成功推進世代並寫登錄表，錯誤寫 Console，結束解除 busy | 建置與共用匯入測試，未操作原生對話框 |
| `use_model` | 新增階層或指派已選節點 | 模型或子項 GUID、指派旗標、Context | 無回傳 | assets 點擊 → history_ready、model_transaction、submit、reveal | 缺選取提示，只有交易成功才聚焦目標，不覆寫場景 | model_round_trip，原生點擊未測 |
| `choose` | 開啟 Windows 單檔選擇器 | Context | 無 | 工具列／key → prompt_for_paths、load | 試玩中直接返回。async 閉包等候回覆，update 只處理存活的視窗。取消不換案，系統選擇器失敗寫入 Console | 編譯及程式審查，未自動操作原生對話框 |
| `toggle_size` | 切換暫時預覽大小 | 目前解析度 | 無 | key／canvas／exercise → 寬度判斷 | 只改目前 Viewport，下一幀重算 plan | smoke 320→640，重載恢復 |
| `history_ready` | 判斷能否操作交易歷史 | Shell | bool | toolbar、restore_history → Tools.status | 排除試玩中、載入中、拖曳中、文字草稿以及選父和刪除確認，無寫入 | 編譯，原生操作待驗 |
| `restore_history` | 復原或重做單筆交易 | 方向、專案世代、版本、Context | 無 | toolbar、key → history_ready、snapshot、restore、cancel_input、reveal、message、notify | 忽略換案和忙碌狀態，失敗顯示原因，成功撤回舊拾取並依 ID 重選，遺失或檔案選取改選預設節點，要求清單捲動 | 建置及共用 restore 測試 |
| `key` | 處理工作區快捷鍵 | KeyDownEvent、視窗與 Context | 無 | render 的 listener → [start_play](editor-play-shell.md)、draft_key、restore_history、set_tools、choose、load、toggle_size、PreviewMode.toggle | 輸入時先交給草稿，其他情況略過長按與未定義按鍵，Ctrl+Z 復原、Ctrl+Y 或 Ctrl+Shift+Z 重做，Q/W/E/R 選工具、L 切座標系、S 切吸附。Home 透過 home 還原視角，Esc 呼叫 cancel_input 並退出選父或確認模式，Ctrl+O、F5、P、G 觸發後刷新。F6 進入試玩，遊戲畫面另接鍵盤事件 | 操作指南，smoke 直接檢查共用狀態轉換 |
| `exercise` | 限時驗收狀態機 | GPUI Window、Context | Result<()> | advance → waiting、resize、toggle_size、load、nudge、submit、reveal、tree_action、subtree、exercise_field | 每步先等穩定畫面及下一次繪製，記錄預覽和選取、尺寸、錯案仍存活、重載世代、提交及畫面更新。find／all 閉包選不存在的 ID，檢查重播和錯誤目標被拒及只有一筆歷史。後續連續兩次建立，複製兩層、以 find 閉包選兄弟換父，再刪除四節點子樹。第 13 步確認 revision 和歷史深度均為 6。再切換鏡頭與 unlit，最終兩者均為 8。is_some_and 檢查最後一筆錯誤；斷言失敗回錯 | Vulkan 和 DX12 --smoke |
| `advance` | 交接影像並記錄結果 | 原生視窗、Context | Result<()> | render → Game.advance、Viewport.update_source、current_stage、cancel_input、sync_tools、Viewport.update、poll_pick、pick_selection、exercise、waiting、summary、capability_report | 試玩期間只更新遊戲畫面並跳過拾取。失焦或載入中取消輸入。提交預覽前與拾取成功後同步工具。命中有效節點才清除草稿並要求樹捲動。替換影像後於 on_next_frame 回呼釋放前圖；未完成才要求動畫幀。只在目前計畫已有影像時登記驗收結果，錯誤向上傳遞 | M3-06 離屏驗證更新及拾取，原生回呼僅建置 |
| `render` | 組成固定五面板 | Window、Context | GPUI element | GPUI → advance、[game_screen](editor-play-shell.md)、[面板函式](editor-panels.md)、key | 試玩時直接顯示遊戲介面。編輯時依邏輯寬高限制側欄及底列，綁焦點、鍵盤與 move_view listener；渲染錯誤保留原因並退出 | 1400×880 和 1100×720 視窗 |
| `run` | 啟動與結束 Editor | 專案、工作階段後端覆寫、秒數、smoke | Result、EDITOR JSON | main → observe_window_activation（activation 回呼清理失焦輸入與重設計時）、Viewport.new、Application.run、open_window、initial | 計時工作到期 quit，on_window_closed 在末窗關閉時退出，建窗閉包設標題及焦點，初始化三筆訊息及前 60 筆未知元件診斷。限時模式缺幀或 smoke 未滿 16 步傳回錯誤 | [M3 驗收](../validation/M3.md) |
| `nudge` | 固定繪製當時的節點與預期版本 | 節點索引、軸與位移 | Transaction | inspector／exercise → snapshot、json! | 以專案世代和 revision 產生交易 ID，在局部位置上加減 0.25，不修改 ECS | Gate X+、雙後端 smoke |
| `submit` | 提交 UI 交易 | 視窗世代、Transaction、Context | 無 | 按鍵回呼／exercise／release_tool → transact、message、notify | 試玩中直接返回。忙碌或世代過期不提交。成功要求刷新，失敗在 Console 和 stderr 顯示 | smoke 舊版及失效目標 |
| `save_copy` | 儲存目前版本複本 | Context | 無 | toolbar 點擊 → snapshot、save_as、message、notify | 試玩中直接返回。來源檔名加 -r 和版本號，已有同名檔案時回報失敗。原入口不變 | Gate 另存實測 |
| `current_stage` | 檢查量測時效 | Window | Stage | advance／canvas／move_view／release_tool → viewport_size、scale_factor | 尺寸或 DPI 已改先回空舞台，等待 prepaint | 編譯、離屏 DPI 測試 |
| `move_view` | 轉接滑鼠移動 | MouseMoveEvent、Window、Context | 無 | render 的根回呼 → current_stage、Tools.status、Tools.motion、cancel_input、Viewport.motion、notify | 工具擷取時優先處理左鍵，失去按鍵即取消。右鍵對應環繞，中鍵平移，缺鍵中止，接受後才要求更新 | 編譯及 offscreen_picking |
| `set_tools` | 變更工具或吸附 | Options、Context | 無 | key、gizmo_bar → cancel_input、notify | 取消現有手勢和點選，保留選取並重繪 | 編譯，工具狀態由 gesture 驗證 |
| `release_tool` | 結束一次左鍵編輯 | MouseUpEvent、Window、Context | 無 | canvas 放鍵回呼 → status、current_stage、sync_tools、finish、submit、message、notify | 失焦和載入中取消，無變化不提交，錯誤寫 Console。合法時只送一次 | 編譯，離屏 gesture 走 finish 和 transact |
| `sync_tools` | 同步工具目標 | Stage | 無 | advance、release_tool → Tools.bind | 限瀏覽模式的節點，其他情況解除綁定 | 編譯及離屏 bind |
