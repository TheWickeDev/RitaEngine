//! Portable texture payload shared by the build host and the runtime. No importer or GPU types.

pub const MAGIC: &[u8; 4] = b"RTX1";

pub struct Texture<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
    pub bc1: Option<&'a [u8]>,
}

/// Compute the complete BC1 chain including the minimum one block for each tail level.
pub fn bc1_len(mut w: u32, mut h: u32) -> Option<usize> {
    if !(4..=4096).contains(&w)
        || !(4..=4096).contains(&h)
        || !w.is_multiple_of(4)
        || !h.is_multiple_of(4)
    {
        return None;
    }
    let mut bytes = 0;
    loop {
        bytes += w.div_ceil(4) * h.div_ceil(4) * 8;
        if w == 1 && h == 1 {
            return Some(bytes as usize);
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
}

/// Check version, shape, flags and exact lengths before borrowing either texture representation.
pub fn unpack(data: &[u8]) -> Option<Texture<'_>> {
    let header = data.get(..13)?;
    if &header[..4] != MAGIC {
        return None;
    }
    let width = u32::from_le_bytes(header[4..8].try_into().ok()?);
    let height = u32::from_le_bytes(header[8..12].try_into().ok()?);
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
        return None;
    }
    let (rgba, rest) = data[13..].split_at_checked((width * height * 4) as usize)?;
    let bc1 = match header[12] {
        0 if rest.is_empty() => None,
        1 if rest.len() == bc1_len(width, height)?
            && rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255) =>
        {
            Some(rest)
        }
        _ => return None,
    };
    Some(Texture {
        width,
        height,
        rgba,
        bc1,
    })
}

/// Decode an sRGB byte before averaging color samples.
fn decode_srgb(byte: u8) -> f32 {
    let x = f32::from(byte) / 255.;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Round linear light to the nearest sRGB byte for texture storage.
fn encode_srgb(x: f32) -> u8 {
    let encoded = if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    };
    (encoded * 255.).round() as u8
}

/// Box-filter an opaque albedo level in linear light, weighting partial edge texels on odd axes.
pub fn next_mip(src: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    let mut dst = Vec::with_capacity((w * h * 4) as usize);
    // Use integer subpixel units. Each output cell spans width × height units.
    for y in 0..h {
        let (top, bottom) = (y * height, (y + 1) * height);
        for x in 0..w {
            let (left, right) = (x * width, (x + 1) * width);
            let mut sum = [0f32; 4];
            for sy in top / h..bottom.div_ceil(h) {
                let dy = bottom.min((sy + 1) * h) - top.max(sy * h);
                for sx in left / w..right.div_ceil(w) {
                    let dx = right.min((sx + 1) * w) - left.max(sx * w);
                    let weight = (dx * dy) as f32 / (width * height) as f32;
                    let i = ((sy * width + sx) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += decode_srgb(src[i + c]) * weight;
                    }
                    sum[3] += f32::from(src[i + 3]) * weight;
                }
            }
            dst.extend_from_slice(&[
                encode_srgb(sum[0]),
                encode_srgb(sum[1]),
                encode_srgb(sum[2]),
                sum[3].round() as u8,
            ]);
        }
    }
    dst
}

/// Verify sRGB transfer, straight alpha and the last column of a non-power-of-two level.
#[test]
fn linear_mip_reference() {
    for byte in 0..=255 {
        assert_eq!(encode_srgb(decode_srgb(byte)), byte);
    }
    assert_eq!(
        next_mip(&[0, 0, 0, 0, 255, 255, 255, 255], 1, 2),
        [188, 188, 188, 128]
    );
    let mut row = [0; 20];
    row[16..].fill(255);
    assert_eq!(next_mip(&row, 5, 1), [0, 0, 0, 0, 170, 170, 170, 102]);
}
