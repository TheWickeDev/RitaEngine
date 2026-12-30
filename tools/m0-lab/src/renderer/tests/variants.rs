//! Exercise the offline compiler, fallback and actual compressed texture on a real device.
use super::super::{Renderer, instance, loaded_runtime};
use super::{presentation_target, read_scene, read_target};
use image::ImageEncoder;
use rita_render::{RenderTexture, viewport::PreviewMode};

/// Compare the emitted modules against development WGSL, then probe both BC1 opt-in states.
#[test]
#[ignore = "requires a local GPU"]
fn cooked_variants_readback() -> anyhow::Result<()> {
    let backend = std::env::var("RITA_TEST_BACKEND").unwrap_or_else(|_| "vulkan".into());
    let gpu = instance(&backend)?;
    let mut runtime = loaded_runtime()?;
    let mut original = pollster::block_on(Renderer::new(&gpu, None, 320, 180))?;
    let mut sources = Vec::new();
    for name in rita_cook::FILES {
        let input = std::fs::read_to_string(format!("../../crates/rita_render_wgpu/src/{name}"))?;
        sources.push(String::from_utf8(rita_cook::wgsl(
            std::env::consts::ARCH,
            &backend,
            name,
            &input,
        )?)?);
    }
    let mut cooked = pollster::block_on(Renderer::new_with_assets(
        &gpu,
        None,
        320,
        180,
        true,
        std::array::from_fn(|i| sources[i].as_str()),
        true,
    ))?;
    for device in [&mut original, &mut cooked] {
        device.configure_present(wgpu::TextureFormat::Rgba8UnormSrgb)?;
    }
    let area = (960, 540);
    for case in 0..8 {
        runtime.sample_baseline(f64::from(case) * 15. + 3.75);
        let plan = PreviewMode::Pixel
            .plan(runtime.pixel_size((0, 0)), area)
            .unwrap();
        let frame = runtime.render_viewport(16. / 9., plan);
        let size = frame.grid.map_or(plan.source, |g| g.raster_size());
        let capture = |device: &mut Renderer| -> anyhow::Result<Vec<u8>> {
            device.resize_targets(size.0, size.1)?;
            let target = presentation_target(device, area);
            device.submit(
                &frame,
                Some((&target.create_view(&Default::default()), plan)),
                false,
            )?;
            Ok(read_target(device, &target))
        };
        let a = capture(&mut original)?;
        let b = capture(&mut cooked)?;
        assert!(a == b, "offline WGSL changed Station case {case}");
    }
    let mut runtime = loaded_runtime()?;
    runtime
        .app
        .handle_event(rita_demo::runtime::HostEvent::Key {
            key: rita_demo::runtime::HostKey::KeyC,
            pressed: true,
        });
    runtime.update(std::time::Duration::from_millis(18));
    let mut frame = runtime.render_frame(16. / 9.);
    frame.objects.truncate(1);
    let floor = &mut frame.objects[0];
    floor.material.options = rita_render::MaterialOptions {
        unlit: true,
        mipmaps: true,
        ..Default::default()
    };
    floor.material.base_color = [1.; 4];
    floor.material.uv_scale = [1.; 2];
    floor.material.key.revision += 1;
    let mut png = Vec::new();
    let pixels = [255, 0, 0, 255, 0, 255, 0, 255].repeat(32);
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        &pixels,
        8,
        8,
        image::ExtendedColorType::Rgba8,
    )?;
    let data = rita_cook::texture(&png, true)?;
    let tex = rita_render::cooked::unpack(&data).unwrap();
    assert_eq!(tex.bc1.unwrap().len(), 56);
    floor.material.texture = Some(RenderTexture {
        revision: 9999,
        width: 8,
        height: 8,
        rgba8: tex.rgba.into(),
        bc1: tex.bc1.map(Into::into),
    });
    for (i, expected) in [[255, 0, 0, 255], [0, 255, 0, 255]].iter().enumerate() {
        let mesh = &mut frame.objects[0].mesh;
        mesh.key.revision += 1;
        for v in std::sync::Arc::make_mut(&mut mesh.vertices) {
            v.uv = [(i as f32 + 0.5) / 8., 0.5]
        }
        for device in [&mut original, &mut cooked] {
            device.resize_targets(320, 180)?;
            let rgba = read_scene(device, &frame);
            let j = (90 * 320 + 160) * 4;
            assert_eq!(&rgba[j..j + 4], expected);
            device.check_errors()?;
        }
    }
    assert_eq!(original.cache_stats().bc1_uploads, 0);
    let report = cooked.capability_report();
    let supported = report["compression_supported"]["bc"].as_bool().unwrap();
    assert_eq!(report["bc1_enabled"], supported);
    assert_eq!(cooked.cache_stats().bc1_uploads, u64::from(supported));
    eprintln!("cooked: {report}");
    Ok(())
}
