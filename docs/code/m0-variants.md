# tools/m0-lab/src/renderer/tests/variants.rs

rita-m0 的 GPU 整合測試。只在測試依賴使用 image 和 rita-cook，透過 rita_render、wgpu、pollster 讀回兩個 device 的輸出。需在 crate 目錄下執行，cargo test 已處理。最後釋放 renderer 及所有暫存資料。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `cooked_variants_readback` | 離線 shader 等價性與 BC1 真實取樣 | RITA_TEST_BACKEND、四份開發 WGSL、Station、合成 8×8 紅綠條紋 PNG | Result、能力 JSON、測試斷言 | ignored test → wgsl、new_with_assets、sample_baseline、texture、unpack、read_scene | from_fn 閉包組合 shader。capture 閉包設定目標並讀回 960×540，八組須與原版逐像素相等。壓縮開／關均驗兩個中心色，按裝置能力檢查 BC1 實際上傳次數。錯誤、中途逾時或不相符即失敗 | Windows Vulkan／DX12 及 WOW64 Vulkan |
