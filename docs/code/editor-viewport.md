# crates/rita_editor/src/viewport.rs

Editor 為靜態專案建立獨立的 wgpu renderer。只在畫面需求改變時提交一次，每個 Viewport 最多等待一張彩圖及一筆 ObjectId 讀回。ImageFrame 將 RenderOutput、實際取景、計畫、[工具疊圖](editor-gizmo.md)和 revision 打包。Click 再保存 Stage 和含留邊的像素。見[手勢座標](editor-navigation.md)與[離屏驗收](editor-pick-tests.md)。渲染使用 [預覽契約](viewport.md)、核心 Camera、bevy_math、[GPU 橋接](render-wgpu.md)、image 與 GPUI。換案時舊裝置和等待狀態隨 Viewport 釋放。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `snapshot` | 取得編輯影格 | Project、規劃、Orbit | RenderFrame | update_source、測試 → snapshot_source | 使用 None 讀原稿 | snapshot_modes |
| `snapshot_source` | 以原稿或 [Play](editor-play.md) 的節點與 profile 產生 RenderFrame | 專案、實體顯示規劃、Orbit 和可選 Play | 獨立幀資料 | snapshot、update_source → Play.objects、 Orbit.sample、stabilize、filter／map、sort_unstable_by_key | map_or 選定局內設定，閉包依 layers 選物件、複製共享資料、按 ID 排序、依模式選 grading。依有效相機決定投影，透視略過 snap 並傳遞輪廓深度旗標，3D 略過像素效果；隱藏父節點不消除子節點的世界變換 | snapshot_modes |
| `new` | 準備專案裝置 | 已驗證 Project | Result<Viewport> | run／Shell.load → instance、block_on、Renderer.new、Orbit.from | 初始化原稿及工作視角，採專案解析度，初始 Pixel 和 Select。裝置或 pipeline 建立失敗就回錯 | 雙後端建立及重載 |
| `update` | 驅動編輯視口 | Project、實體寬高 | Result 與可選 RenderImage | advance、settle → update_source | 用 None 標記編輯影格，轉傳錯誤 | offscreen_picking |
| `update_source` | 畫面提交及讀回發布 | Project、實體寬高、可選 Play | Result 與可選 RenderImage | advance、update、play_image → snapshot_source、 Orbit.from、home、plan、cancel_input、take_frame、Tools.overlay、continuous、bgra、paint、snapshot、preview、resize_targets、submit | map 與 map_or 取得局號、tick、版本及相機。試玩時停用疊圖，valid 閉包過濾異局及編輯／遊戲混用的回覆，允許同局前一張影像先顯示再補送最新 tick。另核對版本與計畫，核對幀號、世代、grid 及尺寸。map_or 取補邊大小，失敗閉包報告影像錯誤。先將草稿投影到臨時子樹，再對放大後的 BGRA 疊圖。同軸拖曳允許顯示中間畫面，丟棄失效讀回時清掉 shown，重送原稿以同步 ObjectId，下一次提交取消舊拾取。新鏡頭設定重設暫時視角 | offscreen_picking、offscreen_gizmos、offscreen_play |
| `waiting` | 判斷是否需要再更新 | 實體面積 | bool | advance／exercise／settle → plan、Tools.overlay | 計算 pending、reading、顯示計畫與鏡頭差異。閉包比較已呈現視角和工具變更，無 I/O | 靜態畫面只提交一幀 |
| `snapshot_modes` | 比較兩種預覽來源 | Station | 測試斷言 | cargo test → Project.open、render 閉包呼叫 plan 和 snapshot | 核對兩者 229 個物件相同、像素效果分離、回到 Pixel 時同一幀可重建。另呼叫 transact 切到 Perspective，驗證矩陣、輪廓、無 snap | editor 單測 |
| `frame` | 讀取已發布的幀號 | Viewport | u64 | canvas／advance／exercise → map_or | 閉包只取顯示幀，未就緒回 0 | edge |
| `presented` | 讀取已發布計畫 | Viewport | Option<ViewportPlan> | canvas／advance／motion／exercise／waiting → map | 閉包略去待讀回的計畫，不接觸 GPU | offscreen_picking |
| `moved` | 決定 Home 高亮 | Viewport | bool | canvas／測試 → Orbit 比較 | 無副作用 | Home 前後 |
| `cancel_input` | 放棄舊按鍵意圖 | Viewport | 無 | load／advance／key／canvas／home／begin／zoom／click／update／grab／set_tools／release_tool／move_view → Tools.cancel、清空狀態 | 不直接操作 GPU，已送出者另行排空 | offscreen_picking |
| `home` | 返回生效相機 | Viewport | 無 | key／canvas／update → cancel_input | 捨棄手勢、選取請求及本機視角，不修改原稿 | offscreen_picking |
| `inside` | 判斷內容矩形 | Stage、游標 | 可選影像與實體像素 | begin／zoom／click／grab → plan、point、pick_texel | 無同計畫影像、超出舞台或留邊就忽略 | edge |
| `begin` | 記錄手勢起點 | Stage、位置、手勢 | 是否接受 | canvas → cancel_input、inside | 清掉舊意圖，只在畫面內啟動 | edge、offscreen_picking |
| `motion` | 處理連續拖曳 | 版面、位置、現有按鍵 | 是否要求更新 | move_view → presented、Orbit.drag | 用 DPI 和顯示尺寸正規化。按鍵、座標或版面失效立即結束 | offscreen_picking |
| `end_drag` | 釋放手勢 | Viewport | 無 | canvas 的內外放鍵回呼 → 清空 drag | 不動選取或原稿 | offscreen_picking |
| `zoom` | 套用滾輪 | 舞台、位置、行數 | 是否接受 | canvas → inside、cancel_input、wheel | 只在影像內修改工作倍率並中止舊意圖 | edge、offscreen_picking |
| `click` | 固定點擊地址 | Stage、邏輯點、幀號、revision | 是否接受 | canvas／edge／gesture → cancel_input、inside、Tools.overlay、start_pick | 影像未就緒、過期、工具或鏡頭不符拒絕。只留最後一次合法請求 | offscreen_picking |
| `start_pick` | 啟動單點 ID 複製 | 已記錄 Click | 更新 reading | click／poll_pick → Renderer.request_pick | 若已有讀回則延後，送出失敗清除意圖 | edge 連點 |
| `poll_pick` | 排空或發布命中 | 目前 Stage 和 revision | Result<Option<PickResult>> | advance／settle → plan、take_pick、pick_texel、start_pick | 比對點擊、畫面、版面、版本、相機、輸出及 texel，舊結果丟棄，必要時啟動最新點擊。GPU 錯誤向上傳遞 | edge、隱藏門板競態 |
