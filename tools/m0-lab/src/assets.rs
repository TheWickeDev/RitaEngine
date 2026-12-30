//! Exercise the shared room loader against real development fixtures.

use crate::runtime::Runtime;
use bevy_asset::{AssetServer, Assets, LoadState};
pub use rita_demo::assets::{RoomAsset, RoomLoader};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

/// 驗證全層場景與啟動情境，並檢查設定檔錯誤及載入中的關閉行為。
pub fn verify_assets() -> anyhow::Result<()> {
    let mut runtime = Runtime::try_new()?;
    let server = runtime.app.world().resource::<AssetServer>();
    let valid = server.load::<RoomAsset>("valid.room");
    let invalid = server.load::<RoomAsset>("invalid.room");
    let missing = server.load::<RoomAsset>("missing.room");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        runtime.update(Duration::from_millis(10));
        let server = runtime.app.world().resource::<AssetServer>();
        anyhow::ensure!(
            runtime.scene_diagnostics.is_empty(),
            "scene: {:?}",
            runtime.scene_diagnostics
        );
        if server.is_loaded_with_dependencies(valid.id())
            && runtime.scene_objects == 235
            && matches!(server.load_state(invalid.id()), LoadState::Failed(_))
            && matches!(server.load_state(missing.id()), LoadState::Failed(_))
        {
            break;
        }
        anyhow::ensure!(Instant::now() < deadline, "asset verification timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    let asset = runtime
        .app
        .world()
        .resource::<Assets<RoomAsset>>()
        .get(&valid)
        .unwrap();
    anyhow::ensure!(
        (asset.speed - 0.35).abs() < f32::EPSILON,
        "wrong loaded value"
    );
    anyhow::ensure!(
        runtime.scenario() == asset.scenario,
        "wrong startup scenario"
    );
    let slow = runtime
        .app
        .world()
        .resource::<AssetServer>()
        .load::<RoomAsset>("slow.room");
    let active = runtime.active_loaders.clone();
    let deadline = Instant::now() + Duration::from_secs(2);
    while active.load(Ordering::SeqCst) == 0 {
        runtime.update(Duration::from_millis(2));
        anyhow::ensure!(Instant::now() < deadline, "slow fixture did not start");
        std::thread::sleep(Duration::from_millis(1));
    }
    let start = Instant::now();
    drop(slow);
    drop(runtime);
    anyhow::ensure!(
        start.elapsed() < Duration::from_secs(1),
        "World drop blocked"
    );
    while active.load(Ordering::SeqCst) != 0 {
        anyhow::ensure!(
            start.elapsed() < Duration::from_secs(2),
            "loader did not drain"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    println!(
        "PASS assets: valid, malformed, missing; 235 nodes with scenario, materials and PNG; pending load drained after World drop in {:?}",
        start.elapsed()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Run file-loader and bounded shutdown scenarios under the ordinary test runner.
    #[test]
    fn async_assets_and_shutdown() {
        super::verify_assets().unwrap();
    }
}
