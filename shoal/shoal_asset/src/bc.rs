//! Texture formats of the baked cache: GPU block compression (BC7 for colour and ORM, BC5 for
//! normals) with an RGBA8 fallback, the encoders (the `block_compression` crate, a pure-Rust
//! port of Intel's ISPC compressor) and our own decoders, used for tests and for GPUs without
//! BC support.

use std::borrow::Cow;

use block_compression::{encode::compress_rgba8, BC7Settings, CompressionVariant};

use crate::Image;

/// Pixel format of a baked texture. The numbers are the on-disk tags.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum TexFormat {
    Rgba8Unorm = 0,
    Rgba8Srgb = 1,
    Bc7Unorm = 2,
    Bc7Srgb = 3,
    /// Two channels (tangent-space normal XY); the shader rebuilds Z.
    Bc5Unorm = 4,
}

impl TexFormat {
    pub fn from_tag(t: u32) -> Option<Self> {
        Some(match t {
            0 => Self::Rgba8Unorm,
            1 => Self::Rgba8Srgb,
            2 => Self::Bc7Unorm,
            3 => Self::Bc7Srgb,
            4 => Self::Bc5Unorm,
            _ => return None,
        })
    }

    pub fn is_bc(self) -> bool {
        matches!(self, Self::Bc7Unorm | Self::Bc7Srgb | Self::Bc5Unorm)
    }

    pub fn is_srgb(self) -> bool {
        matches!(self, Self::Rgba8Srgb | Self::Bc7Srgb)
    }

    /// Bytes of one `width` x `height` level (BC levels round up to whole 4x4 blocks).
    pub fn level_bytes(self, width: u32, height: u32) -> usize {
        if self.is_bc() {
            width.div_ceil(4) as usize * height.div_ceil(4) as usize * 16
        } else {
            width as usize * height as usize * 4
        }
    }
}

/// BC7 encoder effort. Measured on a 2048² texture, one thread: `Fast` 0.26 s, `Normal` 2.7 s
/// (+1 to 3 dB), `High` 14 s (+0.5 dB more).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    Fast,
    Normal,
    High,
}

impl Quality {
    pub(crate) fn tag(self) -> u64 {
        self as u64
    }

    fn bc7(self, alpha: bool) -> BC7Settings {
        match (self, alpha) {
            (Quality::Fast, false) => BC7Settings::opaque_ultra_fast(),
            (Quality::Fast, true) => BC7Settings::alpha_ultrafast(),
            (Quality::Normal, false) => BC7Settings::opaque_very_fast(),
            (Quality::Normal, true) => BC7Settings::alpha_very_fast(),
            (Quality::High, false) => BC7Settings::opaque_basic(),
            (Quality::High, true) => BC7Settings::alpha_basic(),
        }
    }
}

/// Copy `level` into a buffer whose sides are multiples of 4, repeating the last row/column.
fn pad_to_blocks(level: &Image) -> (u32, u32, Cow<'_, [u8]>) {
    let (w, h) = (level.width, level.height);
    let (pw, ph) = (w.div_ceil(4) * 4, h.div_ceil(4) * 4);
    if (pw, ph) == (w, h) {
        return (w, h, Cow::Borrowed(&level.rgba));
    }
    let mut out = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        let row = &level.rgba[(y.min(h - 1) * w * 4) as usize..][..(w * 4) as usize];
        out.extend_from_slice(row);
        for _ in w..pw {
            out.extend_from_slice(&row[row.len() - 4..]);
        }
    }
    (pw, ph, Cow::Owned(out))
}

/// Encode one level to `format`, splitting the rows over up to `threads` threads.
pub fn encode(format: TexFormat, level: &Image, quality: Quality, threads: usize) -> Vec<u8> {
    if !format.is_bc() {
        return level.rgba.clone();
    }
    let (pw, ph, src) = pad_to_blocks(level);
    let variant = match format {
        TexFormat::Bc5Unorm => CompressionVariant::BC5,
        _ => {
            let alpha = src.as_chunks::<4>().0.iter().any(|p| p[3] != 255);
            CompressionVariant::BC7(quality.bc7(alpha))
        }
    };
    let row_bytes = (pw / 4 * 16) as usize;
    let block_rows = (ph / 4) as usize;
    let mut out = vec![0u8; row_bytes * block_rows];
    // Strips of whole block rows; small levels are not worth a thread.
    let strips = threads
        .min(block_rows)
        .min((pw * ph / (256 * 256)).max(1) as usize);
    let per = block_rows.div_ceil(strips.max(1));
    let src_strip = per * 4 * pw as usize * 4;
    let encode_strip = |dst: &mut [u8], src: &[u8]| {
        let rows = (dst.len() / row_bytes) as u32 * 4;
        compress_rgba8(variant, src, dst, pw, rows, pw * 4);
    };
    if strips <= 1 {
        encode_strip(&mut out, &src);
    } else {
        std::thread::scope(|s| {
            for (dst, src) in out.chunks_mut(per * row_bytes).zip(src.chunks(src_strip)) {
                s.spawn(move || encode_strip(dst, src));
            }
        });
    }
    out
}

