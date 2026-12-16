//! Every flag and washed garment on one picture, painted by arithmetic (ADR 0162).

use glam::{Vec2, Vec3};

/// Straight-alpha sRGB, row 0 at the head.
pub const SIZE: usize = 1024;

/// Pixels round a tile painted as its edge is, so a mip never takes its neighbour's colour.
const GUTTER: f32 = 4.0;
const SAMPLES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Picture {
    RedEnsign,
    BlueEnsign,
    WhiteStar,
    Stars,
    House(u8),
    Signal(u8),
    Pennant(u8),
    Garment(u8),
}

pub const HOUSES: u8 = 5;
pub const SIGNALS: u8 = 12;
pub const PENNANTS: u8 = 4;
pub const GARMENTS: u8 = 7;

const RED: Vec3 = Vec3::new(0.72, 0.09, 0.12);
const BLUE: Vec3 = Vec3::new(0.07, 0.14, 0.37);
const WHITE: Vec3 = Vec3::new(0.9, 0.89, 0.85);
const YELLOW: Vec3 = Vec3::new(0.88, 0.68, 0.12);
const BLACK: Vec3 = Vec3::new(0.08, 0.08, 0.09);
const GREEN: Vec3 = Vec3::new(0.1, 0.36, 0.2);
const NAVY: Vec3 = Vec3::new(0.11, 0.14, 0.25);
const DRAB: Vec3 = Vec3::new(0.42, 0.36, 0.27);

impl Picture {
    pub fn all() -> impl Iterator<Item = Picture> {
        [
            Picture::RedEnsign,
            Picture::BlueEnsign,
            Picture::WhiteStar,
            Picture::Stars,
        ]
        .into_iter()
        .chain((0..HOUSES).map(Picture::House))
        .chain((0..SIGNALS).map(Picture::Signal))
        .chain((0..PENNANTS).map(Picture::Pennant))
        .chain((0..GARMENTS).map(Picture::Garment))
    }

    /// Its tile in pixels, corner then size, its gutter within.
    fn tile(self) -> [usize; 4] {
        let wide = |at: usize| [at % 2 * 512, at / 2 * 256, 512, 256];
        let small = |at: usize| [at % 8 * 128, 512 + at / 8 * 128, 128, 128];
        let (houses, signals, pennants) = (HOUSES as usize, SIGNALS as usize, PENNANTS as usize);
        match self {
            Picture::RedEnsign => wide(0),
            Picture::BlueEnsign => wide(1),
            Picture::WhiteStar => wide(2),
            Picture::Stars => wide(3),
            Picture::House(n) => small(n as usize),
            Picture::Signal(n) => small(houses + n as usize),
            Picture::Pennant(n) => small(houses + signals + n as usize),
            Picture::Garment(n) => small(houses + signals + pennants + n as usize),
        }
    }

    /// `at` from its head by the hoist, across its fly and down, on the whole picture.
    pub fn uv(self, at: Vec2) -> Vec2 {
        let [x, y, w, h] = self.tile().map(|v| v as f32);
        let inner = Vec2::new(w, h) - 2.0 * GUTTER;
        (Vec2::new(x, y) + GUTTER + at.clamp(Vec2::ZERO, Vec2::ONE) * inner) / SIZE as f32
    }

    /// None where it is cut away.
    fn paint(self, at: Vec2) -> Option<Vec3> {
        match self {
            Picture::RedEnsign => Some(ensign(at, RED)),
            Picture::BlueEnsign => Some(ensign(at, BLUE)),
            Picture::WhiteStar => burgee(at),
            Picture::Stars => Some(stars(at)),
            Picture::House(n) => Some(house(n, at)),
            Picture::Signal(n) => Some(signal(n, at)),
            Picture::Pennant(n) => pennant(n, at),
            Picture::Garment(n) => garment(n, at),
        }
    }
}

/// The Union of 1801 at two to one, its red saltire counterchanged.
fn union(at: Vec2) -> Vec3 {
    let p = Vec2::new(at.x * 60.0 - 30.0, at.y * 30.0 - 15.0);
    let (x, y) = (p.x.abs(), p.y.abs());
    if x < 3.0 || y < 3.0 {
        return RED;
    }
    if x < 5.0 || y < 5.0 {
        return WHITE;
    }
    // Distance over the diagonal its quarter holds, positive toward her upper edge.
    let over = (x - 2.0 * y) / 5f32.sqrt();
    let off = if p.y < 0.0 { -over } else { over };
    let red_over = p.x > 0.0;
    if off.abs() < 2.0 && (off > 0.0) == red_over {
        return RED;
    }
    if off.abs() < 3.0 {
        return WHITE;
    }
    BLUE
}

