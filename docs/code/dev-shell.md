# scripts/dev-shell.ps1

用途：以 dot-source 啟用本機 Rust x64 host／MSVC 開發環境。入口為 `. .\scripts\dev-shell.ps1`，沒有具名函式。`TargetArch` 接受 x64（預設）或 x86；輸入另含 Windows 的 ProgramFiles、USERPROFILE、可選 CARGO_HOME 與現有 PATH；輸出是目前 PowerShell process 的環境變數和一行成功訊息。

流程：確認 Windows → 找到 vswhere → 查詢有 C++ 工具的 Visual Studio → 匯入 DevShell → 以 `-host_arch=x64` 及所選 `-arch` 設定 compiler／linker／lib 路徑 → 補入 Cargo、GitHub CLI、CMake、Ninja 路徑。只修改目前 shell，沒有修改系統永久 PATH。x86 交叉編譯仍使用 x64 Rust 工具，並需要另外安裝 `i686-pc-windows-msvc` 標準庫。

呼叫者是開發者、啟動器、platform-inventory 與 x86 CI；呼叫對象為 vswhere、Import-Module、Enter-VsDevShell。缺少安裝或查詢失敗即中止。驗證方式為 x64 原型建置及 x86 Player build／test／Clippy；用 PE machine 驗證輸出確實為指定架構。CI 的 core job 使用預裝環境，x86 job 呼叫本腳本。
