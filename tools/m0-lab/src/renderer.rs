//! GPU integration checks using the engine's wgpu backend and the laboratory runtime.

use crate::{metrics::Metrics, runtime::Runtime};
pub use rita_render_wgpu::{Frame, Renderer, fit_viewport, instance};
use std::time::{Duration, Instant};

/// A worker owns only candidate assets, never the live runtime or presentation surface.
pub struct RenderReload {
    assets: rita_demo::runtime::RenderAssets,
    shaders: rita_render_wgpu::ShaderUpdate,
}

impl RenderReload {
    /// Read a bounded checkout-local batch on a worker, allowing at most one per Preview.
    pub fn start(
        renderer: &Renderer,
    ) -> std::io::Result<std::thread::JoinHandle<anyhow::Result<Self>>> {
        let compiler = renderer.shader_compiler();
        let limit = renderer.device.limits().max_texture_dimension_2d;
        std::thread::Builder::new()
            .name("rita-render-reload".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates");
                Self::prepare(compiler, limit, |key| {
                    use std::io::Read;
                    let max = if key.ends_with(".png") {
                        16 * 1024 * 1024
                    } else {
                        1024 * 1024
                    };
                    let path = root.join(key).canonicalize()?;
                    anyhow::ensure!(
                        path.starts_with(root.canonicalize()?) && path.is_file(),
                        "invalid render source {key}"
                    );
                    let mut bytes = Vec::new();
                    std::fs::File::open(path)?
                        .take(max + 1)
                        .read_to_end(&mut bytes)?;
                    anyhow::ensure!(bytes.len() as u64 <= max, "oversized render source {key}");
                    Ok(bytes)
                })
            })
    }

    /// Stage every file through the same reader and compile a complete candidate set.
    fn prepare(
        compiler: rita_render_wgpu::ShaderCompiler,
        limit: u32,
        read: impl Fn(&str) -> anyhow::Result<Vec<u8>> + Sync,
    ) -> anyhow::Result<Self> {
        use anyhow::Context;
        let assets = pollster::block_on(rita_demo::runtime::RenderAssets::stage(
            |key| read(&format!("rita_demo/assets/{key}")).with_context(|| key.to_owned()),
            limit,
        ))?;
        let mut sources = std::array::from_fn(|_| String::new());
        for (file, slot) in rita_render_wgpu::SHADER_FILES.into_iter().zip(&mut sources) {
            *slot = String::from_utf8(read(&format!("rita_render_wgpu/src/{file}")).context(file)?)
                .context(file)?;
        }
        let shaders = pollster::block_on(compiler.compile(sources))?;
        Ok(Self { assets, shaders })
    }

    /// Commit under exclusive host ownership after live entity and device checks.
    pub fn apply(self, runtime: &mut Runtime, renderer: &mut Renderer) -> anyhow::Result<u64> {
        runtime.install_render_assets(self.assets, || renderer.install_shaders(self.shaders))
    }
}