fn ensign(at: Vec2, field: Vec3) -> Vec3 {
    if at.x < 0.5 && at.y < 0.5 {
        union(at * 2.0)
    } else {
        field
    }
}

/// Inside a five-pointed star of unit reach, a point of it up.
fn in_star(p: Vec2) -> bool {
    let radius = p.length();
    if radius > 1.0 {
        return false;
    }
    let fifth = std::f32::consts::TAU / 5.0;
    let turn = (p.x.atan2(-p.y) + 0.5 * fifth).rem_euclid(fifth) - 0.5 * fifth;
    let (x, y) = (radius * turn.sin().abs(), radius * turn.cos());
    // The edge from a point (0, 1) to the notch beside it.
    let notch = 0.382;
    let (nx, ny) = (notch * (0.5 * fifth).sin(), notch * (0.5 * fifth).cos());
    x * (1.0 - ny) <= nx * (1.0 - y)
}

/// The White Star Line's: a red swallow-tail with its star.
fn burgee(at: Vec2) -> Option<Vec3> {
    let mid = (at.y - 0.5).abs();
    if mid > 0.5 - 0.14 * at.x || at.x > 1.0 - 0.28 * (1.0 - mid / 0.36).max(0.0) {
        return None;
    }
    let star = Vec2::new((at.x - 0.36) * 2.0, at.y - 0.5) / 0.3;
    Some(if in_star(star) { WHITE } else { RED })
}

/// The United States' of forty-eight stars, six rows of eight.
fn stars(at: Vec2) -> Vec3 {
    if at.x < 0.4 && at.y < 7.0 / 13.0 {
        let cell = Vec2::new(at.x / 0.4 * 8.0, at.y / (7.0 / 13.0) * 6.0);
        let in_cell = (cell.fract() - 0.5) * Vec2::new(1.12, 1.0);
        return if in_star(in_cell / 0.36) { WHITE } else { BLUE };
    }
    if (at.y * 13.0) as i32 % 2 == 0 {
        RED
    } else {
        WHITE
    }
}

/// The small lines' own (`flags::house`).
fn house(n: u8, at: Vec2) -> Vec3 {
    let p = at - 0.5;
    match n {
        0 if p.length() < 0.24 => RED,
        0 => WHITE,
        1 if p.x.abs() + p.y.abs() < 0.36 => WHITE,
        1 => GREEN,
        2 if (p.x - p.y).abs() < 0.13 || (p.x + p.y).abs() < 0.13 => WHITE,
        2 => BLUE,
        3 if p.y.abs() < 0.17 => YELLOW,
        3 => BLACK,
        _ if p.x.abs() < 0.09 || p.y.abs() < 0.09 => WHITE,
        _ => RED,
    }
}

/// Twelve after the International Code's.
fn signal(n: u8, at: Vec2) -> Vec3 {
    let p = at - 0.5;
    let pick = |first: bool, a: Vec3, b: Vec3| if first { a } else { b };
    let square = p.x.abs().max(p.y.abs());
    match n {
        0 => RED,
        1 if p.y.abs() < 0.1 => RED,
        1 => pick(p.y.abs() < 0.3, WHITE, BLUE),
        2 => pick(p.y.abs() < 0.25, BLUE, YELLOW),
        3 => pick(at.y < 0.5, BLUE, RED),
        4 => pick((at.x * 6.0) as i32 % 2 == 0, YELLOW, BLUE),
        5 => pick(at.x < 0.5, WHITE, RED),
        6 => pick((at.x < 0.5) == (at.y < 0.5), YELLOW, BLACK),
        7 => pick(
            ((at.x * 4.0) as i32 + (at.y * 4.0) as i32) % 2 == 0,
            BLUE,
            WHITE,
        ),
        8 => pick(square < 0.2, WHITE, BLUE),
        9 => pick((p.x - p.y).abs().min((p.x + p.y).abs()) < 0.12, RED, WHITE),
        10 if square < 0.17 => RED,
        10 => pick(square < 0.34, WHITE, BLUE),
        _ => pick(p.x.abs().min(p.y.abs()) < 0.12, BLUE, WHITE),
    }
}

/// A triangle hung by its base.
fn pennant(n: u8, at: Vec2) -> Option<Vec3> {
    if (at.x - 0.5).abs() > 0.5 * (1.0 - at.y) {
        return None;
    }
    Some([RED, YELLOW, BLUE, WHITE][n as usize % 4])
}

