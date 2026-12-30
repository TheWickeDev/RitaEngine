# crates/rita_demo/src/assets.rs

用途：為兩個 host 提供同一個 bevy_asset 檔案 loader。RoomAsset 包含 0～4 rad/s 的有限 speed 以及啟動用 Scenario；RoomLoader 保存 active futures 的 Arc atomic 計數，不擁有 World。fixtures 位於 crates/rita_demo/assets：valid.room、invalid.room、slow.room；missing.room 刻意不存在。

ROOM_GUID 是房間的持久識別，兩個 host 都把它解析至 ROOM_KEY。BUNDLED_ROOM 使用 include_bytes! 讀入 valid.room，Cargo 會在內容變更時重新編譯。SCENE_GUID 對應 pixel.scene，Player 編入場景及 pixel.material。tiles.png 仍是邏輯鍵，對應 [Player 變體包](player-bundle.md) 的 RTX1。GPUI 與載入驗證直接讀取磁碟 fixture。[場景格式與匯入](scene-asset.md)

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `drop` | LoadingGuard 平衡 active 計數 | guard 的 Arc | 無 | future 完成／失敗／取消 → Drop | SeqCst 減一；不接觸 World | pending-load 關閉測例觀察歸零 |
| `label` | 取得情境名稱 | Scenario | 靜態字串 | parse_room／預覽／status → 逐一匹配 | 無配置，名稱同時供設定檔比對 | 四情境解析及啟動器 |
| `parse_room` | 解析速度與選填情境 | 已去頭尾空白的 UTF-8 | io::Result<RoomAsset> | load → parse／Scenario.label | 第二行 scenario= 選取情境，find 閉包忽略名稱大小寫。舊版單行採 Classic，超出範圍、未知或重複設定回錯 | scenario_settings_are_checked |
| `scenario_settings_are_checked` | 驗證向下相容與錯誤處理 | 舊資料、四種 CRLF 設定與錯誤案例 | 測試斷言 | cargo test → parse_room／label | 無 I/O，檢查四種名稱、缺省、拼錯、重複及非有限速度 | cargo test -p rita_demo |
| `load` | 非同步讀 bytes、解析 speed 與情境 | Reader、空 settings、LoadContext | RoomAsset 或 IO error | AssetServer worker → read_to_end／parse_room；slow fixture → async timer | 不合法 UTF-8／數字／非有限範圍回錯；slow: 前綴等待 200 ms，無阻塞 sleep | valid、invalid、missing、關閉測例 |
| `extensions` | 對 AssetServer 宣告格式 | loader | room 副檔名切片 | register_asset_loader → extensions | 無副作用 | 三個 fixture 經相同 loader |

關閉契約：drop World 本身不得長時間阻塞；已開始的有限 loader 可以自然完成並歸零。這項測試不宣稱能強制中斷任意第三方 loader 或作業系統 I/O。slow fixture 的資料在背景完成後不會再寫入已銷毀的 World。
