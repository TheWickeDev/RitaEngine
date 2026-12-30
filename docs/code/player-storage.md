# crates/rita_player/src/storage.rs

[桌面 Player](player.md) 用 [PlatformServices](platform.md) 提供選用儲存。Windows 的預設位置為 `%LOCALAPPDATA%/RitaEngine/PixelRoom/saves/<u32>.sav`。數字槽不能傳入路徑，目錄跟隨啟動時的使用者，首次寫入才建立。測試注入獨立暫存目錄，結束時清除。正常遊戲尚未觸發進度寫入。

blocking 將檔案工作移到背景，tempfile 在目標目錄建立唯一暫存檔。舊版直到 persist 成功才被替換。失敗時暫存物件在 drop 嘗試清理；放棄等待不保證撤回已開始的寫入。並行提交以最後成功替換者為準。沒有跨槽交易、目錄斷電保證或雲端同步。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `for_user` | 選取儲存位置 | Windows 使用者環境 | Option<DesktopStorage> | run → var_os、is_absolute | then 閉包只組路徑，非 Windows 或缺少絕對路徑不提供服務 | 建置及分支審查，未寫真實使用者目錄 |
| `commit` | 發布完整版本 | 根目錄、槽號、寫入閉包 | io::Result<()> | replace／故障測試 → create_dir_all → new_in → write → sync_all → persist | 同目錄暫存，回傳原始錯誤，失敗不先刪舊檔 | 覆蓋、部分寫入後注入 StorageFull |
| `read` | 限制槽位讀取 | 槽號 | StorageTask 回傳 bytes | SceneRefs.load／測試 → unblock → File.open、take | worker 最多讀上限加一，缺檔 NotFound、超限 InvalidData | 缺槽、滿槽、外部超大檔 |
| `replace` | 儲存一整槽 | 槽號、自有 bytes | StorageTask 回傳單位值或錯誤 | SceneRefs.save／測試 → unblock → commit → write_all | worker 先檢查上限，超限回 InvalidInput；寫入閉包傳遞檔案錯誤 | 重開、覆蓋、超限保舊 |
| `bundled_scene_refs_survive_reopen` | 驗證平台與核心串接 | 內建 pixel.scene、測試 GUID | 測試斷言 | cargo test → block_on → read_asset、SceneRefs.save／load | open 閉包在同一測試目錄重建 host；此測試只讀場景，貼圖參數傳空切片。依 JSON 順序解析所有 ID，另測空槽及壞資料 | 兩 ABI 比對引用清單 |
| `failed_commit_keeps_previous_slot` | 驗證失敗保護 | 暫存目錄與邊界資料 | 測試斷言 | cargo test → replace、commit、read | 回呼在寫入部分內容後模擬磁碟已滿，核對暫存清理與完整舊檔，再外部寫入超限檔 | x64、WOW64 檔案測試 |