/// Hung by its head: a sheet, two shirts, a jersey, a towel, trousers and long drawers.
fn garment(n: u8, at: Vec2) -> Option<Vec3> {
    let x = (at.x - 0.5).abs();
    let y = at.y;
    let shirt = |long: f32| {
        let body = x < 0.29 && y < long;
        let sleeve = (0.02..0.62).contains(&y) && (0.29..0.47 - 0.1 * y).contains(&x);
        let neck = x < 0.1 && y < 0.06;
        (body || sleeve) && !neck
    };
    let legs = |from: f32| {
        let waist = x < 0.27 && y < from;
        waist || (y >= from && (0.035..0.28 - 0.04 * y).contains(&x))
    };
    match n {
        0 => Some(WHITE),
        1 => shirt(0.92).then_some(WHITE),
        2 => shirt(0.88).then(|| {
            if (at.x * 26.0) as i32 % 3 == 0 {
                BLUE.lerp(WHITE, 0.45)
            } else {
                WHITE
            }
        }),
        3 => shirt(0.8).then_some(NAVY),
        4 => (x < 0.36 && y < 0.8).then(|| {
            if (0.62..0.7).contains(&y) || (0.08..0.16).contains(&y) {
                RED
            } else {
                WHITE
            }
        }),
        5 => legs(0.3).then_some(DRAB),
        _ => legs(0.24).then_some(WHITE.lerp(DRAB, 0.2)),
    }
}

/// `SIZE` rows of `SIZE` pixels; cut away, a tile keeps a colour of its own at no alpha.
pub fn picture() -> Vec<[u8; 4]> {
    let mut pixels = vec![[0u8; 4]; SIZE * SIZE];
    for picture in Picture::all() {
        let [x0, y0, w, h] = picture.tile();
        let inner = Vec2::new(w as f32, h as f32) - 2.0 * GUTTER;
        let spare = picture.paint(Vec2::new(0.5, 0.3)).unwrap_or(WHITE);
        for y in 0..h {
            for x in 0..w {
                let (mut colour, mut cover) = (Vec3::ZERO, 0.0f32);
                for sample in 0..SAMPLES * SAMPLES {
                    let within = Vec2::new((sample % SAMPLES) as f32, (sample / SAMPLES) as f32);
                    let at = Vec2::new(x as f32, y as f32) + (within + 0.5) / SAMPLES as f32;
                    let at = ((at - GUTTER) / inner).clamp(Vec2::ZERO, Vec2::splat(0.9999));
                    if let Some(painted) = picture.paint(at) {
                        colour += painted;
                        cover += 1.0;
                    }
                }
                let painted = if cover > 0.0 { colour / cover } else { spare };
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[(y0 + y) * SIZE + x0 + x] = [
                    byte(painted.x),
                    byte(painted.y),
                    byte(painted.z),
                    byte(cover / (SAMPLES * SAMPLES) as f32),
                ];
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_lie_on_the_picture_and_never_on_one_another() {
        let tiles: Vec<[usize; 4]> = Picture::all().map(Picture::tile).collect();
        for (index, &[x, y, w, h]) in tiles.iter().enumerate() {
            assert!(x + w <= SIZE && y + h <= SIZE, "{index}");
            for &[ox, oy, ow, oh] in &tiles[..index] {
                assert!(x >= ox + ow || ox >= x + w || y >= oy + oh || oy >= y + h);
            }
        }
    }

    #[test]
    fn an_ensign_wears_the_union_in_its_upper_hoist_alone() {
        assert_eq!(ensign(Vec2::new(0.25, 0.25), RED), RED, "the cross");
        assert_eq!(ensign(Vec2::new(0.25, 0.07), BLUE), RED, "its upright");
        assert_eq!(ensign(Vec2::new(0.12, 0.02), RED), BLUE, "the field");
        assert_eq!(ensign(Vec2::new(0.75, 0.25), RED), RED);
        assert_eq!(ensign(Vec2::new(0.25, 0.75), BLUE), BLUE);
    }

    #[test]
    fn the_unions_red_saltire_turns_about_its_middle() {
        for step in 0..400 {
            let at = Vec2::new((step % 20) as f32 + 0.5, (step / 20) as f32 + 0.37) / 20.0;
            assert_eq!(union(at), union(Vec2::ONE - at), "{at}");
        }
        // The broad white lies uppermost next the hoist.
        assert_eq!(union(Vec2::new(0.2, 0.16)), WHITE);
        assert_eq!(union(Vec2::new(0.2, 0.24)), RED);
    }

    #[test]
    fn a_burgee_and_a_pennant_are_cut_to_their_shape() {
        assert!(burgee(Vec2::new(0.98, 0.5)).is_none(), "its swallow-tail");
        assert_eq!(burgee(Vec2::new(0.36, 0.5)), Some(WHITE), "its star");
        assert!(pennant(0, Vec2::new(0.02, 0.9)).is_none());
        assert!(pennant(0, Vec2::new(0.5, 0.9)).is_some());
    }
}
