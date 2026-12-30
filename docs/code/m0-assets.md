# tools/m0-lab/src/assets.rs

用途：以真正的 bevy_asset 檔案 loader 驗證非同步工作與關閉。載入器與資料型別由 [rita_demo::assets](demo-assets.md) 提供。RoomAsset 包含 0～4 rad/s 的有限 speed 以及啟動用 Scenario；RoomLoader 保存 active futures 的 Arc atomic 計數，不擁有 World。fixtures 位於 crates/rita_demo/assets：valid.room、invalid.room、slow.room；missing.room 刻意不存在。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `verify_assets` | 整合載入與有界關閉測試 | repository fixture 路徑 | Result／PASS | CLI 或 test → Runtime、AssetServer、Assets | 更新 World 等到成功／兩種 Failed 及場景 235 個節點建立，核對 Runtime.scenario 與設定一致，若有材質或貼圖診斷即回錯；drop runtime 後等待 active 歸零；有 5／2 秒期限 | CLI assets 及 cargo test |
| `async_assets_and_shutdown` | 在測試 runner 重用整合驗證 | 無 | test assertion | cargo test → verify_assets | 失敗 panic，回報測試失敗 | 一般 CI 可執行，不需要 GPU |

關閉契約：drop World 本身不得長時間阻塞；已開始的有限 loader 可以自然完成並歸零。這項測試不宣稱能強制中斷任意第三方 loader 或作業系統 I/O。slow fixture 的資料在背景完成後不會再寫入已銷毀的 World。
