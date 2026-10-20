# RitaEngine

以完整 3D 世界為基礎、專注高品質像素風格的遊戲引擎。

技術方向：**Rust + Bevy Modular Core + Custom wgpu Pixel Renderer + GPUI Editor + Rust Native Blueprint**。

目前已建立開發工具與環境驗證 workspace；正式引擎功能依實作計畫逐步建立。核心明確納入 `bevy_time` 與 `bevy_input`。

## 產品目標

- 同一個 3D 場景支援自由旋轉，以及俯視、側視、2D 平面玩法、第一人稱與第三人稱模式。
- 以 Top-Down／Side 2.5D 為主要創作流程，同時維持完整的空間、深度與遮擋關係。
- 提供低解析度 3D 渲染、可控制的像素穩定性、風格化光影、輪廓與調色。
- 透過 GPUI 編輯場景、資產、元件屬性與 Blueprint。
- 讓 Rust 開發者註冊可視化節點，讓內容創作者以型別化圖表組合遊戲行為。

t3ssel8r 與《SIGNALIS》是視覺方向參考；RitaEngine 的實作以自己的渲染規格與測試場景驗收。

## 文件

| 文件 | 內容 |
| --- | --- |
| [架構設計](docs/architecture.md) | 模組責任、執行流程、攝影機、渲染器、GPUI 整合、Blueprint 與資產契約 |
| [分階段實作計畫](docs/roadmap.md) | 技術驗證、階段依賴、交付物、驗收條件及第一個可玩範例 |
| [開發環境](docs/development.md) | 已安裝工具、PowerShell 開發環境、驗證命令與 GitHub 設定 |

## 開始開發

```powershell
. .\scripts\dev-shell.ps1
cargo run --locked -p rita-env-check
```

驗證 wgpu GPU 初始化與 GPUI 依賴建置：

```powershell
cargo run --locked -p rita-env-check --all-features
```

此驗證程式不包含遊戲視窗或 GPUI viewport 整合。

## 第一個里程碑

先完成 Windows 上的技術驗證：Bevy 模組能獨立驅動世界更新、wgpu 能畫出可旋轉的低解析度 3D 房間、GPUI 的 viewport 路徑有實測結果。通過後再擴充編輯器與 Blueprint。

設計基準日：2026-10-20。開發環境更新：2026-10-21。
