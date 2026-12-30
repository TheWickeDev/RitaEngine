# tools/m0-lab/src/runtime.rs

此模組保留實驗工具既有的 Runtime 與 Orbit 匯入路徑。編譯器將型別解析至 [rita_demo::runtime](demo-runtime.md)。Editor、GPU 驗證及載入器測試共用相同模擬。模組沒有自行建立 World 或註冊系統。

入口是兩個公開型別；呼叫者建立 Runtime 時取得核心與資產 handle 的所有權，啟動錯誤由 try_new 傳回，關閉時由該實例釋放資源。可用 rita-m0 的 assets 測試驗證經此路徑建立的世界能載入房間。
