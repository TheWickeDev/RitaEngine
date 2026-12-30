# scripts/m2-comparison.ps1

Windows 視覺驗收的選用頂層腳本，沒有具名函式。由[操作指南](../demo-guide.md)在雙後端錄製成功後手動執行。

1. 以 Directory 選取 [visual_baseline_readback](m0-renderer.md) 產生的 vulkan.mp4。Encoder 預設為 PATH 的 ffmpeg.exe，需含 drawtext、xstack、libx264 和本機 Segoe UI Bold。
2. 分成四格，每格用兩次輸入分別擷取該組的 15 秒正交與 15 秒透視。concat 後最近鄰縮成 640×360，依序加註風格和解析度。xstack 以欄區分解析度、以列區分風格，第 360 幀更換投影標題。
3. 同步等候 FFmpeg 輸出 1328×888 的 H.264 comparison.mp4。原片僅讀，已有輸出時拒絕覆寫。缺檔、濾鏡或編碼失敗拋錯，失敗可能留下部分影片。驗收解碼 720 幀並抽查兩段標題與畫面。這份經縮放、再次編碼的影片只供瀏覽，像素驗收使用原始 RGBA 和 PNG。
