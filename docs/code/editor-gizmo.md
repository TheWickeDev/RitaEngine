# crates/rita_editor/src/viewport/gizmo.rs

[Shell](editor-shell.md) 將選取和量測交給 Tools，Viewport.grab 擷取一個左鍵手勢。Drag 持有原稿識別、版面、父矩陣和[把手](editor-handles.md)。Overlay 是每張彩圖的不可變副本。依賴 Project、ScenePreviewNode、bevy_math、rita_render、serde_json 與 anyhow。取消即釋放草稿，只有有效放鍵才交回 [Transaction](editor-commands.md)。[測試](editor-gizmo-tests.md)涵蓋離屏與拒絕路徑。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `matrix` | 組合局部變換 | Pose | Mat4 | world_delta、sample、preview、Handles.new → from_scale_rotation_translation | 純計算，與場景相同的縮放、旋轉、位移順序 | gesture 矩陣比對 |
| `world_delta` | 把世界旋轉或比例轉回局部 TRS | 原 Pose、父矩陣、變化矩陣 | Result Pose | sample → matrix、inverse、to_scale_rotation_translation | 保持樞紐，map 取正規化基軸，all 檢查正交與重組精度。保留未變欄位，非正行列式、剪切及精度不足回錯 | rejected_drags、世界模式 gesture |
| `target` | 取得可見節點與父世界變換 | Project、ID | 借用節點及 Mat4 或錯誤 | bind、grab、preview、Handles.new、測試 → snapshot、find | 閉包按 ID 和圖層找目標，父可隱藏，根以單位矩陣替代。缺節點回錯 | Gate 根和子節點 |
| `continuous` | 決定是否可先發布中間幀 | 前後 Overlay | bool | Viewport.update → 比較剔除姿態後的欄位 | 兩者須有預覽且活動軸、節點、工具、空間與 DPI 一致，無寫入 | gesture 取消 |
| `preview` | 套用臨時子樹變換 | Project、可寫 RenderFrame | Result 空值 | update、gesture → target、snapshot、matrix、to_matrix | 依父先子後次序推導含隱藏中介的世界矩陣。all 閉包確認有限才替換可見物件，無草稿略過，缺目標回錯 | 對比提交後全部物件 |
| `paint` | 在放大後彩圖上合成工具 | Project、ImageFrame、BGRA | 就地更新 | update → Handles.new、paint | 不可投影就略過，原始 ID 附件保留 | capture、取消後拾取 |
| `sample` | 從固定起點重算整段手勢 | 視窗邏輯位置 | Result 可選 Pose 與提示 | motion、finish、單測 → translation、angle、direction、world_delta、matrix | snap 閉包按 0.25、15 度或比例 0.1 四捨五入。小於 2 像素或未改變時無值。非法游標、尺度或矩陣回錯，不寫原稿 | coordinate_spaces、rejected_drags |
| `transaction` | 建立單筆變動欄位集合 | Drag、最終姿態 | Transaction | finish、單測 → to_euler、map、json | push 閉包只加入有變的 translation、rotation_degrees、scale，旋轉按 XYZ 轉度，帶原 source 和 revision，尚未送出 | receipt 與 history_depth |
| `overlay` | 取得本幀工具資料 | 綁定與草稿 | 可選 Overlay | update、waiting、click、grab → map、and_then | 閉包取軸和最近合法預覽。Select 或無節點時不疊圖 | gesture |
| `cancel` | 撤回未提交手勢 | 可寫 Tools | 無 | cancel_input、bind、motion、單測 → 清空 drag | 保留工具選項及目標，無歷史 | rejected_drags |
| `status` | 借用拖曳提示或錯誤 | Tools | 可選文字 | canvas、move_view、release_tool → map | 閉包取目前狀態，無手勢回空 | 建置及錯誤狀態測試 |
| `bind` | 同步目前可用目標 | 專案、Stage、選取 ID | 更新 binding | sync_tools、gesture → target、snapshot、cancel | filter、map 排除空舞台和不可見節點，is_some_and 比較來源、版本、選項及量測，變更就取消 | gesture、建置 |
| `motion` | 消費左鍵移動 | Stage、位置 | 是否處理 | move_view、測試 → sample、cancel | 版面改變中止。unwrap_or_else 閉包用錯誤字串取代無效預覽，不沿用舊結果 | rejected_drags、gesture |
| `finish` | 消耗拖曳並以放開點重算 | Project、Stage、位置 | Result 可選交易 | release_tool、測試 → take、snapshot、sample、transaction | 過期或非法回錯。map 閉包只為有效變化建交易，重複放開回空 | gesture、rejected_drags |
| `grab` | 以當幀幾何命中把手 | 專案、舞台、位置、畫面編號 | 是否擷取 | canvas、gesture → inside、overlay、Handles.new、hit、target、cancel_input | 拒絕待讀回、幀號、相機、工具或版本不合。命中清舊拾取意圖，保存起點、軸、父與原稿資訊 | gesture 過期幀、留邊和競態 |
