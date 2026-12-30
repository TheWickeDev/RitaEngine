//! 將主機提供的具名唯讀資產接入 Bevy 的預設 source。

use bevy_app::App;
use bevy_asset::{
    AssetApp, AssetServer,
    io::{
        AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceBuilders, AssetSourceId,
        PathStream, VecReader,
    },
};
use bevy_ecs::prelude::Resource;
use rita_platform::PlatformServices;
use std::{
    io,
    path::{Component, Path},
    sync::Arc,
};

/// World 和讀取工作共用主機提供的同一個 adapter。
#[derive(Clone, Resource)]
pub struct HostServices(pub Arc<dyn PlatformServices>);

impl HostServices {
    /// 在 AssetPlugin 啟動前檢查能力、註冊 reader 並將服務提供給遊戲系統。
    pub fn install_asset_source(
        app: &mut App,
        services: Arc<dyn PlatformServices>,
    ) -> io::Result<()> {
        if !services.capabilities().read_assets {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "host does not provide named asset reads",
            ));
        }
        if app.world().contains_resource::<AssetServer>()
            || app.world().contains_resource::<Self>()
            || app
                .world_mut()
                .get_resource_mut::<AssetSourceBuilders>()
                .is_some_and(|mut sources| sources.get_mut(AssetSourceId::Default).is_some())
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "install the platform asset source before AssetPlugin or any other default source",
            ));
        }
        let host = Self(services);
        let reader = host.clone();
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || Box::new(reader.clone())),
        );
        app.insert_resource(host);
        Ok(())
    }
}

/// 將原生相對路徑轉為 '/' 分隔的 UTF-8 鍵，保留大小寫並拒絕上層、磁碟及絕對路徑。
pub(super) fn asset_key(path: &Path) -> io::Result<String> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a relative UTF-8 asset key",
        )
    };
    let mut key = String::new();
    for component in path.components() {
        let Component::Normal(name) = component else {
            return Err(invalid());
        };
        let name = name.to_str().ok_or_else(invalid)?;
        if name.contains([':', '\\', '\0']) {
            return Err(invalid());
        }
        if !key.is_empty() {
            key.push('/');
        }
        key.push_str(name);
    }
    if key.is_empty() {
        return Err(invalid());
    }
    Ok(key)
}

impl AssetReader for HostServices {
    /// 將成功讀取的自有 bytes 交給 loader，缺檔保留 Bevy 所需的原始路徑。
    async fn read(&self, path: &Path) -> Result<VecReader, AssetReaderError> {
        let key = asset_key(path)?;
        match self.0.read_asset(&key).await {
            Ok(bytes) => Ok(VecReader::new(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(AssetReaderError::NotFound(path.to_owned()))
            }
            Err(error) => Err(error.into()),
        }
    }

    /// 具名來源使用 loader 的預設設定，沒有獨立的 Bevy meta 檔案。
    async fn read_meta(&self, path: &Path) -> Result<VecReader, AssetReaderError> {
        Err(AssetReaderError::NotFound(path.to_owned()))
    }

    /// 具名讀取不包含列舉目錄的能力。
    async fn read_directory(&self, _: &Path) -> Result<Box<PathStream>, AssetReaderError> {
        Err(io::Error::from(io::ErrorKind::Unsupported).into())
    }

    /// 呼叫端若要求查詢目錄型別，回報此來源的能力限制。
    async fn is_directory(&self, _: &Path) -> Result<bool, AssetReaderError> {
        Err(io::Error::from(io::ErrorKind::Unsupported).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rita_platform::{AssetRead, Capabilities};
    use std::{
        future::{self, Future},
        task::{Context, Waker},
    };

    struct PendingRead(Arc<()>);

    impl PlatformServices for PendingRead {
        /// 宣告此測試替身可接受唯讀資產請求。
        fn capabilities(&self) -> Capabilities {
            Capabilities { read_assets: true }
        }

        /// 開始 poll 後持有探針引用，直到未完成的 future 被取消。
        fn read_asset<'a>(&'a self, _: &'a str) -> AssetRead<'a> {
            Box::pin(async {
                let _guard = self.0.clone();
                future::pending().await
            })
        }
    }

    /// 放棄 Bevy 的讀取請求會同步釋放該次 host future 所持資源。
    #[test]
    fn dropping_pending_read_cancels_host_request() {
        let guard = Arc::new(());
        let host = HostServices(Arc::new(PendingRead(guard.clone())));
        let mut request = Box::pin(host.read(Path::new("slow.room")));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(request.as_mut().poll(&mut cx).is_pending());
        assert_eq!(Arc::strong_count(&guard), 3);
        drop(request);
        assert_eq!(Arc::strong_count(&guard), 2);
    }

    /// 重複安裝須保留原有來源及 World 的服務實例。
    #[test]
    fn competing_source_keeps_original_service() {
        let first: Arc<dyn PlatformServices> = Arc::new(PendingRead(Arc::new(())));
        let second = Arc::new(PendingRead(Arc::new(())));
        let mut app = App::new();
        HostServices::install_asset_source(&mut app, first.clone()).unwrap();
        let error = HostServices::install_asset_source(&mut app, second).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(Arc::ptr_eq(
            &first,
            &app.world().resource::<HostServices>().0
        ));
    }

    /// 檢查跨架構鍵保留 Unicode 及大小寫，拒絕逃出來源的路徑。
    #[test]
    fn portable_asset_keys_preserve_spelling() {
        assert_eq!(
            asset_key(Path::new("房間/Demo.room")).unwrap(),
            "房間/Demo.room"
        );
        for invalid in [
            "",
            "../valid.room",
            "rooms/../valid.room",
            "/valid.room",
            "C:/valid.room",
        ] {
            assert_eq!(
                asset_key(Path::new(invalid)).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }
}
