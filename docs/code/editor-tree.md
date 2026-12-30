# crates/rita_editor/src/shell/tree.rs

[Hierarchy](editor-panels.md) 將按鍵、模式及選取交給 [Shell](editor-shell.md)。TreeMode 是視窗內的瀏覽、刪除確認或選父狀態，切換專案時重設。TreeAction 表示單一使用者意圖。只讀取 EditorSnapshot，透過 [Transaction](editor-commands.md) 變更原稿。依賴 GPUI、serde_json 及 blake3。錯誤由 Shell.submit 顯示，編輯不自動寫磁碟。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `expand` | 展開父鏈 | 專案、展開集合、可選 ID | Selection | reveal／pick_selection → snapshot、initial | map 閉包建立父表，retain 清無效鍵，filter 檢查節點，沒有指定對象時選預設節點 | picked_branch |
| `pick_selection` | 過濾拾取目標 | 專案、展開集合、TreeMode、可選 ID | Option<Selection> | advance → snapshot、expand | any 閉包確認命中有效且可見。背景、隱藏、選父和確認模式維持原選取 | picked_branch |
| `picked_branch` | 無視窗選取測試 | Gate 和測試遮罩 | Result 與斷言 | cargo test → Project.open、pick_selection | 驗證無效情境，點左柱只展開根，遮罩只改測試記憶體 | Windows x64 |
| `reveal` | 發布後恢復選取 | 預期節點或 None | 更新 Shell | tree_action／restore_history／load／exercise → expand | 清除 Inspector 草稿和樹模式 | 建置及 picked_branch 的共用邏輯 |
| `tree_action` | 產生階層交易和成功後的目標 | TreeAction、Context | 模式或提交結果顯示於 UI | tree_controls／hierarchy／exercise → snapshot、derived_id、submit、reveal、message、notify | hex 閉包與 map 將穩定 ID 轉成字串，新增沿用所選材質與專案遮罩。複製根由現行內容、revision 和來源 ID 衍生。刪除須為確認模式，換父須為選父模式。成功才切換選取，忙碌或無節點時不動作 | Gate 按鍵、雙後端 13 步 smoke |
