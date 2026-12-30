//! 在每個 World 內把穩定 ID 轉為 Bevy 實體，並集中處理階層變更。

use crate::identity::SceneEntityId;
use anyhow::{Context, Result, ensure};
use bevy_app::App;
use bevy_ecs::{
    lifecycle::HookContext,
    prelude::{ChildOf, Component, Entity, Resource, World},
    world::DeferredWorld,
};
use bevy_transform::components::Transform;
use std::collections::{HashMap, HashSet};

#[derive(Component)]
#[component(immutable, on_remove = forget_entity)]
struct SceneIdentity(SceneEntityId);

#[derive(Default, Resource)]
struct SceneEntities(HashMap<SceneEntityId, Entity>);

/// 安裝 World 專屬的穩定實體索引。
pub(super) fn configure(app: &mut App) {
    app.init_resource::<SceneEntities>();
}

/// 建立一個受場景管理的實體，父節點存在且 ID 唯一時才寫入 World。
pub fn spawn_entity(
    world: &mut World,
    id: SceneEntityId,
    transform: Transform,
    parent: Option<SceneEntityId>,
) -> Result<Entity> {
    ensure!(
        find_entity(world, id).is_none(),
        "duplicate scene entity id: {id:?}"
    );
    let parent = parent.map(|id| require_entity(world, id)).transpose()?;
    let mut entity = world.spawn((SceneIdentity(id), transform));
    if let Some(parent) = parent {
        entity.insert(ChildOf(parent));
    }
    let entity = entity.id();
    world.resource_mut::<SceneEntities>().0.insert(id, entity);
    Ok(entity)
}

/// 在目前的 World 查詢實體並檢查索引仍指向同一個穩定識別。
pub fn find_entity(world: &World, id: SceneEntityId) -> Option<Entity> {
    let entity = *world.resource::<SceneEntities>().0.get(&id)?;
    (world.get::<SceneIdentity>(entity)?.0 == id).then_some(entity)
}

/// 若傳入實體屬於場景，回傳其穩定識別。
pub fn entity_id(world: &World, entity: Entity) -> Option<SceneEntityId> {
    world
        .get::<SceneIdentity>(entity)
        .map(|identity| identity.0)
}

/// 重新指定父節點，或在 parent 為 None 時成為根節點。保留本地 Transform。
pub fn reparent_entity(
    world: &mut World,
    id: SceneEntityId,
    parent: Option<SceneEntityId>,
) -> Result<()> {
    let entity = require_entity(world, id)?;
    if let Some(parent_id) = parent {
        let parent = require_entity(world, parent_id)?;
        let mut ancestor = Some(parent);
        let mut visited = HashSet::new();
        while let Some(current) = ancestor {
            ensure!(
                current != entity && visited.insert(current),
                "scene hierarchy would contain a cycle"
            );
            ancestor = world.get::<ChildOf>(current).map(ChildOf::parent);
        }
        world.entity_mut(entity).insert(ChildOf(parent));
    } else {
        world.entity_mut(entity).remove::<ChildOf>();
    }
    Ok(())
}

/// 依 ChildOf 關係遞迴刪除整棵子樹，並移除所有受管理後代的索引。
pub fn despawn_subtree(world: &mut World, id: SceneEntityId) -> Result<()> {
    let entity = require_entity(world, id)?;
    world.try_despawn(entity)?;
    Ok(())
}

/// 解析命令目標，將缺失 ID 轉為可回報的錯誤。
fn require_entity(world: &World, id: SceneEntityId) -> Result<Entity> {
    find_entity(world, id).with_context(|| format!("unknown scene entity id: {id:?}"))
}

