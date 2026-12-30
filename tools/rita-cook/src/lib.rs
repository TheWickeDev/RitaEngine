//! Offline Station render asset cooker. Output directories are immutable and content addressed.
mod texture;
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
pub use texture::texture;

pub const FILES: [&str; 4] = ["room.wgsl", "outline.wgsl", "grading.wgsl", "upscale.wgsl"];
pub const NAGA: &str = "naga-30.0.1-wgsl-v1";

/// Restrict the current wgpu package matrix to the same targets as Player.
pub fn backends(target: &str) -> Result<&'static [&'static str]> {
    Ok(match target {
        "x86_64-pc-windows-msvc" | "i686-pc-windows-msvc" => &["vulkan", "dx12"],
        "x86_64-unknown-linux-gnu" | "aarch64-linux-android" => &["vulkan"],
        "aarch64-apple-darwin" | "x86_64-apple-darwin" | "aarch64-apple-ios" => &["metal"],
        _ => anyhow::bail!("unsupported target {target}"),
    })
}

/// Validate and emit portable WGSL offline. Driver pipeline compilation stays on the device.
pub fn wgsl(_target: &str, _backend: &str, _name: &str, source: &str) -> Result<Vec<u8>> {
    let module = naga::front::wgsl::parse_str(source)
        .map_err(|e| anyhow::anyhow!("{}", e.emit_to_string(source)))?;
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)?;
    let text =
        naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty())?;
    Ok(text.into_bytes())
}

/// Produce a coherent set of five files. Include source, recipe and actual compiler output digests.
pub fn cook(
    root: &Path,
    out: &Path,
    target: &str,
    backend: &str,
    compression: &str,
    compiler: &str,
    compile: impl Fn(&str, &str, &str, &str) -> Result<Vec<u8>>,
) -> Result<String> {
    ensure!(
        backends(target)?.contains(&backend),
        "unsupported renderer {backend} for {target}"
    );
    ensure!(
        matches!(compression, "rgba8" | "bc1"),
        "unknown compression {compression}"
    );
    ensure!(!compiler.is_empty(), "missing compiler identity");
    let mut files = Vec::new();
    let mut entries = Vec::new();
    for name in FILES.into_iter().chain(["tiles.png"]) {
        let source = if name == "tiles.png" {
            root.join("crates/rita_demo/assets")
        } else {
            root.join("crates/rita_render_wgpu/src")
        }
        .join(name);
        let input = fs::read(&source).with_context(|| source.display().to_string())?;
        let (file, data) = if name == "tiles.png" {
            ("tiles.rtx", texture(&input, compression == "bc1")?)
        } else {
            (
                name,
                compile(target, backend, name, std::str::from_utf8(&input)?).context(name)?,
            )
        };
        ensure!(!data.is_empty(), "empty output {file}");
        entries.push(
            serde_json::json!({"source":name,"sha256":format!("{:x}",Sha256::digest(&input)),
            "file":file,"cooked_sha256":format!("{:x}",Sha256::digest(&data))}),
        );
        files.push((file, data));
    }
    let tex = rita_render::cooked::unpack(&files[4].1).context("invalid cooked texture")?;
    let manifest = serde_json::json!({"schema":1,"target":target,"renderer":backend,"compression":compression,
        "compiler":compiler,"texture_recipe":"srgb-straight-box-bc1-two-colors-v1",
        "texture":if tex.bc1.is_some(){"rgba8+bc1"}else{"rgba8"},"assets":entries});
    let bytes = serde_json::to_vec_pretty(&manifest)?;
    let key = format!("{:x}", Sha256::digest(&bytes));
    files.push(("manifest.json", bytes));
    let dest = out.join(&key);
    if !dest.exists() {
        fs::create_dir_all(out)?;
        let tmp = tempfile::tempdir_in(out)?;
        for (name, data) in &files {
            fs::write(tmp.path().join(name), data)?
        }
        if let Err(e) = fs::rename(tmp.path(), &dest)
            && !dest.is_dir()
        {
            return Err(e.into());
        }
    }
    for (name, data) in files {
        ensure!(
            fs::read(dest.join(name))? == data,
            "damaged cache entry {key}/{name}"
        );
    }
    Ok(key)
}

/// Pin the matrix and prove that recipe, source and compiler changes cannot reuse stale files.
#[test]
fn variant_keys_and_failure_isolation() -> Result<()> {
    use std::collections::HashSet;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let out = root.join("cache");
    let src = root.join("crates/rita_render_wgpu/src");
    let assets = root.join("crates/rita_demo/assets");
    fs::create_dir_all(&src)?;
    fs::create_dir_all(&assets)?;
    fs::write(
        assets.join("tiles.png"),
        include_bytes!("../../../crates/rita_demo/assets/tiles.png"),
    )?;
    for file in FILES {
        fs::write(src.join(file), "@compute @workgroup_size(1) fn main() {}")?
    }
    let mut keys = HashSet::new();
    let win = "x86_64-pc-windows-msvc";
    for target in [
        win,
        "i686-pc-windows-msvc",
        "x86_64-unknown-linux-gnu",
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "aarch64-apple-ios",
        "aarch64-linux-android",
    ] {
        for backend in backends(target)? {
            for compression in ["rgba8", "bc1"] {
                let key = cook(root, &out, target, backend, compression, NAGA, wgsl)?;
                assert!(keys.insert(key));
            }
        }
    }
    assert_eq!(keys.len(), 18);
    let standard = || cook(root, &out, win, "vulkan", "rgba8", NAGA, wgsl);
    let key = standard()?;
    assert!(keys.contains(&key));
    assert!(cook(root, &out, win, "metal", "rgba8", NAGA, wgsl).is_err());
    assert!(cook(root, &out, win, "vulkan", "astc", NAGA, wgsl).is_err());
    assert!(backends("unlisted").is_err());
    let alternate = cook(
        root,
        &out,
        win,
        "vulkan",
        "rgba8",
        "fixture-v1",
        |t, b, n, _| Ok(format!("{t}/{b}/{n}").into_bytes()),
    )?;
    assert!(keys.insert(alternate.clone()));
    assert_eq!(
        fs::read_to_string(out.join(alternate).join(FILES[0]))?,
        format!("{win}/vulkan/room.wgsl")
    );
    assert!(keys.insert(cook(
        root,
        &out,
        win,
        "vulkan",
        "rgba8",
        "compiler-v2",
        wgsl
    )?));
    fs::write(
        src.join(FILES[0]),
        "// same IR\n@compute @workgroup_size(1) fn main() {}",
    )?;
    let changed = standard()?;
    assert!(keys.insert(changed.clone()));
    fs::write(out.join(changed).join("tiles.rtx"), b"broken")?;
    assert!(standard().is_err());
    fs::write(src.join(FILES[0]), "not valid WGSL")?;
    assert!(standard().is_err());
    assert_eq!(fs::read_dir(&out)?.count(), keys.len());
    assert!(out.join(key).join("manifest.json").is_file());
    Ok(())
}
