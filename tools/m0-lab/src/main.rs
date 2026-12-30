//! CLI entry point for independently reproducible M0 validation modes.

/// Parse mode/backend/resolution/duration, then invoke the selected host on the main thread.
fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("assets");
    if mode == "assets" {
        return rita_m0::assets::verify_assets();
    }
    #[cfg(feature = "gpu")]
    {
        let backend = args.get(1).map(String::as_str).unwrap_or("vulkan");
        let width: u32 = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(320);
        anyhow::ensure!(width == 320 || width == 640, "width must be 320 or 640");
        let height = width * 9 / 16;
        let seconds: u64 = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(0);
        match mode {
            "gpu" => return rita_m0::renderer::verify_gpu(backend, width, height),
            #[cfg(feature = "player")]
            "window" => return rita_m0::standalone::run(backend, width, height, seconds),
            #[cfg(all(feature = "editor", windows))]
            "editor" => return rita_m0::editor::run(backend, width, height, seconds),
            _ => {
                let _ = seconds;
            }
        }
    }
    anyhow::bail!(
        "Usage: rita-m0 assets | gpu BACKEND WIDTH | window/editor BACKEND WIDTH SECONDS\nUse --features player for window; --features editor for Windows GPUI; desktop enables both. SECONDS=0 means interactive."
    )
}
