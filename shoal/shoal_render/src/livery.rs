//! A livery laid over a plated material by its fragment stage (ADR 0038, livery.wgsl): paint by
//! height, rows of ports, a ship's name and draft marks lettered in a block font, and rust run
//! down from her openings, all worked out from the fragment's place on its paint in metres (its
//! `uv` before `uv_scale`, as `Plating` reads it: `u` along, `v` up). No texture: every edge is
//! filtered by the pixel's footprint, so it is crisp near and settles to its average far off.

use glam::Vec3;

/// How many runs of ports a livery holds (livery.wgsl's LIVERY_RUNS).
pub const PORT_ROWS: usize = 40;

/// How many characters a line of lettering holds.
pub const LETTERS: usize = 16;

/// Where a livery's runs of ports start in its `vec4`s, and how many it rides in (material.wgsl's
/// `Material.livery`).
const RUNS_AT: usize = 16;
pub const LIVERY_VEC4S: usize = RUNS_AT + PORT_ROWS;

/// A run's side is packed this many times over its count (livery.wgsl's RUN_SIDE).
const RUN_SIDE: f32 = 4096.0;

/// A height so far up `v` it stands for no end (an infinity would make NaNs on the GPU).
pub const UP_TO_THE_SKY: f32 = 1.0e6;

/// Her port of registry is lettered under her stern name: its capitals this share of the
/// name's height, their foot this many of the name's heights under the name's (livery.wgsl's).
pub const PORT_LINE: f32 = 0.6;
pub const PORT_LINE_UNDER: f32 = 1.1;

/// A draft mark's numeral: Roman, as a British ship's were.
pub fn roman(n: u32) -> String {
    const UNITS: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    "X".repeat((n / 10) as usize) + UNITS[(n % 10) as usize]
}

/// The block font the lettering is set in: its characters in order, each a code one more than
/// its place here (0 is a space), and each glyph as seven rows of five, top row first.
pub const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
pub const GLYPHS: [&str; 36] = [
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

/// A glyph as livery.wgsl's `LIVERY_GLYPHS` holds it: its first four rows, then its last three,
/// a row's leftmost column its lowest bit.
pub fn glyph_bits(glyph: &str) -> [u32; 2] {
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

/// A character's code in the font: 0 for a space and for anything it has no glyph for.
pub fn code(letter: char) -> u32 {
    ALPHABET
        .find(letter.to_ascii_uppercase())
        .map_or(0, |at| at as u32 + 1)
}

/// A band of paint from `from` to `to` up `v`, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub from: f32,
    pub to: f32,
    /// Linear colour.
    pub colour: Vec3,
}

impl Band {
    /// No band.
    pub const NONE: Band = Band {
        from: 0.0,
        to: 0.0,
        colour: Vec3::ZERO,
    };
}

/// A run of ports along `u`, evenly spaced: their middles `v` up, the first half a `pitch` from
/// `from` and the last no further than `to`. A run `near` is drawn at every distance; one that
/// is not is drawn only once its ports are a few pixels across, where models stand in for them
/// near, and must then stand exactly where the models do. `hand`: drawn only on faces whose
/// tangent's handedness has its sign (one side of a ship, as the ship's `u` runs either way
/// seen from outside), or on every face for 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortRow {
    pub v: f32,
    pub from: f32,
    pub to: f32,
    pub pitch: f32,
    pub near: bool,
    pub hand: f32,
}

impl PortRow {
    /// No row.
    pub const NONE: PortRow = PortRow {
        v: 0.0,
        from: 0.0,
        to: 0.0,
        pitch: 0.0,
        near: true,
        hand: 0.0,
    };

    /// How many ports it has: as many as fit from the first to `to`.
    pub fn count(&self) -> u32 {
        if self.pitch <= 0.0 {
            return 0;
        }
        let first = self.from + 0.5 * self.pitch;
        (((self.to - first) / self.pitch + 1e-3).floor() + 1.0).max(0.0) as u32
    }
}

