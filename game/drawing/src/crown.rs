//! The sheet of water a fall throws up round itself, and the rings a touch sends out (ADR 0179).

use crate::maths::{lerp, GRAVITY};
use crate::mesh_builder::DrawVertex;
use glam::{Vec2, Vec3};

/// Round it, and from its rim down.
const ROUND: usize = 144;
const DOWN: usize = 9;
/// Seconds the water goes on leaving the surface: its rim first, its foot last.
const LEAVES: f32 = 0.13;
/// Rim and foot as they leave (m/s), up.
const RISES: [f32; 2] = [1.55, 2.6];
const FOOT_SLOWER: f32 = 0.3;
const OUT: [f32; 2] = [0.75, 1.35];
/// Metres from the middle it stands up at.
const FROM: f32 = 0.26;
/// Share of its rise a finger of its rim goes over or under the rest.
const FINGERS: f32 = 0.17;
/// Share of its way out the sheet is folded by, and of a turn its water strays by.
const FOLDS: f32 = 0.13;
const STRAYS: f32 = 0.05;
/// Seconds water fallen back takes to sink into the rest.
const SINKS: f32 = 0.12;

/// Seconds a ring runs out over.
pub const RING_SECONDS: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crown {
    pub at: Vec3,
    /// 0 to 1.
    pub hard: f32,
    pub seed: f32,
    pub age: f32,
    pub inside: bool,
}

/// Where something touched the water, and how hard: 1 a body dropped in, 0.1 a drip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub at: Vec3,
    pub age: f32,
    pub strength: f32,
}

impl Crown {
    fn rise(&self) -> f32 {
        lerp(RISES[0], RISES[1], self.hard)
    }

    /// Over its picture's own (`crown_picture`): a harder fall throws a wider crown.
    pub fn size(&self) -> f32 {
        lerp(0.8, 1.3, self.hard)
    }

    /// Seconds of its picture gone by: one twice as wide plays out slower by a root of two.
    pub fn played(&self) -> f32 {
        self.age / self.size().sqrt()
    }

    pub fn lasts(&self) -> f32 {
        crate::crown_picture::SECONDS * self.size().sqrt()
    }

    /// Over the rest of the rim, about -1 to 1: thin fingers between broad dips.
    fn finger(&self, round: f32) -> f32 {
        let wave = |count: f32, off: f32| (round * count + self.seed * off).sin();
        let broad = 0.35 * wave(3.0, 5.1) + 0.25 * wave(7.0, 11.7);
        let thin = |count: f32, off: f32| (0.5 + 0.5 * wave(count, off)).powi(2) * 1.6 - 0.6;
        broad + 0.45 * thin(19.0, 3.3) + 0.3 * thin(31.0, 7.9)
    }

    /// `down` 0 at the rim, 1 at the foot: where that water is now, from the crown's middle.
    fn place(&self, round: f32, down: f32) -> Vec3 {
        self.flown(round, down).0
    }

    /// As `place`, with the seconds since it fell back, below 0 while it flies.
    fn flown(&self, round: f32, down: f32) -> (Vec3, f32) {
        let flown = (self.age - down * LEAVES).max(0.0);
        let finger = 1.0 + FINGERS * self.finger(round) * (1.0 - down).powi(2);
        let up = self.rise() * lerp(1.0, FOOT_SLOWER, down) * finger;
        let out = lerp(OUT[0], OUT[1], self.hard) * lerp(1.0, 0.45, down) * (0.5 + 0.5 * finger);
        let high = (up * flown - 0.5 * GRAVITY * flown * flown).max(-0.06);
        let free = (1.0 - 0.8 * down) * (flown * 4.0).min(1.0);
        let wave = |count: f32, off: f32| (round * count + self.seed * off + down * 1.7).sin();
        let out = out * (1.0 + FOLDS * free * (wave(9.0, 2.3) + 0.6 * wave(16.0, 8.9)));
        let round = round + STRAYS * free * (wave(7.0, 4.1) + 0.6 * wave(13.0, 6.7));
        let way = Vec3::new(round.cos(), 0.0, round.sin());
        (
            way * (FROM + out * flown) + Vec3::Y * high,
            flown - 2.0 * up / GRAVITY,
        )
    }

