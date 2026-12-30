# crates/rita_editor/src/project/play/replay.rs

入口為 [CLI](editor-main.md) 的 --play-example 和 --play-case。案例 v1 將同一份逐 tick 輸入分別送入兩個[獨立試玩世界](editor-play.md)。依賴 serde、blake3、Bevy 及 [ActionInput](input.md)。每局獨立分配 Tape，結束後僅留下觀測。錯誤返回 anyhow，無磁碟輸出。範例見 [Gate](../validation/evidence/m3-11/gate.case.json)。

| 函式 | 用途 | 輸入 | 輸出 | 呼叫關係 | 副作用／錯誤 | 驗證 |
| --- | --- | --- | --- | --- | --- | --- |
| `inject` | 注入完整動作 | 可選 Tape、Driver、ActionInput | 無 | FixedFirst 排在 PublishInput 後 → samples.get | 真人局略過。以尚未執行的下一步索引取樣，若缺漏標記首個缺步並清空輸入 | replay_rejections |
| `observe` | 記錄固定更新後狀態 | Tape、Driver、Members、輸入與變換查詢 | 無 | FixedLast → Query.get、to_matrix | 只在有效重播局寫入。filter_map 按穩定 ID 取局部位置與全域矩陣，保留事件順序及互動數 | replay_equivalence |
| `example` | 建立可重現的四步範例 | Project | Result<Case> | headless、測試 → snapshot、Play.start、timestep、stop | find 選第一個可見節點，map 建立連號輸入。填入當前來源和兩條時間控制序列，沒有可見目標回錯 | --play-example |
| `validate` | 檢查可比較條件 | 案例與 Project | Result<u128> | Case.run → snapshot、from_str_radix | 檢查版本、場景、摘要、初始狀態、目標、誤差與容量，閉包驗證軸值及有限位移，缺步或亂序拒絕 | replay_rejections |
| `run` | 執行一條控制序列 | Project、Control 切片 | 局號、逐步觀測、每次控制後的 tick 數或錯誤 | headless、測試 → validate、Play.start、pause、advance、step、stop | 插入 Tape，核對固定步長、暫停不動、Stop 位於末尾與輸入耗盡。不得提前停止或多消費 | replay_equivalence、replay_rejections |
| `compare` | 定位首個觀測分歧 | 兩份結果和絕對容差 | Result<()> | headless、replay_equivalence → zip、abs | 依序核對 tick、動作、互動數、節點數與 ID，再比較局部和全域欄位。差異包含 tick、欄位及預期和實際值 | 故意改第二步的 world[12] |
| `headless` | 輸出案例或驗收 JSON | Project、可選檔案 | Result<()>、stdout | main → example、read、serde_json、hash、run、compare | 限 4 MiB。兩次皆成功且一致才印出 matching、局號、控制進度、輸入摘要與一份觀測。失敗返回非零 | Gate CLI 正例及六種拒絕案例 |
| `replay_equivalence` | 比對影格分組和錯誤定位 | Gate | Result<()> | cargo test → example、run、compare | 斷言短按順序、子矩陣和互動次數，最後只在測試副本注入分歧 | 正常相符、故障指出 tick 2 |
| `replay_rejections` | 核對不相容輸入 | Gate 衍生案例 | Result<()> | cargo test → example、from_value、run | 逐項改版本、來源、步長、相依、tick 及控制，要求全部失敗 | Editor 一般組 |
