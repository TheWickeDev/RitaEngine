//! 場景資料使用固定寬度 ID 與持久型別鍵。Bevy 的暫存 handle 留在當前 World。

use crate::platform_assets::asset_key;
use anyhow::{Result, ensure};
use bevy_app::App;
use bevy_ecs::prelude::Resource;
use bevy_reflect::{GetTypeRegistration, Reflect};
use bevy_transform::components::{GlobalTransform, Transform};
use std::{any::TypeId, collections::HashMap, path::Path};

/// 由場景來源指派的 16-byte 實體 ID。陣列依 big-endian 順序儲存。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Reflect)]
pub struct SceneEntityId(pub [u8; 16]);

impl SceneEntityId {
    /// 將固定的數字 ID 轉成跨架構一致的 bytes。
    pub const fn from_u128(value: u128) -> Self {
        Self(value.to_be_bytes())
    }
}

/// 由資產來源指派的 16-byte GUID，與路徑及載入中的 handle 分離。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Reflect)]
pub struct AssetGuid(pub [u8; 16]);

impl AssetGuid {
    /// 將固定的數字 GUID 轉成跨架構一致的 bytes。
    pub const fn from_u128(value: u128) -> Self {
        Self(value.to_be_bytes())
    }
}

/// 將持久資產識別解析到目前的來源鍵，同一來源鍵只可屬於一個 GUID。
#[derive(Default, Resource)]
pub struct AssetCatalog {
    paths: HashMap<AssetGuid, String>,
    ids: HashMap<String, AssetGuid>,
}

impl AssetCatalog {
    /// 綁定或搬移 GUID 的來源鍵，碰到無效鍵或其他 GUID 的鍵時保留原狀。
    pub fn set_path(&mut self, guid: AssetGuid, path: &str) -> Result<()> {
        let key = asset_key(Path::new(path))?;
        ensure!(key == path, "expected a canonical asset key: {path:?}");
        if let Some(owner) = self.ids.get(path) {
            ensure!(*owner == guid, "asset key is already bound: {path:?}");
            return Ok(());
        }
        if let Some(previous) = self.paths.insert(guid, key.clone()) {
            self.ids.remove(&previous);
        }
        self.ids.insert(key, guid);
        Ok(())
    }

    /// 輸出此 GUID 目前的邏輯來源鍵，缺失時回傳 None。
    pub fn path(&self, guid: AssetGuid) -> Option<&str> {
        self.paths.get(&guid).map(String::as_str)
    }
}

/// 將穩定的 TypeKey 解析到同一 App 的 Bevy 型別註冊。
#[derive(Default, Resource)]
pub struct SceneTypeRegistry(HashMap<&'static str, TypeId>);

impl SceneTypeRegistry {
    /// 解析持久鍵，供呼叫者向 AppTypeRegistry 查詢型別與 Reflect 資訊。
    pub fn resolve(&self, key: &str) -> Option<TypeId> {
        self.0.get(key).copied()
    }
}

/// 讓原稿解碼與 Reflect 註冊使用相同的持久鍵語法。
pub(crate) fn valid_type_key(key: &str) -> bool {
    key.split('.').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    })
}

/// 註冊穩定型別鍵及 Bevy Reflect 型別。相同配對可重複註冊，衝突會回報。
pub fn register_scene_type<T: GetTypeRegistration + 'static>(
    app: &mut App,
    key: &'static str,
) -> Result<()> {
    ensure!(valid_type_key(key), "invalid scene type key: {key:?}");
    let type_id = TypeId::of::<T>();
    let mut registry = app.world_mut().resource_mut::<SceneTypeRegistry>();
    if let Some(previous) = registry.resolve(key) {
        ensure!(
            previous == type_id,
            "scene type key is already bound: {key:?}"
        );
        return Ok(());
    }
    ensure!(
        !registry.0.values().any(|registered| *registered == type_id),
        "type already has a scene type key: {}",
        std::any::type_name::<T>()
    );
    registry.0.insert(key, type_id);
    app.register_type::<T>();
    Ok(())
}

/// 初始化每個 World 的識別目錄與型別表，並安裝核心場景型別。
pub(super) fn configure(app: &mut App) -> Result<()> {
    app.init_resource::<AssetCatalog>()
        .init_resource::<SceneTypeRegistry>()
        .register_type::<GlobalTransform>();
    register_scene_type::<Transform>(app, "rita.transform")?;
    register_scene_type::<SceneEntityId>(app, "rita.scene_entity_id")?;
    register_scene_type::<AssetGuid>(app, "rita.asset_guid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreRuntime;
    use bevy_ecs::reflect::{AppTypeRegistry, ReflectComponent};

    /// 核對兩種 ID 的固定編碼，以及資產改名與錯誤時的目錄一致性。
    #[test]
    fn asset_moves_keep_the_guid_and_failed_changes_keep_the_old_path() {
        let id = 0x01234567_89abcdef_10203040_50607080;
        let guid = AssetGuid::from_u128(id);
        let bytes = [
            1, 35, 69, 103, 137, 171, 205, 239, 16, 32, 48, 64, 80, 96, 112, 128,
        ];
        assert_eq!(guid.0, bytes);
        assert_eq!(SceneEntityId::from_u128(id).0, bytes);

        let other = AssetGuid::from_u128(2);
        let mut catalog = AssetCatalog::default();
        catalog.set_path(guid, "房間/Demo.room").unwrap();
        catalog.set_path(other, "房間/Other.room").unwrap();
        assert!(catalog.set_path(guid, "房間/Other.room").is_err());
        for path in ["../escape.room", "D:/file.room", "房間//bad.room"] {
            assert!(catalog.set_path(guid, path).is_err());
        }
        assert_eq!(catalog.path(guid), Some("房間/Demo.room"));
        catalog.set_path(guid, "房間/demo.room").unwrap();
        catalog.set_path(guid, "房間/demo.room").unwrap();
        catalog.set_path(other, "房間/Demo.room").unwrap();
        assert_eq!(catalog.path(guid), Some("房間/demo.room"));
        assert_eq!(catalog.path(other), Some("房間/Demo.room"));
    }

    /// 確認持久鍵連到對應 Reflect 型別，並拒絕鍵與型別的衝突。
    #[test]
    fn stable_type_keys_resolve_reflected_types() {
        let runtime = CoreRuntime::start(|app| {
            register_scene_type::<Transform>(app, "rita.transform")?;
            assert!(register_scene_type::<Transform>(app, "rita.alias").is_err());
            assert!(register_scene_type::<AssetGuid>(app, "rita.transform").is_err());
            assert!(register_scene_type::<u32>(app, "bad..key").is_err());
            register_scene_type::<u32>(app, "demo.score")
        })
        .unwrap();
        let world = runtime.world();
        let keys = world.resource::<SceneTypeRegistry>();
        let types = world.resource::<AppTypeRegistry>().read();
        let transform = keys.resolve("rita.transform").unwrap();
        assert_eq!(transform, TypeId::of::<Transform>());
        assert!(types.get_type_data::<ReflectComponent>(transform).is_some());
        assert!(types.get(TypeId::of::<GlobalTransform>()).is_some());
        assert_eq!(keys.resolve("demo.score"), Some(TypeId::of::<u32>()));
        assert_eq!(keys.resolve("rita.alias"), None);
    }
}