    /// Both its sides, wound to be seen from without and from within.
    fn add(&self, vertices: &mut Vec<DrawVertex>, indices: &mut Vec<u32>) {
        let gone = (self.age / self.lasts()).min(1.0);
        for side in [1.0f32, -1.0] {
            let first = vertices.len() as u32;
            for k in 0..=ROUND {
                let round = (k % ROUND) as f32 / ROUND as f32 * std::f32::consts::TAU;
                for d in 0..=DOWN {
                    let down = d as f32 / DOWN as f32;
                    let (at, fallen) = self.flown(round, down);
                    let gone = gone.max((fallen / SINKS).clamp(0.0, 1.0));
                    let along = self.place(round + 0.05, down) - self.place(round - 0.05, down);
                    let fall = self.place(round, (down + 0.04).min(1.0))
                        - self.place(round, (down - 0.04).max(0.0));
                    let way = fall.normalize_or(Vec3::NEG_Y);
                    let normal = along.cross(way).normalize_or(Vec3::X) * side;
                    vertices.push(DrawVertex {
                        pos: (self.at + at).into(),
                        normal: normal.into(),
                        tangent: [way.x, way.y, way.z, gone],
                        uv: [k as f32 / ROUND as f32, down],
                        uv1: [0, 0],
                    });
                }
            }
            let row = DOWN as u32 + 1;
            for k in 0..ROUND as u32 {
                for d in 0..DOWN as u32 {
                    let a = first + k * row + d;
                    let (b, c, e) = (a + row, a + row + 1, a + 1);
                    if side > 0.0 {
                        indices.extend_from_slice(&[a, b, c, a, c, e]);
                    } else {
                        indices.extend_from_slice(&[a, c, b, a, e, c]);
                    }
                }
            }
        }
    }
}

/// The crowns standing, in the world.
pub fn mesh<'a>(crowns: impl Iterator<Item = &'a Crown>) -> (Vec<DrawVertex>, Vec<u32>) {
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for crown in crowns {
        crown.add(&mut vertices, &mut indices);
    }
    (vertices, indices)
}

/// The `most` rings best seen from `eye`.
pub fn seen(rings: &[Ring], eye: Vec3, most: usize) -> Vec<Ring> {
    let mut seen = rings.to_vec();
    let matters = |ring: &Ring| {
        let off = Vec2::new(ring.at.x - eye.x, ring.at.z - eye.z).length();
        ring.strength * (1.0 - ring.age / RING_SECONDS) / (1.0 + off)
    };
    seen.sort_by(|a, b| matters(b).total_cmp(&matters(a)));
    seen.truncate(most);
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crown(age: f32) -> Crown {
        Crown {
            at: Vec3::new(3.0, 1.0, -2.0),
            hard: 0.6,
            seed: 0.4,
            age,
            inside: true,
        }
    }

    fn highest(crown: &Crown) -> f32 {
        let (vertices, _) = mesh([*crown].iter());
        vertices.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max)
    }

    #[test]
    fn a_crown_stands_up_and_falls_back() {
        let lasts = crown(0.0).lasts();
        assert!((0.4..1.2).contains(&lasts), "{lasts}");
        let (young, full, done) = (crown(0.03), crown(lasts * 0.45), crown(lasts));
        assert!(highest(&young) < 1.2);
        assert!(highest(&full) > 1.2);
        assert!(highest(&done) < 1.05);
    }

    #[test]
    fn a_crown_faces_out_on_one_side_and_in_on_the_other() {
        let crown = crown(0.2);
        let (vertices, indices) = mesh([crown].iter());
        let mut folded = 0;
        for triangle in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| vertices[triangle[k] as usize]);
            let (p, q, r) = (Vec3::from(a.pos), Vec3::from(b.pos), Vec3::from(c.pos));
            let wound = (q - p).cross(r - p);
            folded += usize::from(wound.dot(Vec3::from(a.normal)) < -1e-6);
        }
        assert!(
            folded * 20 < indices.len() / 3,
            "only between its fingers: {folded}"
        );
        let out = Vec3::from(vertices[4].normal).dot(Vec3::X);
        assert!(out.abs() > 0.3);
    }

    #[test]
    fn the_rings_kept_are_the_nearest_and_the_strongest() {
        let ring = |x: f32, strength: f32| Ring {
            at: Vec3::new(x, 0.0, 0.0),
            age: 0.1,
            strength,
        };
        let rings = [ring(20.0, 0.5), ring(1.0, 0.5), ring(1.0, 0.05)];
        let kept = seen(&rings, Vec3::ZERO, 1);
        assert_eq!(kept, [rings[1]]);
    }
}