/// A line of lettering: its characters (`code`s, at most LETTERS), its middle along `u`, the
/// foot of its capitals up `v`, and their height. It reads left to right from outside whichever
/// way `u` runs on the face (the face's tangent's handedness).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters {
    pub codes: [u32; LETTERS],
    pub count: usize,
    pub at: f32,
    pub foot: f32,
    pub height: f32,
}

impl Letters {
    pub const NONE: Letters = Letters {
        codes: [0; LETTERS],
        count: 0,
        at: 0.0,
        foot: 0.0,
        height: 0.0,
    };

    /// Words lettered at a place: those after LETTERS characters are left off.
    pub fn new(words: &str, at: f32, foot: f32, height: f32) -> Letters {
        let mut codes = [0; LETTERS];
        let mut count = 0;
        for (slot, letter) in codes.iter_mut().zip(words.chars()) {
            *slot = code(letter);
            count += 1;
        }
        Letters {
            codes,
            count,
            at,
            foot,
            height,
        }
    }

    /// How wide it is lettered, metres: six cells a character but the last, seven to a capital.
    pub fn width(&self) -> f32 {
        (self.count as f32 * 6.0 - 1.0).max(0.0) * self.height / 7.0
    }

    /// Its codes four to a float, six bits each from the lowest: exact in an f32.
    fn packed(&self) -> [f32; 4] {
        let mut words = [0u32; 4];
        for (index, &c) in self.codes.iter().enumerate() {
            words[index / 4] |= (c & 63) << (6 * (index % 4));
        }
        words.map(|w| w as f32)
    }
}

/// A column of draft marks: a numeral every foot up from `keel` (Roman, six inches high, its foot
/// on the foot's line), at `u` either end of her (`fore`, `aft`), up to `top`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DraftMarks {
    pub fore: f32,
    pub aft: f32,
    pub keel: f32,
    pub top: f32,
    /// Linear colour.
    pub colour: Vec3,
}

/// Paint, ports, lettering and weathering by height over a plated material (ADR 0038). Heights
/// (`v`) and places along (`u`) are in the material's own metres, as its plating reads them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Livery {
    /// Bands of paint over the material's own colour (its texture kept), laid in order: a later
    /// band over an earlier one.
    pub bands: [Band; 3],
    /// How worn: 0 new paint, 1 a working ship's, 2 a rust-streaked one. Scales the rust run
    /// down from her openings, the salt dried on her and the grime at her waterline.
    pub age: f32,
    /// Rust's colour, linear.
    pub rust: Vec3,
    /// Her ports: a brass rim round dark glass, in runs.
    pub ports: [PortRow; PORT_ROWS],
    pub port_radius: f32,
    pub port_rim: f32,
    /// The light of a lit room seen through a port, linear nits, and how much of it shows (her
    /// lamps' power and the dark: set each frame, `Renderer::update_material`).
    pub glow: Vec3,
    pub lit: f32,
    /// A hawse pipe rust runs down from: its middle (u, v) and its radius; a radius of 0 is none.
    pub hawse: [f32; 3],
    /// Scuppers rust runs down from: a row as a row of ports is laid.
    pub scuppers: PortRow,
    /// Her name on her bow, on her stern, and her port of registry under it.
    pub bow: Letters,
    pub stern: Letters,
    pub port_of: Letters,
    /// The lettering's paint, linear.
    pub lettering: Vec3,
    pub draft: Option<DraftMarks>,
}

impl Default for Livery {
    fn default() -> Self {
        Livery {
            bands: [Band::NONE; 3],
            age: 0.0,
            rust: Vec3::new(0.25, 0.08, 0.025),
            ports: [PortRow::NONE; PORT_ROWS],
            port_radius: 0.2,
            port_rim: 0.04,
            glow: Vec3::ZERO,
            lit: 0.0,
            hawse: [0.0; 3],
            scuppers: PortRow::NONE,
            bow: Letters::NONE,
            stern: Letters::NONE,
            port_of: Letters::NONE,
            lettering: Vec3::ONE,
            draft: None,
        }
    }
}

