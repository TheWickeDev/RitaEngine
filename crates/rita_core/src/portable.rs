//! 跨 ABI 的場景引用清單。只保存穩定識別，不保存 World 或完整玩法狀態。
use crate::identity::{AssetGuid, SceneEntityId};
use rita_platform::{SLOT_LIMIT, Storage};
use std::io::{self, ErrorKind};

// 版本標記、場景 GUID、u32 筆數，後接各 16 bytes 的實體 ID。
const MAGIC: &[u8; 4] = b"RRF1";
const HEADER: usize = 24;

#[derive(Debug, Eq, PartialEq)]
pub struct SceneRefs {
    pub scene: AssetGuid,
    pub entities: Vec<SceneEntityId>,
}

/// 先以固定寬度計算總長，再檢查本機 Vec 容量、平台字寬和單槽預算。
fn encoded_len(count: u32) -> io::Result<usize> {
    let size = u64::from(count) * 16 + HEADER as u64;
    let len = usize::try_from(size).map_err(|_| ErrorKind::InvalidData)?;
    if len > isize::MAX as usize || size > u64::from(SLOT_LIMIT) {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(len)
}

impl SceneRefs {
    /// 按清單順序寫入固定格式，拒絕過大輸入，配置失敗回傳錯誤。
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        let count = u32::try_from(self.entities.len()).map_err(|_| ErrorKind::InvalidInput)?;
        let len = encoded_len(count).map_err(|_| ErrorKind::InvalidInput)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(len)
            .map_err(|_| ErrorKind::OutOfMemory)?;
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.scene.0);
        bytes.extend_from_slice(&count.to_be_bytes());
        for entity in &self.entities {
            bytes.extend_from_slice(&entity.0);
        }
        Ok(bytes)
    }

    /// 嚴格檢查版本與精確長度才建立 ID 清單，無效輸入不產生部分結果。
    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < HEADER || !bytes.starts_with(MAGIC) {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut scene = [0; 16];
        scene.copy_from_slice(&bytes[4..20]);
        let mut count = [0; 4];
        count.copy_from_slice(&bytes[20..HEADER]);
        if bytes.len() != encoded_len(u32::from_be_bytes(count))? {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut entities = Vec::new();
        let (ids, _) = bytes[HEADER..].as_chunks::<16>();
        entities
            .try_reserve_exact(ids.len())
            .map_err(|_| ErrorKind::OutOfMemory)?;
        entities.extend(ids.iter().copied().map(SceneEntityId));
        Ok(Self {
            scene: AssetGuid(scene),
            entities,
        })
    }

    /// 先完成編碼，再將整份資料交給注入的非同步服務。
    pub async fn save(&self, storage: &dyn Storage, slot: u32) -> io::Result<()> {
        storage.replace(slot, self.encode()?).await
    }

    /// 讀取單一版本，保留平台 I/O 錯誤與格式錯誤的區別。
    pub async fn load(storage: &dyn Storage, slot: u32) -> io::Result<Self> {
        Self::decode(&storage.read(slot).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 固定測資使用實際 v1 場景首個節點，編解碼各自比對手寫的位元組序列。
    #[test]
    fn stable_bytes_match_v1_ids() {
        let refs = SceneRefs {
            scene: AssetGuid::from_u128(0x000102030405060708090a0b0c0d0e0f),
            entities: vec![SceneEntityId::from_u128(0x10000000000000000000000000000001)],
        };
        let golden = [
            82, 82, 70, 49, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 0, 0, 1, 16,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
        ];
        assert_eq!(refs.encode().unwrap(), golden);
        assert_eq!(SceneRefs::decode(&golden).unwrap(), refs);
        for n in 0..golden.len() {
            assert!(SceneRefs::decode(&golden[..n]).is_err());
        }
        let mut invalid = golden.to_vec();
        invalid.push(0);
        assert!(SceneRefs::decode(&invalid).is_err());
        invalid.pop();
        invalid[3] = b'2';
        assert!(SceneRefs::decode(&invalid).is_err());
    }

    /// 不配置巨型陣列即可測試超過 32 位元容量、惡意計數及有效邊界。
    #[test]
    fn reject_impossible_lengths_before_allocation() {
        let mut refs = SceneRefs {
            scene: AssetGuid([0; 16]),
            entities: vec![],
        };
        let mut header = refs.encode().unwrap();
        assert_eq!(SceneRefs::decode(&header).unwrap(), refs);
        for count in [65535_u32, 1 << 27, 1 << 28, u32::MAX] {
            header[20..].copy_from_slice(&count.to_be_bytes());
            assert_eq!(
                SceneRefs::decode(&header).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
        }
        refs.entities.resize(65534, SceneEntityId([1; 16]));
        assert_eq!(SceneRefs::decode(&refs.encode().unwrap()).unwrap(), refs);
        refs.entities.push(SceneEntityId([2; 16]));
        assert_eq!(refs.encode().unwrap_err().kind(), ErrorKind::InvalidInput);
    }
}
