//! A wrapping picture of billows, inverted Worley noise, that the clouds' faces are worn by.

pub const BILLOW_SIZE: u32 = 64;
pub const BILLOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;

/// Cells a side, each octave's: the great billows' then the small ones'.
const GREAT: [(u32, f32); 3] = [(4, 0.6), (8, 0.27), (16, 0.13)];
const SMALL: [(u32, f32); 2] = [(8, 0.65), (16, 0.35)];

fn hash(x: u32, y: u32, z: u32, salt: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8da6_b343)
        ^ y.wrapping_mul(0xd816_3841)
        ^ z.wrapping_mul(0xcb1a_b31f)
        ^ salt.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// A point in each of `cells` cubed cells, in cells from its cell's corner.
fn points(cells: u32, salt: u32) -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity((cells * cells * cells) as usize);
    for z in 0..cells {
        for y in 0..cells {
            for x in 0..cells {
                let h = hash(x, y, z, salt);
                out.push([0, 10, 20].map(|s| ((h >> s) & 1023) as f32 / 1024.0));
            }
        }
    }
    out
}

/// 1 at a point of the lattice, falling to 0 a cell away from every one.
fn billow(points: &[[f32; 3]], cells: u32, at: [f32; 3]) -> f32 {
    let p = at.map(|v| v * cells as f32);
    let corner = p.map(|v| v.floor() as i32);
    let mut nearest = 1.0f32;
    for k in 0..27 {
        let cell = [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1];
        let own: [i32; 3] = std::array::from_fn(|i| corner[i] + cell[i]);
        let [x, y, z] = own.map(|v| v.rem_euclid(cells as i32) as u32);
        let point = points[((z * cells + y) * cells + x) as usize];
        let d2: f32 = (0..3)
            .map(|i| (own[i] as f32 + point[i] - p[i]).powi(2))
            .sum();
        nearest = nearest.min(d2);
    }
    1.0 - nearest.sqrt()
}

/// Two bytes a texel, x then y then z: the great billows and the small ones.
pub fn billows() -> Vec<u8> {
    let octaves = |of: &[(u32, f32)], salt: u32| -> Vec<(u32, f32, Vec<[f32; 3]>)> {
        of.iter()
            .map(|&(cells, share)| (cells, share, points(cells, salt + cells)))
            .collect()
    };
    let channels = [octaves(&GREAT, 1), octaves(&SMALL, 101)];
    let n = BILLOW_SIZE;
    let mut out = Vec::with_capacity((n * n * n * 2) as usize);
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let at = [x, y, z].map(|v| (v as f32 + 0.5) / n as f32);
                for channel in &channels {
                    let sum: f32 = channel
                        .iter()
                        .map(|(cells, share, points)| share * billow(points, *cells, at))
                        .sum();
                    // Its spread, about 0.25 to 0.85, over the whole byte.
                    out.push((((sum - 0.25) / 0.6).clamp(0.0, 1.0) * 255.0).round() as u8);
                }
            }
        }
    }
    out
}

pub(crate) fn texture(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    use wgpu::util::DeviceExt;
    let size = wgpu::Extent3d {
        width: BILLOW_SIZE,
        height: BILLOW_SIZE,
        depth_or_array_layers: BILLOW_SIZE,
    };
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("cloud billows"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: BILLOW_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &billows(),
        )
        .create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_billows_fill_their_range_and_wrap() {
        let picture = billows();
        let n = BILLOW_SIZE as usize;
        assert_eq!(picture.len(), n * n * n * 2);
        for channel in 0..2 {
            let of = |x: usize, y: usize, z: usize| {
                f64::from(picture[((z * n + y) * n + x) * 2 + channel])
            };
            let mut mean = 0.0;
            let (mut within, mut across) = (0.0, 0.0);
            for a in 0..n {
                for b in 0..n {
                    mean += (0..n).map(|x| of(x, a, b)).sum::<f64>();
                    within += (of(n / 2, a, b) - of(n / 2 - 1, a, b)).abs();
                    across += (of(0, a, b) - of(n - 1, a, b)).abs();
                }
            }
            mean /= (n * n * n) as f64 * 255.0;
            assert!((0.35..0.65).contains(&mean), "{channel}: {mean}");
            assert!(across < within * 1.6, "{channel}: {across} {within}");
        }
    }
}
