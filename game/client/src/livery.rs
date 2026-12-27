//! Her livery as Shoal's material extension (ADR 0038, 0066); Shoal binds the block, reads none.

use drawing::livery::{Lettered, PortRow, ShipLivery, DRAFT_WHITE, PLACES, ROWS};
use glam::Vec3;
use shoal_render::{srgb_curve, MaterialExtension};

const LETTERS: usize = 16;

const ROWS_AT: usize = 16;
/// Two ports to a vec4.
const PLACES_AT: usize = ROWS_AT + ROWS;
const DARK_AT: usize = PLACES_AT + PLACES / 2;
const VEC4S: usize = DARK_AT + 1;

/// A row's side, 3 more if drawn far only, packed so many times over its count (livery.wgsl).
const ROW_SIDE: f32 = 4096.0;
const ROW_FAR: f32 = 3.0;

/// No end up `v`: an infinity would make NaNs on the GPU.
const UP_TO_THE_SKY: f32 = 1.0e6;

/// livery.wgsl's `mat_ext[4].w`.
const LIT: (usize, usize) = (4, 3);

pub fn extension() -> MaterialExtension {
    MaterialExtension {
        wgsl: include_str!("livery.wgsl").into(),
        vec4s: VEC4S,
    }
}

/// A character's code is one more than its place here (0 is a space).
const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
#[cfg(test)]
const GLYPHS: [&str; 36] = [
    "01110 10001 10001 11111 10001 10001 10001",
    "11110 10001 10001 11110 10001 10001 11110",
    "01110 10001 10000 10000 10000 10001 01110",
    "11110 10001 10001 10001 10001 10001 11110",
    "11111 10000 10000 11110 10000 10000 11111",
    "11111 10000 10000 11110 10000 10000 10000",
    "01110 10001 10000 10111 10001 10001 01111",
    "10001 10001 10001 11111 10001 10001 10001",
    "01110 00100 00100 00100 00100 00100 01110",
    "00111 00010 00010 00010 00010 10010 01100",
    "10001 10010 10100 11000 10100 10010 10001",
    "10000 10000 10000 10000 10000 10000 11111",
    "10001 11011 10101 10101 10001 10001 10001",
    "10001 10001 11001 10101 10011 10001 10001",
    "01110 10001 10001 10001 10001 10001 01110",
    "11110 10001 10001 11110 10000 10000 10000",
    "01110 10001 10001 10001 10101 10010 01101",
    "11110 10001 10001 11110 10100 10010 10001",
    "01111 10000 10000 01110 00001 00001 11110",
    "11111 00100 00100 00100 00100 00100 00100",
    "10001 10001 10001 10001 10001 10001 01110",
    "10001 10001 10001 10001 10001 01010 00100",
    "10001 10001 10001 10101 10101 10101 01010",
    "10001 10001 01010 00100 01010 10001 10001",
    "10001 10001 01010 00100 00100 00100 00100",
    "11111 00001 00010 00100 01000 10000 11111",
    "01110 10001 10011 10101 11001 10001 01110",
    "00100 01100 00100 00100 00100 00100 01110",
    "01110 10001 00001 00010 00100 01000 11111",
    "11111 00010 00100 00010 00001 10001 01110",
    "00010 00110 01010 10010 11111 00010 00010",
    "11111 10000 11110 00001 00001 10001 01110",
    "00110 01000 10000 11110 10001 10001 01110",
    "11111 00001 00010 00100 01000 01000 01000",
    "01110 10001 10001 01110 10001 10001 01110",
    "01110 10001 10001 01111 00001 00010 01100",
];

/// 0 for a space and for anything without a glyph.
pub fn code(letter: char) -> u32 {
    ALPHABET
        .find(letter.to_ascii_uppercase())
        .map_or(0, |at| at as u32 + 1)
}

/// Codes four to a float, six bits each from the lowest (exact in an f32); past LETTERS cut.
fn letters(l: Option<&Lettered>) -> ([f32; 4], usize) {
    let Some(l) = l else {
        return ([0.0; 4], 0);
    };
    let mut words = [0u32; 4];
    let mut count = 0;
    for (index, letter) in l.words.chars().take(LETTERS).enumerate() {
        words[index / 4] |= (code(letter) & 63) << (6 * (index % 4));
        count += 1;
    }
    (words.map(|w| w as f32), count)
}

fn placed(l: Option<&Lettered>, count: usize) -> [f32; 4] {
    l.map_or([0.0; 4], |l| [l.at, l.foot, l.height, count as f32])
}

/// Its span up `v` and its first port's place; side 0 both, 1 starboard (hand positive), 2 port.
fn header(row: &PortRow, first: usize) -> [f32; 4] {
    let side = match row.side.signum() {
        1 => 1.0,
        -1 => 2.0,
        _ => 0.0,
    };
    let far = if row.near { 0.0 } else { ROW_FAR };
    let [low, high] = row.span();
    [
        low,
        high,
        first as f32,
        row.ports.len() as f32 + ROW_SIDE * (side + far),
    ]
}

