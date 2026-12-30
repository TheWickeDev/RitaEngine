//! Station comparisons usable without GPUI, including on the i686 GPU test binary.
use super::super::{Renderer, instance, loaded_runtime};
use super::{presentation_target, read_target};
use rita_render::{
    RenderOutput,
    passes::Attachment,
    viewport::{PreviewMode, SafeArea, ViewportPlan, sample_axes},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Layout {
    label: &'static str,
    surface: (u32, u32),
    scale: f64,
    insets: [f64; 4],
}

const LAYOUTS: [Layout; 7] = [
    Layout {
        label: "desktop-100",
        surface: (1001, 601),
        scale: 1.,
        insets: [0.; 4],
    },
    Layout {
        label: "desktop-150",
        surface: (1502, 902),
        scale: 1.5,
        insets: [0.; 4],
    },
    Layout {
        label: "retina-200",
        surface: (2002, 1202),
        scale: 2.,
        insets: [0.; 4],
    },
    Layout {
        label: "left",
        surface: (2532, 1170),
        scale: 3.,
        insets: [47., 0., 0., 21.],
    },
    Layout {
        label: "portrait",
        surface: (1170, 2532),
        scale: 3.,
        insets: [0., 47., 0., 34.],
    },
    Layout {
        label: "right",
        surface: (2532, 1170),
        scale: 3.,
        insets: [0., 0., 47., 21.],
    },
    Layout {
        label: "small",
        surface: (319, 179),
        scale: 1.,
        insets: [0.; 4],
    },
];

/// Check the complete presented surface, including unsafe margins, against the unscaled color buffer.
fn verify_layout(
    layout: &Layout,
    plan: ViewportPlan,
    output: RenderOutput,
    source: &[u8],
    pixels: &[u8],
) {
    let (w, h) = layout.surface;
    let (x0, y0) = plan.origin;
    let (dw, dh) = plan.display;
    let [l, t, r, b] = layout.insets.map(|v| (v * layout.scale).ceil() as u32);
    assert!(x0 >= l && y0 >= t && x0 + dw <= w - r && y0 + dh <= h - b);
    assert_eq!(x0 - l, (w - l - r - dw) / 2);
    assert_eq!(y0 - t, (h - t - b - dh) / 2);
    let [sx, sy] = sample_axes((output.width, output.height), plan.display, output.grid);
    for (x, y) in [(0, 0), (dw - 1, dh - 1), (dw / 2, dh / 2)] {
        assert_eq!(
            output.pick_texel(plan, (x + x0, y + y0)),
            Some((sx.texel(x), sy.texel(y)))
        );
    }
    for point in [
        (x0 + dw, y0),
        (x0, y0 + dh),
        (x0.wrapping_sub(1), y0),
        (x0, y0.wrapping_sub(1)),
    ] {
        assert_eq!(output.pick_texel(plan, point), None);
    }
    assert_eq!(pixels.len(), (w * h * 4) as usize);
    for (i, rgba) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let x = (i as u32 % w).wrapping_sub(x0);
        let y = (i as u32 / w).wrapping_sub(y0);
        let expected = if x < dw && y < dh {
            let j = ((sy.texel(y) * output.width + sx.texel(x)) * 4) as usize;
            &source[j..j + 4]
        } else {
            // The surface is cleared in linear light to (0.018, 0.025, 0.04, 1).
            &[36, 44, 56, 255][..]
        };
        assert!(
            rgba.iter().zip(expected).all(|(a, b)| a.abs_diff(*b) <= 1),
            "{} pixel {i}: {rgba:?} vs {expected:?}",
            layout.label
        );
    }
}

/// Compare raw attachment samples at equal camera time, before viewport scaling or compression.
fn compare_pose(path: &Path, color: &[u8], depth: &[u8], edges: &[u8]) -> anyhow::Result<Value> {
    let bytes = fs::read(path)?;
    anyhow::ensure!(
        bytes.len() == color.len() + depth.len() + edges.len(),
        "unexpected sample size {path:?}"
    );
    let (rgb, other) = bytes.split_at(color.len());
    let (z, mask) = other.split_at(depth.len());
    let mut colors = 0usize;
    let mut peak = 0;
    for (a, b) in rgb.as_chunks::<4>().0.iter().zip(color.as_chunks::<4>().0) {
        let delta = (0..4).map(|i| a[i].abs_diff(b[i])).max().unwrap();
        colors += usize::from(delta > 1);
        peak = peak.max(delta);
    }
    let mut depths = 0usize;
    let mut coverage = 0usize;
    for (a, b) in z.as_chunks::<4>().0.iter().zip(depth.as_chunks::<4>().0) {
        let (a, b) = (f32::from_le_bytes(*a), f32::from_le_bytes(*b));
        anyhow::ensure!(
            (0.0..=1.).contains(&a) && (0.0..=1.).contains(&b),
            "invalid depth"
        );
        coverage += usize::from((a == 1.) != (b == 1.));
        depths += usize::from((a - b).abs() > 1e-5);
    }
    let outlines = mask.iter().zip(edges).filter(|(a, b)| a != b).count();
    let n = edges.len();
    let diff = json!({"pixels":n,"color":colors,"peak":peak,"depth":depths,"coverage":coverage,"outline":outlines});
    anyhow::ensure!(
        colors <= n / 500 && outlines <= n / 500 && depths <= n / 1000 && coverage <= n / 1000,
        "Station threshold exceeded {path:?}: {diff}"
    );
    Ok(diff)
}