/// 選定經典對照組並等候匯入與階層傳播，保持既有六物件離屏測試可比較。
fn loaded_runtime() -> anyhow::Result<Runtime> {
    let mut runtime = Runtime::try_new()?;
    runtime.select_scenario(rita_demo::runtime::Scenario::Classic);
    let deadline = Instant::now() + Duration::from_secs(5);
    while runtime.scene_objects == 0 {
        runtime.update(Duration::ZERO);
        anyhow::ensure!(
            runtime.scene_diagnostics.is_empty(),
            "scene: {:?}",
            runtime.scene_diagnostics
        );
        anyhow::ensure!(Instant::now() < deadline, "scene load timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(runtime)
}

/// 驗證載入場景後的真實網格提交、讀回及顏色，並回報時間。
pub fn verify_gpu(backend: &str, width: u32, height: u32) -> anyhow::Result<()> {
    let instance = instance(backend)?;
    let mut renderer = pollster::block_on(Renderer::new(&instance, None, width, height))?;
    let mut runtime = loaded_runtime()?;
    let mut metrics = Metrics::default();
    let mut received = 0;
    let deadline = Instant::now() + Duration::from_secs(15);
    while received < 120 {
        let start = Instant::now();
        runtime.update(Duration::from_secs_f64(1.0 / 60.0));
        renderer.submit(
            &runtime.render_frame(width as f32 / height as f32),
            None,
            true,
        )?;
        if let Some(frame) = renderer.take_frame()? {
            let colors: std::collections::HashSet<_> = frame
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| [p[0], p[1], p[2]])
                .collect();
            anyhow::ensure!(
                colors.len() >= 6,
                "blank/invalid render: {} colors",
                colors.len()
            );
            metrics.record("readback_ms", frame.readback_ms);
            metrics.record("readback_age_submissions", frame.age as f64);
            if let Some(value) = frame.gpu_ms {
                metrics.record("gpu_room_ms", value);
            }
            received += 1;
        }
        metrics.record(
            "cpu_update_encode_poll_ms",
            start.elapsed().as_secs_f64() * 1000.0,
        );
        anyhow::ensure!(Instant::now() < deadline, "GPU verification timeout");
        std::thread::sleep(Duration::from_millis(2));
    }
    println!(
        "{}",
        serde_json::json!({"mode":"gpu", "adapter":renderer.info, "capabilities":renderer.capability_report(), "resolution":[width,height], "frames":received,"metrics":metrics.report()})
    );
    renderer.check_errors()
}

#[cfg(test)]
mod tests {
    mod quality;
    mod variants;

    /// 提交並等候唯一一張待讀回影像，核對像素測試所使用的提交 ID。
    fn read_scene(renderer: &mut super::Renderer, frame: &rita_render::RenderFrame) -> Vec<u8> {
        let submitted = renderer.submit(frame, None, true).unwrap();
        let deadline = super::Instant::now() + super::Duration::from_secs(5);
        loop {
            if let Some(image) = renderer.take_frame().unwrap() {
                assert_eq!(image.id, submitted.frame_id);
                // Missing pass boundaries must never reuse a previous submission's timestamps.
                assert_eq!(
                    image.gpu_frame_ms.is_some(),
                    image.gpu_ms.is_some() && frame.shadow.enabled && frame.grading.is_some()
                );
                return image.rgba;
            }
            assert!(super::Instant::now() < deadline, "GPU readback timed out");
            std::thread::sleep(super::Duration::from_millis(2));
        }
    }

    /// Build two adjacent white quads with independently controlled depth, normals and IDs.
    fn outline_quads(
        frame: &mut rita_render::RenderFrame,
        perspective: bool,
        distance: f32,
        gap: f32,
        fold: bool,
        split: bool,
    ) {
        use rita_render::Vertex;
        let (n, f) = (0.25, 80.);
        let view = frame.outline.as_mut().unwrap();
        view.clip = [n, f];
        view.perspective = perspective;
        frame.view_projection = if perspective {
            [
                1.,
                0.,
                0.,
                0.,
                0.,
                1.,
                0.,
                0.,
                0.,
                0.,
                f / (n - f),
                -1.,
                0.,
                0.,
                n * f / (n - f),
                0.,
            ]
        } else {
            [
                1.,
                0.,
                0.,
                0.,
                0.,
                1.,
                0.,
                0.,
                0.,
                0.,
                1. / (n - f),
                0.,
                0.,
                0.,
                n / (n - f),
                1.,
            ]
        };
        let quad = |x: f32, d: f32, normal| {
            let scale = if perspective { d } else { 1. };
            [[x, -0.75], [x + 0.75, -0.75], [x + 0.75, 0.75], [x, 0.75]].map(|[u, v]| Vertex {
                position: [u * scale, v * scale, -d],
                normal,
                uv: [0.; 2],
            })
        };
        let front = [0., 0., 1.];
        let left = quad(-0.75, distance, front);
        let right = quad(0., distance + gap, if fold { [1., 0., 0.] } else { front });
        frame.objects.truncate(1);
        let object = &mut frame.objects[0];
        object.model = [
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
        ];
        object.mesh.key.revision += 1;
        if split {
            object.mesh.vertices = left.into();
            object.mesh.indices = vec![0, 1, 2, 0, 2, 3].into();
            let mut other = object.clone();
            other.id += 1;
            other.mesh.key.id += 1;
            other.mesh.vertices = right.into();
            frame.objects.push(other);
        } else {
            object.mesh.vertices = [left, right].concat().into();
            object.mesh.indices = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7].into();
        }
    }

    /// Isolate all three edge signals and measure inner stroke width before presentation.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn outline_readback() {
        use rita_render::passes::Attachment::{Depth, Normal, ObjectId};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 640, 360)).unwrap();
        let runtime = super::loaded_runtime().unwrap();
        let mut frame = runtime.render_frame(16. / 9.);
        #[cfg(feature = "editor")]
        if std::env::var_os("RITA_OUTLINE_EVIDENCE").is_some() {
            let mut preview = frame.clone();
            for width in [0, 1, 2] {
                preview.outline.as_mut().unwrap().settings.width = width;
                let pixels = read_scene(&mut renderer, &preview);
                image::save_buffer(
                    format!("../../logs/m2-06-{backend}-{width}.png"),
                    &pixels,
                    640,
                    360,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
        renderer.resize_targets(96, 64).unwrap();
        frame.shadow.enabled = false;
        frame.outline.as_mut().unwrap().settings = rita_render::OutlineSettings {
            width: 1,
            color: [0.; 3],
            depth_threshold: 0.2,
            normal_cosine: 0.5,
        };
        let material = &mut frame.objects[0].material;
        material.texture = None;
        material.options.unlit = true;
        material.base_color = [1.; 4];
        material.key.revision += 1;
        let red = |pixels: &[u8], x: usize| pixels[(32 * 96 + x) * 4];
        for perspective in [false, true] {
            for d in [2., 40.] {
                for (gap, fold, split, edge) in [
                    (0., false, false, false),
                    (0.05, false, false, false),
                    (0.5, false, false, true),
                    (0., true, false, true),
                    (0., false, true, true),
                ] {
                    outline_quads(&mut frame, perspective, d, gap, fold, split);
                    let pixels = read_scene(&mut renderer, &frame);
                    assert_eq!(
                        red(&pixels, 47),
                        if edge { 0 } else { 255 },
                        "perspective={perspective} d={d} gap={gap} fold={fold} split={split}"
                    );
                    assert_eq!(red(&pixels, 48), 255);
                }
            }
        }
        let attachments = |renderer: &mut super::Renderer, frame: &rita_render::RenderFrame| {
            let output = renderer.submit(frame, None, false).unwrap();
            [Depth, Normal, ObjectId]
                .map(|role| read_target(renderer, renderer.attachment(output, role).unwrap()))
        };
        let original = attachments(&mut renderer, &frame);
        for width in 0..=4 {
            frame.outline.as_mut().unwrap().settings.width = width;
            let pixels = read_scene(&mut renderer, &frame);
            for x in 12..84 {
                let ink = x < 12 + width || (48 - width..48).contains(&x) || x >= 84 - width;
                assert_eq!(
                    red(&pixels, x as usize),
                    if ink { 0 } else { 255 },
                    "x={x} width={width}"
                );
            }
            assert!(original == attachments(&mut renderer, &frame));
        }
        frame.objects[0].material.options.no_outline = true;
        let masked = read_scene(&mut renderer, &frame);
        assert_eq!(red(&masked, 12), 255);
        assert_eq!(red(&masked, 47), 255);
        assert_eq!(red(&masked, 83), 0);
        frame.debug_view = rita_render::DebugView::Normals;
        let debug = read_scene(&mut renderer, &frame);
        let saved = frame.outline.take();
        assert!(debug == read_scene(&mut renderer, &frame));
        frame.outline = saved;
        frame.outline.as_mut().unwrap().clip = [0., 1.];
        let last = renderer.frame_id;
        assert!(renderer.submit(&frame, None, false).is_err());
        assert_eq!(last, renderer.frame_id);
        eprintln!(
            "{backend} outline: 20 signal cases, widths 0..4, attachments unchanged, mask and debug bypass"
        );
        renderer.check_errors().unwrap();
    }

    /// Verify world-locked shadow depth, receiver coverage and dynamic caster updates.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn directional_shadow_readback() {
        use rita_render::passes::Attachment::{Color, ShadowDepth};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let runtime = super::loaded_runtime().unwrap();
        let mut frame = runtime.render_frame(16. / 9.);
        frame.outline = None;
        #[cfg(feature = "editor")]
        if std::env::var_os("RITA_SHADOW_EVIDENCE").is_some() {
            let mut preview = frame.clone();
            renderer.resize_targets(640, 360).unwrap();
            for (name, enabled, soft) in [
                ("off", false, false),
                ("hard", true, false),
                ("soft", true, true),
            ] {
                preview.shadow.enabled = enabled;
                preview.shadow.soft = soft;
                let pixels = read_scene(&mut renderer, &preview);
                image::save_buffer(
                    format!("../../logs/m2-05-{backend}-{name}.png"),
                    &pixels,
                    640,
                    360,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            renderer.resize_targets(320, 180).unwrap();
        }
        frame.objects.swap(1, 3);
        frame.objects.truncate(2);
        let floor = &mut frame.objects[0].material;
        floor.base_color = [1.; 4];
        floor.key.revision += 1;
        floor.texture = None;
        frame.objects[1].model = [
            0.4, 0., 0., 0., 0., 0.5, 0., 0., 0., 0., 0.4, 0., 0., 0.9, 0., 1.,
        ];
        frame.lighting.direction = [1., 1., 0.];
        frame.lighting.ambient = [0.1; 3];
        frame.lighting.direct = [0.9; 3];
        frame.lighting.ramp = vec![0., 1.];
        frame.shadow.soft = false;
        // Top-down orthographic camera, 40 pixels per world unit, rotating around Y.
        let camera = |angle: f32, tx: f32, tz: f32| {
            let (s, c) = angle.sin_cos();
            [
                c / 4.,
                s / 2.25,
                0.,
                0.,
                0.,
                0.,
                -0.1,
                0.,
                s / 4.,
                -c / 2.25,
                0.,
                0.,
                tx / 4.,
                tz / 2.25,
                0.5,
                1.,
            ]
        };
        let mut baseline = None;
        for step in 0..=12 {
            let angle = step as f32 * std::f32::consts::TAU / 12.;
            let (s, c) = angle.sin_cos();
            let (tx, tz) = (0.18 * s, 0.11 * (1. - c));
            frame.view_projection = camera(angle, tx, tz);
            let out = renderer.submit(&frame, None, false).unwrap();
            let map = renderer.attachment(out, ShadowDepth).unwrap();
            assert_eq!(
                (map.width(), map.height(), map.format()),
                (1024, 1024, wgpu::TextureFormat::Depth32Float)
            );
            let depth = read_target(&renderer, map);
            if let Some(previous) = &baseline {
                assert!(previous == &depth, "shadow drift at {step}");
            } else {
                baseline = Some(depth);
            }
            let pixels = read_target(&renderer, renderer.attachment(out, Color).unwrap());
            // Floor y=-0.1. Cube y=0.4..1.4 casts onto x=-1.9..-0.1.
            for ix in -20..=-6 {
                for iz in -6i32..=6 {
                    let (x, z) = (ix as f32 / 10., iz as f32 / 10.);
                    let u = (160. + 40. * (c * x + s * z + tx)) as usize;
                    let v = (90. - 40. * (s * x - c * z + tz)) as usize;
                    let red = pixels[(v * 320 + u) * 4];
                    if ix >= -18 && iz.abs() <= 3 {
                        assert!(red.abs_diff(89) <= 2, "leak step={step} {x},{z}: {red}");
                    } else if ix == -20 || iz.abs() >= 5 {
                        assert!(red >= 253, "acne step={step} {x},{z}: {red}");
                    }
                }
            }
        }
        frame.view_projection = camera(0., 0., 0.);
        let red = |pixels: &[u8], x: usize| pixels[(90 * 320 + x) * 4];
        let hard = read_scene(&mut renderer, &frame);
        frame.shadow.soft = true;
        let soft = read_scene(&mut renderer, &frame);
        assert!(soft != hard);
        assert!((78..100).any(|x| (92..253).contains(&red(&soft, x))));
        assert!(red(&soft, 120).abs_diff(89) <= 2);
        // A caster outside the camera must still shadow the visible floor.
        frame.view_projection = camera(0., 4.6, 0.);
        let clipped = read_scene(&mut renderer, &frame);
        assert_eq!(renderer.cache_stats().culled, 1);
        assert!(red(&clipped, 304).abs_diff(89) <= 2);
        frame.view_projection = camera(0., 0., 0.);
        for step in 0..=8 {
            let offset = step * 10;
            frame.objects[1].model[12] = offset as f32 / 40.;
            let moved = read_scene(&mut renderer, &frame);
            let edge = (75 + offset..95 + offset)
                .find(|&x| red(&moved, x) < 172)
                .unwrap();
            assert!(
                edge.abs_diff(84 + offset) <= 1,
                "edge drift {edge} at {step}"
            );
            assert!(red(&moved, 120 + offset).abs_diff(89) <= 2);
            assert!(red(&moved, 78 + offset) >= 253);
            if step == 8 {
                assert!(red(&moved, 120) >= 253);
            }
        }
        frame.shadow.enabled = false;
        let disabled = renderer.submit(&frame, None, false).unwrap();
        assert!(renderer.attachment(disabled, ShadowDepth).is_none());
        assert!(
            red(
                &read_target(&renderer, renderer.attachment(disabled, Color).unwrap()),
                200
            ) >= 253
        );
        frame.shadow.enabled = true;
        frame.shadow.center = [30., 0., 0.];
        assert!(red(&read_scene(&mut renderer, &frame), 200) >= 253);
        // A thin raised slab isolates receiver bias from the visible caster silhouette.
        frame.shadow.center = [0.; 3];
        frame.shadow.soft = false;
        frame.lighting.direction = [2., 1., 0.];
        frame.lighting.ramp = vec![0., 0.99, 1.];
        frame.objects[1].model[12] = 0.;
        frame.objects[1].model[5] = 0.005;
        frame.objects[1].model[13] = -0.075;
        assert!(red(&read_scene(&mut renderer, &frame), 142).abs_diff(89) <= 2);
        frame.shadow.bias = 0.08;
        assert!(red(&read_scene(&mut renderer, &frame), 142) >= 250);
        frame.shadow.bias = -1.;
        let last = renderer.frame_id;
        assert!(renderer.submit(&frame, None, false).is_err());
        assert_eq!(renderer.frame_id, last);
        eprintln!(
            "{backend} Shadow -> OpaqueCutout: 13 identical depth maps, 9 caster poses, hard/PCF, offscreen and bypass"
        );
        renderer.check_errors().unwrap();
    }

    /// Read a white floor under controlled lighting and check band endpoints and bypasses.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn lighting_ramp_readback() {
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        runtime
            .app
            .handle_event(rita_demo::runtime::HostEvent::Key {
                key: rita_demo::runtime::HostKey::KeyC,
                pressed: true,
            });
        runtime.update(super::Duration::from_millis(18));
        let mut frame = runtime.render_frame(16. / 9.);
        frame.objects.truncate(1);
        let material = &mut frame.objects[0].material;
        material.base_color = [1.; 4];
        material.texture = None;
        material.key.revision += 1;
        let mut sample = |frame: &rita_render::RenderFrame, expected: [u8; 3]| {
            let bytes = read_scene(&mut renderer, frame);
            let i = (90 * 320 + 160) * 4;
            let rgb = &bytes[i..i + 3];
            eprintln!("{backend} lighting expected={expected:?} actual={rgb:?}");
            assert!(rgb.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2));
            renderer.cache_stats()
        };
        // The bundled profile reaches its top band on the floor.
        sample(&frame, [255; 3]);
        frame.lighting.ambient = [0., 0.25, 1.];
        frame.lighting.direct = [1., 0.5, 0.5];
        frame.lighting.direction = [0., -1., 0.];
        frame.lighting.ramp = vec![0., 0.2, 0.7, 1.];
        let initial = sample(&frame, [0, 137, 255]);
        for (direction, rgb) in [
            ([1., 0., 0.], [0, 137, 255]),
            ([3., 1., 0.], [124, 160, 255]),
            ([4., 3., 0.], [218, 203, 255]),
            ([0., 2., 0.], [255, 225, 255]),
        ] {
            frame.lighting.direction = direction;
            assert_eq!(sample(&frame, rgb), initial);
        }
        frame.lighting.direction = [4., 3., 0.];
        frame.lighting.ramp = vec![0., 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 1.];
        assert_eq!(sample(&frame, [170, 179, 255]), initial);
        frame.lighting.ramp.clear();
        assert_eq!(sample(&frame, [203, 196, 255]), initial);
        frame.lighting.direct = [0.; 3];
        frame.lighting.ambient = [0.; 3];
        sample(&frame, [0; 3]);
        frame.objects[0].material.options.unlit = true;
        sample(&frame, [255; 3]);
        frame.debug_view = rita_render::DebugView::Normals;
        sample(&frame, [188, 255, 188]);
        let last = renderer.frame_id;
        frame.lighting.direction = [0.; 3];
        assert!(renderer.submit(&frame, None, false).is_err());
        assert_eq!(renderer.frame_id, last);
        renderer.check_errors().unwrap();
    }

    /// Measure sRGB decoding, linear tint, lighting, filtering and actual mip selection on a floor.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn material_sdr_readback() {
        use rita_render::{MaterialOptions, RenderTexture};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        runtime
            .app
            .handle_event(rita_demo::runtime::HostEvent::Key {
                key: rita_demo::runtime::HostKey::KeyC,
                pressed: true,
            });
        runtime.update(super::Duration::from_millis(18));
        let mut frame = runtime.render_frame(16. / 9.);
        frame.objects.truncate(1);
        // M2-03 compares continuous lighting against its original numerical reference.
        frame.lighting = rita_render::Lighting::default();
        let sample = |renderer: &mut super::Renderer,
                      frame: &rita_render::RenderFrame,
                      expected: [u8; 3]| {
            let bytes = read_scene(renderer, frame);
            let i = (90 * 320 + 160) * 4;
            let rgb = &bytes[i..i + 3];
            eprintln!("{backend} expected={expected:?} actual={rgb:?}");
            assert!(rgb.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2));
            assert_eq!(bytes[i + 3], 255);
        };
        let floor = &mut frame.objects[0];
        floor.material.options = MaterialOptions {
            unlit: true,
            ..Default::default()
        };
        floor.material.base_color = [0.5, 0.5, 1., 1.];
        floor.material.texture = Some(RenderTexture {
            bc1: None,
            revision: 100,
            width: 1,
            height: 1,
            rgba8: vec![128, 255, 128, 255].into(),
        });
        sample(&mut renderer, &frame, [92, 188, 128]);
        frame.objects[0].material.options.unlit = false;
        sample(&mut renderer, &frame, [90, 184, 126]);
        let floor = &mut frame.objects[0];
        let original = floor.mesh.clone();
        floor.mesh.key.revision += 1;
        for vertex in std::sync::Arc::make_mut(&mut floor.mesh.vertices) {
            vertex.uv = [0.375, 0.5];
        }
        floor.material.key.revision += 1;
        floor.material.options.unlit = true;
        floor.material.base_color = [1.; 4];
        floor.material.uv_scale = [1.; 2];
        floor.material.texture = Some(RenderTexture {
            bc1: None,
            revision: 101,
            width: 2,
            height: 1,
            rgba8: vec![0, 0, 0, 255, 255, 255, 255, 255].into(),
        });
        sample(&mut renderer, &frame, [0; 3]);
        let before = renderer.cache_stats();
        frame.objects[0].material.options.smooth_minification = true;
        sample(&mut renderer, &frame, [0; 3]);
        frame.objects[0].material.options.linear_filter = true;
        sample(&mut renderer, &frame, [137; 3]);
        assert_eq!(
            renderer.cache_stats().texture_uploads,
            before.texture_uploads
        );
        let floor = &mut frame.objects[0];
        floor.mesh = original;
        floor.material.key.revision += 1;
        floor.material.uv_scale = [4096.; 2];
        floor.material.options.linear_filter = false;
        floor.material.options.smooth_minification = false;
        floor.material.options.mipmaps = true;
        sample(&mut renderer, &frame, [188; 3]);
        frame.objects[0].material.options.linear_filter = true;
        sample(&mut renderer, &frame, [188; 3]);
        assert_eq!(
            renderer.cache_stats().texture_uploads,
            before.texture_uploads + 1
        );
        renderer.check_errors().unwrap();
    }

    /// 比較四種測試情境的像素，核對層篩選、鏡位共用資源和循環復原。
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn station_scenarios_readback() {
        use rita_demo::runtime::{CameraCommand, CameraRig, Scenario};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        let mut images = Vec::new();
        for preset in Scenario::ALL {
            runtime.cycle_scenario();
            assert_eq!(runtime.scenario(), preset);
            let image = read_scene(&mut renderer, &runtime.render_frame(16. / 9.));
            assert!(!images.contains(&image));
            assert!(image.as_chunks::<4>().0.iter().any(|p| p != &image[..4]));
            images.push(image);
            let stats = renderer.cache_stats();
            assert_eq!(stats.mesh_uploads, 1);
            if preset == Scenario::Classic {
                assert_eq!((stats.objects, stats.materials), (6, 6));
            } else {
                assert_eq!((stats.objects, stats.transform_uploads), (229, 229));
            }
        }
        runtime.cycle_scenario();
        assert!(images[0] == read_scene(&mut renderer, &runtime.render_frame(16. / 9.)));
        runtime.control_camera(CameraCommand::Select(CameraRig::FirstPerson));
        let eye = read_scene(&mut renderer, &runtime.render_frame(16. / 9.));
        assert_eq!(renderer.cache_stats().objects, 188);
        assert!(!images.contains(&eye));
    }

    /// 以俯視讀回驗證平移只更新一個實例，切換控制不重建資產，回起點後畫面復原。
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn player_motion_readback() {
        use rita_demo::runtime::{CameraCommand, CameraRig, HostEvent, HostKey};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        runtime.control_camera(CameraCommand::Select(CameraRig::TopDown));
        let original = read_scene(&mut renderer, &runtime.render_frame(16. / 9.));
        let mut expected = renderer.cache_stats();
        runtime.app.handle_event(HostEvent::Key {
            key: HostKey::KeyW,
            pressed: true,
        });
        runtime.update(super::Duration::from_millis(60));
        runtime.app.handle_event(HostEvent::Key {
            key: HostKey::KeyW,
            pressed: false,
        });
        let moved = read_scene(&mut renderer, &runtime.render_frame(16. / 9.));
        assert!(moved != original);
        expected.transform_uploads += 1;
        assert_eq!(renderer.cache_stats(), expected);
        runtime.cycle_movement();
        assert!(moved == read_scene(&mut renderer, &runtime.render_frame(16. / 9.)));
        assert_eq!(renderer.cache_stats(), expected);
        runtime.app.handle_event(HostEvent::Key {
            key: HostKey::KeyH,
            pressed: true,
        });
        runtime.update(super::Duration::from_millis(20));
        assert!(original == read_scene(&mut renderer, &runtime.render_frame(16. / 9.)));
        expected.transform_uploads += 1;
        assert_eq!(renderer.cache_stats(), expected);
    }

    /// 逐鏡位讀回兩種投影，檢查圖像、共用快取和正交與透視的線性深度。
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn camera_rigs_readback() {
        use rita_demo::runtime::{CameraCommand, CameraRig};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        let mut images = Vec::new();
        for _ in 0..5 {
            for _ in 0..2 {
                let mut frame = runtime.render_frame(16. / 9.);
                let image = read_scene(&mut renderer, &frame);
                assert!(image.as_chunks::<4>().0.iter().any(|p| p != &image[..4]));
                assert!(
                    !images.contains(&image),
                    "duplicate view {:?}",
                    runtime.lens()
                );
                images.push(image);
                let stats = renderer.cache_stats();
                assert_eq!((stats.mesh_uploads, stats.transform_uploads), (1, 6));
                if runtime.lens().rig == CameraRig::TopDown {
                    frame.debug_view = rita_render::DebugView::Depth;
                    let pixels = read_scene(&mut renderer, &frame);
                    let offset = (90 * 320 + 160) * 4;
                    assert!(
                        pixels[offset..offset + 3]
                            .iter()
                            .all(|c| c.abs_diff(171) <= 2)
                    );
                }
                runtime.control_camera(CameraCommand::ToggleProjection);
            }
            runtime.control_camera(CameraCommand::Cycle);
        }
    }

    /// 俯視地板中心核對 sRGB 座標、法線與線性深度，再只移動相機驗證剔除與快取。
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn debug_views_and_frustum_readback() {
        use rita_render::DebugView;
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        runtime
            .app
            .handle_event(rita_demo::runtime::HostEvent::Key {
                key: rita_demo::runtime::HostKey::KeyC,
                pressed: true,
            });
        runtime.update(super::Duration::from_millis(18));
        let mut frame = runtime.render_frame(16. / 9.);
        frame.objects.truncate(1);
        let original = read_scene(&mut renderer, &frame);
        let stats = renderer.cache_stats();
        assert_eq!((stats.objects, stats.culled), (1, 0));
        // 眼高 12，地板頂面 y = -0.1，中心像素距離光軸不到 0.05。
        for (mode, expected) in [
            (DebugView::WorldPosition, [188u8, 185, 188]),
            (DebugView::Normals, [188, 255, 188]),
            (DebugView::Depth, [171, 171, 171]),
        ] {
            frame.debug_view = mode;
            let pixels = read_scene(&mut renderer, &frame);
            let offset = (90 * 320 + 160) * 4;
            let center = &pixels[offset..offset + 3];
            assert!(
                center.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2),
                "{mode:?} {center:?}"
            );
            assert!(pixels != original);
            assert_eq!(renderer.cache_stats(), stats);
        }
        frame.debug_view = DebugView::Shaded;
        let camera = frame.view_projection;
        frame.view_projection[12] += 1000.;
        let clear = read_scene(&mut renderer, &frame);
        assert!(
            clear
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel == &clear[..4])
        );
        assert_eq!(renderer.cache_stats().culled, 1);
        frame.view_projection = camera;
        assert!(original == read_scene(&mut renderer, &frame));
        assert_eq!(renderer.cache_stats(), stats);

        // 同一份幾何的一個實例離開視錐，另一個仍應繪製。
        let mut extra = frame.objects[0].clone();
        extra.id += 1;
        extra.model[12] += 1000.;
        frame.objects.push(extra);
        assert!(original == read_scene(&mut renderer, &frame));
        let mixed = renderer.cache_stats();
        assert_eq!((mixed.objects, mixed.culled), (2, 1));
        assert_eq!(mixed.mesh_uploads, stats.mesh_uploads);
    }

    /// 以真實讀回確認矩陣、材質、貼圖及網格的增量更新，並驗證刪除與錯誤復原。
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn scene_updates_only_upload_changed_resources() {
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        runtime.toggle_orbit();
        let mut frame = runtime.render_frame(16. / 9.);
        let original = read_scene(&mut renderer, &frame);
        let initial = renderer.cache_stats();
        assert_eq!(
            (
                initial.meshes,
                initial.textures,
                initial.materials,
                initial.objects
            ),
            (1, 2, 6, 6)
        );
        assert_eq!(initial.mesh_uploads, 1);
        assert!(original == read_scene(&mut renderer, &frame));
        assert_eq!(renderer.cache_stats(), initial);

        runtime
            .app
            .handle_event(rita_demo::runtime::HostEvent::Key {
                key: rita_demo::runtime::HostKey::KeyE,
                pressed: true,
            });
        runtime.update(super::Duration::from_millis(18));
        frame = runtime.render_frame(16. / 9.);
        let lifted = read_scene(&mut renderer, &frame);
        assert!(original != lifted);
        let mut expected = initial;
        expected.transform_uploads += 1;
        assert_eq!(renderer.cache_stats(), expected);

        frame.objects[0].material.base_color = [1., 0., 0., 1.];
        frame.objects[0].material.key.revision += 1;
        let red = read_scene(&mut renderer, &frame);
        assert!(red != lifted);
        expected.material_uploads += 1;
        assert_eq!(renderer.cache_stats(), expected);
        let tiles = frame.objects[0].material.texture.as_mut().unwrap();
        tiles.revision += 1;
        tiles.rgba8 = vec![0; 16].into();
        let black = read_scene(&mut renderer, &frame);
        assert!(black != red);
        expected.texture_uploads += 1;
        expected.material_uploads += 1;
        assert_eq!(renderer.cache_stats(), expected);

        let mut bad = frame.clone();
        bad.objects[0].mesh.key.revision += 1;
        bad.objects[0].mesh.indices = vec![0, 1, u32::MAX].into();
        assert!(renderer.submit(&bad, None, false).is_err());
        assert_eq!(renderer.cache_stats(), expected);
        assert!(black == read_scene(&mut renderer, &frame));
        for object in &mut frame.objects {
            object.mesh.key.revision += 1;
        }
        assert!(black == read_scene(&mut renderer, &frame));
        expected.mesh_uploads += 1;
        assert_eq!(renderer.cache_stats(), expected);
        frame.objects.clear();
        let empty = read_scene(&mut renderer, &frame);
        let pixels = empty.as_chunks::<4>().0;
        assert!(pixels.iter().all(|pixel| pixel == &pixels[0]));
        let released = renderer.cache_stats();
        assert_eq!(
            (
                released.objects,
                released.materials,
                released.meshes,
                released.textures
            ),
            (0, 0, 0, 0)
        );
    }

    /// Exercise target changes with in-flight maps and prove that 3D preview adds real spatial detail.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn preview_resize_with_pending_readbacks() {
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let runtime = super::loaded_runtime().unwrap();
        let camera = runtime.render_frame(16.0 / 9.0);
        use rita_render::FrameRenderer;
        let mut generation = 1;
        let mut frames = Vec::new();
        // Include non-aligned rows and a return to the original resolution, without resetting IDs.
        for (width, height) in [(320, 180), (640, 360), (319, 179), (1280, 720), (320, 180)] {
            let previous_id = renderer.frame_id;
            if renderer.resize_targets(width, height).unwrap() {
                generation += 1;
            }
            assert!(!renderer.resize_targets(width, height).unwrap());
            assert!(renderer.take_frame().unwrap().is_none());
            let output = renderer.render(&camera).unwrap();
            assert_eq!(output.target_generation, generation);
            assert_eq!((output.width, output.height), (width, height));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            let frame = loop {
                if let Some(frame) = renderer.take_frame().unwrap() {
                    break frame;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "GPU readback timed out"
                );
                std::thread::sleep(std::time::Duration::from_millis(2));
            };
            assert_eq!((frame.width, frame.height), (width, height));
            assert_eq!(frame.rgba.len(), (width * height * 4) as usize);
            assert!(frame.id > previous_id);
            assert_eq!(
                (frame.id, frame.target_generation),
                (output.frame_id, generation)
            );
            frames.push(frame);
            // Leave the entire staging ring pending before the next target replacement.
            for _ in 0..3 {
                renderer.render(&camera).unwrap();
            }
        }
        // An upscaled 320x180 image has uniform 2x2 blocks. Native 640x360 geometry must not.
        let raw = &frames[1];
        let mut detailed_blocks = 0;
        for y in (0..raw.height).step_by(2) {
            for x in (0..raw.width).step_by(2) {
                let a = ((y * raw.width + x) * 4) as usize;
                let b = a + 4;
                let c = a + raw.width as usize * 4;
                let d = c + 4;
                if raw.rgba[a..a + 4] != raw.rgba[b..b + 4]
                    || raw.rgba[a..a + 4] != raw.rgba[c..c + 4]
                    || raw.rgba[a..a + 4] != raw.rgba[d..d + 4]
                {
                    detailed_blocks += 1;
                }
            }
        }
        assert!(
            detailed_blocks > 100,
            "preview must rerender at higher resolution"
        );
        assert_eq!(
            frames[0].rgba, frames[4].rgba,
            "returning to Pixel must restore its exact image"
        );
        assert!(renderer.resize_targets(0, 180).is_err());
        assert!(renderer.resize_targets(3841, 2160).is_err());
        assert_eq!((renderer.width, renderer.height), (320, 180));
        renderer.check_errors().unwrap();
    }

    /// Copy a four-byte attachment, wait for its map and remove row padding.
    fn read_target(renderer: &super::Renderer, target: &wgpu::Texture) -> Vec<u8> {
        let size = target.size();
        let (w, h) = (size.width, size.height);
        let stride = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("attachment readback"),
            size: u64::from(stride) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = renderer.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                aspect: if target.format() == wgpu::TextureFormat::Depth32Float {
                    wgpu::TextureAspect::DepthOnly
                } else {
                    wgpu::TextureAspect::All
                },
                ..target.as_image_copy()
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(h),
                },
            },
            size,
        );
        renderer.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        let deadline = super::Instant::now() + super::Duration::from_secs(5);
        loop {
            renderer.device.poll(wgpu::PollType::Poll).unwrap();
            if let Ok(result) = rx.try_recv() {
                result.unwrap();
                break;
            }
            assert!(super::Instant::now() < deadline, "attachment timeout");
            std::thread::sleep(super::Duration::from_millis(1));
        }
        let bytes = buffer.get_mapped_range(..).unwrap();

        let result = bytes
            .chunks_exact(stride as usize)
            .flat_map(|row| &row[..w as usize * 4])
            .copied()
            .collect();
        drop(bytes);
        buffer.unmap();
        result
    }

    /// Verify real MRT contents, ID mapping, frame expiry, resize and clear on both backends.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn scene_attachment_contract() {
        use rita_render::passes::Attachment::*;
        use wgpu::TextureFormat::*;
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut frame = super::loaded_runtime().unwrap().render_frame(16. / 9.);
        let first = renderer.submit(&frame, None, false).unwrap();
        let read = |role, format| {
            let t = renderer.attachment(first, role).unwrap();
            assert_eq!((t.width(), t.height(), t.format()), (320, 180, format));
            read_target(&renderer, t)
        };
        let color = read(Color, Rgba8UnormSrgb);
        let depth = read(Depth, Depth32Float);
        let normal = read(Normal, Rgba8Unorm);
        let ids = read(ObjectId, R32Uint);
        let mut seen = std::collections::HashSet::new();
        for i in (0..ids.len()).step_by(4) {
            let id = u32::from_ne_bytes(ids[i..i + 4].try_into().unwrap());
            let z = f32::from_ne_bytes(depth[i..i + 4].try_into().unwrap());
            assert_eq!(color[i + 3], 255);
            if id == 0 {
                assert_eq!(z, 1.);
                assert_eq!(&normal[i..i + 4], &[0; 4]);
            } else {
                assert!((0.0..1.).contains(&z));
                assert_eq!(normal[i + 3], 255);
                let length_sq = normal[i..i + 3]
                    .iter()
                    .map(|&v| (v as f32 / 127.5 - 1.).powi(2))
                    .sum::<f32>();
                assert!((length_sq - 1.).abs() < 0.02);
                assert_eq!(
                    renderer.object_id(first, id),
                    Some(frame.objects[id as usize - 1].id)
                );
                seen.insert(id);
            }
        }
        assert!(seen.len() > 1);
        assert_eq!(renderer.object_id(first, 0), None);
        assert_eq!(renderer.object_id(first, u32::MAX), None);
        assert!(renderer.configure_present(R32Uint).is_err());
        renderer.configure_present(Rgba8UnormSrgb).unwrap();
        let wrong = renderer
            .attachment(first, Normal)
            .unwrap()
            .create_view(&Default::default());
        let plan = rita_render::viewport::PreviewMode::Pixel
            .plan((320, 180), (320, 180))
            .unwrap();
        frame.objects.reverse();
        let err = renderer
            .submit(&frame, Some((&wrong, plan)), false)
            .unwrap_err();
        assert!(err.to_string().contains("surface format"));
        assert_eq!(renderer.frame_id, first.frame_id);
        assert_eq!(
            renderer.object_id(first, 1),
            Some(frame.objects.last().unwrap().id)
        );
        drop(wrong);
        let second = renderer.submit(&frame, None, false).unwrap();
        assert_eq!(first.target_generation, second.target_generation);
        assert_eq!(renderer.object_id(first, 1), None);
        assert_eq!(renderer.object_id(second, 1), Some(frame.objects[0].id));
        assert!(renderer.resize_targets(321, 181).unwrap());
        assert!(renderer.attachment(second, Normal).is_none());
        assert_eq!(renderer.object_id(second, 1), None);
        frame.objects.clear();
        let empty = renderer.submit(&frame, None, false).unwrap();
        assert_eq!(empty.target_generation, first.target_generation + 1);
        for role in [Color, Depth, Normal, ObjectId] {
            let t = renderer.attachment(empty, role).unwrap();
            assert_eq!((t.width(), t.height()), (321, 181));
            let clear = match role {
                Depth => 1f32.to_ne_bytes(),
                Color => continue,
                _ => [0; 4],
            };
            assert!(
                read_target(&renderer, t)
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|pixel| *pixel == clear)
            );
        }
        eprintln!(
            "{backend} Shadow -> OpaqueCutout {first:?} visible={} reordered={second:?} cleared={empty:?}",
            seen.len()
        );
        renderer.check_errors().unwrap();
    }

    /// Allocate a readable sRGB stand-in for Player presentation.
    fn presentation_target(
        renderer: &super::Renderer,
        (width, height): (u32, u32),
    ) -> wgpu::Texture {
        renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test presentation"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            dimension: wgpu::TextureDimension::D2,
            mip_level_count: 1,
            sample_count: 1,
            view_formats: &[],
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        })
    }

    /// Exercise disabled queries and verify that even an identical replacement invalidates prior work.
    #[test]
    #[ignore = "requires local GPU"]
    fn capability_recovery_readback() -> anyhow::Result<()> {
        use rita_render::{passes::Attachment, viewport::PreviewMode};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend)?;
        let mut renderer = pollster::block_on(super::Renderer::new_with_timestamps(
            &instance, None, 320, 180, false,
        ))?;
        assert!(
            !renderer
                .device
                .features()
                .contains(wgpu::Features::TIMESTAMP_QUERY)
        );
        let mut runtime = super::loaded_runtime()?;
        runtime.sample_baseline(30.);
        let area = (640, 360);
        let plan = PreviewMode::Pixel.plan((320, 180), area).unwrap();
        let scene = runtime.render_viewport(16. / 9., plan);
        assert!(scene.grading.is_some() && scene.shadow.enabled);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        renderer.configure_present(format)?;
        let candidate = super::RenderReload::start(&renderer)?.join().unwrap()?;
        let old = {
            let target = presentation_target(&renderer, area);
            let view = target.create_view(&Default::default());
            renderer.submit(&scene, Some((&view, plan)), true)?
        };
        assert!(renderer.request_pick(old, plan, (320, 180)));
        assert_eq!(renderer.bridge_slots(), (1, 1));
        renderer.release_surface();
        assert!(renderer.attachment(old, Attachment::Color).is_none());
        assert!(renderer.object_id(old, 1).is_none());
        assert!(!renderer.request_pick(old, plan, (320, 180)));
        assert!(renderer.take_pick()?.is_none() && renderer.take_frame()?.is_none());
        assert_eq!(renderer.bridge_slots(), (0, 0));
        let target = presentation_target(&renderer, area);
        let view = target.create_view(&Default::default());
        assert!(renderer.submit(&scene, Some((&view, plan)), false).is_err());
        renderer.configure_present(format)?;
        assert!(
            candidate
                .apply(&mut runtime, &mut renderer)
                .unwrap_err()
                .to_string()
                .contains("stale")
        );
        let next = renderer.submit(&scene, Some((&view, plan)), true)?;
        assert_eq!(next.target_generation, old.target_generation + 1);
        assert_eq!(next.frame_id, old.frame_id + 1);
        let pixels = read_target(&renderer, &target);
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[0] > 100));
        let read = renderer.take_frame()?.unwrap();
        assert_eq!(
            (read.id, read.target_generation),
            (next.frame_id, next.target_generation)
        );
        assert_eq!((read.gpu_ms, read.gpu_frame_ms), (None, None));
        let report = renderer.capability_report();
        assert_eq!(report["surface_generation"], 2);
        assert_eq!(report["timestamps"], "disabled_by_host");
        eprintln!("{report}");
        renderer.check_errors()
    }

    /// Replay the same native-resolution cases on one GPU or capture both desktop backends in lockstep.
    #[cfg(feature = "editor")]
    #[test]
    #[ignore = "requires local GPU; RITA_CAPTURE_DIR opts in to dual-backend 120 s film"]
    fn visual_baseline_readback() -> anyhow::Result<()> {
        use rita_render::viewport::PreviewMode;
        use std::{
            io::Write,
            path::PathBuf,
            process::{Command, Stdio},
        };
        let directory = std::env::var_os("RITA_CAPTURE_DIR").map(PathBuf::from);
        let golden = std::env::var_os("RITA_REFERENCE_DIR").map(PathBuf::from);
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let area = (1280, 720);
        let mut runtime = super::loaded_runtime()?;
        let mut comparison = None;
        if let Some(dir) = &directory {
            std::fs::create_dir(dir)?;
            let mut file = std::fs::File::create(dir.join("comparison.csv"))?;
            writeln!(
                file,
                "frame,case,width,height,raster_width,raster_height,visible,objects,materials,textures,meshes,changed_pixels,peak_channel_delta"
            )?;
            comparison = Some(file);
        }
        let mut runs = Vec::new();
        for name in if directory.is_some() {
            vec!["vulkan", "dx12"]
        } else {
            vec![backend.as_str()]
        } {
            let instance = super::instance(name)?;
            let mut renderer = pollster::block_on(super::Renderer::new(&instance, None, 320, 180))?;
            renderer.configure_present(wgpu::TextureFormat::Rgba8UnormSrgb)?;
            let target = presentation_target(&renderer, area);
            let view = target.create_view(&Default::default());
            let film = if let Some(dir) = &directory {
                Some(
                    Command::new(std::env::var("RITA_FFMPEG")?)
                        .args([
                            "-v",
                            "error",
                            "-nostdin",
                            "-f",
                            "rawvideo",
                            "-pixel_format",
                            "rgba",
                            "-video_size",
                            "1280x720",
                            "-framerate",
                            "24",
                            "-i",
                            "pipe:0",
                            "-an",
                            "-c:v",
                            "libx264",
                            "-threads",
                            "4",
                            "-preset",
                            "veryfast",
                            "-crf",
                            "16",
                            "-pix_fmt",
                            "yuv420p",
                            "-movflags",
                            "+faststart",
                        ])
                        .arg(dir.join(format!("{name}.mp4")))
                        .stdin(Stdio::piped())
                        .spawn()?,
                )
            } else {
                None
            };
            runs.push((name, renderer, target, view, film));
        }
        let samples: usize = if directory.is_some() { 360 } else { 4 };
        for case in 0..8 {
            let mut first = Vec::new();
            for step in 0..samples {
                let t = 15. * (case as f64 + step as f64 / samples as f64);
                assert_eq!(runtime.sample_baseline(t), case);
                let pixel = runtime.pixel_size((320, 180));
                let plan = PreviewMode::Pixel.plan(pixel, area).unwrap();
                let frame = runtime.render_viewport(16. / 9., plan);
                let raster = frame.grid.map_or(pixel, |g| g.raster_size());
                let mut reference: Option<Vec<u8>> = None;
                for (name, renderer, target, view, film) in &mut runs {
                    renderer.resize_targets(raster.0, raster.1)?;
                    renderer.submit(&frame, Some((view, plan)), false)?;
                    let pixels = read_target(renderer, target);
                    renderer.check_errors()?;
                    let stats = renderer.cache_stats();
                    assert_eq!(stats.objects, 229);
                    assert!(stats.objects > stats.culled);
                    assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[0] > 100));
                    if let (Some(dir), Some(movie)) = (&directory, film) {
                        movie.stdin.as_mut().unwrap().write_all(&pixels)?;
                        if step.is_multiple_of(90) {
                            image::save_buffer(
                                dir.join(format!("{name}-{case}-{}.png", step / 90)),
                                &pixels,
                                area.0,
                                area.1,
                                image::ColorType::Rgba8,
                            )?;
                        }
                    }
                    if let Some(base) = &golden
                        && step.is_multiple_of(samples / 4)
                    {
                        let path = base.join(format!("{name}-{case}-{}.png", step / (samples / 4)));
                        let expected = image::open(&path)?.into_rgba8();
                        anyhow::ensure!(
                            expected.dimensions() == area && expected.as_raw() == &pixels,
                            "baseline differs: {}",
                            path.display()
                        );
                    }
                    if let (Some(a), Some(log)) = (&reference, &mut comparison) {
                        let mut changed = 0;
                        let mut peak = 0;
                        if a != &pixels {
                            for (left, right) in
                                a.as_chunks::<4>().0.iter().zip(pixels.as_chunks::<4>().0)
                            {
                                if left != right {
                                    changed += 1;
                                    for i in 0..4 {
                                        peak = peak.max(left[i].abs_diff(right[i]));
                                    }
                                }
                            }
                        }
                        writeln!(
                            log,
                            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
                            case * samples + step,
                            case,
                            pixel.0,
                            pixel.1,
                            raster.0,
                            raster.1,
                            stats.objects - stats.culled,
                            stats.objects,
                            stats.materials,
                            stats.textures,
                            stats.meshes,
                            changed,
                            peak
                        )?;
                    } else {
                        if step == 0 {
                            first = pixels.clone();
                        } else if step == samples / 2 {
                            assert!(pixels != first);
                        }
                        reference = Some(pixels);
                    }
                }
            }
            eprintln!("Station case {case}: {samples} frames per backend");
        }
        for (_, _, _, _, movie) in runs {
            if let Some(mut child) = movie {
                anyhow::ensure!(child.wait()?.success(), "video encoder failed");
            }
        }
        Ok(())
    }

    /// Reload in-memory variants and a real checkout without touching the artist's source files.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn render_reload_readback() {
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        renderer
            .configure_present(wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        runtime.cycle_profile();
        runtime.cycle_profile();
        let frame = |rt: &super::Runtime| rt.render_frame(16. / 9.);
        let initial = frame(&runtime);
        let before = read_scene(&mut renderer, &initial);
        let stats = renderer.cache_stats();
        let prepare = |renderer: &super::Renderer, variant: &str| {
            super::RenderReload::prepare(
                renderer.shader_compiler(),
                renderer.device.limits().max_texture_dimension_2d,
                |key| {
                    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../crates")
                        .join(key);
                    let bytes = std::fs::read(path)?;
                    if key.ends_with(".png") {
                        #[cfg(feature = "editor")]
                        if variant == "texture" {
                            use image::ImageEncoder;
                            let mut png = Vec::new();
                            image::codecs::png::PngEncoder::new(&mut png).write_image(
                                &[0, 0, 0, 255],
                                1,
                                1,
                                image::ExtendedColorType::Rgba8,
                            )?;
                            return Ok(png);
                        }
                        return Ok(if variant == "png" { vec![0] } else { bytes });
                    }
                    let text = String::from_utf8(bytes)?;
                    let changed = match key.rsplit('/').next().unwrap() {
                        "pixel.material" if variant != "original" => {
                            text.replace("0.21, 0.27, 0.32", "0.95, 0.04, 0.03")
                        }
                        "retro-horror.json" if variant == "profile" => {
                            text.replace("\"levels\": 16", "\"levels\": 1")
                        }
                        "retro-horror.json" if variant != "original" => {
                            text.replace("\"levels\": 16", "\"levels\": 24")
                        }
                        "grading.wgsl" if variant == "shader" => {
                            text.replace("q * q", "q.bgr * q.bgr")
                        }
                        "room.wgsl" if variant == "syntax" => format!("{text}\nfn bad("),
                        "room.wgsl" if variant == "layout" => {
                            text.replace("@binding(2)", "@binding(5)")
                        }
                        "grading.wgsl" if variant == "uniform" => text.replace(
                            "gain_saturation: vec4<f32>",
                            "extra: vec4<f32>, gain_saturation: vec4<f32>",
                        ),
                        "outline.wgsl" if variant == "pipeline" => {
                            text.replace("outline_fragment", "other_fragment")
                        }
                        "pixel.scene" if variant == "entity" => text.replace(
                            "10000000000000000000000000000001",
                            "99999999000000000000000000000001",
                        ),
                        _ => text,
                    };
                    Ok(changed.into_bytes())
                },
            )
        };
        let resident = || {
            let hub = instance.generate_report().unwrap().hub;
            [
                hub.render_pipelines,
                hub.bind_groups,
                hub.buffers,
                hub.textures,
                hub.shader_modules,
            ]
            .map(|r| r.num_allocated)
        };
        let baseline = resident();
        let job = super::RenderReload::start(&renderer).unwrap();
        assert!(before == read_scene(&mut renderer, &initial));
        let valid = job.join().unwrap().unwrap();
        let stale = prepare(&renderer, "assets").unwrap();
        assert_eq!(valid.apply(&mut runtime, &mut renderer).unwrap(), 1);
        assert!(stale.apply(&mut runtime, &mut renderer).is_err());
        assert_eq!(initial, frame(&runtime));
        assert!(before == read_scene(&mut renderer, &frame(&runtime)));
        assert_eq!(stats, renderer.cache_stats());
        prepare(&renderer, "assets")
            .unwrap()
            .apply(&mut runtime, &mut renderer)
            .unwrap();
        let changed = frame(&runtime);
        assert_eq!(changed.grading.unwrap().levels, 24);
        assert!(
            changed
                .objects
                .iter()
                .any(|o| o.material.base_color == [0.95, 0.04, 0.03, 1.])
        );
        let assets = read_scene(&mut renderer, &changed);
        assert!(before != assets);
        assert_eq!(
            renderer.cache_stats().material_uploads,
            stats.material_uploads + 1
        );
        assert_eq!(
            renderer.cache_stats().texture_uploads,
            stats.texture_uploads
        );
        prepare(&renderer, "shader")
            .unwrap()
            .apply(&mut runtime, &mut renderer)
            .unwrap();
        let swapped = read_scene(&mut renderer, &frame(&runtime));
        assert!(swapped != assets);
        for (a, b) in assets
            .as_chunks::<4>()
            .0
            .iter()
            .zip(swapped.as_chunks::<4>().0)
        {
            assert_eq!([a[2], a[1], a[0], a[3]], *b);
        }
        for (bad, message) in [
            ("profile", "grading"),
            ("png", "tiles.png"),
            ("syntax", "room.wgsl"),
            ("layout", "pipeline layout"),
            ("uniform", "pipeline layout"),
            ("pipeline", "shader pipeline"),
            ("entity", "identities"),
        ] {
            let error = prepare(&renderer, bad)
                .and_then(|batch| batch.apply(&mut runtime, &mut renderer))
                .unwrap_err();
            assert!(format!("{error:#}").contains(message), "{bad}: {error:#}");
            assert_eq!(changed, frame(&runtime));
            assert!(swapped == read_scene(&mut renderer, &frame(&runtime)));
            renderer.check_errors().unwrap();
        }
        for revision in 4..=15 {
            let original = revision % 2 == 1;
            let batch = prepare(&renderer, if original { "original" } else { "shader" }).unwrap();
            assert_eq!(batch.apply(&mut runtime, &mut renderer).unwrap(), revision);
            let pixels = read_scene(&mut renderer, &frame(&runtime));
            let expected = if original { &before } else { &swapped };
            assert!(&pixels == expected);
            assert_eq!(resident(), baseline);
        }
        let final_stats = renderer.cache_stats();
        assert_eq!(stats.mesh_uploads, final_stats.mesh_uploads);
        assert_eq!(stats.texture_uploads, final_stats.texture_uploads);
        eprintln!(
            "{backend} reload revisions=15 rejected=8 live={baseline:?} stats={final_stats:?}"
        );
        #[cfg(feature = "editor")]
        {
            for (revision, variant) in [(16, "texture"), (17, "original")] {
                let batch = prepare(&renderer, variant).unwrap();
                assert_eq!(batch.apply(&mut runtime, &mut renderer).unwrap(), revision);
                let snapshot = frame(&runtime);
                let pixels = read_scene(&mut renderer, &snapshot);
                if revision == 16 {
                    assert_eq!(
                        snapshot.objects[0].material.texture.as_ref().unwrap().width,
                        1
                    );
                    assert!(pixels != assets);
                } else {
                    assert!(pixels == before);
                }
                assert_eq!(resident(), baseline);
            }
            assert_eq!(
                renderer.cache_stats().texture_uploads,
                stats.texture_uploads + 2
            );
            eprintln!(
                "{backend} PNG swap and restore revision=17 live={:?}",
                resident()
            );
        }
        renderer.check_errors().unwrap();
    }

    /// Compare fixed Station presets through both output paths and check ordered quantization.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn pixel_profiles_readback() {
        use rita_demo::runtime::{CameraCommand, Scenario};
        use rita_render::{
            DebugView, Grading,
            passes::Attachment,
            viewport::{PreviewMode, sample_axes},
        };
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        renderer
            .configure_present(wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        runtime.select_scenario(Scenario::Station);
        let startup = (320, 180);
        let initial = runtime.render_frame(16. / 9.);
        let area = (640, 360);
        let target = presentation_target(&renderer, area);
        let view = target.create_view(&Default::default());
        for (name, size, width, bands, soft, dither) in [
            ("Pixel Diorama", area, 2, 4, true, false),
            ("Retro Horror", startup, 1, 3, false, true),
        ] {
            let status = runtime.status();
            let before = runtime.render_frame(16. / 9.);
            runtime.cycle_profile();
            assert_eq!(runtime.status(), status);
            assert_eq!(runtime.profile_label(), name);
            assert_eq!(runtime.pixel_size(startup), size);
            runtime.toggle_resolution(startup);
            assert_ne!(runtime.pixel_size(startup), size);
            runtime.toggle_resolution(startup);
            assert_eq!(runtime.pixel_size(startup), size);
            let raw = runtime.render_preview(16. / 9., PreviewMode::Scene);
            assert_eq!(raw.objects, before.objects);
            assert_eq!(raw.view_projection, before.view_projection);
            assert!(raw.grading.is_none() && raw.outline.is_none() && raw.lighting.ramp.is_empty());
            runtime.debug_view = DebugView::Depth;
            assert!(runtime.render_frame(16. / 9.).grading.is_none());
            runtime.debug_view = DebugView::Shaded;
            let plan = PreviewMode::Pixel.plan(size, area).unwrap();
            let mut frame = runtime.render_viewport(16. / 9., plan);
            assert_eq!(frame.outline.unwrap().settings.width, width);
            assert_eq!(frame.lighting.ramp.len(), bands);
            assert!(frame.shadow.enabled && frame.shadow.soft == soft);
            assert_eq!(frame.grading.unwrap().dither, dither);
            let raster = frame.grid.map_or(size, |g| g.raster_size());
            renderer.resize_targets(raster.0, raster.1).unwrap();
            let output = renderer.submit(&frame, Some((&view, plan)), true).unwrap();
            let pixels = read_target(&renderer, &target);
            let cpu = renderer.take_frame().unwrap().unwrap();
            assert_eq!(output.frame_id, cpu.id);
            assert_eq!(cpu.gpu_frame_ms.is_some(), cpu.gpu_ms.is_some());
            if let (Some(total), Some(room)) = (cpu.gpu_frame_ms, cpu.gpu_ms) {
                assert!(total.is_finite() && total >= room);
            }
            let [ax, ay] = sample_axes(raster, area, cpu.grid);
            for y in 0..area.1 {
                for x in 0..area.0 {
                    let i = ((y * area.0 + x) * 4) as usize;
                    let j = ((ay.texel(y) * raster.0 + ax.texel(x)) * 4) as usize;
                    assert!(
                        pixels[i..i + 4]
                            .iter()
                            .zip(&cpu.rgba[j..j + 4])
                            .all(|(a, b)| a.abs_diff(*b) <= 1)
                    );
                }
            }
            let ids = read_target(
                &renderer,
                renderer.attachment(output, Attachment::ObjectId).unwrap(),
            );
            assert!(cpu.rgba == read_scene(&mut renderer, &frame));
            frame.grading.as_mut().unwrap().dither = !dither;
            let changed = read_scene(&mut renderer, &frame)
                .iter()
                .zip(&cpu.rgba)
                .filter(|(a, b)| a != b)
                .count();
            assert!(changed > 1000);
            frame.grading = None;
            let plain = renderer.submit(&frame, None, false).unwrap();
            assert!(
                ids == read_target(
                    &renderer,
                    renderer.attachment(plain, Attachment::ObjectId).unwrap()
                )
            );
            assert!(
                cpu.rgba
                    != read_target(
                        &renderer,
                        renderer.attachment(plain, Attachment::Color).unwrap()
                    )
            );
            eprintln!("{backend} {name} raster={raster:?} changed channels={changed}");
            #[cfg(feature = "editor")]
            if std::env::var_os("RITA_PROFILE_EVIDENCE").is_some() {
                image::save_buffer(
                    format!("../../logs/m2-10-{backend}-{width}.png"),
                    &pixels,
                    area.0,
                    area.1,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            runtime.control_camera(CameraCommand::ToggleProjection);
            if soft {
                runtime.control_camera(CameraCommand::ZoomIn);
            }
        }
        runtime.control_camera(CameraCommand::ZoomOut);
        runtime.cycle_profile();
        assert_eq!(runtime.pixel_size(startup), startup);
        assert_eq!(runtime.render_frame(16. / 9.), initial);
        let mut probe = initial;
        probe.objects.clear();
        probe.outline = None;
        probe.shadow.enabled = false;
        renderer.resize_targets(8, 8).unwrap();
        probe.grading = Some(Grading {
            gain: [1.; 3],
            saturation: 1.,
            levels: 2,
            dither: true,
        });
        let pixels = read_scene(&mut renderer, &probe);
        // Background red sqrt(0.018) rounds up at Bayer ranks 14 and 15 only.
        for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let on = matches!((i % 4, i / 8 % 4), (2, 1) | (0, 3));
            assert_eq!(p[0], if on { 255 } else { 0 });
        }
        probe.grading.as_mut().unwrap().dither = false;
        assert!(
            read_scene(&mut renderer, &probe)
                .iter()
                .step_by(4)
                .all(|v| *v == 0)
        );
        let last = renderer.frame_id;
        probe.grading.as_mut().unwrap().gain[0] = f32::NAN;
        assert!(renderer.submit(&probe, None, false).is_err());
        assert_eq!(renderer.frame_id, last);
        renderer.check_errors().unwrap();
    }

    /// Exercise cutout holes, optical ordering, shadow coverage and asynchronous pick invalidation.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn alpha_pick_readback() {
        use rita_render::{
            AlphaMode, MaterialOptions, RenderTexture, passes::Attachment, viewport::PreviewMode,
        };
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 160, 90)).unwrap();
        let runtime = super::loaded_runtime().unwrap();
        let mut frame = runtime.render_frame(16. / 9.);
        outline_quads(&mut frame, false, 4., 0., false, false);
        frame.shadow.enabled = true;
        frame.shadow.extent = 4.;
        frame.shadow.center = [0., 0., -3.];
        frame.lighting.direction = [0., 0., 1.];
        let mut panel = frame.objects.pop().unwrap();
        for v in std::sync::Arc::make_mut(&mut panel.mesh.vertices) {
            v.uv = [0.5 + v.position[0] / 1.5, 0.5];
        }
        for (i, (offset, color, alpha)) in [
            (3., [1., 0., 0., 0.5], AlphaMode::Blend),
            (2., [1.; 4], AlphaMode::Cutout(128)),
            (1., [0., 1., 0., 0.5], AlphaMode::Blend),
            (0., [0., 0., 1., 0.], AlphaMode::Opaque),
        ]
        .into_iter()
        .enumerate()
        {
            panel.id = (1u128 << 96) + i as u128;
            panel.model[14] = offset;
            panel.material.key.id = panel.id;
            panel.material.options = MaterialOptions {
                alpha,
                unlit: true,
                ..Default::default()
            };
            panel.material.base_color = color;
            panel.material.uv_scale = [1.; 2];
            panel.material.texture = (i == 1).then(|| RenderTexture {
                bc1: None,
                revision: 990,
                width: 2,
                height: 1,
                rgba8: vec![255, 255, 255, 127, 255, 255, 255, 128].into(),
            });
            frame.objects.push(panel.clone());
        }
        let output = renderer.submit(&frame, None, false).unwrap();
        let read = |role| read_target(&renderer, renderer.attachment(output, role).unwrap());
        let color = read(Attachment::Color);
        let ids = read(Attachment::ObjectId);
        let depth = read(Attachment::Depth);
        let shadow = read(Attachment::ShadowDepth);
        let word =
            |bytes: &[u8], i: usize| -> [u8; 4] { bytes[i * 4..i * 4 + 4].try_into().unwrap() };
        for (x, expected, index, z, light_x) in [
            (50, [188, 137, 137, 255], 4, 4., 464),
            (110, [255, 188, 188, 255], 2, 2., 560),
        ] {
            let i = 45 * 160 + x;
            let pixel = word(&color, i);
            eprintln!("{backend} x={x} rgba={pixel:?} index={index}");
            assert!(
                pixel
                    .into_iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(b) <= 2)
            );
            assert_eq!(u32::from_le_bytes(word(&ids, i)), index);
            assert!((f32::from_le_bytes(word(&depth, i)) - (z - 0.25) / 79.75).abs() < 1e-5);
            assert!(
                (f32::from_le_bytes(word(&shadow, 512 * 1024 + light_x)) - (0.5 + (z - 3.) / 16.))
                    .abs()
                    < 1e-5
            );
        }
        #[cfg(feature = "editor")]
        if std::env::var_os("RITA_ALPHA_EVIDENCE").is_some() {
            image::save_buffer(
                format!("../../logs/m2-09-{backend}.png"),
                &color,
                160,
                90,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        let plan = PreviewMode::Pixel.plan((160, 90), (484, 274)).unwrap();
        assert!(!renderer.request_pick(output, plan, (1, 20)));
        for (x, object) in [
            (50, Some(frame.objects[3].id)),
            (110, Some(frame.objects[1].id)),
            (1, None),
        ] {
            assert!(renderer.request_pick(output, plan, (2 + x * 3, 137)));
            assert!(!renderer.request_pick(output, plan, (2, 2)));
            let deadline = super::Instant::now() + super::Duration::from_secs(5);
            loop {
                if let Some(hit) = renderer.take_pick().unwrap() {
                    assert_eq!(
                        (hit.output, hit.texel, hit.object),
                        (output, (x, 45), object)
                    );
                    break;
                }
                assert!(super::Instant::now() < deadline);
                std::thread::sleep(super::Duration::from_millis(1));
            }
        }
        assert!(renderer.request_pick(output, plan, (152, 137)));
        frame.objects.reverse();
        let next = renderer.submit(&frame, None, false).unwrap();
        assert!(renderer.take_pick().unwrap().is_none());
        assert!(!renderer.request_pick(output, plan, (152, 137)));
        assert!(
            read_target(
                &renderer,
                renderer.attachment(next, Attachment::Color).unwrap()
            ) == color
        );
        assert!(renderer.request_pick(next, plan, (152, 137)));
        renderer.resize_targets(170, 100).unwrap();
        assert!(renderer.take_pick().unwrap().is_none());
        assert!(!renderer.request_pick(next, plan, (152, 137)));
        frame.view_projection[12] = 0.008;
        frame.grid = plan.stabilize(&mut frame.view_projection, true);
        let padded = renderer.submit(&frame, None, false).unwrap();
        assert_eq!(padded.pick_texel(plan, (152, 137)), Some((55, 50)));
        assert_eq!(padded.pick_texel(plan, (154, 137)), Some((56, 50)));
        renderer.check_errors().unwrap();
    }

    /// Track texel centers through a rolling perspective lens, isolating texture aliasing from motion.
    fn rotation_chart(
        renderer: &mut super::Renderer,
        frame: &mut rita_render::RenderFrame,
        mipmaps: bool,
        smooth: bool,
    ) -> [f64; 3] {
        use rita_render::{AssetKey, MaterialOptions, RenderMesh, RenderTexture, Vertex};
        frame.objects.truncate(3);
        frame.grid = None;
        frame.outline = None;
        frame.shadow.enabled = false;
        let mesh = RenderMesh {
            key: AssetKey {
                id: 900,
                revision: 1,
            },
            vertices: [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
                .map(|[u, v]| Vertex {
                    position: [2. * u - 1., 2. * v - 1., 0.],
                    normal: [0., 0., 1.],
                    uv: [u, v],
                })
                .into(),
            indices: [0, 1, 2, 0, 2, 3].into(),
        };
        // Same physical size, different depths. Center coordinates are divided by distance.
        let panels = [(-0.35, 0., 2.5), (0.35, 0.24, 15.), (0.35, -0.24, 30.)];
        for (i, (obj, (x, y, d))) in frame.objects.iter_mut().zip(panels).enumerate() {
            obj.mesh = mesh.clone();
            obj.model = [
                1.,
                0.,
                0.,
                0.,
                0.,
                1.,
                0.,
                0.,
                0.,
                0.,
                1.,
                0.,
                x * d,
                y * d,
                -d,
                1.,
            ];
            let mat = &mut obj.material;
            mat.key = AssetKey {
                id: 901 + i as u128,
                revision: 1,
            };
            mat.options = MaterialOptions {
                unlit: true,
                mipmaps,
                smooth_minification: smooth,
                ..Default::default()
            };
            mat.base_color = [1.; 4];
            mat.uv_scale = [1.; 2];
            let mut bytes = Vec::new();
            for v in 0..16 {
                for u in 0..16 {
                    let white = if i == 2 { u % 4 == 0 } else { (u + v) % 2 == 0 };
                    let k = if white { 255 } else { 0 };
                    bytes.extend([k, k, k, 255]);
                }
            }
            mat.texture = Some(RenderTexture {
                bc1: None,
                revision: 901 + u64::from(i == 2),
                width: 16,
                height: 16,
                rgba8: bytes.into(),
            });
        }
        let mut previous = [[0u8; 100]; 3];
        let mut total = [0u32; 3];
        let mut brightness = [0u32; 3];
        for step in 0..=64 {
            let (sin, cos) = (std::f32::consts::TAU * (step % 64) as f32 / 64.).sin_cos();
            let zoom = 1. + 0.2 * cos;
            let (c, s) = (cos * zoom, sin * zoom);
            let a = 9. / 16.;
            frame.view_projection = [
                c * a,
                s,
                0.,
                0.,
                -s * a,
                c,
                0.,
                0.,
                0.,
                0.,
                -1.01,
                -1.,
                0.,
                0.,
                -1.01,
                0.,
            ];
            let pixels = read_scene(renderer, frame);
            for (i, (x, y, d)) in panels.into_iter().enumerate() {
                for (j, last) in previous[i].iter_mut().enumerate() {
                    let (u, v) = (3 + j % 10, 3 + j / 10);
                    let px = x + ((u as f32 + 0.5) / 8. - 1.) / d;
                    let py = y + ((v as f32 + 0.5) / 8. - 1.) / d;
                    let col = (160. + 90. * (c * px - s * py)) as usize;
                    let row = (90. - 90. * (s * px + c * py)) as usize;
                    let value = pixels[4 * (row * 320 + col)];
                    if i == 0 {
                        assert_eq!(value, if (u + v) % 2 == 0 { 255 } else { 0 });
                    }
                    if step > 0 {
                        brightness[i] += u32::from(value);
                        total[i] += u32::from(last.abs_diff(value));
                    }
                    *last = value;
                }
            }
        }
        if smooth {
            // Half and quarter white in linear light encode to roughly 188 and 137.
            let mean = brightness.map(|sum| sum / 6400);
            assert!(
                mean[1].abs_diff(188) < 20 && mean[2].abs_diff(137) < 20,
                "{mean:?}"
            );
        }
        total.map(|sum| f64::from(sum) / 6400.)
    }

    /// Compare three filtering policies, then verify both Station orbits and save quarter turns.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn rotation_quality_readback() {
        use rita_demo::runtime::{Projection, Scenario};
        use rita_render::viewport::PreviewMode;
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        let mut chart = runtime.render_frame(16. / 9.);
        let point = rotation_chart(&mut renderer, &mut chart, false, false);
        let mip = rotation_chart(&mut renderer, &mut chart, true, false);
        let uploads = renderer.cache_stats().texture_uploads;
        let smooth = rotation_chart(&mut renderer, &mut chart, true, true);
        assert_eq!(renderer.cache_stats().texture_uploads, uploads);
        eprintln!("{backend} near/far/line point={point:?} mip={mip:?} smooth={smooth:?}");
        for i in 1..3 {
            assert!(point[i] > 30. && smooth[i] < point[i] * 0.5);
            assert!(smooth[i] < mip[i]);
        }
        runtime.select_scenario(Scenario::Station);
        let mut frame = runtime.render_frame(16. / 9.);
        assert!(frame.objects.iter().any(|obj| {
            let options = obj.material.options;
            options.smooth_minification && options.mipmaps && !options.linear_filter
        }));
        renderer
            .configure_present(wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap();
        let plan = PreviewMode::Pixel.plan((320, 180), (320, 180)).unwrap();
        let target = presentation_target(&renderer, (320, 180));
        let view = target.create_view(&Default::default());
        for projection in [Projection::Orthographic, Projection::Perspective] {
            let ortho = projection == Projection::Orthographic;
            let mut start = Vec::new();
            let mut sheet = Vec::new();
            for step in 0..=48 {
                let angle = std::f32::consts::TAU * (step % 48) as f32 / 48.;
                let mut lens = runtime.lens();
                lens.projection = projection;
                lens.zoom_by(1. + 0.2 * angle.cos());
                frame.view_projection = lens
                    .sample(
                        [0., 1.20, -1.65].into(),
                        [0.84 + angle, 0.52 + 0.1 * angle.sin()].into(),
                        16. / 9.,
                    )
                    .view_projection
                    .to_cols_array();
                frame.outline.as_mut().unwrap().perspective = !ortho;
                frame.grid = plan.stabilize(&mut frame.view_projection, ortho);
                assert_eq!(frame.grid.is_some(), ortho);
                let (w, h) = frame.grid.map_or(plan.source, |g| g.raster_size());
                renderer.resize_targets(w, h).unwrap();
                renderer.submit(&frame, Some((&view, plan)), false).unwrap();
                let pixels = read_target(&renderer, &target);
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[0] > 80)
                        .count()
                        > 100
                );
                if step == 0 {
                    start = pixels.clone();
                } else if step < 48 {
                    assert!(pixels != start);
                }
                if step == 48 {
                    assert!(pixels == start);
                } else if step % 12 == 0 {
                    sheet.extend_from_slice(&pixels);
                }
            }
            #[cfg(feature = "editor")]
            if std::env::var_os("RITA_ROTATION_EVIDENCE").is_some() {
                image::save_buffer(
                    format!("../../logs/m2-08-{backend}-{projection:?}.png"),
                    &sheet,
                    320,
                    720,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
        renderer.check_errors().unwrap();
    }

    /// Sweep quarter-pixel diagonal translation across snap boundaries and compare CPU/GPU crops.
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn orthographic_pan_readback() {
        use rita_render::viewport::{PreviewMode, sample_axes};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 74, 46)).unwrap();
        renderer
            .configure_present(wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap();
        let mut runtime = super::loaded_runtime().unwrap();
        let mut frame = runtime.render_frame(16. / 9.);
        frame.objects.truncate(2);
        frame.outline = None;
        frame.shadow.enabled = false;
        for (i, obj) in frame.objects.iter_mut().enumerate() {
            obj.material.key.revision += 1;
            obj.material.texture = None;
            obj.material.options.unlit = true;
            obj.material.base_color = if i == 0 { [1.; 4] } else { [1., 0., 0., 1.] };
            let (x, y, z) = if i == 0 {
                (2., 2., 0.)
            } else {
                (0.25, 0.5, 0.5)
            };
            obj.model = [
                x, 0., 0., 0., 0., y, 0., 0., 0., 0., 0.05, 0., 0., 0., z, 1.,
            ];
        }
        let plan = PreviewMode::Pixel.plan((64, 36), (259, 147)).unwrap();
        let target = presentation_target(&renderer, (259, 147));
        let view = target.create_view(&Default::default());
        for step in -8..=8 {
            let t = step as f32 / 4.;
            frame.view_projection = [
                1.,
                0.,
                0.,
                0.,
                0.,
                1.,
                0.,
                0.,
                0.,
                0.,
                -0.5,
                0.,
                2. * t / 64.,
                2. * t / 36.,
                0.5,
                1.,
            ];
            frame.grid = plan.stabilize(&mut frame.view_projection, true);
            let output = renderer.submit(&frame, Some((&view, plan)), true).unwrap();
            let pixels = read_target(&renderer, &target);
            let cpu = renderer.take_frame().unwrap().unwrap();
            assert_eq!((cpu.id, cpu.grid), (output.frame_id, frame.grid));
            let [ax, ay] = sample_axes((cpu.width, cpu.height), plan.display, cpu.grid);
            for y in 0..147i32 {
                for x in 0..259i32 {
                    let i = ((y * 259 + x) * 4) as usize;
                    let color = &pixels[i..i + 4];
                    let (u, v) = (x - 1, y - 1);
                    if !(0..256).contains(&u) || !(0..144).contains(&v) {
                        assert!(color[0] < 50);
                        continue;
                    }
                    let j = ((ay.texel(v as u32) * cpu.width + ax.texel(u as u32)) * 4) as usize;
                    assert_eq!(color, &cpu.rgba[j..j + 4]);
                    let inside = (96..160).contains(&(u - step)) && (36..108).contains(&(v + step));
                    let expected = if inside { [255, 0, 0, 255] } else { [255; 4] };
                    assert_eq!(color, expected, "step={step} local={u},{v}");
                }
            }
        }
        runtime.select_scenario(rita_demo::runtime::Scenario::Station);
        for (pixel, area) in [
            ((320, 180), (960, 540)),
            ((640, 360), (1280, 720)),
            ((640, 360), (319, 179)),
        ] {
            let plan = PreviewMode::Pixel.plan(pixel, area).unwrap();
            let station = runtime.render_viewport(16. / 9., plan);
            let raster = station.grid.unwrap().raster_size();
            if raster != (renderer.width, renderer.height) {
                assert!(renderer.submit(&station, None, false).is_err());
            }
            renderer.resize_targets(raster.0, raster.1).unwrap();
            let target = presentation_target(&renderer, area);
            let output = renderer
                .submit(
                    &station,
                    Some((&target.create_view(&Default::default()), plan)),
                    true,
                )
                .unwrap();
            let pixels = read_target(&renderer, &target);
            let cpu = renderer.take_frame().unwrap().unwrap();
            assert_eq!(cpu.grid, output.grid);
            let [ax, ay] = sample_axes(raster, plan.display, cpu.grid);
            for v in 0..plan.display.1 {
                for u in 0..plan.display.0 {
                    let i = (((v + plan.origin.1) * area.0 + u + plan.origin.0) * 4) as usize;
                    let j = ((ay.texel(v) * cpu.width + ax.texel(u)) * 4) as usize;
                    assert!(
                        pixels[i..i + 4]
                            .iter()
                            .zip(&cpu.rgba[j..j + 4])
                            .all(|(a, b)| a.abs_diff(*b) <= 1)
                    );
                }
            }
            #[cfg(feature = "editor")]
            if std::env::var_os("RITA_PAN_EVIDENCE").is_some() {
                image::save_buffer(
                    format!("../../logs/m2-07-{backend}-{}.png", area.0),
                    &pixels,
                    area.0,
                    area.1,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            eprintln!(
                "{backend} visible={pixel:?} raster={raster:?} display={:?} frame={} generation={}",
                plan.display, output.frame_id, output.target_generation
            );
        }
        renderer.check_errors().unwrap();
    }

    /// 以可讀回的 sRGB 紋理代替 surface，實際執行 Player 使用的合成 pass。
    #[test]
    #[ignore = "requires a local GPU; RITA_TEST_BACKEND selects vulkan or dx12"]
    fn composite_pixels_match_viewport() {
        use rita_render::viewport::{PreviewMode, nearest_index};
        let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
        let instance = super::instance(&backend).unwrap();
        let mut renderer =
            pollster::block_on(super::Renderer::new(&instance, None, 320, 180)).unwrap();
        let runtime = super::loaded_runtime().unwrap();
        let frame = runtime.render_frame(16. / 9.);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        renderer.configure_present(format).unwrap();
        for (pixel, area, mode) in [
            ((320, 180), (1001, 601), PreviewMode::Pixel),
            ((640, 360), (1281, 721), PreviewMode::Pixel),
            ((640, 360), (319, 179), PreviewMode::Pixel),
            ((320, 180), (160, 90), PreviewMode::Pixel),
            ((320, 180), (1, 1), PreviewMode::Pixel),
            ((320, 180), (1601, 901), PreviewMode::Scene),
            ((320, 180), (1001, 601), PreviewMode::Pixel),
        ] {
            let plan = mode.plan(pixel, area).unwrap();
            let (sw, sh) = plan.source;
            renderer.resize_targets(sw, sh).unwrap();
            let source = read_scene(&mut renderer, &frame);
            let (w, h) = area;
            let target = presentation_target(&renderer, area);
            renderer
                .submit(
                    &frame,
                    Some((&target.create_view(&Default::default()), plan)),
                    false,
                )
                .unwrap();
            let bytes = read_target(&renderer, &target);
            let stride = w * 4;
            let (left, top) = plan.origin;
            let (dw, dh) = plan.display;
            for y in 0..h {
                for x in 0..w {
                    let index = (y * stride + x * 4) as usize;
                    let actual = &bytes[index..index + 4];
                    if x < left || y < top || x >= left + dw || y >= top + dh {
                        let corner = ((h - 1) * stride + (w - 1) * 4) as usize;
                        assert_eq!(actual, &bytes[corner..corner + 4], "letterbox at {x},{y}");
                        assert_eq!(actual[3], 255);
                        assert!(actual[0] < 50 && actual[1] < 50 && actual[2] < 65);
                    } else {
                        let sx = nearest_index(x - left, sw, dw);
                        let sy = nearest_index(y - top, sh, dh);
                        let offset = ((sy * sw + sx) * 4) as usize;
                        let expected = &source[offset..offset + 4];
                        assert!(
                            actual
                                .iter()
                                .zip(expected)
                                .all(|(a, b)| a.abs_diff(*b) <= 1),
                            "{plan:?} at {x},{y}: {actual:?} expected {expected:?}"
                        );
                    }
                }
            }

            renderer.check_errors().unwrap();
        }
    }

    /// Validate integer letterboxing, physical DPI scaling, small-window shrink and zero-size skip.
    #[test]
    fn viewport_dpi_and_small_sizes() {
        for scale in [1.0_f32, 1.5, 2.0] {
            let (x, y, w, h) =
                super::fit_viewport((640.0 * scale) as u32, (360.0 * scale) as u32, 320, 180);
            assert_eq!((x, y), (0.0, 0.0));
            assert_eq!(w, 640.0 * scale);
            assert_eq!(h, 360.0 * scale);
        }
        assert_eq!(
            super::fit_viewport(1000, 600, 320, 180),
            (20.0, 30.0, 960.0, 540.0)
        );
        assert_eq!(
            super::fit_viewport(160, 90, 320, 180),
            (0.0, 0.0, 160.0, 90.0)
        );
        assert_eq!(super::fit_viewport(0, 0, 320, 180), (0.0, 0.0, 0.0, 0.0));
    }
}
