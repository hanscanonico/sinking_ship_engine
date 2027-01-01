//! Foam's picture, baked once: lace of bubbles that tiles, read as how late it thins (ADR 0167).

pub(crate) const SIZE: usize = 512;
/// Cells a side of the rafts, the bubbles between them and the finest.
const CELLS: [usize; 4] = [7, 17, 41, 97];

pub(crate) fn hash(x: usize, y: usize, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

pub(crate) fn share(h: u32) -> f32 {
    (h & 0xffff) as f32 / 65535.0
}

/// 1 on the walls between bubbles, 0 at their middles; `cells` a side, wrapping.
fn walls(u: f32, v: f32, cells: usize, seed: u32) -> f32 {
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (cx, cy) = (x.floor() as isize, y.floor() as isize);
    let (mut first, mut second) = (f32::MAX, f32::MAX);
    for dy in -1..=1isize {
        for dx in -1..=1isize {
            let wrap = |c: isize| c.rem_euclid(cells as isize) as usize;
            let h = hash(wrap(cx + dx), wrap(cy + dy), seed);
            let at = [
                (cx + dx) as f32 + 0.1 + 0.8 * share(h),
                (cy + dy) as f32 + 0.1 + 0.8 * share(h >> 16),
            ];
            let off = (x - at[0]).hypot(y - at[1]);
            if off < first {
                (first, second) = (off, first);
            } else {
                second = second.min(off);
            }
        }
    }
    1.0 - ((second - first) * 1.7).min(1.0)
}

/// Among four neighbours, `fx` and `fy` of the way from the first.
pub(crate) fn between(at: impl Fn(usize, usize) -> f32, fx: f32, fy: f32) -> f32 {
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (low - top) * fy
}

/// Smooth noise that wraps, 0 to 1.
pub(crate) fn noise(u: f32, v: f32, cells: usize, seed: u32) -> f32 {
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (x0, y0) = (x.floor(), y.floor());
    let ease = |f: f32| f * f * (3.0 - 2.0 * f);
    let (fx, fy) = (ease(x - x0), ease(y - y0));
    let at = |dx: usize, dy: usize| {
        let wrap = |c: f32, d: usize| (c as isize + d as isize).rem_euclid(cells as isize) as usize;
        share(hash(wrap(x0, dx), wrap(y0, dy), seed))
    };
    between(at, fx, fy)
}

/// Each value's rank among all: a threshold `t` then leaves `1 - t` of the picture covered.
pub(crate) fn ranked(values: &[f32]) -> Vec<u8> {
    let mut order: Vec<u32> = (0..values.len() as u32).collect();
    order.sort_by(|&a, &b| {
        values[a as usize]
            .total_cmp(&values[b as usize])
            .then(a.cmp(&b))
    });
    let mut out = vec![0; values.len()];
    for (rank, &at) in order.iter().enumerate() {
        out[at as usize] = (rank * 256 / values.len()) as u8;
    }
    out
}

/// Two bytes a texel: the rafts' lace, and the finer bubbles'.
pub(crate) fn picture() -> Vec<[u8; 2]> {
    let mut rafts = Vec::with_capacity(SIZE * SIZE);
    let mut fine = Vec::with_capacity(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (u, v) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            // Pushed about, so no wall runs straight.
            let push = |seed| {
                0.045 * (noise(u, v, 6, seed) - 0.5) + 0.016 * (noise(u, v, 19, seed + 9) - 0.5)
            };
            let (s, t) = ((u + push(1)).rem_euclid(1.0), (v + push(2)).rem_euclid(1.0));
            let patch = 0.6 * noise(s, t, 5, 3) + 0.4 * noise(s, t, 13, 4);
            let grown = |k: usize| walls(s, t, CELLS[k], 20 + k as u32).powi(2);
            rafts.push(0.55 * patch + 0.40 * grown(0) + 0.34 * grown(1) + 0.16 * grown(2));
            fine.push(0.35 * patch + 0.30 * grown(1) + 0.36 * grown(2) + 0.30 * grown(3));
        }
    }
    let (rafts, fine) = (ranked(&rafts), ranked(&fine));
    rafts.into_iter().zip(fine).map(|(r, f)| [r, f]).collect()
}

/// The open sea's own (`tools/make_sea_lace.py`): bubbles gathered by water that wells and turns.
const LACE: &[u8] = include_bytes!("pictures/sea_lace.png");
/// And near the eye (`tools/make_sea_froth.py`): how late it tears, how open it lies, its climbs.
const FROTH: &[u8] = include_bytes!("pictures/sea_froth.png");
/// And thrown up her plates (`tools/make_sea_splash.py`), told as the froth is.
const SPLASH: &[u8] = include_bytes!("pictures/sea_splash.png");
/// The same near the eye (`tools/make_sea_drops.py`), where its ropes were a web.
const DROPS: &[u8] = include_bytes!("pictures/sea_drops.png");
const DRAWN_SIZE: usize = 1024;

fn drawn(png: &[u8]) -> image::DynamicImage {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .expect("src/pictures is fetched by git lfs pull");
    let side = DRAWN_SIZE as u32;
    assert_eq!((picture.width(), picture.height()), (side, side));
    picture
}

pub(crate) fn lace() -> Vec<[u8; 1]> {
    let grey = drawn(LACE).into_luma8().into_raw();
    grey.into_iter().map(|late| [late]).collect()
}

fn in_four(png: &[u8]) -> Vec<[u8; 4]> {
    drawn(png).into_rgba8().pixels().map(|p| p.0).collect()
}

