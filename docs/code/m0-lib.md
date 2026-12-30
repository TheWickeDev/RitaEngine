# tools/m0-lab/src/lib.rs

用途：宣告 M0 驗證套件的模組邊界，沒有具名函式。always-on 模組是 assets、runtime、metrics；gpu feature 加入 renderer；player 加入 winit standalone；editor 在 Windows 加入 GPUI editor。desktop 是相容 umbrella，同時啟用 player／editor。

輸入是 Cargo feature 選擇，輸出是供 CLI 與測試使用的 Rust 模組。core-only 與 `--no-default-features --features player` 均不編譯 GPUI；player 帶入 winit，editor 帶入 GPUI／image，兩者各自包含 gpu。遊戲 Player 建置不要使用 desktop／all-features，後者是既有 Windows x64 啟動器路徑。實際視窗只由 CLI 選中的一個 host 啟動。

呼叫關係由 main.rs 進入各模式；所有權與完整流程見本目錄 README。模擬、載入器、GPU 及原生 Player 已委派給 M1 crates，測試與 GPUI 預覽入口留在此工具。驗證用 default cargo test、all-features build／Clippy 及實機視窗測試。