/// Decode a level back to RGBA8 (BC5 gives R, G, 0, 255 as GPUs sample it).
pub fn decode(format: TexFormat, width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    if !format.is_bc() {
        return data.to_vec();
    }
    let bw = width.div_ceil(4) as usize;
    let mut out = vec![0u8; (width * height * 4) as usize];
    for (bi, block) in data.as_chunks::<16>().0.iter().enumerate() {
        let px = match format {
            TexFormat::Bc5Unorm => decode_bc5_block(block),
            _ => decode_bc7_block(block),
        };
        let (bx, by) = ((bi % bw) as u32 * 4, (bi / bw) as u32 * 4);
        for (i, p) in px.iter().enumerate() {
            let (x, y) = (bx + i as u32 % 4, by + i as u32 / 4);
            if x < width && y < height {
                let o = ((y * width + x) * 4) as usize;
                out[o..o + 4].copy_from_slice(p);
            }
        }
    }
    out
}

/// One BC4 channel: two endpoints and sixteen 3-bit indices.
fn decode_bc4(block: &[u8]) -> [u8; 16] {
    let (a, b) = (block[0] as u32, block[1] as u32);
    let mut pal = [0u8; 8];
    pal[0] = a as u8;
    pal[1] = b as u8;
    if a > b {
        for i in 1..7u32 {
            pal[i as usize + 1] = (((7 - i) * a + i * b + 3) / 7) as u8;
        }
    } else {
        for i in 1..5u32 {
            pal[i as usize + 1] = (((5 - i) * a + i * b + 2) / 5) as u8;
        }
        pal[6] = 0;
        pal[7] = 255;
    }
    let mut bits = 0u64;
    for (i, &byte) in block[2..8].iter().enumerate() {
        bits |= (byte as u64) << (8 * i);
    }
    std::array::from_fn(|i| pal[((bits >> (3 * i)) & 7) as usize])
}

pub fn decode_bc5_block(block: &[u8; 16]) -> [[u8; 4]; 16] {
    let (r, g) = (decode_bc4(&block[..8]), decode_bc4(&block[8..]));
    std::array::from_fn(|i| [r[i], g[i], 0, 255])
}

/// Per-mode layout of a BC7 block (the table in the D3D11 BC7 specification).
#[derive(Clone, Copy)]
struct Bc7Mode {
    subsets: usize,
    partition_bits: u32,
    rotation_bits: u32,
    index_select_bits: u32,
    color_bits: u32,
    alpha_bits: u32,
    /// One P-bit per endpoint.
    endpoint_pbits: bool,
    /// One P-bit per subset, shared by its two endpoints.
    shared_pbits: bool,
    index_bits: u32,
    index2_bits: u32,
}

#[allow(clippy::too_many_arguments)]
const fn m(
    s: usize,
    pb: u32,
    rb: u32,
    isb: u32,
    cb: u32,
    ab: u32,
    ep: bool,
    sp: bool,
    ib: u32,
    ib2: u32,
) -> Bc7Mode {
    Bc7Mode {
        subsets: s,
        partition_bits: pb,
        rotation_bits: rb,
        index_select_bits: isb,
        color_bits: cb,
        alpha_bits: ab,
        endpoint_pbits: ep,
        shared_pbits: sp,
        index_bits: ib,
        index2_bits: ib2,
    }
}

const BC7_MODES: [Bc7Mode; 8] = [
    m(3, 4, 0, 0, 4, 0, true, false, 3, 0),
    m(2, 6, 0, 0, 6, 0, false, true, 3, 0),
    m(3, 6, 0, 0, 5, 0, false, false, 2, 0),
    m(2, 6, 0, 0, 7, 0, true, false, 2, 0),
    m(1, 0, 2, 1, 5, 6, false, false, 2, 3),
    m(1, 0, 2, 0, 7, 8, false, false, 2, 2),
    m(1, 0, 0, 0, 7, 7, true, false, 4, 0),
    m(2, 6, 0, 0, 5, 5, true, false, 2, 0),
];