/// Unlit (`light`); `rust` and `glow` (a lit room's light through a port, nits) linear.
pub fn block(l: &ShipLivery, rust: Vec3, glow: Vec3) -> Vec<[f32; 4]> {
    let linear = |srgb: [f32; 3]| Vec3::from(srgb.map(srgb_curve));
    let mut out = vec![[0.0; 4]; VEC4S];
    // Her last three bands, her sheer line over the rest.
    let mut bands = [(0.0, 0.0, Vec3::ZERO); 3];
    let from = l.bands.len().saturating_sub(3);
    for (slot, b) in bands.iter_mut().zip(&l.bands[from..]) {
        *slot = (b.from, b.to.min(UP_TO_THE_SKY), linear(b.colour));
    }
    let [b0, b1, b2] = bands;
    out[0] = [b0.0, b0.1, b1.0, b1.1];
    out[1] = [b2.0, b2.1, l.scheme.age, l.boot];
    out[2] = b0.2.extend(l.port_radius).into();
    out[3] = b1.2.extend(l.port_rim).into();
    out[4] = b2.2.extend(0.0).into();
    let hawse = l.hawse.unwrap_or([0.0; 3]);
    out[5] = glow.extend(hawse[0]).into();
    out[6] = rust.extend(hawse[1]).into();
    out[7] = l
        .scuppers
        .map_or([0.0; 4], |r| [r.v, r.from, r.to, r.pitch]);
    let (bow, bow_count) = letters(l.bow.as_ref());
    let (stern, stern_count) = letters(l.stern.as_ref());
    let (port_of, port_of_count) = letters(l.port_of.as_ref());
    out[8] = bow;
    out[9] = stern;
    out[10] = port_of;
    out[11] = placed(l.bow.as_ref(), bow_count);
    out[12] = placed(l.stern.as_ref(), stern_count);
    // No draft marks: their top under her keel's foot.
    let (draft, colour) = l.draft.map_or(([0.0, 0.0, 0.0, -1.0], Vec3::ZERO), |d| {
        ([d.fore, d.aft, d.keel, d.top], linear(DRAFT_WHITE))
    });
    out[13] = [port_of_count as f32, draft[0], draft[1], draft[2]];
    out[14] = linear(l.scheme.lettering).extend(draft[3]).into();
    out[15] = colour.extend(hawse[2]).into();
    // In order up `v`, empty ones after: livery.wgsl stops at the first over it or empty.
    let mut rows: Vec<&PortRow> = l.ports.iter().filter(|r| !r.ports.is_empty()).collect();
    rows.sort_by(|a, b| a.span()[0].total_cmp(&b.span()[0]));
    let mut first = 0;
    for (k, row) in rows.into_iter().take(ROWS).enumerate() {
        assert!(first + row.ports.len() <= PLACES, "her ports' places");
        out[ROWS_AT + k] = header(row, first);
        for (at, &[u, v]) in row.ports.iter().enumerate() {
            let (word, slot) = ((first + at) / 2, (first + at) % 2 * 2);
            out[PLACES_AT + word][slot] = u;
            out[PLACES_AT + word][slot + 1] = v;
        }
        first += row.ports.len();
    }
    out
}

/// How much of a lit room's light shows through her ports; none between `dark`'s two along her.
pub fn light(block: &mut [[f32; 4]], lit: f32, dark: [f32; 2]) {
    block[LIT.0][LIT.1] = lit;
    block[DARK_AT] = [dark[0], dark[1], 0.0, 0.0];
}

