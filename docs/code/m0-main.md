# tools/m0-lab/src/main.rs

用途：讓各 M0 驗收可獨立重現。沒有參數時執行 assets；參數順序為 mode、backend、internal width、seconds。GPU 寬度限 320／640，高度按 16:9 計算；seconds=0 是人工關閉的互動模式。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `main` | 解析參數並在主執行緒啟動唯一 host | CLI arguments 與編譯 features | Result、各模式訊息／JSON | assets→verify_assets；gpu→verify_gpu；window→standalone.run；editor→editor.run | 非法數字、寬度、backend／缺少 feature 回報錯誤；實際 I/O 由各模式擁有 | 各模式成功命令及非法參數非零退出 |

GPUI 只在 Windows editor feature 開啟；window 由 player feature 開啟，desktop 同時啟用兩者以相容既有啟動器。缺少模式所需 feature 時回報 usage，不回退到其他 host；沒有在同一條主執行緒同時跑 winit 與 GPUI 的阻塞事件迴圈。x86 Player 只選 player，故 editor 模式必須失敗且不開視窗。