/// Subset of each pixel (2 bits per pixel, pixel 0 lowest) for the 64 two-subset partitions.
#[rustfmt::skip]
const PART2: [u32; 64] = [
    0x50505050, 0x40404040, 0x54545454, 0x54505040, 0x50404000, 0x55545450, 0x55545040, 0x54504000,
    0x50400000, 0x55555450, 0x55544000, 0x54400000, 0x55555440, 0x55550000, 0x55555500, 0x55000000,
    0x55150100, 0x00004054, 0x15010000, 0x00405054, 0x00004050, 0x15050100, 0x05010000, 0x40505054,
    0x00404050, 0x05010100, 0x14141414, 0x05141450, 0x01155440, 0x00555500, 0x15014054, 0x05414150,
    0x44444444, 0x55005500, 0x11441144, 0x05055050, 0x05500550, 0x11114444, 0x41144114, 0x44111144,
    0x15055054, 0x01055040, 0x05041050, 0x05455150, 0x14414114, 0x50050550, 0x41411414, 0x00141400,
    0x00041504, 0x00105410, 0x10541000, 0x04150400, 0x50410514, 0x41051450, 0x05415014, 0x14054150,
    0x41050514, 0x41505014, 0x40011554, 0x54150140, 0x50505500, 0x00555050, 0x15151010, 0x54540404,
];

/// The same for the 64 three-subset partitions.
#[rustfmt::skip]
const PART3: [u32; 64] = [
    0xaa685050, 0x6a5a5040, 0x5a5a4200, 0x5450a0a8, 0xa5a50000, 0xa0a05050, 0x5555a0a0, 0x5a5a5050,
    0xaa550000, 0xaa555500, 0xaaaa5500, 0x90909090, 0x94949494, 0xa4a4a4a4, 0xa9a59450, 0x2a0a4250,
    0xa5945040, 0x0a425054, 0xa5a5a500, 0x55a0a0a0, 0xa8a85454, 0x6a6a4040, 0xa4a45000, 0x1a1a0500,
    0x0050a4a4, 0xaaa59090, 0x14696914, 0x69691400, 0xa08585a0, 0xaa821414, 0x50a4a450, 0x6a5a0200,
    0xa9a58000, 0x5090a0a8, 0xa8a09050, 0x24242424, 0x00aa5500, 0x24924924, 0x24499224, 0x50a50a50,
    0x500aa550, 0xaaaa4444, 0x66660000, 0xa5a0a5a0, 0x50a050a0, 0x69286928, 0x44aaaa44, 0x66666600,
    0xaa444444, 0x54a854a8, 0x95809580, 0x96969600, 0xa85454a8, 0x80959580, 0xaa141414, 0x96960000,
    0xaaaa1414, 0xa05050a0, 0xa0a5a5a0, 0x96000000, 0x40804080, 0xa9a8a9a8, 0xaaaaaa44, 0x2a4a5254,
];

/// Anchor pixel of subset 1 (two subsets) and of subsets 1 and 2 (three subsets).
#[rustfmt::skip]
const ANCHOR2: [u8; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
    15, 2, 8, 2, 2, 8, 8, 15, 2, 8, 2, 2, 8, 8, 2, 2,
    15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6,
    6, 2, 6, 8, 15, 15, 2, 2, 15, 15, 15, 15, 15, 2, 2, 15,
];
#[rustfmt::skip]
const ANCHOR3_1: [u8; 64] = [
    3, 3, 15, 15, 8, 3, 15, 15, 8, 8, 6, 6, 6, 5, 3, 3,
    3, 3, 8, 15, 3, 3, 6, 10, 5, 8, 8, 6, 8, 5, 15, 15,
    8, 15, 3, 5, 6, 10, 8, 15, 15, 3, 15, 5, 15, 15, 15, 15,
    3, 15, 5, 5, 5, 8, 5, 10, 5, 10, 8, 13, 15, 12, 3, 3,
];
#[rustfmt::skip]
const ANCHOR3_2: [u8; 64] = [
    15, 8, 8, 3, 15, 15, 3, 8, 15, 15, 15, 15, 15, 15, 15, 8,
    15, 8, 15, 3, 15, 8, 15, 8, 3, 15, 6, 10, 15, 15, 10, 8,
    15, 3, 15, 10, 10, 8, 9, 10, 6, 15, 8, 15, 3, 6, 6, 8,
    15, 3, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 3, 15, 15, 8,
];

