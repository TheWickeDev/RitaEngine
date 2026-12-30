//! Host-only PNG import and conservative compression for opaque pixel art.
use anyhow::{Result, ensure};
use rita_render::cooked::{MAGIC, bc1_len, next_mip};

/// Encode up to two RGB565 endpoints per block. Reject complex blocks instead of dropping colors.
fn blocks(out: &mut Vec<u8>, pixels: &[u8], w: u32, h: u32) -> Option<()> {
    for y in (0..h).step_by(4) {
        for x in (0..w).step_by(4) {
            let mut endpoints = [None; 2];
            let mut indices = 0u32;
            for i in 0..16 {
                let offset = (((y + i / 4).min(h - 1) * w + (x + i % 4).min(w - 1)) * 4) as usize;
                let rgb = &pixels[offset..offset + 3];
                let color = (u16::from(rgb[0] >> 3) << 11)
                    | (u16::from(rgb[1] >> 2) << 5)
                    | u16::from(rgb[2] >> 3);
                let slot = endpoints
                    .iter()
                    .position(|e| e.is_none() || *e == Some(color))?;
                endpoints[slot] = Some(color);
                indices |= (slot as u32) << (2 * i);
            }
            let first = endpoints[0]?;
            out.extend(first.to_le_bytes());
            out.extend(endpoints[1].unwrap_or(first).to_le_bytes());
            out.extend(indices.to_le_bytes());
        }
    }
    Some(())
}

/// Import a bounded PNG and always keep RGBA8 when a BC1 chain is requested.
pub fn texture(png: &[u8], bc: bool) -> Result<Vec<u8>> {
    ensure!(png.len() <= 16 << 20, "PNG exceeds 16 MiB");
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 << 20);
    reader.limits(limits);
    let image = reader.decode()?.into_rgba8();
    let (mut w, mut h) = image.dimensions();
    let mut out = MAGIC.to_vec();
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.push(0);
    let mut pixels = image.into_raw();
    out.extend_from_slice(&pixels);
    if bc && bc1_len(w, h).is_some() && pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
        let base = out.len();
        loop {
            if blocks(&mut out, &pixels, w, h).is_none() {
                out.truncate(base);
                break;
            }
            if w == 1 && h == 1 {
                out[12] = 1;
                break;
            }
            pixels = next_mip(&pixels, w, h);
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
    }
    Ok(out)
}

/// Verify non-square levels, truncation rejection and fallback for alpha, size and color complexity.
#[test]
fn texture_policy_and_corruption() {
    use image::ImageEncoder;
    use rita_render::cooked::unpack;
    let encode = |rgba: &[u8], w, h, bc| {
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(rgba, w, h, image::ExtendedColorType::Rgba8)
            .unwrap();
        texture(&png, bc).unwrap()
    };
    let mut pixels = [255, 0, 0, 255, 0, 255, 0, 255].repeat(24);
    let mut data = encode(&pixels, 12, 4, true);
    let tex = unpack(&data).unwrap();
    assert_eq!(tex.rgba, pixels);
    assert_eq!(tex.bc1.unwrap().len(), 56);
    for n in 0..data.len() {
        assert!(unpack(&data[..n]).is_none())
    }
    data.push(0);
    assert!(unpack(&data).is_none());
    data.pop();
    for index in [0, 4, 8, 12, 16] {
        let mut bad = data.clone();
        bad[index] ^= 255;
        assert!(unpack(&bad).is_none());
    }
    assert!(
        unpack(&encode(&pixels, 12, 4, false))
            .unwrap()
            .bc1
            .is_none()
    );
    assert!(unpack(&encode(&pixels, 6, 8, true)).unwrap().bc1.is_none());
    pixels[3] = 254;
    assert!(unpack(&encode(&pixels, 12, 4, true)).unwrap().bc1.is_none());
    pixels[..4].copy_from_slice(&[0, 0, 255, 255]);
    assert!(unpack(&encode(&pixels, 12, 4, true)).unwrap().bc1.is_none());
    assert!(texture(b"bad PNG", true).is_err());
}
