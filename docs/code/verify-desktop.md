# scripts/verify-desktop.py

M1-16 的本機及 CI 共用入口。使用 Python 3 標準庫、rust-toolchain.toml 指定的 rustc、Cargo.lock 和安裝好的桌面 target。從專案根目錄執行 `python scripts/verify-desktop.py TARGET MODE`。目標名稱見[平台矩陣](../platforms.md)，建置前載入對應 linker 環境，避免另設 CARGO_BUILD_TARGET。原生模式沿用 Cargo 預設 target，交叉模式明確傳入 --target。可用 CARGO_NET_OFFLINE=true 重用完整快取。

| 模式 | 可證明範圍 |
| --- | --- |
| check | 六個 runtime crates 的 cargo check --all-targets，含測試程式編譯檢查 |
| lib | 六個 crates 的 cargo build --lib，產出目標 rlib，尚未連結 Player |
| build | cargo build -p rita_player，需目標的 linker 與系統函式庫 |
| test | 原生或 Windows x64 主機執行 i686。先建置 Player，測六個 crates，再用 cargo run 核對 --help，不開視窗 |

四種模式都先以 cargo tree 檢查目標正常依賴，忽略 dev 與 build edges。Windows → macOS ARM64 的 check／lib 額外選用 rita_core/portable-check，讓 blake3 使用純 Rust。這只改變交叉編譯配置，原生 runner 不帶此選項。檢查以 stdout、stderr 和退出碼記錄，產物保留在 Cargo target，失敗須重新執行，不會切換至其他 target。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `run` | 執行受控命令並印出參數 | argv、capture | UTF-8 字串或 None | main／check_tree → subprocess.run | 固定工作目錄，未經 shell 轉譯，子程序失敗立即拋錯，保留 stderr | 逐目標 log、缺少編譯器的失敗紀錄 |
| `check_tree` | 檢查套件與後端界線 | target、套件 | 成功無回傳 | main → run → cargo tree | 獨立 Player 的 normal 依賴拒絕 image 與 rita-cook，允許建置端使用。四個共用包拒絕 GPU、視窗與 Player，五個包都拒絕 GPUI、Editor 與工具。比對唯一 wgpu 版本列的完整 feature 集合，差異非零退出 | 五個目標各查五份正常依賴樹 |
| `main` | 決定驗收層級 | CLI 目標及模式 | PASS 或非零退出 | Python 入口 → argparse、run、check_tree、cargo | 由 rustc -vV 判定 host，拒絕不相容的 test。檢查、建置、測試依序等待，test 另核對 CLI 後端清單 | Windows test、三個交叉 check／lib、拒絕跨 OS test |