const W2: [u32; 4] = [0, 21, 43, 64];
const W3: [u32; 8] = [0, 9, 18, 27, 37, 46, 55, 64];
const W4: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

fn interp(e0: u32, e1: u32, index: u32, bits: u32) -> u8 {
    let w = match bits {
        2 => W2[index as usize],
        3 => W3[index as usize],
        _ => W4[index as usize],
    };
    (((64 - w) * e0 + w * e1 + 32) >> 6) as u8
}

/// Widen an n-bit endpoint to 8 bits by repeating its top bits.
fn expand(v: u32, bits: u32) -> u32 {
    let v = v << (8 - bits);
    v | (v >> bits)
}

pub fn decode_bc7_block(block: &[u8; 16]) -> [[u8; 4]; 16] {
    if block[0] == 0 {
        return [[0; 4]; 16]; // reserved mode: transparent black
    }
    let mode_n = block[0].trailing_zeros();
    let md = BC7_MODES[mode_n as usize];
    let bits = u128::from_le_bytes(*block);
    let mut pos = mode_n + 1;
    let mut read = |n: u32| -> u32 {
        let v = ((bits >> pos) as u32) & ((1u32 << n) - 1);
        pos += n;
        v
    };
    let partition = read(md.partition_bits) as usize;
    let rotation = read(md.rotation_bits);
    let index_select = read(md.index_select_bits);

    let n_ep = md.subsets * 2;
    let mut ep = [[0u32; 4]; 6];
    for c in 0..3 {
        for e in ep.iter_mut().take(n_ep) {
            e[c] = read(md.color_bits);
        }
    }
    if md.alpha_bits > 0 {
        for e in ep.iter_mut().take(n_ep) {
            e[3] = read(md.alpha_bits);
        }
    }
    let (mut cb, mut ab) = (md.color_bits, md.alpha_bits);
    if md.endpoint_pbits || md.shared_pbits {
        let pbits: Vec<u32> = if md.endpoint_pbits {
            (0..n_ep).map(|_| read(1)).collect()
        } else {
            (0..md.subsets).flat_map(|_| [read(1); 2]).collect()
        };
        for (e, p) in ep.iter_mut().zip(pbits) {
            for v in e.iter_mut() {
                *v = (*v << 1) | p;
            }
        }
        cb += 1;
        if ab > 0 {
            ab += 1;
        }
    }
    for e in ep.iter_mut().take(n_ep) {
        for v in e.iter_mut().take(3) {
            *v = expand(*v, cb);
        }
        e[3] = if ab > 0 { expand(e[3], ab) } else { 255 };
    }

    let subset_of = |i: usize| -> usize {
        match md.subsets {
            2 => ((PART2[partition] >> (2 * i)) & 3) as usize,
            3 => ((PART3[partition] >> (2 * i)) & 3) as usize,
            _ => 0,
        }
    };
    let is_anchor = |i: usize| -> bool {
        i == 0
            || match md.subsets {
                2 => i == ANCHOR2[partition] as usize,
                3 => i == ANCHOR3_1[partition] as usize || i == ANCHOR3_2[partition] as usize,
                _ => false,
            }
    };
    let mut idx = [0u32; 16];
    for (i, v) in idx.iter_mut().enumerate() {
        *v = read(md.index_bits - is_anchor(i) as u32);
    }
    let mut idx2 = [0u32; 16];
    if md.index2_bits > 0 {
        for (i, v) in idx2.iter_mut().enumerate() {
            *v = read(md.index2_bits - (i == 0) as u32);
        }
    }

    std::array::from_fn(|i| {
        let s = subset_of(i);
        let (e0, e1) = (ep[s * 2], ep[s * 2 + 1]);
        let ((ci, cbits), (ai, abits)) = if md.index2_bits == 0 {
            ((idx[i], md.index_bits), (idx[i], md.index_bits))
        } else if index_select == 0 {
            ((idx[i], md.index_bits), (idx2[i], md.index2_bits))
        } else {
            ((idx2[i], md.index2_bits), (idx[i], md.index_bits))
        };
        let mut p = [
            interp(e0[0], e1[0], ci, cbits),
            interp(e0[1], e1[1], ci, cbits),
            interp(e0[2], e1[2], ci, cbits),
            interp(e0[3], e1[3], ai, abits),
        ];
        match rotation {
            1 => p.swap(0, 3),
            2 => p.swap(1, 3),
            3 => p.swap(2, 3),
            _ => {}
        }
        p
    })
}

