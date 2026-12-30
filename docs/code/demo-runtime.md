# crates/rita_demo/src/runtime.rs

用途：由 host 執行緒獨佔 Bevy App，提供更新、輸入、相機快照與診斷。Orbit 保存 yaw／pitch、auto-orbit 開關、tick 數與載入速度；Runtime 保存 CoreRuntime、資產 handle 和背景載入計數。RoomActions 保存情境選擇、[移動約束](movement.md)的模式、互動次數、[相機設定](camera.md)與第一及第三人稱各自的角度。PreviousOrbit 保存活動鏡位上一次固定更新的角度。核心與平台的時間及事件 API 供兩個 host 共用，demo 只消費每個固定 tick 的 ActionInput。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `new` | 建立同執行緒 runtime、註冊 loader 與 schedules | 無 | Runtime | Default／測試 → try_new | 初始化失敗會 panic，host 以 try_new 傳回錯誤 | assets 測例、兩種 host |
| `update` | 推進時間，實例化成功才接收場景的 PixelProfile | elapsed Duration | 無 | host frame → AssetServer.load_state／SceneAsset.instantiate → CoreRuntime.advance → App.update → advance_orbit／asset schedules | 第一次取得場景時在 App 更新前建立子樹，清掉 pending handle 並印出診斷。為預設橘箱登記 LiftBlock 起點與未升起的高度，主檔失敗時用 placeholder。elapsed 限 100 ms，取得設定後更新 speed，尚未手動選擇時由 select_scenario 套用一次預設情境 | 固定 tick、關閉、視窗恢復 |
| `key` | 以 Bevy 實體鍵轉接相容呼叫者 | Bevy KeyCode、pressed | 無 | 相容呼叫者／測試 → CoreRuntime.key → InputPlugin 及 action 佇列 | 既有方法沿用共用按鍵映射，桌面 host 直接送 HostEvent | fixed_ticks_and_focus_release |
| `clear_input` | 送出失焦事件 | 無 | 無 | GPUI.sync_input_focus／set_mode、測試 → CoreRuntime.handle_event(FocusLost) | 核心清掉按住狀態和尚未消費的邊緣與位移，等待 FocusGained | fixed_ticks_and_focus_release |
| `drag` | 立即改變軌道姿態 | dx／dy 邏輯像素 | 無 | 相機檢查／測試 → apply_look → 清除 PreviousOrbit | 立即更新可見的 Orbit 姿態。桌面手勢從 HostEvent 進入固定更新的 Look | 螢幕投影方向及插值回歸測試 |
| `toggle_orbit` | 切換自動旋轉 | 無 | 無 | Space／按鈕 → Orbit.paused | 僅停自動旋轉；不是 M1 遊戲暫停，tick 及 UI 繼續 | UI 狀態列、Space |
| `default` | 建立 RoomActions 預設值 | 無 | RoomActions | build → init_resource → Camera.new | 情境尚未選擇，互動歸零，預設 XZ 移動，選擇環繞，設定第一及第三人稱的初始方向 | 五鏡位測試 |
| `angles` | 取得目前鏡位的角度 | Orbit 借用 | Vec2 | advance_orbit／camera／render_frame／status → 取對應角度 | 俯視與側視回傳零，三種旋轉鏡位分開保存 | rigs_isolate_look_input |
| `label` | 共用移動模式文字 | MovementMode | 靜態字串 | status／GPUI.render → 列舉對應 | 無配置，與按鈕 ID 共用 | 主機狀態及畫面 |
| `constraint` | 選定控制基底 | MovementMode | MovementConstraint | move_player → MovementPlane.new | 斜面法線為 Y+Z，右向為 X，固定參數必須有效。其他三種直接映射 | 移動模式切換測試 |
| `settings_loaded` | 分辨設定是否可用 | Runtime 唯讀借用 | bool | Player 結束報告 → Assets<RoomAsset>.get | 查詢啟動設定 handle，不等待或推進載入。未載入、失敗或已移除皆回傳 false，與場景主檔狀態獨立 | Player 重複啟停驗收 |
| `station_hierarchy_projects_after_single_step` | 檢查單步後的階層傳播、抽取與投影 | 站房根節點平移和旋轉、玩家升降、靴子局部矩陣 | 測試斷言 | cargo test → wait_for_scene／control_time／update／render_frame／camera | 單步後比較三層矩陣乘積和世界姿態，find 閉包依 ID 取靴子。核對正交、透視投影的可見範圍及反投影，切換後 tick 仍為 1 | cargo test -p rita_demo |
| `station_input_pause_step_and_resume` | 核對暫停時短按順序與失焦清除 | E 短按、D 持續、待送 C、焦點事件 | 測試斷言 | cargo test → handle_event／control_time／update／render_frame | 暫停期間保持原快照。單步核對三個輸入邊緣，失焦並恢復後前進三個 tick，互動仍一次且畫面不再變動 | cargo test -p rita_demo |
| `failed_scene_does_not_poison_next_world` | 驗證場景缺檔後關閉與重建 | 缺場景的 AlternateRooms 與正常磁碟來源 | 測試斷言 | cargo test → with_platform_services／wait_for_scene／update／render_frame／Runtime.new | any 閉包找缺檔診斷。替代場景可跑兩步，釋放後其棋盤格快照可讀。新世界有 229 個可見層物件，不沿用先前按鍵、時鐘或診斷 | cargo test -p rita_demo |
| `scenario` | 取得目前情境 | Runtime 借用 | Scenario | GPUI／cycle_scenario／測試 → RoomActions.scenario | 設定尚未就緒時預設 Classic，不改狀態 | assets 驗證及切換 |
| `select_scenario` | 套用幾何情境及鏡頭預設 | Scenario | 無 | update／GPUI／cycle_scenario → Camera.new／zoom_by | 切換抽取層、鏡位、投影、角度、自轉及倍率，清除插值端點。重選同一情境會重新取景。保留 ECS、玩家位置、互動、移動約束、除錯模式及時鐘 | 角色跟隨、全景與 GPU 測試 |
| `cycle_scenario` | 輪巡四情境 | Runtime 可變借用 | 無 | Player／GPUI 的 B → scenario／select_scenario | position 閉包在 Scenario.ALL 取得索引，末項接回首項，列舉值須全數收錄 | 循環測試及兩主機實測 |
| `station_geometry_fits_and_connects` | 核對站房幾何 | 載入後的全景與模型矩陣 | 測試斷言 | cargo test → wait_for_scene／select_scenario／render_frame | 檢查所有頂點進入 16:9 畫面。model 閉包依 ID 查坡道與標記，驗證接點、尺寸及深度順序，any 確認門體存在，並逐點檢查 Ramp 取景的走廊與門未被裁切 | x64／i686 |
| `pilot_parts_follow_and_survive_scenario_changes` | 核對角色、相機與情境切換 | 載入後的玩家、升降和右移 | 測試斷言 | cargo test → key／update／cycle_scenario／render_frame／control_camera | 逐一檢查 41 個角色零件和其餘物件。驗證循環後世界未重建，all 閉包核對第一人稱不抽取角色 | x64／i686 |
| `movement_mode` | 讀取控制模式 | Runtime 借用 | MovementMode | 主機／測試 → RoomActions | 回傳副本，尚未載入場景也可讀 | 預設 XZ 與 M 循環 |
| `set_movement_mode` | 立即更換控制 | MovementMode | 無 | GPUI 按鈕／cycle_movement → RoomActions | 只改設定，下一個固定 tick 開始套用，不改鏡頭、位置或互動 | 暫停與世界保留測試 |
| `cycle_movement` | 循環選擇移動設定 | Runtime 可變借用 | 無 | 桌面 M → movement_mode／set_movement_mode | position 閉包在 ALL 找目前模式，末項接回首項，清單需涵蓋所有變體 | 四種模式依序切換 |
| `player_position` | 取得玩家局部座標 | Runtime 借用 | Option<[f32; 3]> | GPUI.render、兩主機退出、測試 → find_entity／World.get | 未載入、已移除或缺少 Transform 時回傳 None | 觀察 XYZ 與驗證起點 |
| `move_player` | 將平移與升降合併至局部 Transform | 固定時鐘、ActionInput、Orbit、RoomActions、玩家查詢 | 無 | FixedUpdate 在 advance_orbit 後 → angles／constraint／direction | any 閉包查 H 按下邊緣，此步優先回起點。平時每秒移動 2.4 單位，E 依奇偶疊加 1.25 高度，未改變時略過寫入。無目標時不動作 | 單步、失焦、移動、GPU 讀回 |
| `movement_switches_keep_player_and_world` | 驗證四種約束和切鏡保留世界 | 已載入房間、固定 tick、方向和互動 | 測試斷言 | cargo test → key／update／control_camera／cycle_movement／render_frame | 檢查同一 ECS 實體、投影、局部位移、斜面距離、升降與 H 復位 | x64、WOW64 |
| `travel_waits_for_step_and_stops_on_focus_loss` | 驗證暫停、跨模式單步及失焦 | 玩家移動鍵、H、時間和焦點事件 | 測試斷言 | cargo test → control_time／update／clear_input／handle_event | 暫停不移動，單步依最新模式走一次，失焦後清掉移動與待處理的 H | x64、WOW64 |
| `lens` | 讀取鏡頭設定 | Runtime 借用 | Camera 副本 | UI／depth_range／測試 → World.resource | 無借用離開 World | 預覽顯示、命令回歸 |
| `control_camera` | 立即變更活動鏡位、投影、縮放、裁切或重設 | CameraCommand | 無 | GPUI／Player → Camera.new／zoom_by／set_clip | 修改 RoomActions.camera，換鏡重設鏡頭並清除跨鏡插值。同鏡重選不動。裁切預設保證近遠合法。保留原角度及世界 | 暫停切換、重設測試 |
| `depth_range` | 取得深度檢視的白、黑端點 | Runtime 借用 | 兩個距離 | render_frame／GPUI → lens | 跟隨鏡位為 0 到 8，其他 5 到 17，與裁切獨立 | 圖例與 GPU 像素 |
| `camera` | 抽取當前模擬視角的 owned view-projection | aspect | Mat4 | 相機驗證／測試 → camera_matrix | 依目前鏡位及投影取得右手矩陣，取樣最新角度，深度 [0,1] | 中心投影／有限矩陣、切換視角 |
| `status` | 取得診斷快照 | 無 | String | Editor／Player → Orbit、RoomActions、AssetServer.load_state、Time<Virtual> | 顯示 tick、活動鏡位的 yaw、orbit（離開環繞顯示 inactive）、資產、暫停與倍率、目前視角、Scenario.label、MovementMode.label、已執行的互動次數、安裝的場景物件數及診斷數 | UI 狀態列及兩種 host 結束 JSON |
| `default` | 提供 Default trait | 無 | Runtime | Default → new | 與 new 相同 | 建置／Clippy |
| `advance_orbit` | 每個固定 tick 消費輸入及自動旋轉 | Fixed／Virtual 時鐘、ActionInput、Orbit、PreviousOrbit、RoomActions | 無 | FixedUpdate → apply_look；讀取有序 action 邊緣 | then 閉包保留上次活動角度。Move 依固定步長旋轉，Look 累積位移直接套用。環繞才自動旋轉，第一及第三人稱分別限制 pitch，固定鏡位忽略旋轉；Interact 按下累計一次，交給同 tick 的 move_player 處理升降。SwitchView 從俯視返回環繞，其他鏡位進入俯視。保存活動姿態供插值，單步或切鏡直接顯示當前姿態 | focus、快速按放及暫停單步測試 |
| `fixed_ticks_and_focus_release` | 檢查固定更新、失焦與相機邊界 | 方向鍵按住、另一個排隊的按鍵、失焦及恢復、極端拖曳 | 測試斷言 | cargo test → select_scenario(Classic)／Runtime.key／update／clear_input → CoreRuntime.handle_event(FocusGained) | 驗證先轉動再停住，確認事件清除並檢查投影仍為有限值 | cargo test -p rita_demo |
| `horizontal_drag_tracks_cursor_in_screen_space` | 驗證向左／右拖曳時，近側場景在螢幕上的位移跟隨游標 | 四個起始 yaw × 正負 dx，固定 pitch | 測試通過／panic | cargo test → select_scenario(Classic)／Runtime.new／drag／camera → Mat4.project_point3 | 以實際投影比較位移方向及深度，並確認水平拖曳不改 pitch；不建立 GPU／GUI | cargo test --all-features；舊反向符號會失敗 |
| `try_new` | 組裝共享 Pixel Room | 無 | Result<Runtime> | Editor／資產驗證 → build(None) | 從此 crate 的 assets 目錄讀取可編輯房間。初始化錯誤交給呼叫端 | assets 測試、兩個 host 啟動 |
| `extract_objects` | 從 World 抽取場景快照 | World 唯讀借用 | Vec<RenderObject> | render_frame → try_query／scene.entity_id／GlobalTransform.to_matrix／[MeshInstance.render_object](cpu-assets.md) | 依 MeshInstance.layers 位元交集選出 Classic 的 1、站房的 2 和角色的 4，站房第一人稱只用 2。取 GlobalTransform，略過未登記物件，依 ID 排序。按值複製材質取樣與光照選項。共用的抽取方法以閉包傳遞 RGBA8 和選用的 BC1 全鏈 Arc，複製相同版本和尺寸；無 ECS 借用離開函式 | 父節點移動、刪除與 RecordingRenderer 測試 |
| `stage` | 建立獨立 RenderAssets | 同步讀取回呼、裝置貼圖上限 | 非同步 Result<RenderAssets> | RenderReload.prepare → serde_json、validate_profile、stage_render_assets | preset 閉包解析兩份 JSON，主檔與所有相依資料由同一來源讀取。失敗帶檔名，未動到現有設定 | 無效階數、貼圖與背景換版 |
| `install_render_assets` | 在幀邊界發布三份設定與材質 | RenderAssets、管線提交閉包 | Result<u64> | RenderReload.apply → SceneAsset.install_materials → commit | 初載尚未完成時拒絕。提交成功後替換 profiles 並清除初載診斷，保留相機、時間、當前風格及手動尺寸 | 過期拒絕、像素還原 |
| `sample_baseline` | 以絕對時間重播 Station，隔離自動旋轉與插值歷史 | 有限秒數，可為負 | 0～7 組號 | Metrics.begin_sample／visual_baseline_readback → select_scenario、Camera.new／zoom_by、world_mut | 120 秒循環，每 15 秒依序指定 profile、解析度、投影及軌道角度，重設 PreviousOrbit，不推進 tick | baseline_path_and_window 與逐幀讀回 |
| `cycle_profile` | 循環 Scene、Pixel Diorama、Retro Horror | Runtime | 無 | GPUI.key_down、Player.window_event → 更新索引 | 清除手動解析度，不改相機與時間 | pixel_profiles_readback |
| `profile_label` | 提供顯示名稱 | 當前索引 | 靜態字串 | GPUI.render／drop、Player.window_event → 固定表 | 唯讀，索引受 cycle_profile 限制 | 預設順序測試 |
| `pixel_size` | 決定 Pixel 尺寸 | host 啟動寬高 | 可見寬高 | 兩宿主、toggle_resolution → or_else 與 map 取設定尺寸 | 手動覆寫優先，其次 profile，最後啟動值。無 GPU 變更 | 兩種預設及恢復 |
| `toggle_resolution` | 手動切換解析度 | 啟動尺寸 | 無 | GPUI.key_down、Player.window_event → pixel_size | 只更新暫時覆寫，下次風格切換清除 | G 兩次還原 |
| `render_frame` | 產生預設 Pixel 快照 | 寬高比 | RenderFrame | 離屏量測與測試 → render_preview(Pixel) | 使用目前 profile 的 ramp，不改世界 | GPU 讀回 |
| `preview_lighting_is_local` | 驗證切換檢視只影響光照階梯 | 示範場景 | 測試斷言 | cargo test → wait_for_scene、render_frame、render_preview | 確認啟用陰影並檢查透視與近遠面，移除本地副本的 ramp 與 OutlineView 後比較整幀，確保切回可復原 | rita_demo 單測 |
| `render_viewport` | 依 host 計畫建立顯示快照 | 可見寬高比與 ViewportPlan | 含選用 grid 的 RenderFrame | Player.redraw／GPUI.update_frame → render_preview、lens、stabilize | 修改自有矩陣副本，正交 Pixel 保留補償資訊。其他模式沿用原矩陣 | viewport_snap_is_local、Station 實機 |
| `viewport_snap_is_local` | 驗證相機與模擬隔離 | Classic 及兩種預覽 | 測試斷言 | cargo test → wait_for_scene、control_camera、render_viewport、camera | 本地切換投影，比對原相機、物件、連續快照和 3D 旁路 | rita_demo 單測 |
| `render_preview` | 取得後端可接收的場景快照 | 正的寬高比與 PreviewMode | RenderFrame | render_viewport／render_frame → overstep_fraction → yaw／pitch 插值 → camera_matrix | 選用當前 profile，map 閉包只為一般著色 Pixel 複製 grading，按值複製相同的 shadow 設定，複製 lighting，grid 初始為 None。Scene 清空副本 ramp 並略過輪廓。Pixel 線寬非零才帶入鏡頭 clip、投影模式與設定。直接複製宿主設定的 DebugView。同鏡位角度插值後取樣，按 depth_range 將線性深度平面換算成亮度係數。以 extract_objects 補上世界矩陣、網格、材質、貼圖及版本 | GPU 讀回與尺寸回歸、切換視角測試 |
| `camera_commands_preserve_scene` | 暫停時切換五鏡位及調整鏡頭 | 已載入場景 | 測試斷言 | cargo test → control_time／control_camera／render_frame | 比較相機差異與物件不變，驗證重設和循環返回 | x64／i686 測試 |
| `rigs_isolate_look_input` | 確認鏡位姿態獨立 | 方向鍵按放 | 測試斷言 | cargo test → key／update／control_camera／camera | 跟隨鏡位旋轉，固定鏡位不動，切回各鏡位驗證姿態 | x64／i686 測試 |
| `cameras_follow_world_target` | 測試兩種跟隨鏡位 | 互動、根節點位移、刪除目標 | 測試斷言 | cargo test → key／update／camera／despawn_subtree | 比對平移前後的矩陣，刪除後回到有限的備用視圖 | x64／i686 測試 |
| `views_cycle_without_simulation` | 檢查檢視與模擬獨立 | 已載入的 Pixel Room | 測試斷言 | cargo test → wait_for_scene／cycle／render_frame | 不更新模擬，逐次核對三種除錯檢視再回到一般光照，物件與矩陣保持相同 | cargo test -p rita_demo |
| `room_submits_to_recording_backend` | 驗證遊戲相機與後端間的邊界 | 320×180、固定拖曳量 | 測試斷言 | cargo test → try_new／drag／render_frame → RecordingRenderer.render／last_frame | 等候場景後核對六個物件、共用幾何、UV、地板 mip 開關及其他材質預設值。移動根節點並刪一物件後，核對新矩陣、版本、五物件與後端保留的舊快照 | cargo test -p rita_demo |
| `with_platform_services` | 由 host 提供遊戲內容 | Arc<dyn PlatformServices> | Result<Runtime> | Player.run／headless 測試 → build(Some) | 啟動前要求具名讀取，失敗回報給 host | injected_room_source_drives_simulation、限時 Player |
| `build` | 組裝共用的 Pixel Room 與預設 PixelProfile | 可選 host 服務 | Result<Runtime> | try_new／with_platform_services → CoreRuntime.start → AssetCatalog.set_path／scene.spawn_entity → AssetCatalog.path → AssetServer.load | configure 閉包先選定預設來源，然後安裝 AssetPlugin、RoomLoader、SceneLoader、Orbit、RoomActions 及依序執行的 advance_orbit、move_player 固定更新系統。建立 ROOM_ROOT 場景根節點，初始檢視為 Shaded。透過 serde_json 解析內嵌 pixel-diorama.json 和 retro-horror.json，validate_profile 失敗時回錯。場景載入只更新第零份設定。解析 ROOM_GUID 與 SCENE_GUID 後以 AssetPath 請求情境設定檔及場景；Runtime 保留 handle，讀取錯誤進入 LoadState | 檔案驗證、替身速度、Player 載入狀態 |
| `capabilities` | PartialScene 宣告測試能力 | 服務借用 | Capabilities | Runtime.build → HostServices → PartialScene | 允許測試來源接受具名讀取 | missing_dependencies_use_diagnostic_materials |
| `read_asset` | 模擬部分檔案可用的來源 | 精確鍵 | AssetRead | Bevy reader → PartialScene 非同步區塊 | 供應速度和場景，測例選擇是否提供材質庫，PNG 回報缺檔 | 檢查替代資料與來源鍵 |
| `baseline_path_and_window` | 核對 30 秒暖機與半開的 120 秒時窗、單圈與整段重播 | 非零起始時間、八個切點和兩端界外值 | 測試斷言 | cargo test → wait_for_scene、settings_loaded、update、begin_sample、record、sample_baseline、render_frame | 最多等五秒取得設定，檢查相隔半圈矩陣不同、兩分鐘後相同、一般模式不改風格或分組 | rita_demo 單元測試 |
| `wait_for_scene` | 等候場景建立 | 可變 Runtime | 無 | 測試 → select_scenario／update | 固定 Classic 對照組，以零時間差驅動 App，避免等待 I/O 改變插值餘數，超過五秒會失敗 | 磁碟與注入來源測試 |
| `pixel_scene_loads_while_paused` | 核對真實磁碟匯入 | 展示資產目錄 | 測試斷言 | cargo test → try_new／control_time／wait_for_scene／find_entity | 比對安裝 235 個節點、抽取 6 個經典物件、共用網格、地板世界座標與 PNG 像素，確認 tick 仍為零 | x64／i686 demo |
| `missing_dependencies_use_diagnostic_materials` | 檢查缺材質庫及貼圖時的替代行為 | 兩種 PartialScene | 測試斷言 | cargo test → with_platform_services／wait_for_scene／find_entity | 確認 235 個節點及 6 個經典物件仍存在，錯誤含檔名且替代貼圖為棋盤格 | x64／i686 demo |
| `capabilities` | AlternateRooms 宣告測試能力 | &self | 可具名讀取 | build → HostServices → AlternateRooms | 提供給無視窗測試使用 | injected_room_source_drives_simulation |
| `read_asset` | 回傳替身房間 | 精確邏輯鍵 | AssetRead | Bevy reader → AlternateRooms 的 async 區塊 | 只有 ROOM_KEY 可讀，回傳速度 1.75 的 UTF-8 bytes，其餘鍵回 NotFound | injected_room_source_drives_simulation |
| `capabilities` | NoAssetService 宣告空能力 | &self | 預設 Capabilities | build → HostServices → NoAssetService | 安裝時回 Unsupported，預設讀取也可診斷 | missing_asset_capability_fails_before_game_start |
| `injected_room_source_drives_simulation` | 證明遊戲消費主機來源 | 速度 1.75 的替身及僅存在磁碟的 slow.room | 測試斷言 | cargo test → with_platform_services → update → Assets／Orbit | 先確認 ROOM_GUID 解析到 ROOM_KEY、場景實體與 ROOM_ROOT 可雙向查詢。暫停期間模擬套用 1.75，slow.room 載入 Failed，缺失的 pixel.scene 產生一個替代物件和診斷；最多等待五秒 | cargo test -p rita_demo |
| `missing_asset_capability_fails_before_game_start` | 檢查缺少能力的診斷 | 無服務替身 | 測試斷言 | cargo test → 預設 read_asset／with_platform_services | 檢查直接呼叫與初始化失敗均為 Unsupported | cargo test -p rita_demo |
| `camera_matrix` | 取得遊戲鏡位的視圖投影與深度平面 | World、角度、寬高比 | CameraView | camera／render_frame／測試 → find_entity／GlobalTransform.translation／Camera.sample | 跟隨鏡位以閉包查玩家世界變換，站房眼位加高 0.71，Classic 加高 1.85，第三人稱中心加高 0.3，缺少目標改用中心。Station 與 Ramp 各自指定環繞中心 | 父節點移動、目標刪除、插值測試 |
| `orbit_interpolation_freezes_and_steps_without_rewind` | 驗證顯示端取樣與暫停控制 | 半步餘數、暫停、兩倍速單步、恢復與拖曳 | 測試斷言 | cargo test → update／render_frame／camera／control_time／drag | 以相機矩陣核對半步姿態，確認 World 保留最新 yaw，單步與拖曳立即顯示 | x64／i686 demo 測試 |
| `apply_look` | 以向右／下為正的相對位移改變軌道角度 | Orbit、dx／dy | 無 | 立即 drag／advance_orbit → apply_look | yaw 減去 dx × 0.008，pitch 加上 dy × 0.008 並限制於 0.12～1.4 rad | 水平拖曳的螢幕投影及 Look 單步測試 |
| `room_actions_consume_quick_taps_once` | 驗證短按跨零 tick 後只觸發一次 | E、C 的快速按放，接三個固定 tick | 測試斷言 | cargo test → HostEvent::Key／update／render_frame | Interact 僅累加一次，正交俯視與原本 Orbit 矩陣不同，再按 C 復原視角，第二次 E 復原高度及整份快照 | cargo test -p rita_demo |
| `queued_look_applies_once_on_step` | 驗證左鍵拖曳與暫停單步 | 無左鍵的移動、左鍵按放及相對位移、兩次 Step | 測試斷言 | cargo test → select_scenario(Classic)／HostEvent／control_time／update → advance_orbit | 無左鍵的位移忽略。暫停保持原 yaw，第一步套用一次拖曳，第二步不重複 | cargo test -p rita_demo |

平台事件交給核心排隊。每個固定 tick 先由 FixedFirst 發布當次 ActionInput，再由 FixedUpdate 更新相機及互動。資產結果和相機快照在 host 更新後讀取。E 按互動計數的奇偶切換玩家高度，C 在 Orbit 與固定俯視之間切換。B 選擇情境，R 輪巡五鏡位，M 獨立切換移動約束。
