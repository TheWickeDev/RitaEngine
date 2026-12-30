# OP Nova 架構研究與 RitaEngine 取捨

2026-12-27 靜態研究。[OP Nova v0.3.0 發行頁](https://github.com/ZSeven-W/op-nova/releases/tag/v0.3.0)，提交 [90342a7](https://github.com/ZSeven-W/op-nova/tree/90342a725aea5890f793c63165005cb1da15e919)。下列原始碼及測試連結固定在該提交。未建置 Nova、呼叫模型、試玩、上傳或驗證其目標平台。測試描述指程式中的斷言，範例數值取自倉庫，均非本機跑分。

**採用的主線**　讓人與工具預覽同一筆修改，在指定版本試玩，保存操作和結果，最後能查到哪一包遊戲接受過哪一項檢查。[Acacia 研究](acacia-review.md)已確立共用原稿、穩定身分和可重建投影。這次補上工作跨越編輯、試玩、建置時的版本檢查、回放證據與失敗處理。實作依[架構第 9 節](architecture.md#nova-contracts)和[固定里程碑](roadmap.md#nova-plan)推進。

## 1. 從外部命令到專案修改

[Cargo.toml](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/Cargo.toml#L1-L30)和[入口](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/main.rs#L44-L145)顯示，Nova 在同一個 Rust 套件整合 Jian UI／GPU、OP Studio、QuickJS、桌面視窗、CLI 與 MCP。以下追蹤三條路徑，區分共用的領域邏輯及各自的狀態。

| 路徑 | 原始碼觀察 | RitaEngine 的選擇 |
| --- | --- | --- |
| CLI／MCP | [api.rs](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/api.rs#L11-L206)用 schema 描述 16 個工具。一般 JSON 命令與 MCP tools/call 共用 call，回覆帶結構化內容或錯誤。部分命令如 patch 可選帶 revision。GUI 也能直接操作領域物件 | M3-08 沿用 [Project::transact](../crates/rita_editor/src/project/commands.rs)，所有作者資料變更一律核對版本。共用命令語意，無須共享可變 World 或要求 CLI 已連到開啟中的視窗 |
| 戰鬥草稿 | [project.rs](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/project.rs#L107-L139)根據企劃和舊版本排除失效腳本，候選依次含草稿、正式檔與企劃內的規則。[版本來源](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/project.rs#L13-L36)包含檔案修改時間。[測試](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/play_tests.rs#L82-L165)覆蓋換企劃和重開 | M3-09／10／12 用內容摘要、GUID 與依賴版本。換案或來源已改時明示衝突，缺失內容不得自動替換成舊版或展示場景 |
| 編輯與復原 | [Lab::edit／history](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/battle.rs#L417-L463)先嘗試寫草稿，再搬移 undo／redo 項目。新編輯清空 redo。[save](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/battle.rs#L301-L323)驗規則，正式檔須有解，鎖內比對預期內容、備份再寫入 | M3-08 沿用有界歷史，在記憶體驗證候選並重建 Edit World，成功才移動歷史。M3-12 另處理保存和衝突。未完成的關卡仍可保存，玩法通過與否另列 |

RitaEngine 的 [M3-03](validation/M3.md#m3-03-editorcommand-與-snapshot) 已能預覽與提交，且提交前保留原稿。[M3-07](validation/M3.md#m3-07-transform-gizmos) 已能合併拖曳。下一步要證明撤銷後舊請求仍會失效，以及失敗不會吃掉可復原的操作。引入另一套 AI 歷史會使這兩點更難驗證。

## 2. 讓背景工作帶著來源版本回來

[模型選擇](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/routing.rs#L256-L332)依任務、偏好及工具能力安排候選。[排程](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/dispatch.rs#L342-L426)先核對企劃並預留工作，再並行處理獨立素材，最後處理戰鬥草稿。工作逐項記錄結果。[attach](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/project.rs#L58-L85)鎖內再比對企劃和素材種類，過期時可以略過掛接。因此「有檔案」與「已被目前專案引用」是兩個不同結果。批次中有個別成功也不能推出整批可用。

[M3-09 匯入](architecture.md#m3-09-assets-與靜態-gltf-匯入)已採用此順序。各 worker 只寫自己的候選資料，合併一個匯入單位的所有子資產前，必須確認必要結果齊全且輸入仍一致。測試讓舊匯入晚於新匯入完成，再移除一個依賴，兩種情況都應保留上次有效資產。M3-14／15 沿用工作識別和版本核對，避免舊 builder 回覆覆蓋較新的輸出。

[派送的錯誤處理](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/dispatch.rs#L90-L114)也區分服務請求與記錄失敗。若日後加入付費服務，記錄失敗不得重送已完成的操作。模型設定、授權與替代服務屬選用工具，維持在 Editor 外圍。

## 3. 驗證器能證明什麼

[Game::validate](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/play.rs#L67-L126)依玩法選擇驗證器。同一個「能玩」標記會掩蓋以下差異。

| Nova 路徑 | 能從原始碼推得的範圍 | 對 Pixel Room 的啟示 |
| --- | --- | --- |
| Story | 從入口遍歷選項，檢查場景可達、成功結局及分支 | M4-03 從事件入口檢查圖表結構。可達的節點未必在特定遊戲狀態下執行 |
| World | [格子搜尋](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/play.rs#L281-L303)用已訪問集合及步數界限。超過 60,000 個狀態也回 false | 若日後做有限狀態搜尋，分開回報「找到路徑」、「完整探索指定範圍仍無解」和「超出預算，結論未知」 |
| Battle | [Rules::compile](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/battle.rs#L196-L285)反覆呼叫 step，記錄前驅和技能，最多保留 180,000 個狀態。因敵人行動與玩家 HP 無關，合併其他條件相同的存活路徑時可保留較高 HP | 特化剪枝依賴玩法規則，低血觸發技能就可能破壞假設。M4／M5 先用明確的成功與拒絕操作序列，不在引擎內建通用求解器 |
| Script | [probe、Machine](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/program.rs#L79-L207)檢查首幀並注入輸入跑四步。QuickJS 設記憶體、堆疊與中斷條件，另限輸出量。[負向測試](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/program.rs#L276-L292)含無限迴圈與缺畫面 | 短跑僅證明可啟動。M4-05／07 對 typed IR 計數、限制待辦量，診斷回到原節點。保留 Rust executor，不引進 QuickJS 或照抄數字 |

[Orbital Defense 的 solution.json](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/examples/orbital-defense/solution.json)記有 2,338 個狀態與 11 次選擇。[戰鬥回歸](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/checks.rs#L317-L355)以預設規則重跑求得的路徑，另用 300 個種子比對轉移表和直接 step 的部分欄位與結局。範例資料和預設規則測試各有來源。RitaEngine 可沿用「重跑再比對」的做法，以實際 Play 和 Player 的事件、穩定 ID、變數、取消和存檔結果作判定。

## 4. 從重播取圖到發行證據

[review.rs](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/review.rs#L13-L95)先用戰鬥 lab 走技能序列，逐步記錄狀態，再將開局、換波、終局狀態送進離屏 Jian 視圖，以 1100×704 與 1600×900 取圖。結尾核對維度與規則，寫出腳本、PNG、replay.json、HTML，供人標記待檢、通過或返工。這條路徑沒有重播任意即時腳本的原生滑鼠事件。規則和維度核對也無法涵蓋所有相依資產。

RitaEngine 將這兩個工作分開。先讓同一組輸入走真實固定更新，找出首次狀態差異。畫面則綁到指定 tick 的渲染快照、幀號與附件世代。已有的 [M2-12 基準](validation/M2.md)和 [M3-07 預覽證據](validation/M3.md#m3-07-transform-gizmos)可供比較，現有離屏測試仍不足以證明 GPUI 原生事件或 Player 實機通過。

例如在 Editor 裡把 B 門的鎖取消後，以未存快照試玩成功。此時磁碟版本仍有鎖。若直接拿舊包的結果為新修改背書，報告會把兩套規則混在一起。M3-11／12 讓試玩記下實際快照，M3-14 的正式建置顯示所用的已存版本，M5-12 先核對兩者的邏輯內容摘要。沒有對應的包時，只保留試玩證據。

[匯出說明](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/docs/exports.md#L1-L23)、[打包分派](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/package.rs#L128-L194)及[portable::build](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/portable.rs#L89-L112)區分不同內容、平台和產物。以帶企劃的專案為例，非戰鬥原型在一般打包分支可選本機桌面或 Web，戰鬥則先核對目前規則與正式檔一致。另有獨立的小遊戲發布分支。portable 路徑會輸出 build.json，不能用單一範例推定所有玩法都有相同目標。[發布流程](https://github.com/ZSeven-W/op-nova/blob/90342a725aea5890f793c63165005cb1da15e919/src/publish.rs#L380-L431)在上傳前核對平台、建置編號、長度和摘要，避免同一包被重複送出。RitaEngine 採用可追溯的產物識別與部署前核對。建置、裝機、實測各自留證，首版不加入商店上傳或額外平台。

## 5. 決策邊界

- **採用**　工作有來源版本、作者操作走同一筆交易、可重播輸入、分層驗證、關鍵畫面與產物回執。原始碼落點和驗收見[開發計畫](roadmap.md#nova-plan)。
- **有需求再做**　外部客戶端需要時，用 MCP 包裝既有命令。確有生成任務時再做工具選擇和服務調度。有可定義且規模可控的離散規則時，再為該遊戲設計搜尋器。
- **維持既有方向**　Windows x64 GPUI Editor、可移植 Rust 核心與 Blueprint、獨立 Player、renderer 與平台 adapter 邊界。此研究不導入 Nova 程式碼或套件，也不變更 Alpha 的平台清單。
