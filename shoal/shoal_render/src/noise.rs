//! A tile of blue noise made at start (ADR 0037): a rank for each pixel of a 64 x 64 tile that
//! wraps, ranks spread so that every threshold of them is an even scatter of points with no
//! clumps and no gaps (Ulichney's void and cluster). The shadows turn their sample discs by it
//! pixel by pixel, so their few samples' error is fine-grained noise TAA averages away rather
//! than bands. The same tile every run: no randomness but a fixed hash.

/// The tile's side in pixels.
pub const NOISE_SIZE: usize = 64;

/// The width (pixels) of the Gaussian a point's crowding is measured with.
const SIGMA: f32 = 1.9;

/// Ranks 0 .. 64² - 1, one per pixel, row by row.
pub fn blue_noise_ranks() -> Vec<u32> {
    let n = NOISE_SIZE;
    let cells = n * n;
    // The Gaussian at each wrapped offset.
    let mut kernel = vec![0.0f32; cells];
    for dy in 0..n {
        for dx in 0..n {
            let x = dx.min(n - dx) as f32;
            let y = dy.min(n - dy) as f32;
            kernel[dy * n + dx] = (-(x * x + y * y) / (2.0 * SIGMA * SIGMA)).exp();
        }
    }
    let mut energy = vec![0.0f32; cells];
    let mut on = vec![false; cells];
    let toggle = |energy: &mut [f32], on: &mut [bool], p: usize, add: bool| {
        on[p] = add;
        let (px, py) = (p % n, p / n);
        let sign = if add { 1.0 } else { -1.0 };
        for y in 0..n {
            let ky = (y + n - py) % n * n;
            for x in 0..n {
                energy[y * n + x] += sign * kernel[ky + (x + n - px) % n];
            }
        }
    };
    // The tightest cluster (the point most crowded) and the largest void (the empty pixel
    // least crowded); ties to the first.
    let tightest = |energy: &[f32], on: &[bool]| {
        (0..cells)
            .filter(|&p| on[p])
            .fold(None, |best: Option<usize>, p| match best {
                Some(b) if energy[b] >= energy[p] => Some(b),
                _ => Some(p),
            })
            .expect("a point")
    };
    let largest_void = |energy: &[f32], on: &[bool]| {
        (0..cells)
            .filter(|&p| !on[p])
            .fold(None, |best: Option<usize>, p| match best {
                Some(b) if energy[b] <= energy[p] => Some(b),
                _ => Some(p),
            })
            .expect("an empty pixel")
    };

    // A first tenth of the pixels from a fixed hash, then spread evenly: the most crowded
    // point moved to the largest void until it would land where it was.
    let start = cells / 10;
    let mut h: u32 = 0x9e37_79b9;
    let mut placed = 0;
    while placed < start {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        let p = h as usize % cells;
        if !on[p] {
            toggle(&mut energy, &mut on, p, true);
            placed += 1;
        }
    }
    loop {
        let c = tightest(&energy, &on);
        toggle(&mut energy, &mut on, c, false);
        let v = largest_void(&energy, &on);
        toggle(&mut energy, &mut on, v, true);
        if v == c {
            break;
        }
    }
    let (first_energy, first_on) = (energy.clone(), on.clone());

    let mut rank = vec![0u32; cells];
    // The first points ranked from the last down, the most crowded taken out first.
    for r in (0..start).rev() {
        let c = tightest(&energy, &on);
        toggle(&mut energy, &mut on, c, false);
        rank[c] = r as u32;
    }
    // The rest ranked up from there, each into the largest void.
    let (mut energy, mut on) = (first_energy, first_on);
    for r in start..cells {
        let v = largest_void(&energy, &on);
        toggle(&mut energy, &mut on, v, true);
        rank[v] = r as u32;
    }
    rank
}

/// The tile as 8-bit values (rank / 16), as the shaders read it.
pub fn blue_noise_bytes() -> Vec<u8> {
    let per = (NOISE_SIZE * NOISE_SIZE / 256) as u32;
    blue_noise_ranks()
        .iter()
        .map(|&r| (r / per) as u8)
        .collect()
}

/// The tile on the GPU: an R8 texture of [`blue_noise_bytes`].
pub(crate) fn blue_noise_view(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: NOISE_SIZE as u32,
        height: NOISE_SIZE as u32,
        depth_or_array_layers: 1,
    };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("blue noise"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        tex.as_image_copy(),
        &blue_noise_bytes(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(NOISE_SIZE as u32),
            rows_per_image: Some(NOISE_SIZE as u32),
        },
        size,
    );
    tex.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rank_is_given_once() {
        let mut ranks = blue_noise_ranks();
        ranks.sort_unstable();
        assert!(ranks.iter().enumerate().all(|(i, &r)| r == i as u32));
    }

    #[test]
    fn it_is_the_same_every_time() {
        assert_eq!(blue_noise_bytes(), blue_noise_bytes());
    }

    #[test]
    fn each_byte_value_is_used_alike() {
        let mut counts = [0u32; 256];
        for b in blue_noise_bytes() {
            counts[b as usize] += 1;
        }
        assert!(counts.iter().all(|&c| c == 16), "{counts:?}");
    }

    #[test]
    fn its_blocks_are_far_more_even_than_white_noise() {
        // The mean of each 8 x 8 block: white noise's would spread by 73.9 / 8 = 9.2 about
        // 127.5; blue noise has hardly any of the low frequencies that spread.
        let b = blue_noise_bytes();
        let n = NOISE_SIZE;
        let mut means = Vec::new();
        for by in 0..n / 8 {
            for bx in 0..n / 8 {
                let mut sum = 0u32;
                for y in 0..8 {
                    for x in 0..8 {
                        sum += u32::from(b[(by * 8 + y) * n + bx * 8 + x]);
                    }
                }
                means.push(sum as f32 / 64.0);
            }
        }
        let avg = means.iter().sum::<f32>() / means.len() as f32;
        let spread =
            (means.iter().map(|m| (m - avg) * (m - avg)).sum::<f32>() / means.len() as f32).sqrt();
        assert!(spread < 3.0, "blocks spread by {spread}");
        // And no threshold clumps: of the darkest sixteenth, no two are neighbours.
        let dark: Vec<usize> = (0..n * n).filter(|&p| b[p] < 16).collect();
        for &p in &dark {
            let (x, y) = (p % n, p / n);
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (n - 1, 1)] {
                let q = (y + dy) % n * n + (x + dx) % n;
                assert!(b[q] >= 16, "dark neighbours at {p} and {q}");
            }
        }
    }
}
