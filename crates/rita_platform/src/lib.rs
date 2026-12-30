//! Host events consumed by the runtime. Platform adapters own the native event loop.

use std::{future::Future, io, pin::Pin};

/// 主機實際提供的服務。具名資產採用區分大小寫的 UTF-8 相對鍵。
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Capabilities {
    pub read_assets: bool,
}

/// 結果擁有其 bytes。呼叫者可在完成前 drop future 以取消等待。
pub type AssetRead<'a> = StorageTask<'a, Vec<u8>>;

/// 放棄 future 取消等待。已交給平台的提交仍可能完成，重試前應重新讀取。
pub type StorageTask<'a, T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send + 'a>>;

/// 每個使用者獨立的數字槽位，與唯讀資產鍵分離。M1 每槽最多 1 MiB。
pub const SLOT_LIMIT: u32 = 1024 * 1024;

/// 平台負責限制讀取大小及原子替換。並行寫同一槽時以最後成功提交者為準。
pub trait Storage: Send + Sync {
    /// 讀取一個完整版本，空槽回 NotFound，超限回 InvalidData。
    fn read(&self, slot: u32) -> StorageTask<'_, Vec<u8>>;

    /// 完整替換槽位，超限回 InvalidInput，失敗不得先刪除上一版。
    fn replace(&self, slot: u32, bytes: Vec<u8>) -> StorageTask<'_, ()>;
}

/// 由 host 注入。介面可在資產 worker 上使用，沒有視窗或 GPU handle。
pub trait PlatformServices: Send + Sync + 'static {
    /// 回報此 adapter 提供的服務，供遊戲組裝時檢查。
    fn capabilities(&self) -> Capabilities;

    /// 由服務存在性表示可寫能力，唯讀 host 明確回報不支援。
    fn storage(&self) -> io::Result<&dyn Storage> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// 依精確鍵讀取一份資產。缺檔回 NotFound，未提供此服務回 Unsupported。
    fn read_asset<'a>(&'a self, _key: &'a str) -> AssetRead<'a> {
        Box::pin(async { Err(io::ErrorKind::Unsupported.into()) })
    }
}

/// 桌面 host 正規化後的遊戲用實體鍵，包含玩家移動、返回起點與鏡頭操作。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostKey {
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    KeyW,
    KeyA,
    KeyS,
    KeyD,
    KeyU,
    KeyJ,
    KeyH,
    KeyE,
    KeyC,
}

/// 用於啟動相對滑鼠視角操作的按鈕。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostMouseButton {
    Left,
}

/// 在 runtime 所屬執行緒依序送出。滑鼠位移以像素表示，右、下為正。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HostEvent {
    Key {
        key: HostKey,
        pressed: bool,
    },
    MouseButton {
        button: HostMouseButton,
        pressed: bool,
    },
    MouseMotion {
        dx: f32,
        dy: f32,
    },
    FocusGained,
    FocusLost,
    Suspended,
    Resumed,
}