/// Replay two styles, two projections and two resolutions at four yaw/pitch/zoom samples each.
#[test]
#[ignore = "requires a local GPU"]
fn station_display_quality() -> anyhow::Result<()> {
    let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
    let out = std::env::var_os("RITA_QUALITY_DIR").map(PathBuf::from);
    let reference = std::env::var_os("RITA_QUALITY_REFERENCE").map(PathBuf::from);
    let compared_to = if let Some(dir) = &reference {
        let meta: Value = serde_json::from_slice(&fs::read(dir.join("quality.json"))?)?;
        anyhow::ensure!(
            meta["version"] == 1
                && meta["presentations"] == 224
                && meta["poses"]
                    .as_array()
                    .is_some_and(|poses| poses.len() == 32),
            "reference is incomplete or from a different workload"
        );
        Some(json!({"os":meta["os"],"arch":meta["arch"],"backend":meta["capabilities"]["backend"]}))
    } else {
        None
    };
    if let Some(dir) = &out {
        fs::create_dir(dir)?;
    }
    let instance = instance(&backend)?;
    let mut renderer = pollster::block_on(Renderer::new(&instance, None, 320, 180))?;
    renderer.configure_present(wgpu::TextureFormat::Rgba8UnormSrgb)?;
    let mut runtime = loaded_runtime()?;
    let mut poses = Vec::new();
    let mut rectangles = Vec::new();
    for case in 0..8 {
        let mut first = Vec::new();
        for quarter in 0..4 {
            let time = 15. * case as f64 + 3.75 * quarter as f64;
            assert_eq!(runtime.sample_baseline(time), case);
            let size = runtime.pixel_size((0, 0));
            let base = PreviewMode::Pixel.plan(size, size).unwrap();
            let mut scene = runtime.render_viewport(16. / 9., base);
            let raster = scene.grid.map_or(size, |g| g.raster_size());
            renderer.resize_targets(raster.0, raster.1)?;
            let outline = scene.outline.take().unwrap();
            let bare = renderer.submit(&scene, None, false)?;
            let plain = read_target(
                &renderer,
                renderer.attachment(bare, Attachment::Color).unwrap(),
            );
            let depth = read_target(
                &renderer,
                renderer.attachment(bare, Attachment::Depth).unwrap(),
            );
            let mut filled = 0;
            for word in depth.as_chunks::<4>().0 {
                let z = f32::from_le_bytes(*word);
                assert!((0.0..=1.).contains(&z));
                filled += usize::from(z < 1.);
            }
            assert!(filled > 0 && filled < depth.len() / 4);
            scene.outline = Some(outline);
            let full = renderer.submit(&scene, None, false)?;
            let color = read_target(
                &renderer,
                renderer.attachment(full, Attachment::Color).unwrap(),
            );
            let edges: Vec<u8> = color
                .as_chunks::<4>()
                .0
                .iter()
                .zip(plain.as_chunks::<4>().0)
                .map(|(a, b)| u8::from(a != b))
                .collect();
            let strokes = edges.iter().filter(|&&v| v != 0).count();
            assert!(strokes > 0 && strokes < edges.len());
            if quarter == 0 {
                first = color.clone();
            } else {
                assert!(color != first);
            }
            let file = format!("case-{case}-{quarter}.bin");
            let diff = reference
                .as_ref()
                .map(|dir| compare_pose(&dir.join(&file), &color, &depth, &edges))
                .transpose()?;
            if let Some(dir) = &out {
                fs::write(dir.join(file), [color.as_slice(), &depth, &edges].concat())?;
            }
            for layout in &LAYOUTS {
                let area =
                    SafeArea::from_insets(layout.surface, layout.scale, layout.insets).unwrap();
                let plan = area.plan(PreviewMode::Pixel, size).unwrap();
                let target = presentation_target(&renderer, layout.surface);
                let view = target.create_view(&Default::default());
                let frame = runtime.render_viewport(16. / 9., plan);
                let output = renderer.submit(&frame, Some((&view, plan)), false)?;
                let pixels = read_target(&renderer, &target);
                verify_layout(layout, plan, output, &color, &pixels);
                let actual = read_target(
                    &renderer,
                    renderer.attachment(output, Attachment::Depth).unwrap(),
                );
                assert!(
                    depth == actual,
                    "depth changed: {}, case {case} at {time}",
                    layout.label
                );
                if case < 2 && quarter == 0 {
                    rectangles.push(json!({"layout":layout.label,"surface":layout.surface,"scale":layout.scale,
                        "insets":layout.insets,"source":size,"origin":plan.origin,"display":plan.display}));
                }
                #[cfg(feature = "editor")]
                if let Some(dir) = &out
                    && case == 1
                    && quarter == 0
                {
                    image::save_buffer(
                        dir.join(format!("{}.png", layout.label)),
                        &pixels,
                        layout.surface.0,
                        layout.surface.1,
                        image::ColorType::Rgba8,
                    )?;
                }
            }
            renderer.check_errors()?;
            poses.push(
                json!({"case":case,"quarter":quarter,"raster":raster,"depth_pixels":filled,
                "outline_pixels":strokes,"diff":diff}),
            );
        }
        eprintln!("Station {backend} case {case} passed");
    }
    let summary = json!({"version":1,"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "capabilities":renderer.capability_report(),"compared_to":compared_to,"layouts":rectangles,"poses":poses,
        "presentations":poses.len()*LAYOUTS.len()});
    if let Some(dir) = out {
        fs::write(
            dir.join("quality.json"),
            serde_json::to_vec_pretty(&summary)?,
        )?;
    }
    Ok(())
}