/// A row of scuppers as livery.wgsl reads it: v, from, to, pitch.
fn row(r: &PortRow) -> [f32; 4] {
    [r.v, r.from, r.to, r.pitch]
}

/// A run of ports as livery.wgsl reads it: v, its first's middle, its pitch (negative for a run
/// not drawn near), and its count with its side RUN_SIDE times over it (0 both, 1 a positive
/// hand, 2 a negative).
fn run(r: &PortRow) -> [f32; 4] {
    let pitch = if r.near { r.pitch } else { -r.pitch };
    let side = if r.hand > 0.0 {
        1.0
    } else if r.hand < 0.0 {
        2.0
    } else {
        0.0
    };
    [
        r.v,
        r.from + 0.5 * r.pitch,
        pitch,
        r.count() as f32 + RUN_SIDE * side,
    ]
}

impl Livery {
    /// As the material's uniform carries it (material.wgsl's `Material.livery`, livery.wgsl):
    /// none is zeros, its flag ([1].w) 0.
    pub(crate) fn packed(livery: Option<&Livery>) -> [[f32; 4]; LIVERY_VEC4S] {
        let mut out = [[0.0; 4]; LIVERY_VEC4S];
        let Some(l) = livery else {
            return out;
        };
        let [b0, b1, b2] = l.bands;
        let top = |b: &Band| b.to.min(UP_TO_THE_SKY);
        out[0] = [b0.from, top(&b0), b1.from, top(&b1)];
        out[1] = [b2.from, top(&b2), l.age, 1.0];
        out[2] = b0.colour.extend(l.port_radius).into();
        out[3] = b1.colour.extend(l.port_rim).into();
        out[4] = b2.colour.extend(l.lit).into();
        out[5] = l.glow.extend(l.hawse[0]).into();
        out[6] = l.rust.extend(l.hawse[1]).into();
        out[7] = row(&l.scuppers);
        out[8] = l.bow.packed();
        out[9] = l.stern.packed();
        out[10] = l.port_of.packed();
        out[11] = [l.bow.at, l.bow.foot, l.bow.height, l.bow.count as f32];
        out[12] = [
            l.stern.at,
            l.stern.foot,
            l.stern.height,
            l.stern.count as f32,
        ];
        let draft = l.draft.unwrap_or(DraftMarks {
            fore: 0.0,
            aft: 0.0,
            keel: 0.0,
            top: -1.0,
            colour: Vec3::ZERO,
        });
        out[13] = [l.port_of.count as f32, draft.fore, draft.aft, draft.keel];
        out[14] = l.lettering.extend(draft.top).into();
        out[15] = draft.colour.extend(l.hawse[2]).into();
        // Its runs in order up `v`, the empty ones after: livery.wgsl stops at the first run
        // over the fragment, and at the first empty one.
        let mut runs: Vec<&PortRow> = l.ports.iter().filter(|r| r.count() > 0).collect();
        runs.sort_by(|a, b| a.v.total_cmp(&b.v));
        for (k, r) in runs.into_iter().enumerate() {
            out[RUNS_AT + k] = run(r);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_livery_matches_the_wgsl_layout() {
        assert_eq!(Livery::packed(None), [[0.0; 4]; LIVERY_VEC4S]);
        let mut l = Livery {
            age: 0.5,
            ..Livery::default()
        };
        l.bands[1] = Band {
            from: 12.0,
            to: f32::INFINITY,
            colour: Vec3::ONE,
        };
        l.ports[2] = PortRow {
            v: 3.0,
            from: -10.0,
            to: 20.0,
            pitch: 2.5,
            near: false,
            hand: -1.0,
        };
        l.ports[5] = PortRow {
            v: 1.0,
            from: 0.0,
            to: 3.0,
            pitch: 1.0,
            near: true,
            hand: 0.0,
        };
        l.bow = Letters::new("Titanic", 120.0, 4.0, 0.45);
        let p = Livery::packed(Some(&l));
        assert_eq!(p[1], [0.0, 0.0, 0.5, 1.0], "its flag on");
        assert_eq!(p[0][3], UP_TO_THE_SKY, "no infinity sent");
        // In order up her: the lower first; its first port half a pitch in, three of them.
        assert_eq!(p[RUNS_AT], [1.0, 0.5, 1.0, 3.0]);
        // -8.75 to 18.75 every 2.5 is twelve, drawn far only, on the faces of a negative hand.
        assert_eq!(p[RUNS_AT + 1], [3.0, -8.75, -2.5, 12.0 + 2.0 * RUN_SIDE]);
        assert_eq!(p[RUNS_AT + 2], [0.0; 4], "no more");
        assert_eq!(p[11], [120.0, 4.0, 0.45, 7.0]);
        // T I T A: 20, 9, 20, 1 six bits apart.
        assert_eq!(p[8][0], (20 | 9 << 6 | 20 << 12 | 1 << 18) as f32);
        assert_eq!(p[14][3], -1.0, "no draft marks: none under her keel's foot");
    }

    #[test]
    fn letters_are_coded_and_measured() {
        assert_eq!(code('A'), 1);
        assert_eq!(code('z'), 26);
        assert_eq!(code('0'), 27);
        assert_eq!(code('9'), 36);
        assert_eq!(code(' '), 0);
        assert_eq!(code('.'), 0);
        let l = Letters::new("LIVERPOOL", 0.0, 0.0, 0.7);
        assert_eq!(l.count, 9);
        assert!((l.width() - 53.0 * 0.1).abs() < 1e-5);
        let long = Letters::new("A NAME FAR TOO LONG TO FIT", 0.0, 0.0, 1.0);
        assert_eq!(long.count, LETTERS);
        // Every code fits six bits, four to an f32 exactly.
        let all = Letters::new("ZZZZ9999ZZZZ9999", 0.0, 0.0, 1.0).packed();
        for w in all {
            assert_eq!(w as u32 as f32, w);
            assert!(w < 16_777_216.0);
        }
    }

    /// The glyph table livery.wgsl indexes is the font's, packed as `glyph_bits` packs it.
    #[test]
    fn the_shaders_glyphs_are_the_fonts() {
        let wgsl = include_str!("shaders/livery.wgsl");
        let start = wgsl.find("LIVERY_GLYPHS").expect("the table");
        let table = &wgsl[start..];
        let rows: Vec<&str> = table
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

    /// livery.wgsl reads its runs where `packed` puts them.
    #[test]
    fn the_shaders_runs_are_where_they_are_packed() {
        let wgsl = include_str!("shaders/livery.wgsl");
        assert!(wgsl.contains(&format!("const LIVERY_RUNS: u32 = {PORT_ROWS}u;")));
        assert!(wgsl.contains(&format!("const LIVERY_RUNS_AT: u32 = {RUNS_AT}u;")));
        assert!(wgsl.contains(&format!("const RUN_SIDE: f32 = {RUN_SIDE:.1};")));
        let material = include_str!("shaders/material.wgsl");
        assert!(material.contains(&format!("livery: array<vec4<f32>, {LIVERY_VEC4S}>,")));
    }

    /// livery.wgsl spells a draft mark's units from a table: each the codes of `roman`'s.
    #[test]
    fn the_shaders_numerals_are_roman() {
        let wgsl = include_str!("shaders/livery.wgsl");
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

    #[test]
    fn every_glyph_is_seven_rows_of_five() {
        for glyph in GLYPHS {
            let rows: Vec<&str> = glyph.split(' ').collect();
            assert_eq!(rows.len(), 7, "{glyph}");
            assert!(rows.iter().all(|r| r.len() == 5), "{glyph}");
            assert!(glyph_bits(glyph)[0] < 1 << 20 && glyph_bits(glyph)[1] < 1 << 15);
        }
        // A's top row is its apex's three cells, its fourth its bar.
        assert_eq!(glyph_bits(GLYPHS[0])[0] & 31, 0b01110);
        assert_eq!((glyph_bits(GLYPHS[0])[0] >> 15) & 31, 0b11111);
    }
}
