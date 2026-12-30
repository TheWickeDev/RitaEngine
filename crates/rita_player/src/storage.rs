//! Windows Player 的使用者存檔。唯讀遊戲資產仍由 DesktopServices 獨立提供。
use rita_platform::{SLOT_LIMIT, Storage, StorageTask};
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub(super) struct DesktopStorage(PathBuf);

impl DesktopStorage {
    /// 只接受 Windows 使用者的絕對資料目錄，首次寫入才建立子目錄。
    pub(super) fn for_user() -> Option<Self> {
        if !cfg!(windows) {
            return None;
        }
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        root.is_absolute()
            .then(|| Self(root.join("RitaEngine/PixelRoom/saves")))
    }
}

/// 在同一目錄產生完整暫存檔，寫入和同步皆成功才以單次替換發布。
fn commit(
    root: &Path,
    slot: u32,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let mut temp = NamedTempFile::new_in(root)?;
    write(temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    temp.persist(root.join(format!("{slot}.sav")))
        .map_err(|e| e.error)?;
    Ok(())
}

impl Storage for DesktopStorage {
    /// 在工作執行緒限制實際讀取量，即使外部檔案超限也不依其宣告大小配置。
    fn read(&self, slot: u32) -> StorageTask<'_, Vec<u8>> {
        let path = self.0.join(format!("{slot}.sav"));
        Box::pin(blocking::unblock(move || {
            let mut bytes = Vec::new();
            File::open(path)?
                .take(u64::from(SLOT_LIMIT) + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() > SLOT_LIMIT as usize {
                return Err(ErrorKind::InvalidData.into());
            }
            Ok(bytes)
        }))
    }

    /// 擁有待寫 bytes，拒絕過大提交，避免在主迴圈執行阻塞式檔案操作。
    fn replace(&self, slot: u32, bytes: Vec<u8>) -> StorageTask<'_, ()> {
        let root = self.0.clone();
        Box::pin(blocking::unblock(move || {
            if bytes.len() > SLOT_LIMIT as usize {
                return Err(ErrorKind::InvalidInput.into());
            }
            commit(&root, slot, |file| file.write_all(&bytes))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DesktopServices;
    use pollster::block_on;
    use rita_core::{
        identity::{AssetGuid, SceneEntityId},
        portable::SceneRefs,
    };
    use rita_platform::PlatformServices;

    /// 從實際 v1 JSON 取出 ID，透過 host 儲存後重建 adapter，驗證可搬移的資料邊界。
    #[test]
    fn bundled_scene_refs_survive_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let open = || DesktopServices(Some(DesktopStorage(dir.path().join("saves"))), &[]);
        block_on(async {
            let host = open();
            let bytes = host.read_asset(crate::SCENE_KEY).await.unwrap();
            let scene: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(scene["version"], 1);
            let refs = SceneRefs {
                scene: AssetGuid::from_u128(0x000102030405060708090a0b0c0d0e0f),
                entities: scene["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|node| {
                        SceneEntityId::from_u128(
                            u128::from_str_radix(node["id"].as_str().unwrap(), 16).unwrap(),
                        )
                    })
                    .collect(),
            };
            assert_eq!(
                refs.entities[0],
                SceneEntityId::from_u128(0x10000000000000000000000000000001)
            );
            let storage = host.storage().unwrap();
            assert_eq!(
                storage.read(0).await.unwrap_err().kind(),
                ErrorKind::NotFound
            );
            refs.save(storage, 0).await.unwrap();
            drop(host);
            let next = open();
            let storage = next.storage().unwrap();
            assert_eq!(SceneRefs::load(storage, 0).await.unwrap(), refs);
            assert_eq!(
                storage.read(1).await.unwrap_err().kind(),
                ErrorKind::NotFound
            );
            storage.replace(0, vec![0]).await.unwrap();
            assert_eq!(
                SceneRefs::load(storage, 0).await.unwrap_err().kind(),
                ErrorKind::InvalidData
            );
        });
    }

    /// 模擬暫存檔已寫入後出錯，驗證舊檔、暫存清理及槽位上限。
    #[test]
    fn failed_commit_keeps_previous_slot() {
        let dir = tempfile::tempdir().unwrap();
        let store = DesktopStorage(dir.path().to_owned());
        let old = vec![7; SLOT_LIMIT as usize];
        block_on(store.replace(1, old.clone())).unwrap();
        let error = commit(dir.path(), 1, |f| {
            f.write_all(b"partial")?;
            Err(ErrorKind::StorageFull.into())
        })
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::StorageFull);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        let oversized = vec![0; SLOT_LIMIT as usize + 1];
        assert_eq!(
            block_on(store.replace(1, oversized.clone()))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
        assert_eq!(block_on(store.read(1)).unwrap(), old);
        fs::write(dir.path().join("1.sav"), oversized).unwrap();
        assert_eq!(
            block_on(store.read(1)).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }
}
