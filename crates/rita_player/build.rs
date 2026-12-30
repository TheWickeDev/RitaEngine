//! Host-only step. Cargo builds the cooker for HOST and embeds packages for TARGET.
use rita_cook::{FILES, NAGA, backends, cook, wgsl};
use std::{env, path::PathBuf};

/// Track inputs explicitly and export only fully verified directories to the Player build.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let target = env::var("TARGET")?;
    println!("cargo:rustc-env=RITA_COOK_TARGET={target}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=RITA_COOK_COMPRESSION");
    for file in FILES {
        println!("cargo:rerun-if-changed=../rita_render_wgpu/src/{file}");
    }
    println!("cargo:rerun-if-changed=../rita_demo/assets/tiles.png");
    let compression = env::var("RITA_COOK_COMPRESSION").unwrap_or_else(|_| "rgba8".into());
    for backend in backends(&target)? {
        let key = cook(&root, &out, &target, backend, &compression, NAGA, wgsl)?;
        println!("cargo:rustc-env=RITA_KEY_{backend}={key}");
    }
    Ok(())
}
