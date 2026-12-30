# crates/rita_player/build.rs

Cargo 在 HOST 執行，讀 TARGET 決定內容。連到 [rita-cook](cook.md) 的 build-dependency，使用專案相對路徑，跨目標編譯無須執行目標程式。每個目標與建置組態使用各自的 OUT_DIR。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `main` | 將建置結果交給 rustc | Cargo 環境、RITA_COOK_COMPRESSION、Station 五份來源 | Result、RITA_COOK_TARGET、各後端 RITA_KEY_* | Cargo → env、backends、cook，採用 wgsl 回呼 | 缺省 rgba8。登記來源與設定變更，烘製所有後端。任一出錯時建置停止，舊快取留存；預期 Cargo 提供必要目錄 | 五個 desktop check、i686 bc1 建置 |
