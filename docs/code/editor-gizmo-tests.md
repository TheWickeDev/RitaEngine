# crates/rita_editor/src/viewport/gizmo/tests.rs

測試入口由 cargo test 註冊，使用 Gate、[Viewport](editor-viewport.md)、[操控器](editor-gizmo.md)和既有 [settle](editor-pick-tests.md)。一般測試無需 GPU，ignored 組建立離屏裝置，使用 GPUI RenderImage 資料和 image 編碼，不初始化視窗。每個專案在案例結束時釋放，斷言失敗或 Result 錯誤使測試失敗。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `fixture` | 建立已定位的拖曳（影格 play 為 None） | Project、ID、工具、空間、軸 | Result Drag | coordinate_spaces、rejected_drags → target、measure、plan、Handles.new、direction | 用合成的 960×540 輸出與真實鏡頭，預設吸附，缺目標或投影失敗即失敗 | 一般組 |
| `coordinate_spaces` | 確認世界格點與局部軸 | Gate 子節點 | Result 斷言 | cargo test → fixture、sample、transaction、transact、target | 在記憶體提交移動及旋轉，比對局部軸和世界軸差異，檢查舊交易重送拒絕 | 一般組 |
| `rejected_drags` | 測非法候選及取消 | Gate 根與子節點 | Result 斷言 | cargo test → fixture、sample、motion、cancel、finish、transact | 比對吸附開關，剪切、非正尺度、NaN、無變動及版本過期不得意外寫入 | 一般組 |
| `capture` | 選擇性保留拖曳影像 | RenderImage、plan、工具、倍率 | Result 空值 | gesture → as_bytes、swap、save_buffer | 僅設定 RITA_GIZMO_DIR 時複製像素並交換 B、R，覆寫同名 PNG，I/O 錯誤上傳 | 查核三倍率 PNG |
| `gesture` | 走完命中、取消、再拖及提交 | 可寫專案和視口、Stage、工具與模式 | Result 斷言及 HISTORY、GIZMO JSON | offscreen_gizmos → bind、settle、grab、click、motion、update、capture、preview、finish、transact、restore | 比對取消後 ID、12 次位移前後快照、重複放鍵、歷史增量和物件矩陣。all 閉包逐元素檢查誤差小於 1e-4。排隊拾取後 Undo／Redo，核對幀號、來源、棧深及同一裝置兩次還原的影像 bytes，舊命中不得生效 | 每後端 9 筆 |
| `offscreen_gizmos` | 在真實 GPU 跑三個版面與三工具 | RITA_TEST_BACKEND，預設 vulkan | Result 測試 | cargo test ignored → open、transact、measure、Viewport.new、gesture | 每倍率重開 Gate，150% 切透視，200% 用 3D，僅記憶體修改。裝置或斷言失敗就停 | Vulkan、DX12 離屏 |
