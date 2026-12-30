# scripts/platform-inventory.ps1

用途：建立 M0-15 的 Windows 本機工具基線 JSON。頂層腳本沒有具名函式，不安裝 SDK、不連線遠端、不列舉憑證或手機內容。

入口為 `powershell -NoProfile -File scripts/platform-inventory.ps1`。輸入是標準 Windows 路徑、PATH、可選 ANDROID_HOME／ANDROID_SDK_ROOT 及已安裝 Rust／Visual Studio；輸出為 `logs/platforms/inventory-<timestamp>.json` 和路徑提示。檔案使用 schema_version=1 及 UTC 時戳。

流程：載入 dev-shell 的 x64 host／target → rustc -Vv／rustup targets（非零即失敗）→ Get-Command 找工具 → 檢查指定與預設 Android SDK 目錄下的 NDK／platform 版本 → CIM 讀 OS／GPU／driver → 記錄 MSVC／SDK 與 x86 linker 存在性 → 寫 JSON。工具只是路徑存在，不推定可正常建置；wsl.exe 存在不推定 Linux distro 已安裝。Java 版本須另外執行其版本命令確認。

呼叫者為開發者；呼叫對象是 dev-shell、Rust CLI、PowerShell 檔案／命令查詢、Get-CimInstance 與 JSON serializer。副作用限目前 process 環境及 workspace 下新增 log；系統資訊讀取被限制時會失敗，不能把空值寫成通過。這次受限 shell 的 CIM 存取被拒後，以允許系統查詢的執行環境重新完成，無變更 OS 權限設定。

驗證：實際執行後檢查 x64 host、已安裝 x64／i686 targets、MSVC／SDK 與 x86 linker；Android 沒找到的標準路徑與 PATH 工具標為未發現，不宣稱整台磁碟絕無其他安裝。Mac、Linux、行動裝置及最低支援 OS／GPU 需另有建置和實機證據，不由此腳本自動判定。