#[cfg(test)]
pub fn lit(block: &[[f32; 4]]) -> f32 {
    block[LIT.0][LIT.1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawing::livery::{Band, Draft};
    use drawing::ship_looks::scheme;

    /// A draft mark's numeral: Roman, as a British ship's were.
    fn roman(n: u32) -> String {
        const UNITS: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
        "X".repeat((n / 10) as usize) + UNITS[(n % 10) as usize]
    }

    /// As livery.wgsl's `LIVERY_GLYPHS` holds it.
    fn glyph_bits(glyph: &str) -> [u32; 2] {
        let mut bits = [0u32; 2];
        for (row, cells) in glyph.split(' ').enumerate() {
            for (column, cell) in cells.chars().enumerate() {
                if cell == '1' {
                    let (word, at) = if row < 4 { (0, row) } else { (1, row - 4) };
                    bits[word] |= 1 << (at * 5 + column);
                }
            }
        }
        bits
    }

    fn lettered(words: &str, at: f32, foot: f32, height: f32) -> Lettered {
        Lettered {
            words: words.into(),
            at,
            foot,
            height,
        }
    }

    fn row(ports: &[[f32; 2]], near: bool, side: i32) -> PortRow {
        PortRow {
            ports: ports.to_vec(),
            near,
            side,
        }
    }

    fn bare() -> ShipLivery {
        ShipLivery {
            scheme: scheme("titanic"),
            boot: -9.65,
            bands: Vec::new(),
            ports: Vec::new(),
            port_radius: 0.2,
            port_rim: 0.04,
            hawse: None,
            scuppers: None,
            bow: None,
            stern: None,
            port_of: None,
            draft: None,
        }
    }

    #[test]
    fn a_block_matches_the_wgsl_layout() {
        let mut l = bare();
        l.scheme.age = 0.5;
        l.bands = vec![Band {
            from: 12.0,
            to: f32::INFINITY,
            colour: [1.0; 3],
        }];
        l.ports = vec![
            row(&[[-10.0, 3.0], [-7.5, 3.1], [2.0, 3.5]], false, -1),
            row(&[[0.5, 1.0], [1.5, 1.0], [2.5, 1.0]], true, 0),
        ];
        l.bow = Some(lettered("Titanic", 120.0, 4.0, 0.45));
        let p = block(&l, Vec3::ZERO, Vec3::ONE);
        assert_eq!(p.len(), VEC4S);
        assert_eq!(p[0], [12.0, UP_TO_THE_SKY, 0.0, 0.0], "no infinity sent");
        assert_eq!(p[1], [0.0, 0.0, 0.5, -9.65]);
        assert_eq!(p[ROWS_AT], [1.0, 1.0, 0.0, 3.0], "the lower row first");
        // Drawn far only, on her port side's faces.
        assert_eq!(p[ROWS_AT + 1], [3.0, 3.5, 3.0, 3.0 + 5.0 * ROW_SIDE]);
        assert_eq!(p[ROWS_AT + 2], [0.0; 4], "no more");
        assert_eq!(p[PLACES_AT], [0.5, 1.0, 1.5, 1.0]);
        assert_eq!(p[PLACES_AT + 1], [2.5, 1.0, -10.0, 3.0]);
        assert_eq!(p[PLACES_AT + 2], [-7.5, 3.1, 2.0, 3.5]);
        assert_eq!(p[11], [120.0, 4.0, 0.45, 7.0]);
        // T I T A: 20, 9, 20, 1 six bits apart.
        assert_eq!(p[8][0], (20 | 9 << 6 | 20 << 12 | 1 << 18) as f32);
        assert_eq!(p[14][3], -1.0, "no draft marks: none under her keel's foot");
        l.draft = Some(Draft {
            fore: 1.0,
            aft: 2.0,
            keel: 3.0,
            top: 4.0,
        });
        let mut p = block(&l, Vec3::ZERO, Vec3::ONE);
        assert_eq!(p[13][1..], [1.0, 2.0, 3.0]);
        assert_eq!(p[14][3], 4.0);
        assert_eq!(lit(&p), 0.0, "unlit");
        light(&mut p, 0.7, [-20.0, 4.0]);
        assert_eq!(p[4][3], 0.7);
        assert_eq!(p[DARK_AT], [-20.0, 4.0, 0.0, 0.0]);
    }

    #[test]
    fn letters_are_coded_and_capped() {
        assert_eq!(code('A'), 1);
        assert_eq!(code('z'), 26);
        assert_eq!(code('0'), 27);
        assert_eq!(code('9'), 36);
        assert_eq!(code(' '), 0);
        assert_eq!(code('.'), 0);
        let long = lettered("A NAME FAR TOO LONG TO FIT", 0.0, 0.0, 1.0);
        assert_eq!(letters(Some(&long)).1, LETTERS);
        let (all, _) = letters(Some(&lettered("ZZZZ9999ZZZZ9999", 0.0, 0.0, 1.0)));
        for w in all {
            assert_eq!(w as u32 as f32, w);
            assert!(w < 16_777_216.0);
        }
    }

    #[test]
    fn the_shaders_glyphs_are_the_fonts() {
        let wgsl = include_str!("livery.wgsl");
        let start = wgsl.find("LIVERY_GLYPHS").expect("the table");
        let rows: Vec<&str> = wgsl[start..]
            .lines()
            .skip(1)
            .take_while(|l| l.trim_start().starts_with("vec2<u32>("))
            .collect();
        assert_eq!(rows.len(), ALPHABET.len() + 1, "a space and every glyph");
        assert_eq!(rows[0].trim(), "vec2<u32>(0x0u, 0x0u),");
        for (index, glyph) in GLYPHS.iter().enumerate() {
            let [a, b] = glyph_bits(glyph);
            assert_eq!(
                rows[index + 1].trim(),
                format!("vec2<u32>({a:#x}u, {b:#x}u),"),
                "{}",
                &ALPHABET[index..index + 1]
            );
        }
    }

    #[test]
    fn the_shaders_rows_are_where_they_are_packed() {
        let wgsl = include_str!("livery.wgsl");
        assert!(wgsl.contains(&format!("const LIVERY_ROWS: u32 = {ROWS}u;")));
        assert!(wgsl.contains(&format!("const LIVERY_ROWS_AT: u32 = {ROWS_AT}u;")));
        assert!(wgsl.contains(&format!("const LIVERY_PLACES_AT: u32 = {PLACES_AT}u;")));
        assert!(wgsl.contains(&format!("const LIVERY_DARK_AT: u32 = {DARK_AT}u;")));
        assert!(wgsl.contains(&format!("const ROW_SIDE: f32 = {ROW_SIDE:.1};")));
        assert!(wgsl.contains(&format!("const ROW_FAR: f32 = {ROW_FAR:.1};")));
        let halvings = usize::BITS - PLACES.leading_zeros();
        assert!(wgsl.contains(&format!("const ROW_HALVINGS: u32 = {halvings}u;")));
        assert!(wgsl.contains("if (count == 0u || high <= 0.0"));
        assert!(wgsl.contains("let wide = (f32(count) * 6.0 - 1.0) * cell;"));
        let w = drawing::livery::lettered_width("LIVERPOOL", 0.7);
        assert!((w - 53.0 * 0.1).abs() < 1e-9);
        assert_eq!(extension().vec4s, VEC4S);
    }

    #[test]
    fn the_shaders_numerals_are_roman() {
        let wgsl = include_str!("livery.wgsl");
        let list = |name: &str| -> Vec<u32> {
            let at = wgsl.find(&format!("const {name}")).expect(name);
            let open = at + wgsl[at..].find('(').unwrap() + 1;
            let close = open + wgsl[open..].find(')').unwrap();
            wgsl[open..close]
                .split(',')
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(|w| w.trim_end_matches('u').parse().unwrap())
                .collect()
        };
        let units = list("ROMAN_UNITS");
        let lengths = list("ROMAN_LENGTHS");
        for n in 0..10 {
            let spelt = roman(n);
            let mut packed = 0;
            for (i, letter) in spelt.chars().enumerate() {
                packed |= code(letter) << (6 * i);
            }
            assert_eq!(units[n as usize], packed, "{spelt}");
            assert_eq!(lengths[n as usize] as usize, spelt.len(), "{spelt}");
        }
        assert_eq!(roman(34), "XXXIV");
        assert_eq!(roman(38), "XXXVIII");
    }

    /// wgpu validates the lit passes put together with it, on the noop backend.
    #[test]
    fn shoal_draws_her_livery_as_its_extension() {
        use glam::{Mat4, Vec3};
        use shoal_render::{Camera, DrawItem, Lighting, MaterialDesc, MeshData};
        let mut r = crate::lod_counts::noop_renderer(160, 90);
        let mut l = bare();
        l.bow = Some(lettered("SHOAL", 0.0, 1.5, 0.4));
        l.ports = vec![row(&[[-1.5, 1.0], [0.0, 1.0], [1.5, 1.0]], true, 0)];
        let mut desc = MaterialDesc {
            extension: Some(block(&l, Vec3::splat(0.2), Vec3::splat(50.0))),
            ..crate::paints::desc(drawing::ShipPaint::Hull)
        };
        assert!(desc.plating.is_some(), "laid over her plating");
        let hull = r.add_material(&desc);
        let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
        let items = [DrawItem::new(
            ball,
            hull,
            Mat4::from_translation(Vec3::new(0.0, 1.0, -6.0)),
        )];
        let (cam, sun) = (
            Camera::default(),
            Lighting::from_sun_elevation(-10.0, 200.0),
        );
        r.bench_frame(&items, &cam, &sun);
        light(desc.extension.as_mut().unwrap(), 1.0, [-20.0, 4.0]);
        r.update_material(hull, &desc);
        r.bench_frame(&items, &cam, &sun);
    }

    #[test]
    fn every_glyph_is_seven_rows_of_five() {
        for glyph in GLYPHS {
            let rows: Vec<&str> = glyph.split(' ').collect();
            assert_eq!(rows.len(), 7, "{glyph}");
            assert!(rows.iter().all(|r| r.len() == 5), "{glyph}");
            assert!(glyph_bits(glyph)[0] < 1 << 20 && glyph_bits(glyph)[1] < 1 << 15);
        }
        // A's apex and bar.
        assert_eq!(glyph_bits(GLYPHS[0])[0] & 31, 0b01110);
        assert_eq!((glyph_bits(GLYPHS[0])[0] >> 15) & 31, 0b11111);
    }
}
