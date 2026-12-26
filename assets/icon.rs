//! Resolution-independent construction of the three scales of the path lens.
//! Uncompressed, bottom-up 32-bit Windows icons with transparency masks.
fn sample(x: f32, y: f32) -> [u8; 4] {
    let dx = (x - 8.).abs() - 5.;
    let dy = (y - 8.).abs() - 5.;
    if dx.max(0.).powi(2) + dy.max(0.).powi(2) > 8.95 {
        return [0; 4];
    }
    let mut color = [17, 46, 65, 255];
    if (2.0..14.0).contains(&x) {
        if (3.0..5.0).contains(&y) {
            color = if x < 5.0 {
                [69, 231, 195, 255]
            } else if x >= 6.0 {
                [215, 238, 244, 255]
            } else {
                color
            };
        }
        if (7.0..9.0).contains(&y) {
            color = if x < 9. {
                [69, 231, 195, 255]
            } else if x >= 10. {
                [215, 238, 244, 255]
            } else {
                color
            };
        }
        if (11.0..13.0).contains(&y) {
            color = [69, 231, 195, 255]
        }
    }
    color
}
pub fn make() -> Vec<u8> {
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut pixels = vec![];
    for s in sizes {
        let offset = (6 + sizes.len() * 16 + pixels.len()) as u32;
        let mask = s.div_ceil(32) * 4 * s;
        let size = 40 + s * s * 4 + mask;
        header.extend([s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
        header.extend(size.to_le_bytes());
        header.extend(offset.to_le_bytes());
        for v in [40, s, s * 2, (32 << 16) | 1, 0, s * s * 4, 0, 0, 0, 0] {
            pixels.extend(v.to_le_bytes())
        }
        for y in (0..s).rev() {
            for x in 0..s {
                let mut rgba = [0u32; 4];
                for j in 0..4 {
                    for i in 0..4 {
                        let scale = |v: u32| (v as f32 + 0.5) * 4. / s as f32;
                        let a = sample(scale(4 * x + i), scale(4 * y + j));
                        for k in 0..4 {
                            rgba[k] += a[k] as u32;
                        }
                    }
                }
                let n = (rgba[3] / 255).max(1);
                for k in [2, 1, 0] {
                    pixels.push((rgba[k] / n) as u8);
                }
                pixels.push((rgba[3] / 16) as u8);
            }
        }
        pixels.resize(pixels.len() + mask as usize, 0);
    }
    header.extend(pixels);
    header
}
