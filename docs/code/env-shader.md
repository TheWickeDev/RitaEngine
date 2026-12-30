# tools/env-check/src/check.wgsl

用途：空 compute shader，提供最小 WGSL 與 GPU pipeline 相容性驗證。由 env-check 的 check_gpu 透過 include_str 嵌入，沒有外部檔案查找或資源 binding。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `main` | workgroup_size(1) 的空 compute 入口 | 無 | 無 | check_gpu 建立 pipeline 時指定 entry point；未 dispatch | 無寫入；語法／pipeline 錯誤進入 validation scope | env-check --all-features |

這個 shader 不產生圖像，也不驗證 GPU command submission；M0 的 room shader 與 renderer 才提供畫面驗收。
