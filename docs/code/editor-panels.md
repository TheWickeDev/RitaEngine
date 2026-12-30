# crates/rita_editor/src/shell/panels.rs

由 [Shell.render](editor-shell.md) 組合 GPUI 元素。標題固定，內容區依可用空間捲動。每次 render 重建元素，選取、展開、定位尺寸和影像跨幀存於 Shell。Hierarchy 和 Inspector 從 [EditWorld](scene-document.md) 讀同一份預覽節點，依穩定 ID 對應父節點與標籤，不載入來源或改動遊戲世界。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `icon` | 系統圖示 | 字元碼、RGB | Div | 各面板 → font_family、child | 使用 Segoe MDL2 Assets，依賴 Windows 字型 | 視窗截圖 |
| `heading` | 統一標頭 | 圖示、名稱、輔助文字 | Div | hierarchy／assets／inspector／console → icon | 固定高度和分隔線，無 I/O | 五面板檢查 |
| `panel` | 共用容器 | 無 | Div | 各面板 → div、flex_col | 限制最小寬及裁切 | resize |
| `property` | 顯示鍵值 | 標籤與文字 | Div | inspector → truncate | 過長值使用省略號，無原稿寫入 | 節點及資產屬性 |
| `toolbar` | 顯示專案及入口 | Context | Div | render → [start_play](editor-play-shell.md)、button 與 history_button 閉包、snapshot、history_ready、restore_history、choose、load、save_copy | Play 點擊回呼啟動試玩，依深度與輸入狀態停用按鈕，when 綁定固定世代、版本和方向的 Undo／Redo 回呼。hover 高亮，點擊分別開對話框和重讀目前路徑，busy 顯示載入狀態，版本大於零且閒置時 when 加入 Save copy 回呼 | 工具列建置，原生點擊未實測 |
| `hierarchy` | 以穩定 ID 瀏覽、選取和指定父節點 | 寬度與 Context | Div | render → label、heading、icon、tree_controls、tree_action | map 依父 ID 分組、反序推入堆疊，含被遮罩的父節點。when 和 hover 控制樣式；箭頭回呼獨立展開並阻止事件向上傳遞。列回呼核對世代及 revision，再清除草稿及選取節點或提交換父，滾動區以世代分隔。拾取後用 track_scroll、scroll_to_item 定位展開後的列，計入檔名列 | Pilot、Platform tiles、235 節點 |
| `canvas` | 顯示預覽並轉接輸入 | Window、Context | Div | render → current_stage、plan、Stage.measure、offset、img、gizmo_bar、grab、click、release_tool、zoom、begin、end_drag、cancel_input、home | prepaint 記錄原點、尺寸和倍率，變動請求新幀，paint 閉包留空。模式、解析度與 Home 回呼更新工作階段。按下核對世代及版面，左鍵額外檢查樹狀態與版本，先抓把手，命中清 Inspector 草稿，未中才拾取。左鍵在舞台內放開走 release_tool，外部放開取消。右中鍵啟動拖曳，內外放鍵結束。滾輪以 40 邏輯像素折一行，接受才阻止傳遞。面板外按下取消意圖。when_some、when、map 組合 Tools.status、一般提示及倍率 | 編譯、離屏共用邏輯。未操作桌面 |
| `inspector` | 選取節點表單及唯讀資產 | 寬度、Context | Div | render → snapshot、label、[form](editor-inspector.md)、property、camera | find 取得穩定 ID，section 閉包分組，map 估算 sRGB 及貼圖文字。提示草稿的確認與取消方式，資產頁顯示生效鏡頭 | Gate 實機與重開 |
| `prefab_controls` | 建立實例操作區 | Shell、Context | 可選 Div | assets → snapshot、origin、use_prefab | 依選取找實例，按鈕閉包捕捉工作區世代、revision 和來源 ID。提供 Refresh、Revert all 及選取成員的逐欄重設，舊版本回呼失效 | GPUI 建置，原生按鈕未實測 |
| `assets` | 列出相依及已登錄模型 | 寬度與 Context | Div | render → heading、icon、import_model、use_model、prefab_controls | 模型閉包按來源產生 Add 及每個子項的 Assign，檢查工作區世代，缺件標記警告，匯入按鈕開選檔。map 依副檔名產生卡片，when 和 hover 標示選取，按下取消草稿並切換 Inspector | 入口、材質庫和貼圖 |
| `console` | 診斷面板 | 訊息清單 | Div | render → heading、rev、map | 閉包顯示 INFO 或 ERROR，最新在上，保留捲動查閱 | 重載失敗訊息 |
| `status` | 顯示後端、專案世代和快照版本 | Shell | Div | render → snapshot、to_uppercase、format | 顯示當次後端與操作提示，無存檔副作用 | DX12 覆寫、重載世代 |
| `tree_controls` | 顯示階層操作、父節點模式和刪除確認 | Shell 及 Context | Div | hierarchy → snapshot、kind、subtree、tree_action | row、button、cancel 和 when 閉包按模板根及模式組裝按鍵，點擊前核對世代、revision 與選取，刪除先列節點數，預設保留世界 | Gate 複本實際點擊及 13 步 smoke |
| `gizmo_bar` | 建立視口工具列 | 可用邏輯寬度、Context | Div | canvas → set_tools | button 閉包依選項標亮並綁定點擊回呼，hover 改底色。窄版用 Q/W/E/R 縮寫，另有空間及吸附切換 | 建置，原生點擊未實測 |
