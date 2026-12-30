# tools/m0-lab/src/renderer/tests/quality.rs

這是 rita-m0 的 GPU 整合測試，驗證 Station 同一個相機時間點的輸出。只需 gpu 功能；另開 editor 功能才寫 PNG，WOW64 的測試不依賴 GPUI。每次啟動建立獨立的 wgpu renderer，讀回幀資料後才前進，不參與效能基準。依賴 [viewport](viewport.md)、[renderer 測試共用工具](m0-renderer.md)、rita_demo、serde_json 和標準庫。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `verify_layout` | 核對完整合成與拾取對應 | 方向與倍率、plan、output、未放大和呈現像素 | 測試斷言 | station_display_quality → sample_axes、texel、pick_texel | map 閉包換算各邊，檢查不侵入安全區外、餘量分配、角落和中央拾取以及四側拒絕。逐像素以 all 閉包檢查每通道差至多 1，留邊以線性清除色的 sRGB 值驗證 | 七種離屏配置 |
| `compare_pose` | 比較同鏡位、同光柵大小的跨後端或 ABI 輸出 | 參考檔、色彩、深度與輪廓遮罩 | Result<JSON> | station_display_quality → fs.read、from_le_bytes、json! | 驗證檔案大小與有限深度。map 閉包算每像素最大色差，filter 統計可見輪廓不一致。超出任一逐幀預算、缺檔或非法深度回錯 | Vulkan x64 對 DX12 x64、Vulkan WOW64 |
| `station_display_quality` | 在相同的八組路徑上重播四個鏡位 | RITA_TEST_BACKEND，選用 RITA_QUALITY_DIR 與 RITA_QUALITY_REFERENCE | Result、可選 raw、JSON、PNG | ignored test → loaded_runtime、sample_baseline、render_viewport、submit、read_target、SafeArea.plan、verify_layout、compare_pose | 讀參考前以 is_some_and 確認 v1 報告含 32 鏡位和 224 次呈現，map 閉包轉路徑、選光柵、計算輪廓遮罩並讀相同組號參考。先無輪廓、再啟用，逐個替換實體輸出目標，確認沒有改動深度。以新目錄保存每個鏡位，失敗可能留部分資料。測試返回後釋放裝置及緩衝 | [M2-14 驗收](../validation/M2.md#第十四批-m2-14-桌面mobile-像素品質) |

檔名 `case-組號-四分之一圈序號.bin`，依序為補邊後光柵的 RGBA8、Depth32Float 小端序及一個 byte 的輪廓遮罩，合計每像素九個 bytes。遮罩由啟用與停用輪廓後的最終色彩是否不同產生，代表畫面可見變化。quality.json 在所有 224 個輸出成功後才寫入，包含 adapter、ABI、配置矩形與各鏡位差異。
