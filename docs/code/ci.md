# .github/workflows/ci.yml

用途：在 main push、pull request 或手動觸發時檢查五個桌面目標。YAML 為宣告式工作流，沒有自有函式；內容讀取權限僅限 repository contents: read。

流程：checkout 指定 revision → rustup 讀取 repository toolchain → cargo fmt → cargo clippy → env-check → 全 workspace 的 all-features 測試、[桌面驗收腳本](verify-desktop.md) 的 x64 test與逐函式文件覆蓋檢查。任一步非零就使 job 失敗。一般 hosted runner 不假設具備真實 GPU 或互動式桌面，GPU／GPUI 執行驗收以本機紀錄補足。

windows-x86-player 安裝 i686 標準庫，載入 dev-shell x86 後執行 verify-desktop.py 的 WOW64 test，再執行 M0 相容入口的 build／test／Clippy。這不涵蓋原生 32-bit OS。

desktop-native 各自使用 ubuntu-latest、macos-15、macos-15-intel，對應 Linux x64、Apple Silicon、Intel Mac。執行 rustup show 與 Python 3 的 test 模式，保留預設原生依賴，避免引入 Windows GPUI 工作區。矩陣 fail-fast 關閉，各 job 獨立報告。Runner 標籤依 [GitHub 公開規格](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)，若映像或主機架構改變需重新核對。本機結果見 [M1 第十四批](../validation/M1.md#第十四批桌面跨目標建置與測試)，遠端執行另計。

輸入為 repository commit、Cargo.lock、rust-toolchain.toml 及各套件宣告；輸出是 GitHub Actions job log。沒有部署、發布或寄送訊息。新增 runtime 功能時增加相關測試；工具版本變動需重新完成本機 native 驗證。此說明以最終 workflow 中實際步驟為準。