pub(crate) fn froth() -> Vec<[u8; 4]> {
    in_four(FROTH)
}

pub(crate) fn splash() -> Vec<[u8; 4]> {
    in_four(SPLASH)
}

pub(crate) fn drops() -> Vec<[u8; 4]> {
    in_four(DROPS)
}

/// Each level half the last, its texels' means, down to one.
fn levels<const N: usize>(picture: Vec<[u8; N]>) -> Vec<Vec<u8>> {
    let mut side = picture.len().isqrt();
    let mut levels = vec![picture];
    while side > 1 {
        let last = levels.last().expect("the level over it");
        let half = side / 2;
        let mean = |x: usize, y: usize, c: usize| -> u8 {
            let at = |dx: usize, dy: usize| u32::from(last[(y * 2 + dy) * side + x * 2 + dx][c]);
            ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8
        };
        let next = (0..half * half)
            .map(|k| std::array::from_fn(|c| mean(k % half, k / half, c)))
            .collect();
        levels.push(next);
        side = half;
    }
    levels.into_iter().map(|l| l.concat()).collect()
}

/// Square, of one byte a texel, of two or of four.
pub(crate) fn texture<const N: usize>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    picture: Vec<[u8; N]>,
) -> wgpu::TextureView {
    made(device, queue, label, vec![picture]).create_view(&Default::default())
}

/// Pictures of one size, each a layer.
pub(crate) fn layered<const N: usize>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    pictures: Vec<Vec<[u8; N]>>,
) -> wgpu::TextureView {
    made(device, queue, label, pictures).create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

fn made<const N: usize>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    pictures: Vec<Vec<[u8; N]>>,
) -> wgpu::Texture {
    use wgpu::util::DeviceExt;
    let side = pictures[0].len().isqrt() as u32;
    let layers: Vec<Vec<u8>> = (pictures.into_iter())
        .map(|picture| levels(picture).concat())
        .collect();
    let format = match N {
        1 => wgpu::TextureFormat::R8Unorm,
        2 => wgpu::TextureFormat::Rg8Unorm,
        _ => wgpu::TextureFormat::Rgba8Unorm,
    };
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers.len() as u32,
            },
            mip_level_count: side.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &layers.concat(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covers_what_it_says<const N: usize>(picture: &[[u8; N]]) {
        for c in 0..N {
            for cover in [0.1f32, 0.4, 0.8] {
                let least = ((1.0 - cover) * 256.0) as u8;
                let over = picture.iter().filter(|p| p[c] >= least).count();
                let got = over as f32 / picture.len() as f32;
                assert!((got - cover).abs() < 0.01, "{cover}: {got}");
            }
        }
    }

    fn tiles<const N: usize>(picture: &[[u8; N]]) {
        let size = picture.len().isqrt();
        let step = |a: usize, b: usize| (f32::from(picture[a][0]) - f32::from(picture[b][0])).abs();
        let mean = |pairs: &dyn Fn(usize) -> (usize, usize)| {
            let sum: f32 = (0..size).map(pairs).map(|(a, b)| step(a, b)).sum();
            sum / size as f32
        };
        let inside = mean(&|y| (y * size + 200, y * size + 201));
        let seam = mean(&|y| (y * size + size - 1, y * size));
        let below = mean(&|x| ((size - 1) * size + x, x));
        assert!(
            seam < inside * 2.0 && below < inside * 2.0,
            "{inside} {seam} {below}"
        );
    }

    #[test]
    fn a_threshold_covers_what_it_says() {
        covers_what_it_says(&picture());
        covers_what_it_says(&lace());
        let late: Vec<[u8; 1]> = froth().iter().map(|texel| [texel[0]]).collect();
        covers_what_it_says(&late);
    }

    #[test]
    fn its_pictures_tile() {
        tiles(&picture());
        tiles(&lace());
        tiles(&froth());
        tiles(&splash());
        tiles(&drops());
    }

    #[test]
    fn froth_and_splash_are_level_in_all_and_read_as_they_were_drawn() {
        for picture in [froth(), splash(), drops()] {
            for c in [2, 3] {
                let sum: u64 = picture.iter().map(|texel| u64::from(texel[c])).sum();
                let mean = sum as f32 / picture.len() as f32;
                assert!((mean - 127.5).abs() < 1.0, "{mean}");
            }
        }
        let froth_tool = include_str!("../../../tools/make_sea_froth.py");
        let splash_tool = include_str!("../../../tools/make_sea_splash.py");
        let drops_tool = include_str!("../../../tools/make_sea_drops.py");
        let ocean = include_str!("shaders/ocean.wgsl");
        let wash = include_str!("shaders/sea_wash.wgsl");
        for (tool, drawn, shader, read) in [
            (froth_tool, "TILE", ocean, "FROTH_TILE"),
            (froth_tool, "STEEPEST", ocean, "FROTH_STEEPEST"),
            (splash_tool, "TILE", wash, "SPLASH_TILE"),
            (drops_tool, "TILE", wash, "SPLASH_TILE"),
            (froth_tool, "STEEPEST", wash, "SPLASH_STEEPEST"),
        ] {
            let told = tool
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{drawn} = ")))
                .expect("the tool tells it");
            assert!(
                shader.contains(&format!("const {read}: f32 = {told};")),
                "{read}"
            );
        }
    }

    #[test]
    fn its_levels_end_on_one_texel() {
        let levels = levels(picture());
        assert_eq!(levels.len(), SIZE.ilog2() as usize + 1);
        assert_eq!(levels.last().expect("a level").len(), 2);
    }
}