/// Bevy 移除識別元件時清索引，涵蓋場景 API 及直接由 ECS 刪除的後代。
fn forget_entity(mut world: DeferredWorld, HookContext { entity, .. }: HookContext) {
    if let Some(id) = entity_id(&world, entity) {
        let mut index = world.resource_mut::<SceneEntities>();
        if index.0.get(&id) == Some(&entity) {
            index.0.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreRuntime;
    use bevy_transform::components::GlobalTransform;
    use std::time::Duration;

    const ROOT: SceneEntityId = SceneEntityId::from_u128(1);
    const CHILD: SceneEntityId = SceneEntityId::from_u128(2);
    const LEAF: SceneEntityId = SceneEntityId::from_u128(3);
    const OTHER: SceneEntityId = SceneEntityId::from_u128(4);

    /// 在不同 World 用不同建立順序還原相同 ID，並驗證拒絕重號與未知父節點。
    #[test]
    fn stable_entity_ids_resolve_within_each_world() {
        let mut first = CoreRuntime::start(|_| Ok(())).unwrap();
        let mut second = CoreRuntime::start(|_| Ok(())).unwrap();
        let first_entity =
            spawn_entity(first.world_mut(), ROOT, Transform::IDENTITY, None).unwrap();
        spawn_entity(second.world_mut(), OTHER, Transform::IDENTITY, None).unwrap();
        let second_entity =
            spawn_entity(second.world_mut(), ROOT, Transform::IDENTITY, None).unwrap();
        assert_ne!(first_entity, second_entity);
        assert_eq!(find_entity(first.world(), ROOT), Some(first_entity));
        assert_eq!(entity_id(second.world(), second_entity), Some(ROOT));
        assert!(spawn_entity(second.world_mut(), ROOT, Transform::IDENTITY, None).is_err());
        assert!(spawn_entity(second.world_mut(), CHILD, Transform::IDENTITY, Some(LEAF)).is_err());
        assert_eq!(find_entity(second.world(), CHILD), None);
        assert_eq!(find_entity(second.world(), ROOT), Some(second_entity));
    }

    /// 驗證改掛與移到根保留本地座標，且拒絕循環及不明目的地。
    #[test]
    fn reparent_preserves_local_transform_and_rejects_cycles() {
        let mut runtime = CoreRuntime::start(|app| {
            let world = app.world_mut();
            spawn_entity(world, ROOT, Transform::from_xyz(3.0, 0.0, 0.0), None)?;
            spawn_entity(world, CHILD, Transform::from_xyz(2.0, 0.0, 0.0), Some(ROOT))?;
            spawn_entity(world, LEAF, Transform::from_xyz(1.0, 0.0, 0.0), Some(CHILD))?;
            spawn_entity(world, OTHER, Transform::from_xyz(10.0, 0.0, 0.0), None)?;
            Ok(())
        })
        .unwrap();
        runtime.advance(Duration::ZERO);
        let world = runtime.world_mut();
        let child = find_entity(world, CHILD).unwrap();
        let root = find_entity(world, ROOT).unwrap();
        let leaf = find_entity(world, LEAF).unwrap();
        assert_eq!(
            world.get::<GlobalTransform>(leaf).unwrap().translation().x,
            6.0
        );
        assert!(reparent_entity(world, ROOT, Some(LEAF)).is_err());
        assert!(reparent_entity(world, ROOT, Some(ROOT)).is_err());
        assert!(reparent_entity(world, CHILD, Some(SceneEntityId::from_u128(99))).is_err());
        assert!(world.get::<ChildOf>(root).is_none());
        assert_eq!(world.get::<ChildOf>(child).unwrap().parent(), root);

        reparent_entity(world, CHILD, Some(OTHER)).unwrap();
        runtime.advance(Duration::ZERO);
        let world = runtime.world_mut();
        assert_eq!(world.get::<Transform>(child).unwrap().translation.x, 2.0);
        assert_eq!(
            world.get::<GlobalTransform>(leaf).unwrap().translation().x,
            13.0
        );
        reparent_entity(world, CHILD, None).unwrap();
        runtime.advance(Duration::ZERO);
        assert_eq!(
            runtime
                .world()
                .get::<GlobalTransform>(leaf)
                .unwrap()
                .translation()
                .x,
            3.0
        );
    }

    /// 驗證整棵子樹移除索引，無關實體保留，直接 ECS 刪除也會清理索引。
    #[test]
    fn despawn_removes_descendants_and_allows_explicit_restore() {
        let mut runtime = CoreRuntime::start(|_| Ok(())).unwrap();
        let world = runtime.world_mut();
        let root = spawn_entity(world, ROOT, Transform::IDENTITY, None).unwrap();
        let child = spawn_entity(world, CHILD, Transform::IDENTITY, Some(ROOT)).unwrap();
        let leaf = spawn_entity(world, LEAF, Transform::IDENTITY, Some(CHILD)).unwrap();
        let other = spawn_entity(world, OTHER, Transform::IDENTITY, None).unwrap();
        despawn_subtree(world, ROOT).unwrap();
        for (id, entity) in [(ROOT, root), (CHILD, child), (LEAF, leaf)] {
            assert!(world.get_entity(entity).is_err());
            assert_eq!(find_entity(world, id), None);
        }
        assert!(despawn_subtree(world, ROOT).is_err());
        assert_eq!(find_entity(world, OTHER), Some(other));
        world.try_despawn(other).unwrap();
        assert!(world.resource::<SceneEntities>().0.is_empty());
        let restored = spawn_entity(world, CHILD, Transform::IDENTITY, None).unwrap();
        assert_eq!(find_entity(world, CHILD), Some(restored));
        assert_ne!(restored, child);
    }
}
