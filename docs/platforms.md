# RitaEngine 跨平台與主機移植計畫

更新：2026-12-27。這是開發目標與驗收規格，並非已支援平台清單。Windows 架構分為 **x64（64 位元）與 x86（32 位元）**；其他遊戲目標為 macOS、Linux、iOS、Android，主機保留後續移植路線。M0 已有 Windows x64 與 x86 Player 的 WOW64／Vulkan 最小驗證；[x86 報告](validation/M0-windows-x86.md) 列出 DX12 失敗及未實測範圍。M1 所有未完成項目暫緩，含 M1-15 及 M1-16 剩餘工作。[M2-12](validation/M2.md) 限 Windows x64 本機，已錄製 Vulkan／DX12 畫面，Vulkan 視窗效能未達預算。[M2-13](validation/M2.md#第十三批-m2-13-backend-與-capability) 已驗證 Windows x64 雙後端能力協商與呈現世代，五個桌面目標通過編譯檢查。[M2-14](validation/M2.md#第十四批-m2-14-桌面mobile-像素品質) 完成本機像素比對與行動安全區模擬，其他平台未取得實機畫面。M1-16 的桌面交叉建置與實測層級見[第十四批](validation/M1.md#第十四批桌面跨目標建置與測試)。

[M3-01 Editor Shell](validation/M3.md) 已在 Windows x64 以 GPUI 0.2.2 開窗，離屏場景通過 Vulkan／DX12，實測倍率 100%。其他平台沒有 Editor 支援宣告。五個桌面 Player 的依賴樹與編譯檢查仍獨立執行。

## 1. 產品範圍與交付順序

跨平台指 **同一個引擎可製作並輸出多平台遊戲**。採用 **Windows x64 GPUI Editor + 可獨立打包的跨平台 Player**。Editor 製作的 scene、assets、Blueprint 共用版本化格式；遊戲輸出不依賴 GPUI，也不包含 editor 面板或開發期檔案監看。把完整 Editor 搬到其他 OS 不是本次必要目標。

- **M0～M6 必要製作工具**：Windows x64 Editor，選擇遊戲目標平台、管理建置 profile、觸發本機或適當建置主機的工作並接收結果。
- **M0～M6 必要遊戲輸出**：Windows x64／x86、macOS Apple Silicon／Intel、Linux x86_64、iOS ARM64、Android ARM64 的 Player。手機使用 runtime HUD／觸控操作；各平台共用遊戲核心。
- **架構擴充範圍**：Linux ARM64、Windows ARM64、Android ARMv7 等額外 ABI。新增 ABI 需有獨立的依賴與實機矩陣，不由 OS 名稱自動推定。
- **預留主機移植**：PlayStation、Xbox、Nintendo Switch；M1～M6 必須有可替換邊界與桌面替身驗證，實際主機 port 另走 C0～C3，不要求在 M6 前發布主機遊戲。主機世代於取得平台資料後決定，Switch 後繼機也要另列 target。

先穩定 Windows x64 遊戲輸出，再推進 macOS／Linux Player；Windows x86 相容性調查與 iOS／Android 最小 host 提早進行，不等到功能全部完成才發現依賴障礙。M6 可先交付標示明確的平台候選包；所有必要 Player 仍未通過時，不宣稱完成整體跨平台 Alpha。缺乏 Mac、手機或 SDK 時，保留「待實機驗證」及所需資源，不以模擬器或交叉編譯取代完成證據。

## 2. 平台矩陣

下列 backend 是計畫中的首選，不是硬體保證。最低 OS、SDK、driver、API level 與最低 GPU 由 M0 擴充驗證鎖定，取 Rust、所有原生依賴及產品需求的交集；不可直接拿 Rust 的最低版本當 RitaEngine 最低需求。

| 平台／架構 | Rust target | Editor | Player | Renderer 首選／候選 | 目前狀態 |
| --- | --- | --- | --- | --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc` | 必要 | 必要 | Vulkan；DX12 替代 | M2-13～14 Vulkan／DX12 裝置、視窗與像素比對通過；M1 開發 Player 與驗收範圍見 [M1](validation/M1.md) |
| Windows x86 | `i686-pc-windows-msvc` | 不列本次範圍 | 必要相容性目標 | Vulkan 已跑最小鏈；DX12 保留失敗項 | WOW64 Vulkan 通過 M2-14 畫質與記憶體短測，x86-60 幀間隔 p95 超標。DX12 仍報 0x80070057，原生 32-bit OS 待測 |
| macOS Apple Silicon | `aarch64-apple-darwin` | 不列本次範圍 | 必要 | Metal | Windows 交叉 check／rlib 通過，使用 portable-check；預設組態、連結和實機待驗 |
| macOS Intel | `x86_64-apple-darwin` | 不列本次範圍 | 必要 | Metal | Windows 交叉 check／rlib 通過，待 Intel Mac 連結與測試；不能用 ARM 上的轉譯代替全部驗收 |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | 不列本次範圍 | 必要 | Vulkan；Wayland 與 X11 各自驗證 | Windows 交叉 check／rlib 通過，待 Linux 連結與測試 |
| iOS ARM64 | `aarch64-apple-ios` | 不列首版 | 必要 | Metal | renderer 的 Metal 功能已交叉 check／rlib，待 Apple host、SDK 與實機驗證 |
| Android ARM64 | `aarch64-linux-android` | 不列首版 | 必要 | Vulkan；GLES 僅為需另驗證的降級候選 | renderer 的 Vulkan 功能已交叉 check／rlib，待 NDK／Activity／實機驗證 |
| Linux ARM64 等額外 ABI | 例如 `aarch64-unknown-linux-gnu` | 後續評估 | 後續評估 | 依實機能力 | 擴充目標 |
| PlayStation／Xbox／Switch | 不預填未驗證的 Rust target | 沿用桌面製作工具 | C0～C3 移植 | 授權 SDK 後評估原生 backend 或可用 wgpu port | 僅保留接口，未取得／驗證 SDK |

iOS Simulator 的 `aarch64-apple-ios-sim`、Intel Simulator 的 `x86_64-apple-ios`，及 Android 的 `x86_64-linux-android` 用於測試工作線；它們不是 ARM64 實機發行包。Rust 官方列出這些目標與 iOS SDK 需求，Android ABI 亦需對應 NDK 的 ABI。[Rust 平台表](https://doc.rust-lang.org/rustc/platform-support.html)、[Rust iOS](https://doc.rust-lang.org/rustc/platform-support/apple-ios.html)、[Android ABI](https://developer.android.com/ndk/guides/abis)。

### Windows x86 的獨立門檻

1. 由 x64 開發主機交叉建置 i686，分別驗證 Bevy core、renderer、音訊／物理及套件依賴；記錄實際阻礙的 crate／符號／driver。GPUI 不得成為 x86 Player 的依賴。
2. 區分「32-bit 程式在 64-bit Windows 上運行」與「32-bit Windows OS 支援」；後者仍是相容性工作線的一部分，需有對應 OS、GPU driver 與乾淨環境驗收，不能只測 WOW64 就宣稱完成。
3. 記憶體／檔案尺寸採 checked conversion；持久資料和 Blueprint 不使用 `usize` 作跨平台整數。建立低記憶體資產 profile，預算由可用位址空間實測決定。
4. 若現行依賴鏈無法通過，保留阻塞項，評估隔離相容 backend 或依賴版本線，不能悄悄刪除 x86 或宣稱 wgpu 必然可用。x86 不要求編輯器移植，建置由 x64 host 完成。

Rust 團隊已公告 **自 1.100.0 起** i686 Windows 將不再提供原生 host tools，但仍提供 target 標準庫，建議由 64-bit host 交叉編譯。專案現在固定的 1.99.1 不因本次文件變更而升級。[Rust 官方公告](https://blog.rust-lang.org/2026/10/02/demoting-i686-windows-targets-to-std-only/)

## 3. 依賴現況與需要移除的 Windows 假設

| 現況 | 計畫中的改動 | 完成門檻 |
| --- | --- | --- |
| renderer 按 target 啟用 Windows Vulkan／DX12、Linux／Android Vulkan、macOS／iOS Metal | 行動 host 及 SDK 待驗證 | 每個 target 的 shader／depth／surface 實測 |
| M0 已拆 player／editor features，desktop 保留相容集合 | x86 Player 的 active dependency tree 已確認無 GPUI；其他平台按對應 host 驗證 | Player 無 GPUI；Windows Editor 保有 viewport |
| 固定 GPUI 0.2.2 的 platform 實作涵蓋桌面，沒有 iOS／Android host | GPUI 僅進桌面 Editor；mobile host 驅動相同 Bevy runtime 與 wgpu renderer | mobile Player dependency tree 無 GPUI |
| M0 loader 指向 repository 資產路徑，runner 使用桌面視窗假設 | 可注入 AssetReader／Storage、bundle reader 與平台生命週期 | 離開 repository／沙箱安裝後仍能載入和存檔 |
| `Start-RitaEngine.cmd`、dev-shell、CI 目前為 Windows 工作流 | 保留 Windows Editor 入口，增加 macOS／Linux 建置腳本、原生 CI 與 mobile packaging | 目標遊戲可安裝執行；不要求移植 Editor 啟動器 |
| 已檢查四附件格式與 limits，按能力開啟 timestamps，記錄 BC／ETC2／ASTC | 依設備實測格式、壓縮與降級 | Windows x64 已實測停用時間戳，原生缺少查詢能力的設備待測 |

以上 GPUI 結論來自固定 0.2.2 的 `src/platform.rs` 與 Cargo features；不能把上游 `main` 或第三方 mobile fork 當成已鎖定版本的能力。[固定版本原始碼](https://docs.rs/crate/gpui/0.2.2/source/src/platform.rs)、[固定版本 features](https://docs.rs/crate/gpui/0.2.2/features)。wgpu 提供 Vulkan／Metal／DX12／GLES 等路徑，但 RitaEngine 每個 backend 的呈現、格式及性能仍需自行驗證。[wgpu 官方介紹](https://wgpu.rs/)

## 4. 架構邊界與資料流

下圖是目標架構。M1 已有可獨立建置的桌面 Player、core、platform 事件、render 契約、wgpu 實作及 demo。桌面服務目前提供具名唯讀資產存取，遊戲可查詢 Capabilities.read_assets。Windows Player 已接入可選 Storage，單槽 1 MiB。在 x64 及 WOW64 以暫存目錄驗證，見[第十三批](validation/M1.md#第十三批可攜資料與儲存)。其他平台可寫服務、Blueprint、行動與主機 adapter 仍待實作。現有程式與函式見 [程式文件索引](code/README.md)。

```mermaid
flowchart TD
    Editor["GPUI Editor：Windows x64"] --> Runtime["rita_core + rita_blueprint"]
    Desktop["Desktop Player host"] --> Runtime
    Mobile["iOS / Android host"] --> Runtime
    Console["未來主機 host：獨立私有 adapter"] -.-> Runtime
    Services["rita_platform：服務契約與 capability"] --> Runtime
    Runtime --> Frame["rita_render：RenderFrame / PixelProfile / renderer contract"]
    Frame --> Wgpu["rita_render_wgpu：DX12 / Vulkan / Metal"]
    Frame -.-> Native["未來主機原生 renderer"]
    Wgpu --> Output["平台 surface 或桌面 viewport bridge"]
    Native -.-> ConsoleSurface["主機呈現"]
```

| 邊界 | 必須保持的契約 |
| --- | --- |
| `rita_core` | Bevy App、世界、固定 tick、CPU 資產與遊戲狀態；不依賴 GPUI／wgpu／平台 SDK；只接收通用 input、life-cycle 事件與注入的服務 |
| `rita_platform` | 通用服務 traits／事件／能力資料，不含 OS SDK 實作；host adapters 實作它；平台原生 handle 不放進 scene／Blueprint |
| `rita_render` | 抽取資料、PixelProfile、opaque engine IDs、renderer 及輸出契約；公開接口不暴露 wgpu device／texture，也不依賴 GPUI |
| `rita_render_wgpu` | 已選定的主要 renderer 實作；擁有 device、shader、GPU cache、格式與同步。主機 backend 可替換這一層，不需重寫遊戲世界 |
| `rita_player`／平台 host | 各 target 的啟動、視窗／Activity、主執行緒規則與 surface；桌面、mobile、主機各自接合 event loop，不強迫共用桌面 main |
| `rita_editor` | GPUI、import、authoring、viewport bridge；不作為 Player 或 mobile 的必備依賴 |
| `rita_blueprint`／`rita_demo` | 原生節點＋typed IR、遊戲內容；透過服務接口，不在每個節點散布 OS 分支 |

只抽出現在需要的 renderer／surface／資產契約，不在 M1 重做整套通用 GPU API。主機尚未有實作時，用第二個 headless／recording backend 驗證 RenderFrame 不洩漏 wgpu 型別；這證明替換邊界，不代表已證明主機 GPU 可用。

### 平台服務、資產與時間

- **生命週期**：Created → Running ↔ Suspended → Stopping；surface Available／Unavailable 是獨立狀態。暫停後清空 held／pending input，記錄時間基準；恢復時不追趕背景期間數千個 tick。Android surface 銷毀時釋放其引用，重建後遞增 generation，拒收舊 readback。
- **輸入**：鍵鼠、gamepad、觸控、手勢都映射到 Move／Look／Interact 等 actions。定義 deadzone、裝置斷接、touch pointer ID／cancel、safe area、方向改變、軟鍵盤和返回操作；遊戲不假設永遠有實體鍵盤。
- **儲存**：資產是只讀來源，save／settings 是平台可寫儲存服務；支援 sandbox、bundle、非同步完成、容量不足及使用者切換。PC 的任意絕對路徑不進發行包；大小寫敏感檔名和 Unicode 路徑需要測例。
- **資源**：MemoryPressure、thermal／power hints 與音訊 interruption 映射為通用事件。task concurrency 依設備能力限制，不直接沿用桌面 24 threads。
- **GPU**：每次 surface 重建記錄 generation；支援 feature／limit negotiation。GPU timestamps、特定 texture compression／storage format 為可選能力；保留 RGBA8 等可驗證基準，不以 flag 開啟就宣稱支援。
- **資產建置**：來源 GUID 共用，cooked cache key 包含 schema／target／renderer／compression／content hash。runtime 不依賴 shader 或 mesh 的桌面 importer；native 主機可能需要不同 shader compiler／binary 資產。

## 5. 各階段工作對照

完整逐項驗收以 [roadmap.md](roadmap.md) 的固定 ID 為準；新增工作使用追加編號，現有 106 個 ID 不重新編排。

| 階段 | 新增必要工作 | 關卡 |
| --- | --- | --- |
| M0 | M0-12～15：平台範圍、桌面／x86／mobile feasibility、工具與設備矩陣 | 本文件完成；其他平台 spike 仍待實作，既有 Windows M0 證據保留 |
| M1 | M1-13～16：平台與 renderer 邊界、portable data、mobile host、跨 target CI | core／Player 不帶 GPUI；桌面可啟動；mobile 可 suspend／resume |
| M2 | M2-13～15：backend capability、桌面／mobile 畫面與性能、cooked shader／texture | Metal／Vulkan／DX12 的同場景與降級行為有證據 |
| M3 | M3-13～15：Windows Editor 的平台匯出介面、TargetProfile、建置主機／裝置部署 | 同專案可選不同遊戲 target，mobile preview 真實運作 |
| M4 | M4-14～15：節點 capability／非同步服務、跨 ABI 語意 | unsupported node 可診斷，IR 不依賴指標寬度或即時載入 native code |
| M5 | M5-13～16：桌面／mobile packaging、輸入／儲存／音訊、主機 adapter contract | 同份內容可在所有必要 Player 完成玩法並存讀檔 |
| M6 | M6-11～14：各平台資格、mobile 壓力測試、x86 驗收、主機替換邊界 | 必要矩陣通過才完成跨平台 Alpha；主機只驗收準備度 |

## 6. 工具、建置、打包與 CI

| 工作線 | 開發／建置環境規劃 | 產物與驗證 |
| --- | --- | --- |
| Windows x64／x86 | x64 Windows、MSVC／SDK、Rust x64 host；x86 target 與相依 native libs | 分架構 exe／資產／notices；x86 實際執行及記憶體測試 |
| macOS | Mac 建置主機、相容 Xcode／Apple SDK、Rust ARM64／x64 targets | 分架構遊戲 `.app`，需要時合成 universal；簽章／公證及乾淨機測試 |
| Linux | 鎖定 distro／glibc 基線、C/C++ linker、字型／Wayland／X11 相關系統套件 | 可搬移 bundle；相依稽核、Wayland 與 X11 會話驗收 |
| iOS | Mac＋Xcode／iOS SDK、實體裝置、對應簽章設定；薄原生 host 視需要使用 Swift／Objective-C | Rust library＋app bundle／archive；Simulator 與實機分開，驗證安裝、背景恢復及儲存 |
| Android | Android SDK／NDK／JDK／Gradle、adb；Rust ABI targets；Activity glue 視需要用 Kotlin／Java／C++ | 測試 APK、發行 AAB；ARM64 實機優先，NativeActivity／GameActivity 二擇一後固定 |
| 主機 | C0 通過後取得對應 SDK、工具鏈、測試硬體與建置機 | 私有 adapter workspace；平台封裝與認證結果獨立保存 |

Apple 建置 host 和 SDK 依官方 Xcode 支援矩陣選定，不把 Windows `rustup target add` 視為完整 iOS 建置環境。[Apple Xcode 支援](https://developer.apple.com/support/xcode/)、[Rust iOS requirements](https://doc.rust-lang.org/rustc/platform-support/apple-ios.html)。Android target 必須配合 NDK linker／ABI。[Rust Android](https://doc.rust-lang.org/rustc/platform-support/android.html)

CI 分為四層，均記錄 commit、lockfile、target、OS／SDK 和 profile：

1. **每次提交**：Windows／macOS／Linux 上的 core、資料格式及 Blueprint 測試；格式、Clippy、所有自有 script／function 文件覆蓋。GPUI Editor 只在 Windows job；各 Player target 只選適用 features，不能把 desktop GPUI 的 `--all-features` 強加 mobile。
2. **編譯與封裝**：逐 ABI build／link／package；Windows x86 cross-build，iOS 用 macOS runner，Android 用鎖定 NDK。build 成功標示為「可建置」，未裝機則不升級狀態。
3. **實機回歸**：固定 GPU／driver 的桌面 Player、至少指定一組 iPhone／iPad 與 Android 設備；觸控、gamepad、背景、surface 重建、遊戲文字輸入、音訊及存檔；Editor 互動仍在 Windows 驗收。
4. **發行／主機**：簽章憑證由 CI secrets 或平台金鑰管理；有權限的私有 runner 才處理主機 SDK。一般 workspace／CI 不解析、下載或連結未授權 private adapter。

Windows Editor 負責發出版本化 build request（commit／內容 hash、target、profile）並收取 artifact／diagnostics。Apple 工作由 Mac builder 執行，Linux 由鎖定環境的 builder 執行；第一版可用 CI／明確的建置工作，不先製作通用分散式建置系統。**從 Windows 選擇匯出，不代表 Windows 本機能完成所有平台的 linker、簽章和裝機步驟。**

### 建置回執與重播證據規劃

依[架構第 9.6 節](architecture.md#nova-contracts)及[跨階段驗收](roadmap.md#nova-plan)逐步導入。保留既有平台與建置主機分工。

| 交接 | 輸出與核對 | 必測失敗 |
| --- | --- | --- |
| M3-14／15 Editor → builder → 裝置 | 每個 request 固定已存內容摘要、target／ABI、BuildProfile 與工具版本。每次嘗試有獨立 ID 和輸出目錄。回執包含狀態、診斷、產物相對位置、大小與摘要 | 取消後才收到成功、同名舊包、錯 target 或摘要不符均不得部署。部署結果未知時先核對裝置狀態 |
| M4-13／15 Play → Player | 共用輸入與邏輯內容版本，不同 ABI 分別記錄 graph／IR、預算設定和觀測結果 | 只有交叉編譯的目標不產生玩法通過紀錄。不同版本先報不可比較 |
| M5-10～12 打包 → 重播 | 核對 manifest 和最終產物，分開記錄安裝、啟動、玩法、存讀檔、原生輸入及畫面。報告工具在包外執行 | 先移開開發專案，錯包和漏相依要有明確失敗。離屏結果不能替代裝機 |
| M6-06／09／10 候選包 → 資格表 | 以候選包摘要、裝置及案例版本關聯原始證據，附首次差異或通過紀錄 | 更換候選包須重驗對應結果。人工待審、模擬、缺件、未測與失敗保留原狀 |

跨平台比較使用穩定的邏輯內容識別，各平台另記實際 cooked 變體及包的摘要。建置、裝機與公開發行分開，回執不含簽章密鑰、服務憑證或上傳授權。

2026-10-22 已拆分 Player／Editor features、安裝 i686 Rust 標準庫、加入 x86 CI 設定並在本機執行等價命令；遠端 job 尚未執行。沒有安裝 mobile SDK，其他平台工具與設備依使用者指示暫緩。每個新增 Swift／Objective-C／Kotlin／Java／C++／shell 檔及函式，仍須遵守 AGENTS.md 的說明要求；引入語言時同步擴充文件覆蓋工具。

## 7. 平台完成條件與效能

狀態依序為 **規劃 → 可建置 → 可執行 → 可打包 → 已驗收**，按每個遊戲 target 記錄；Windows Editor 另有自身驗收。跨 target cargo check、真實 GPU 呈現和已安裝發行包不是同一件事。

每個必要平台至少要有：

1. 相同 Pixel Room 與 Blueprint 版本，走完移動／取鑰匙／開門／切鏡／存讀檔；核心事件語意一致。浮點／渲染跨平台採適當容差，不承諾 bitwise determinism。
2. OS／ABI／driver／backend／依賴版本、最低設備與每項降級記錄；桌面 resize／DPI／IME，mobile safe area／觸控／方向改變均能重現。
3. 20 次啟閉或裝機啟動、100 次 suspend／resume／surface 循環、至少 60 分鐘運作；mobile 加上低記憶體、音訊中斷、熱穩態與 process 被回收後恢復。M0 的短測試不能直接沿用為完成證據。
4. 桌面維持原 60 FPS 目標。mobile／x86 使用事先固定的 TargetProfile 與設備預算：優先 60 FPS，必要時明示 30 FPS（p95 ≤ 33.33 ms、p99 ≤ 66.67 ms）的產品影響；不得測完失敗才改標籤隱藏退步。模擬仍固定 60 Hz。
5. 乾淨設備安裝包可運作，不需要 repository、Rust toolchain 或 editor；簽章、資產位置、存檔遷移、缺失功能診斷及第三方 notices 完整。商店公開發布另行安排，不用商店尚未上架掩蓋本地封裝驗收不足。

### M2-14 TargetProfile v1

固定工作量是 Station，八組鏡位與內部解析度沿用 M2-12，輸出基準 1280×720。以下是預先指定的工程驗收上限，未宣稱為最低設備需求。以 [TargetProfile](code/target-profile.md) 選擇；每個裝置類別預設 60 FPS。30 FPS 只供明確指定的低頻配置，不降低解析度、光影、輪廓或模擬頻率。預覽其他類別時報告 native_class=false，不能取得該平台的實機驗收資格。

| 類別 | 可選設定 | 程序記憶體上限 | Pixel 目標與讀回上限 |
| --- | --- | ---: | ---: |
| 桌面 x64／ARM64 | desktop-60 | 1024 MiB | 12 MiB |
| Windows i686 | x86-60、x86-30 | 768 MiB 私有位元組 | 12 MiB |
| Android／iOS ARM64 | mobile-60、mobile-30 | 512 MiB | 12 MiB |

1. 60 FPS 的幀間隔 p95／p99 須 ≤ 16.67／33.33 ms，30 FPS 為 ≤ 33.33／66.67 ms。30 FPS 將一次呈現的時間預算加倍，動態細節較少、輸入反映可能延後。模擬仍為 60 Hz。暖機 30 秒、量測 120 秒、獨立三輪。不得因超標改用另一個設定覆蓋舊結果。
2. 12 MiB 涵蓋最大測例 650×370 的四附件、調色暫存、1024² 深度影圖、三個對齊讀回槽和時間戳。僅計當代資源的有效資料量。surface、場景資產、驅動配置與在途舊世代另計。這是驗收門檻，超出時記錄失敗，不在執行中暗降畫質。
3. 裝置實測前固定型號、OS、ABI、驅動、顯示頻率、電源模式與電量。Windows 每秒取樣 PrivateMemorySize64，Android 預定取程序 PSS，iOS 預定取 physical footprint，不跨 OS 混合比較。x86 還需另驗證可用虛擬位址與碎片。
4. 完整資格需連續 60 分鐘循環。記錄環境溫度、供電、每分鐘熱狀態及記憶體。行動測試固定不充電、起始電量至少 80%、環境 20～25°C。最後 10 分鐘各分鐘必須守住原幀間隔和資源上限，不得有嚴重熱警告、記憶體壓力終止或持續降頻。缺熱狀態資料只報短測。完整熱測與低記憶體壓力驗收歸 M6-12／13。

### M2-15 渲染資產

同一個 [Station cooker](code/cook.md) 在建置主機處理來源。各列後端皆測試 rgba8、bc1 兩種設定。表內的目標僅指輸出配方，支援狀態以實測欄為準。

| Player target | 後端 | 驗收範圍 |
| --- | --- | --- |
| Windows x64 | Vulkan、DX12 | 各自的包、Player 視窗、離線 shader 比對及 BC1 取樣通過 |
| Windows i686 | Vulkan、DX12 | WOW64 Vulkan 通過，DX12 管線錯誤 0x80070057，32 位元 OS 待測 |
| Linux x64 | Vulkan | 產物、依賴及桌面 check，尚無原生 GPU 結果 |
| macOS ARM64／x64 | Metal | 產物、依賴及桌面 check，ARM64 沿用 portable-check |
| Android ARM64 | Vulkan | 產物及渲染函式庫，未裝機 |
| iOS ARM64 | Metal | 產物及渲染函式庫，未裝機 |

預設輸出可攜 WGSL 與 RGBA8。BC1 只供合格的不透明圖，在不啟用 BC 的裝置上仍能使用內附 RGBA8。包內保存兩份資料會增加封裝和 CPU 記憶體，只有使用壓縮上傳才減少 GPU 紋理資料量。ETC2、ASTC 仍只做能力報告。原生主機的離線編譯器、binary loader 和 SDK 留給後續平台 adapter。詳見[實測與命令](validation/M2.md#第十五批-m2-15-平台-shadertexture-變體)。

## 8. PlayStation／Xbox／Switch 擴充空間

**M6 需要的準備度**：renderer 可替換、無 GPUI 的 Player、服務 capability 與非同步錯誤、target-specific cooker、主機 adapter 獨立 workspace、可替換服務的合約測試。具體主機 backend 或 SDK API 不憑公開桌面 API 推測。

| 接口 | 現在保留的範圍 | 未來移植驗證 |
| --- | --- | --- |
| Renderer／presentation | backend-neutral RenderFrame、opaque resources、feature/format negotiation、surface generation | 官方圖形 API、shader compiler、同步及記憶體限制；wgpu 不適用時換 native renderer |
| Input／user | action、controller capabilities、裝置／使用者切換與非同步結果 | 控制器斷接、平台對話框、登入身分與按鍵提示 |
| Storage | user-scoped save transactions、quota/error、原子提交或平台等價行為 | 平台存檔服務、使用者切換、儲存中斷、雲端衝突策略 |
| Lifecycle／audio | suspend／resume、焦點、audio interruption／output change | 主機暫停、恢復、系統 UI 與裝置切換 |
| Platform services | optional achievements／commerce／online capability；未實作時明確 Unsupported | 依產品需要接平台服務，不把成功的空實作當成整合 |
| Build／content | 固定 ABI／格式版本、offline cooking、renderer-specific shader 包 | 平台封裝、簽章、效能、認證測試 |

私有主機 port 不只是一個 Cargo feature：**沒有該 SDK 的 checkout 仍須能解析並建置桌面／mobile workspace**。主機 adapters 放獨立受限 repository／workspace，由其依賴引擎契約；不要在公共 workspace 中放必須解析的私有 path／git dependency。FFI 限制在可審核的 adapter，主體維持 safe Rust；原生 SDK 和 Rust target／linker 可行性必須先證明，C ABI 本身不會自動解決缺少目標工具鏈的問題。

| 主機工作階段 | 目標 | 離開條件 |
| --- | --- | --- |
| C0 接入可行性 | 確定主機世代、開發者資格／SDK／硬體、Rust 與 native 工具鏈、wgpu port 或替代 renderer 成本 | 在授權環境 build／link 最小程式；未通過不得承諾移植日期 |
| C1 最小 Player | 平台 host、input、storage、生命週期與圖形接合 | 真機顯示 Pixel Room，控制器操作與 suspend／resume 通過 |
| C2 功能與性能 | 同一份 Blueprint／場景、平台 shader／資產包、需要的服務 | 完整玩法、存檔與效能預算通過 |
| C3 交付與認證 | 發行包、平台規範、長時間與異常流程測試 | 通過該世代適用的提交要求，保留私有驗收紀錄 |

PlayStation 工具需經官方 partner 流程取得；Xbox 公開 GDK 與 console-specific GDKX 有不同存取範圍；Nintendo 亦有 Switch access request。這些是後續移植的外部前置條件，本次沒有代為註冊或申請。[Sony 官方流程](https://sonyinteractive.com/en/news/blog/showing-your-game-to-playstation/)、[Microsoft GDK](https://github.com/microsoft/GDK)、[Nintendo Developer Portal](https://developer.nintendo.com/register)
