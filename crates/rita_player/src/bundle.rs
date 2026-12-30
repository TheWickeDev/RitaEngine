//! Only prebuilt bytes cross the build-host boundary. No runtime file paths or importers.
pub(super) struct Bundle {
    pub key: &'static str,
    pub shaders: [&'static str; 4],
    pub tiles: &'static [u8],
    pub manifest: &'static str,
}

/// Embed a single verified cache directory per compiled backend, including its fallback texture.
macro_rules! embedded {
    ($name:literal) => {{
        Bundle {
            key: env!($name),
            shaders: [
                include_str!(concat!(env!("OUT_DIR"), "/", env!($name), "/room.wgsl")),
                include_str!(concat!(env!("OUT_DIR"), "/", env!($name), "/outline.wgsl")),
                include_str!(concat!(env!("OUT_DIR"), "/", env!($name), "/grading.wgsl")),
                include_str!(concat!(env!("OUT_DIR"), "/", env!($name), "/upscale.wgsl")),
            ],
            tiles: include_bytes!(concat!(env!("OUT_DIR"), "/", env!($name), "/tiles.rtx")),
            manifest: include_str!(concat!(env!("OUT_DIR"), "/", env!($name), "/manifest.json")),
        }
    }};
}

/// Resolve the exact backend before starting the window. Never use a different backend's package.
pub(super) fn bundle(backend: &str) -> anyhow::Result<Bundle> {
    Ok(match backend {
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        "vulkan" => embedded!("RITA_KEY_vulkan"),
        #[cfg(windows)]
        "dx12" => embedded!("RITA_KEY_dx12"),
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        "metal" => embedded!("RITA_KEY_metal"),
        _ => anyhow::bail!("no cooked render assets for {backend}"),
    })
}

/// Check the compiled backend matrix and independently reopen every embedded texture and manifest.
#[test]
fn packaged_assets_match_backend() {
    use std::collections::HashSet;
    let mut keys = HashSet::new();
    for &(name, _) in rita_render_wgpu::BACKENDS {
        let b = bundle(name).unwrap();
        let m: serde_json::Value = serde_json::from_str(b.manifest).unwrap();
        assert_eq!(m["renderer"], name);
        assert_eq!(m["schema"], 1);
        assert_eq!(m["target"], env!("RITA_COOK_TARGET"));
        assert!(keys.insert(b.key));
        let tex = rita_render::cooked::unpack(b.tiles).unwrap();
        assert_eq!((tex.width, tex.height), (2, 2));
        assert_eq!(
            tex.rgba,
            &[
                255, 255, 255, 255, 224, 224, 224, 255, 224, 224, 224, 255, 255, 255, 255, 255
            ]
        );
        assert!(tex.bc1.is_none());
    }
    assert!(bundle("gles").is_err());
}
