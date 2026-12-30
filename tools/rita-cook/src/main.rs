//! Cook the bundled Station render inputs without linking a renderer or opening a device.
use anyhow::{Result, ensure};
use rita_cook::{NAGA, cook, wgsl};
use std::path::Path;

/// Accept one explicit target, renderer, compression and cache root. Print the verified directory.
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    ensure!(
        args.len() == 4,
        "usage: rita-cook TARGET RENDERER rgba8|bc1 OUT"
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Path::new(&args[3]);
    let key = cook(&root, out, &args[0], &args[1], &args[2], NAGA, wgsl)?;
    println!("{}", out.join(key).display());
    Ok(())
}