/// Peak signal-to-noise ratio in dB over the first `channels` channels of RGBA8 pixels.
pub fn psnr(a: &[u8], b: &[u8], channels: usize) -> f64 {
    assert_eq!(a.len(), b.len());
    let (mut se, mut n) = (0.0f64, 0usize);
    for (pa, pb) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        for c in 0..channels {
            let d = pa[c] as f64 - pb[c] as f64;
            se += d * d;
            n += 1;
        }
    }
    if se == 0.0 {
        return f64::INFINITY;
    }
    10.0 * (255.0f64 * 255.0 / (se / n as f64)).log10()
}

#[cfg(test)]
mod tests {
    use super::*;
    use block_compression::decode::decompress_blocks_as_rgba8;

    fn gradient(w: u32, h: u32) -> Image {
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(&[
                    (x * 255 / w.max(2).saturating_sub(1).max(1)) as u8,
                    (y * 255 / h.max(2).saturating_sub(1).max(1)) as u8,
                    ((x + y) * 7 % 256) as u8,
                    if (x / 3 + y / 2) % 3 == 0 { 40 } else { 255 },
                ]);
            }
        }
        Image {
            width: w,
            height: h,
            rgba,
        }
    }

    /// Our decoder must agree with an independent one (the encoder crate's port of bcdec).
    #[test]
    fn decoders_agree_with_the_reference() {
        let img = gradient(64, 32);
        for q in [Quality::Fast, Quality::Normal] {
            let enc = encode(TexFormat::Bc7Unorm, &img, q, 2);
            let ours = decode(TexFormat::Bc7Unorm, 64, 32, &enc);
            let mut theirs = vec![0u8; ours.len()];
            decompress_blocks_as_rgba8(
                CompressionVariant::BC7(q.bc7(true)),
                64,
                32,
                &enc,
                &mut theirs,
            );
            assert_eq!(ours, theirs, "{q:?}");
        }
        let enc = encode(TexFormat::Bc5Unorm, &img, Quality::Normal, 1);
        let ours = decode(TexFormat::Bc5Unorm, 64, 32, &enc);
        let mut theirs = vec![0u8; ours.len()];
        decompress_blocks_as_rgba8(CompressionVariant::BC5, 64, 32, &enc, &mut theirs);
        for (a, b) in ours.chunks(4).zip(theirs.chunks(4)) {
            for c in 0..2 {
                assert!((a[c] as i32 - b[c] as i32).abs() <= 1, "{a:?} {b:?}");
            }
        }
    }

    /// Every BC7 mode decodes the same as the reference, on random bit patterns.
    #[test]
    fn bc7_matches_the_reference_on_every_mode() {
        let mut s = 0x1234_5678_9abc_def0u64;
        for i in 0..20_000 {
            let mut block = [0u8; 16];
            for b in block.iter_mut() {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                *b = s as u8;
            }
            let mode = i % 8;
            let low = ((2u16 << mode) - 1) as u8;
            block[0] = (block[0] & !low) | (1 << mode);
            let ours = decode(TexFormat::Bc7Unorm, 4, 4, &block);
            let mut theirs = vec![0u8; 64];
            decompress_blocks_as_rgba8(
                CompressionVariant::BC7(BC7Settings::opaque_basic()),
                4,
                4,
                &block,
                &mut theirs,
            );
            assert_eq!(ours, theirs, "mode {mode} block {block:?}");
        }
    }

    #[test]
    fn small_and_odd_levels_pad_to_whole_blocks() {
        for (w, h) in [(1, 1), (2, 2), (6, 3), (8, 4)] {
            let rgba = (0..w * h)
                .flat_map(|i| [100 + (i % w) as u8 * 5, 50 + (i / w) as u8 * 7, 200, 255])
                .collect();
            let img = Image {
                width: w,
                height: h,
                rgba,
            };
            let enc = encode(TexFormat::Bc7Srgb, &img, Quality::Normal, 4);
            assert_eq!(enc.len(), TexFormat::Bc7Srgb.level_bytes(w, h));
            let dec = decode(TexFormat::Bc7Srgb, w, h, &enc);
            assert!(psnr(&img.rgba, &dec, 4) > 30.0, "{w}x{h}");
        }
    }

    #[test]
    fn strips_encode_the_same_as_one_pass() {
        let img = gradient(512, 520);
        let one = encode(TexFormat::Bc7Unorm, &img, Quality::Fast, 1);
        let many = encode(TexFormat::Bc7Unorm, &img, Quality::Fast, 7);
        assert_eq!(one, many);
    }
}
