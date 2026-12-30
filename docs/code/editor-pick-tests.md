# crates/rita_editor/src/viewport/tests.rs

[Viewport](editor-viewport.md) 的離屏整合驗收。只在測試組態編譯，預設忽略，需要 wgpu 裝置，使用環境變數 RITA_TEST_BACKEND 選擇 Vulkan 或 DX12。輸入為既有 Gate.rita 或臨時模型專案，使用記憶體交易和 GPUI RenderImage，不建立視窗、自動移動游標或覆寫場景。失敗回傳 anyhow 或測試斷言。結束即釋放 renderer。詳見[命令、輸出與限制](../validation/M3.md#m3-06-viewport-操作與-picking)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `offscreen_prefab` | 驗證實例可繪、可選與重設 | pair 和指定後端 | Result、PREFAB 摘要 | cargo test → pair、Viewport.new、settle、click、origin、transact、restore | 差異閉包篩出新增色塊，點擊後反查來源子 ID。移動後重設全部覆寫，Undo 再回到移動畫面，逐 byte 比較 | Vulkan 和 DX12 |
| `offscreen_model` | 正視匯入的兩層三角形，驗證像素與拾取 | fixture、內嵌 fin.gltf、後端 | Result 和 MODEL 摘要 | cargo test → fixture、begin_import、publish、model_transaction、transact、settle、click、restore | 僅改暫存相機與材質。閉包找出橘色變更區，點擊其中一點對照穩定 ID，逐 byte 核對 undo／redo，all 檢查重新匯入後每點全藍 | Vulkan、DX12 各 2592 點 |
| `settle` | 輪詢到畫面及選取皆穩定 | Viewport、Project、Stage | Result 包含選填影像及拾取 | edge／offscreen_picking／[gesture](editor-gizmo-tests.md) → update、poll_pick、waiting、sleep | 最多等 10 秒，保留最後一張新圖，拒絕重複發布選取。只用於測試 | 兩種後端 |
| `edge` | 比對實際顏色邊緣及 ObjectId | 有效 GPUI 影像與當幀版面 | Result、EDGE JSON | offscreen_picking → as_bytes、offset、click、settle、sample、inspect | position 找中排首個異色像素，pos 和 click 閉包模擬邏輯點。檢查背景、門板、留邊、中心與最後點擊優先。find 找左柱，pick_column 以正面世界點驗證子節點。要求當幀輸出一致且點擊不重繪 | 每個後端七組 |
| `offscreen_picking` | 測試完整離屏工作階段 | 後端環境變數、Gate 樣本 | Result、GPU 與 STALE JSON | cargo test --ignored → Project.open、Viewport.new、settle、edge、手勢、transact | 預設 Vulkan，stage_at 閉包改 DPI。驗證取消、拖曳、轉動、縮放、Home、零尺寸及恢復、切模式、兩種投影和原稿快照不變。記憶體交易切透視及隱藏已點門板，拒絕舊幀 | Vulkan、DX12 |
| `play_image` | 等待特定局與 tick 的影像 | Viewport、Project、Play、區域 | Result 與影像資料 | offscreen_play → update_source | 輪詢讀回，過期結果不採用，10 秒逾時失敗 | Vulkan／DX12 |
| `offscreen_play` | 驗證遊戲與原稿的非同步影像隔離 | Gate、指定後端 | Result、PLAY 記錄 | cargo test → settle、Play.start、pause、step、play_image、update_source、stop | 等待首幀與單步後影像，在第二步提交後停止並啟新局。核對舊回覆遭拒、新局首幀及原稿位元組一致 | 雙後端各一輪 |
