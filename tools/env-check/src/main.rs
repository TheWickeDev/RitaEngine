//! Checks the development toolchain and modular dependencies, not engine features.

use std::time::Duration;

use bevy_app::{App, FixedUpdate, TaskPoolPlugin};
use bevy_asset::{AssetPlugin, AssetServer};
use bevy_ecs::prelude::*;
use bevy_input::{
    ButtonInput, ButtonState, InputPlugin,
    keyboard::{Key, KeyCode, KeyboardInput},
    mouse::MouseButton,
};
use bevy_math::Vec3;
use bevy_reflect::{Reflect, TypeRegistry};
use bevy_tasks::ComputeTaskPool;
use bevy_time::{Fixed, Time, TimePlugin, TimeUpdateStrategy};
use bevy_transform::{TransformPlugin, components::*};

#[derive(Resource, Default, Reflect)]
struct TickCount(u32);

/// Run core checks, followed by the optional GPU and native GPUI link checks.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    check_bevy();

    #[cfg(feature = "gpu")]
    pollster::block_on(check_gpu())?;

    #[cfg(all(feature = "gpui-check", windows))]
    {
        // Compile/link the native dependency without starting a UI event loop.
        let _constructor: fn() -> gpui::Application = gpui::Application::new;
        println!("PASS: GPUI dependency compiled; window and viewport integration not tested.");
    }

    #[cfg(all(feature = "gpui-check", not(windows)))]
    return Err("The GPUI environment check currently targets Windows only.".into());

    println!("RitaEngine development environment check passed.");
    Ok(())
}

/// Build a headless app and assert time, input, transforms, reflection and plugin resources.
fn check_bevy() {
    let mut app = App::new();
    let step = Duration::from_millis(20);
    app.add_plugins((
        TaskPoolPlugin::default(),
        TimePlugin,
        InputPlugin,
        TransformPlugin,
        AssetPlugin::default(),
    ))
    .insert_resource(Time::<Fixed>::from_duration(step))
    .insert_resource(TimeUpdateStrategy::ManualDuration(step))
    .init_resource::<TickCount>()
    .add_systems(FixedUpdate, |mut count: ResMut<TickCount>| count.0 += 1);

    app.finish();
    app.cleanup();
    let parent = app
        .world_mut()
        .spawn(Transform::from_xyz(1.0, 2.0, 3.0))
        .id();
    let child = app
        .world_mut()
        .spawn((Transform::from_xyz(2.0, 0.0, 0.0), ChildOf(parent)))
        .id();
    let input_source = app.world_mut().spawn_empty().id();

    app.update();
    assert_eq!(app.world().resource::<TickCount>().0, 0);
    send_key(&mut app, input_source, ButtonState::Pressed);
    app.update();
    assert_eq!(app.world().resource::<TickCount>().0, 1);
    let keys = app.world().resource::<ButtonInput<KeyCode>>();
    assert!(keys.pressed(KeyCode::Space));
    assert!(keys.just_pressed(KeyCode::Space));
    assert_eq!(
        app.world()
            .get::<GlobalTransform>(child)
            .unwrap()
            .translation(),
        Vec3::new(3.0, 2.0, 3.0)
    );

    app.update();
    let keys = app.world().resource::<ButtonInput<KeyCode>>();
    assert!(keys.pressed(KeyCode::Space));
    assert!(!keys.just_pressed(KeyCode::Space));
    send_key(&mut app, input_source, ButtonState::Released);
    app.update();
    let keys = app.world().resource::<ButtonInput<KeyCode>>();
    assert!(!keys.pressed(KeyCode::Space));
    assert!(keys.just_released(KeyCode::Space));
    assert_eq!(app.world().resource::<TickCount>().0, 3);
    assert!(app.world().contains_resource::<ButtonInput<MouseButton>>());
    assert!(app.world().contains_resource::<AssetServer>());
    let mut registry = TypeRegistry::default();
    registry.register::<TickCount>();
    assert!(registry.get(std::any::TypeId::of::<TickCount>()).is_some());
    let _pool = ComputeTaskPool::get();
    println!("PASS: Bevy app/ECS/reflect/math/tasks/transform/asset/time/input.");
    println!("PASS: fixed ticks, keyboard press/hold/release, mouse resources, parent transforms.");
}

/// Inject one synthetic Space transition for the headless input assertions.
fn send_key(app: &mut App, window: Entity, state: ButtonState) {
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Space,
        logical_key: Key::Space,
        state,
        text: None,
        repeat: false,
        window,
    });
}

#[cfg(feature = "gpu")]
/// Request a real GPU device and validate a WGSL compute pipeline without presentation.
async fn check_gpu() -> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await?;
    let info = adapter.get_info();
    let (device, _queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await?;
    let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("RitaEngine toolchain WGSL check"),
        source: wgpu::ShaderSource::Wgsl(include_str!("check.wgsl").into()),
    });
    let _pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("RitaEngine toolchain pipeline check"),
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    if let Some(error) = error_scope.pop().await {
        return Err(error.into());
    }
    println!(
        "PASS: wgpu device and WGSL pipeline on {} ({:?}); presentation not tested.",
        info.name, info.backend
    );
    Ok(())
}
