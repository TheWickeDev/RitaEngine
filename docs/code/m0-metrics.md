# tools/m0-lab/src/metrics.rs

本模組將實驗工具既有的 Metrics 名稱連到 [rita_demo::metrics](demo-metrics.md)。GPU 驗證及 GPUI 的 Preview 經由此入口保存採樣，獨立 Player 直接使用相同實作。輸入是具單位的樣本名稱與數值，輸出由呼叫者在結束時寫成 JSON。

此模組只有公開匯出，載入時不配置記憶體或開啟檔案。每個 host 持有自己的樣本，隨實例釋放。用 GPU 或 editor 命令確認報告中各項 count 與分位數；容量及非有限值處理見共用實作。
