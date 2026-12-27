//! The sheets of water a fall throws up round itself, and the rings a touch sends out (ADR 0247).

use crate::maths::{lerp, unit, GRAVITY};
use crate::mesh_builder::DrawVertex;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Across a sheet, and from its rim down.
const ACROSS: usize = 32;
const DOWN: usize = 12;
const SHEETS_MOST: usize = 6;
/// Seconds a sheet's water goes on leaving the surface: its rim first, its foot last.
const LEAVES: f32 = 0.06;
/// A sheet's rim as it leaves (m/s), up and out, after the softest fall and the hardest.
const RISES: [f32; 2] = [2.0, 3.6];
const OUT: [f32; 2] = [0.9, 1.9];
const FOOT_SLOWER: f32 = 0.25;
/// Metres from the middle the sheets stand up at.
const FROM: f32 = 0.24;
/// Share of its rise a finger of a rim goes over or under the rest.
const FINGERS: f32 = 0.28;
/// Share of its way out a sheet is folded by.
const FOLDS: f32 = 0.1;
/// Litres in a sheet of the common size, after the softest fall and the hardest.
const LITRES: [f32; 2] = [0.16, 0.55];
/// Metres of water under which a sheet tears: the shader's rule too (`Flow::Thrown`).
pub const TEARS: f32 = 0.0011;
const THICKEST: f32 = 0.03;
/// Metres the cord under a sheet's rim is thicker than the sheet it gathers.
const CORD: f32 = 0.005;
/// Share of its water a sheet keeps at its two sides: ragged there, with no straight edge.
const SIDES: f32 = 0.15;
/// Seconds in the air between which a sheet's water is given up to drops.
const GIVEN: [f32; 2] = [0.2, 0.34];
/// Seconds water fallen back takes to sink into the rest.
const SINKS: f32 = 0.12;
/// How much of `uv1` a metre of a sheet at rest takes, across and down: its grain rides its water.
const RIDES: Vec2 = Vec2::new(0.125, 0.5);
/// Metres a sheet is taken to be long at rest.
const LONG: f32 = 0.6;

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
    /// The body's own speed along the water as it struck, m/s.
    pub velocity: Vec3,
    /// Of a body's fall, 1: a step or a slap is a small one, a sheet or two thrown ahead.
    pub size: f32,
}

/// Where something touched the water, and how hard: 1 a body dropped in, 0.1 a drip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub at: Vec3,
    pub age: f32,
    pub strength: f32,
}

/// Water leaving a sheet where it has just torn, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tear {
    pub at: Vec3,
    pub velocity: Vec3,
    pub litres: f32,
}

/// One of a crown's: no two alike.
#[derive(Clone, Copy, Debug)]
struct Sheet {
    /// Radians round the crown its middle leaves at, and it spans.
    round: f32,
    wide: f32,
    rise: f32,
    out: f32,
    /// m/s sideways: the whole of it, and its edges apart.
    lean: f32,
    fans: f32,
    starts: f32,
    litres: f32,
    seed: f32,
    slot: usize,
    size: f32,
}

struct Parcel {
    at: Vec3,
    velocity: Vec3,
    /// Seconds since it fell back, below 0 while it flies.
    fallen: f32,
    /// Seconds since it left the water.
    flown: f32,
}

/// A sheet's water at one of its grid's corners, from the crown's middle.
#[derive(Clone, Copy)]
struct Point {
    at: Vec3,
    velocity: Vec3,
    normal: Vec3,
    along: Vec3,
    /// Metres of water, and how it thickens across the sheet and down it, per metre of it at rest.
    thick: f32,
    leans: Vec2,
    litres: f32,
    flies: bool,
}

/// 1 at the middle of a sheet's width, 0 at its two sides.
fn middle(across: f32) -> f32 {
    1.0 - (2.0 * across - 1.0).powi(2)
}

fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The parcels next to one, itself at an edge: a row's, then a column's.
fn beside(i: usize, j: usize) -> [usize; 4] {
    [
        i.saturating_sub(1),
        (i + 1).min(ACROSS),
        j.saturating_sub(1),
        (j + 1).min(DOWN),
    ]
}

impl Sheet {
    /// Over the rest of the rim, about -1 to 1: thin fingers between broad dips.
    fn finger(&self, across: f32) -> f32 {
        let wave = |count: f32, off: f32| (across * count + self.seed * off).sin();
        let thin = |count: f32, off: f32| (0.5 + 0.5 * wave(count, off)).powi(2) * 1.6 - 0.6;
        0.45 * wave(3.0, 5.1) + 0.35 * thin(7.0, 3.3) + 0.1 * thin(11.0, 7.9)
    }

    /// `across` 0 to 1 along its rim, `down` 0 at the rim and 1 at the foot.
    fn parcel(&self, age: f32, across: f32, down: f32) -> Parcel {
        let flown = (age - self.starts - down * LEAVES * self.pace()).max(0.0);
        let round = self.round + (across - 0.5) * self.wide;
        let way = Vec3::new(round.cos(), 0.0, round.sin());
        let aside = Vec3::new(-round.sin(), 0.0, round.cos());
        let middle = middle(across);
        // Low at its two sides, where the next sheet stands before it or behind.
        let tongue = 0.25 + 0.75 * middle.sqrt();
        let finger = 1.0 + FINGERS * self.finger(across) * (1.0 - down).powi(2);
        let up = self.rise * tongue * finger * lerp(1.0, FOOT_SLOWER, down);
        let free = 1.0 - 0.8 * down;
        let wave = |count: f32, off: f32| (across * count + self.seed * off + down * 1.7).sin();
        let folded = 1.0 + FOLDS * free * (wave(5.0, 2.3) + 0.6 * wave(9.0, 8.9));
        let out = self.out
            * lerp(1.0, 0.4, down)
            * (0.5 + 0.5 * finger)
            * folded
            * (0.35 + 0.65 * tongue);
        let sideways = (self.lean + self.fans * (2.0 * across - 1.0)) * free;
        let level = way * out + aside * sideways;
        let high = (up * flown - 0.5 * GRAVITY * flown * flown).max(-0.05);
        Parcel {
            at: way * (FROM * self.size) + level * flown + Vec3::Y * high,
            velocity: level + Vec3::Y * (up - GRAVITY * flown),
            fallen: flown - 2.0 * up / GRAVITY,
            flown,
        }
    }

    /// Its water at `age`, a row across for each step down.
    fn stood(&self, age: f32) -> Vec<Point> {
        let (wide, tall) = (ACROSS + 1, DOWN + 1);
        let parcels: Vec<Parcel> = (0..wide * tall)
            .map(|k| {
                let (i, j) = (k % wide, k / wide);
                self.parcel(age, i as f32 / ACROSS as f32, j as f32 / DOWN as f32)
            })
            .collect();
        let at = |i: usize, j: usize| parcels[j * wide + i].at;
        let mut points = Vec::with_capacity(parcels.len());
        for (k, parcel) in parcels.iter().enumerate() {
            let (i, j) = (k % wide, k / wide);
            let [west, east, north, south] = beside(i, j);
            let over = (at(east, j) - at(west, j)) * (ACROSS as f32 / (east - west) as f32);
            let under = (at(i, south) - at(i, north)) * (DOWN as f32 / (south - north) as f32);
            let area = over.cross(under).length();
            let down = j as f32 / DOWN as f32;
            let share = lerp(0.6, 1.4, down);
            let sunk = (parcel.fallen / (SINKS * self.pace())).clamp(0.0, 1.0);
            let across = i as f32 / ACROSS as f32;
            let sides = lerp(SIDES, 1.0, middle(across) / 0.4);
            let litres = self.litres * share * sides / (ACROSS * DOWN) as f32;
            let given = (parcel.flown / self.pace() - GIVEN[0]) / (GIVEN[1] - GIVEN[0]);
            let kept = sides * (1.0 - sunk) * (1.0 - given.clamp(0.0, 1.0));
            let whole = (self.litres * 1e-3 * share / area.max(1e-6)).min(THICKEST);
            // Its rim itself has none: the shader tears it ragged there, over its cord.
            let (film, cord) = match j {
                0 => (0.0, 0.0),
                1 => {
                    let cord = CORD * self.pace() * (whole * kept / (1.5 * TEARS)).min(1.0);
                    (whole * kept, cord)
                }
                _ => (whole * kept, 0.0),
            };
            points.push(Point {
                at: parcel.at,
                velocity: parcel.velocity,
                normal: over.cross(under).normalize_or(Vec3::Y),
                along: under.normalize_or(Vec3::NEG_Y),
                thick: film + cord,
                leans: Vec2::ZERO,
                litres,
                flies: parcel.fallen < 0.0,
            });
        }
        // Per metre of it at rest, as its grain is laid (`rides`): the shader steps along that.
        let (over, under) = (self.span() / ACROSS as f32, LONG * self.size / DOWN as f32);
        let leans: Vec<Vec2> = (0..points.len())
            .map(|k| {
                let (i, j) = (k % wide, k / wide);
                let [west, east, north, south] = beside(i, j);
                let thick = |i: usize, j: usize| points[j * wide + i].thick;
                Vec2::new(
                    (thick(east, j) - thick(west, j)) / ((east - west) as f32 * over),
                    (thick(i, south) - thick(i, north)) / ((south - north) as f32 * under),
                )
            })
            .collect();
        for (point, leans) in points.iter_mut().zip(leans) {
            point.leans = leans;
        }
        points
    }

    /// How long its flight takes, of a landing's: water falls as the root of how far.
    fn pace(&self) -> f32 {
        self.size.sqrt()
    }

    /// Metres its rim is long at rest.
    fn span(&self) -> f32 {
        (self.wide * FROM * 2.0).min(0.9) * self.size
    }

    fn rides(&self, across: f32, down: f32) -> [u16; 2] {
        let ride = Vec2::new(
            self.slot as f32 + 0.05 + across * self.span(),
            self.seed / 50.0 + down * LONG * self.size,
        );
        let ride = (ride * RIDES * 65535.0).min(Vec2::splat(65535.0));
        [ride.x as u16, ride.y as u16]
    }

    /// One face: the shader draws it from either side (`thrown_face`).
    fn add(&self, crown: &Crown, vertices: &mut Vec<DrawVertex>, indices: &mut Vec<u32>) {
        let row = ACROSS as u32 + 1;
        let first = vertices.len() as u32;
        for (k, point) in self.stood(crown.age).iter().enumerate() {
            let (i, j) = (k % row as usize, k / row as usize);
            let along = point.along;
            vertices.push(DrawVertex {
                pos: (crown.at + point.at).into(),
                normal: point.normal.into(),
                tangent: [along.x, along.y, along.z, point.thick],
                uv: point.leans.into(),
                uv1: self.rides(i as f32 / ACROSS as f32, j as f32 / DOWN as f32),
            });
        }
        for j in 0..DOWN as u32 {
            for i in 0..ACROSS as u32 {
                let a = first + j * row + i;
                let (b, c, e) = (a + 1, a + row + 1, a + row);
                indices.extend_from_slice(&[a, b, c, a, c, e]);
            }
        }
    }

    fn lasts(&self) -> f32 {
        let flies = 2.0 * self.rise * (1.0 + FINGERS * 1.3) / GRAVITY;
        self.starts + flies + (LEAVES + SINKS) * self.pace()
    }
}

impl Crown {
    /// Three to six of them, the more the harder the fall, thrown mostly the way the body went.
    fn sheets(&self) -> impl Iterator<Item = Sheet> + '_ {
        let key = (self.seed * 1000.0) as i64 * 8;
        let draw = move |stream: u32, sheet: usize| unit(stream, key + sheet as i64) as f32;
        let small = self.size < 1.0;
        let count = if small {
            1 + (draw(90, 7) * 1.6) as usize
        } else {
            (3 + (draw(90, 7) * (1.0 + 3.0 * self.hard)) as usize).min(SHEETS_MOST)
        };
        let level = Vec2::new(self.velocity.x, self.velocity.z);
        let heading = level.y.atan2(level.x);
        let pull = (level.length() / 4.0).min(0.6);
        let sector = if small { 1.7 } else { TAU / count as f32 };
        let turn = if small {
            heading - 0.5 * sector * count as f32
        } else {
            draw(91, 7) * TAU
        };
        let pace = self.size.sqrt();
        (0..count).map(move |k| {
            let round = turn + (k as f32 + lerp(0.2, 0.8, draw(92, k))) * sector;
            let off = wrapped(round - heading);
            let ahead = 0.5 + 0.5 * off.cos();
            let thrown = lerp(1.0, lerp(0.55, 1.5, ahead), pull / 0.6);
            let size = lerp(0.75, 1.25, draw(93, k)) * thrown;
            Sheet {
                round: heading + off * (1.0 - pull * (1.0 - off.abs() / PI)),
                wide: sector * lerp(0.85, 1.25, draw(94, k)),
                rise: lerp(RISES[0], RISES[1], self.hard) * size * pace,
                out: lerp(OUT[0], OUT[1], self.hard) * lerp(0.6, 1.3, draw(95, k)) * thrown * pace,
                lean: lerp(-0.5, 0.5, draw(96, k)) * pace,
                fans: lerp(0.3, 1.1, draw(97, k)) * pace,
                starts: 0.02 * draw(98, k),
                litres: lerp(LITRES[0], LITRES[1], self.hard) * size * self.size * self.size,
                seed: draw(99, k) * 40.0,
                slot: k,
                size: self.size,
            }
        })
    }

    pub fn lasts(&self) -> f32 {
        self.sheets().map(|sheet| sheet.lasts()).fold(0.0, f32::max)
    }

    /// Where its sheets tear in the next `seconds`: thinned under `TEARS` while still in the air.
    pub fn torn(&self, seconds: f32) -> Vec<Tear> {
        let mut torn = Vec::new();
        for sheet in self.sheets() {
            let (before, after) = (sheet.stood(self.age), sheet.stood(self.age + seconds));
            for (was, now) in before.iter().zip(&after) {
                if was.thick >= TEARS && now.thick < TEARS && now.flies {
                    torn.push(Tear {
                        at: self.at + now.at,
                        velocity: now.velocity,
                        litres: now.litres,
                    });
                }
            }
        }
        torn
    }
}

/// The crowns standing, in the world, their sheets from the farthest from `eye` to the nearest.
pub fn mesh<'a>(crowns: impl Iterator<Item = &'a Crown>, eye: Vec3) -> (Vec<DrawVertex>, Vec<u32>) {
    let mut sheets: Vec<(f32, &Crown, Sheet)> = Vec::new();
    for crown in crowns {
        for sheet in crown.sheets() {
            let middle = crown.at + sheet.parcel(crown.age, 0.5, 0.5).at;
            sheets.push((middle.distance_squared(eye), crown, sheet));
        }
    }
    sheets.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for (_, crown, sheet) in sheets {
        sheet.add(crown, &mut vertices, &mut indices);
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

    const AT: Vec3 = Vec3::new(3.0, 1.0, -2.0);
    const EYE: Vec3 = Vec3::new(3.0, 2.0, -9.0);
    const SHEET: usize = (ACROSS + 1) * (DOWN + 1);

    fn crown(seed: f32, age: f32) -> Crown {
        Crown {
            at: AT,
            hard: 0.6,
            seed,
            age,
            inside: true,
            velocity: Vec3::ZERO,
            size: 1.0,
        }
    }

    fn drawn(crown: &Crown) -> Vec<Vec<DrawVertex>> {
        let (vertices, _) = mesh([*crown].iter(), EYE);
        vertices.chunks(SHEET).map(|sheet| sheet.to_vec()).collect()
    }

    fn thrown(crown: &Crown) -> f32 {
        crown.sheets().map(|sheet| sheet.litres).sum()
    }

    fn thick(vertex: &DrawVertex) -> f32 {
        vertex.tangent[3]
    }

    fn highest(sheet: &[DrawVertex]) -> f32 {
        sheet.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max) - AT.y
    }

    /// Litres in the mesh: each triangle's area by the water its corners say.
    fn held(crown: &Crown) -> f32 {
        let (vertices, indices) = mesh([*crown].iter(), EYE);
        let mut litres = 0.0;
        for triangle in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| vertices[triangle[k] as usize]);
            let (p, q, r) = (Vec3::from(a.pos), Vec3::from(b.pos), Vec3::from(c.pos));
            let area = 0.5 * (q - p).cross(r - p).length();
            litres += area * (thick(&a) + thick(&b) + thick(&c)) / 3.0 * 1000.0;
        }
        litres
    }

    #[test]
    fn a_fall_throws_three_to_six_sheets_and_no_two_alike() {
        let mut counts = Vec::new();
        for seed in 0..30 {
            let sheets = drawn(&crown(seed as f32 * 1.37, 0.3));
            assert!((3..=6).contains(&sheets.len()), "{}", sheets.len());
            let mut heights: Vec<f32> = sheets.iter().map(|s| highest(s)).collect();
            heights.sort_by(f32::total_cmp);
            assert!(heights[heights.len() - 1] > 1.2 * heights[0], "{heights:?}");
            counts.push(sheets.len());
        }
        counts.dedup();
        assert!(
            counts.len() > 5,
            "the count changes from fall to fall: {counts:?}"
        );
    }

    #[test]
    fn a_kick_throws_a_sheet_or_two_ahead_lower_and_sooner_down_than_a_fall() {
        let tallest = |crown: &Crown| {
            let at = |n: i32| {
                let aged = Crown {
                    age: n as f32 * 0.02,
                    ..*crown
                };
                drawn(&aged)
                    .iter()
                    .map(|s| highest(s))
                    .fold(f32::MIN, f32::max)
            };
            (0..60).map(at).fold(f32::MIN, f32::max)
        };
        let (mut kicks, mut falls) = (0.0, 0.0);
        for seed in 0..20 {
            let fall = crown(seed as f32 * 1.37, 0.0);
            let kick = Crown {
                size: 0.4,
                velocity: Vec3::X * 2.0,
                ..fall
            };
            assert!((1..=2).contains(&drawn(&kick).len()));
            assert!(kick.lasts() < fall.lasts());
            kicks += tallest(&kick);
            falls += tallest(&fall);
        }
        assert!(kicks < 0.7 * falls, "{kicks} against {falls}");
    }

    #[test]
    fn a_moving_body_throws_its_water_ahead() {
        let ahead = |velocity: Vec3| {
            let mut sum = 0.0;
            for seed in 0..40 {
                let crown = Crown {
                    velocity,
                    ..crown(seed as f32 * 0.83, 0.3)
                };
                let (vertices, _) = mesh([crown].iter(), EYE);
                let high = |v: &DrawVertex| (v.pos[1] - AT.y).max(0.0);
                let water: f32 = vertices.iter().map(high).sum();
                let off: f32 = vertices.iter().map(|v| (v.pos[0] - AT.x) * high(v)).sum();
                sum += off / water;
            }
            sum / 40.0
        };
        let (still, moving) = (ahead(Vec3::ZERO), ahead(Vec3::X * 4.0));
        assert!(still.abs() < 0.08, "{still}");
        assert!(moving > still + 0.12, "{moving} against {still}");
    }

    #[test]
    fn the_sheets_stand_up_and_fall_back_to_nothing() {
        let lasts = crown(0.4, 0.0).lasts();
        assert!((0.5..1.6).contains(&lasts), "{lasts}");
        let highest = |age: f32| {
            let sheets = drawn(&crown(0.4, age));
            sheets.iter().map(|s| highest(s)).fold(f32::MIN, f32::max)
        };
        assert!(highest(0.03) < 0.2);
        assert!(highest(lasts * 0.45) > 0.45);
        let (done, _) = mesh([crown(0.4, lasts)].iter(), EYE);
        let left = done.iter().map(thick).fold(0.0, f32::max);
        assert!(left < TEARS, "nothing stands at its end: {left}");
    }

    #[test]
    fn the_sheets_hold_the_water_thrown_to_a_twentieth_and_lose_it_only() {
        for seed in [0.4, 7.7, 21.3] {
            let thrown = thrown(&crown(seed, 0.0));
            assert!((0.8..6.0).contains(&thrown), "{thrown}");
            for step in 0..13 {
                let age = step as f32 * 0.02;
                let up = held(&crown(seed, age));
                // A rim's cord is drawn over its sheet's water, not taken from it.
                assert!(
                    up <= 1.05 * thrown,
                    "seed {seed} at {age}: {up} of {thrown}"
                );
            }
            let all_left = held(&crown(seed, 0.25));
            assert!(
                (0.75 * thrown..thrown).contains(&all_left),
                "seed {seed}: {all_left} of {thrown}"
            );
            let mut last = all_left;
            for step in 1..30 {
                let now = held(&crown(seed, 0.25 + step as f32 * 0.04));
                assert!(
                    now <= last + 1e-4,
                    "seed {seed}, step {step}: {now} > {last}"
                );
                last = now;
            }
            assert!(last < 0.02 * thrown, "{last}");
        }
    }

    #[test]
    fn a_sheet_thins_as_it_stretches_and_keeps_a_cord_under_its_rim() {
        let mean = |crown: &Crown, picked: fn(usize, usize) -> bool| {
            let (mut sum, mut count) = (0.0, 0.0);
            for sheet in drawn(crown) {
                for (k, vertex) in sheet.iter().enumerate() {
                    if picked(k % (ACROSS + 1), k / (ACROSS + 1)) {
                        sum += thick(vertex);
                        count += 1.0;
                    }
                }
            }
            sum / count
        };
        let inner = |i: usize, j: usize| (4..ACROSS - 3).contains(&i) && (3..8).contains(&j);
        let edge = |i: usize, j: usize| (4..ACROSS - 3).contains(&i) && j == 0;
        let rim = |i: usize, j: usize| (8..ACROSS - 7).contains(&i) && j == 1;
        let under = |i: usize, j: usize| (8..ACROSS - 7).contains(&i) && j == 2;
        let (young, older) = (crown(0.4, 0.12), crown(0.4, 0.19));
        assert!(mean(&older, inner) < 0.75 * mean(&young, inner));
        assert!(mean(&young, rim) > 2.0 * mean(&young, under));
        assert_eq!(
            mean(&young, edge),
            0.0,
            "torn ragged by the shader, over its cord"
        );
    }

    #[test]
    fn a_vertex_says_how_its_water_thickens_towards_its_neighbours() {
        let lean = |vertex: &DrawVertex| Vec2::from(vertex.uv);
        let ride = |vertex: &DrawVertex| Vec2::new(vertex.uv1[0] as f32, vertex.uv1[1] as f32);
        let (mut checked, mut wrong) = (0, 0);
        for sheet in drawn(&crown(0.4, 0.16)) {
            for j in 2..DOWN - 1 {
                for i in 2..ACROSS - 1 {
                    let here = &sheet[j * (ACROSS + 1) + i];
                    for there in [
                        &sheet[j * (ACROSS + 1) + i + 1],
                        &sheet[(j + 1) * (ACROSS + 1) + i],
                    ] {
                        let at_rest = (ride(there) - ride(here)) / 65535.0 / RIDES;
                        let said = 0.5 * (lean(here) + lean(there)).dot(at_rest);
                        let rise = thick(there) - thick(here);
                        checked += 1;
                        wrong += usize::from((said - rise).abs() > 0.35 * rise.abs() + 2e-4);
                    }
                }
            }
        }
        assert!(wrong * 12 < checked, "{wrong} of {checked}");
    }

    #[test]
    fn a_sheet_tears_in_the_air_and_gives_up_its_water_with_its_speed() {
        let whole = crown(0.4, 0.0);
        let (mut early, mut all) = (0, Vec::new());
        let step = 1.0 / 60.0;
        let mut age = 0.0;
        while age < whole.lasts() {
            let torn = crown(0.4, age).torn(step);
            if age < 0.08 {
                early += torn.len();
            }
            all.extend(torn);
            age += step;
        }
        assert!(all.len() > 150, "{}", all.len());
        assert!(
            early * 8 < all.len(),
            "but for its sides, whole as it leaves the water: {early}"
        );
        let litres: f32 = all.iter().map(|tear| tear.litres).sum();
        assert!(litres <= thrown(&whole), "{litres}");
        assert!(
            litres > 0.3 * thrown(&whole),
            "a third of it and more tears in the air: {litres}"
        );
        for tear in &all {
            assert!(tear.at.y > AT.y - 0.06, "over the water: {}", tear.at);
            assert!(tear.velocity.length() < 9.0, "{}", tear.velocity);
        }
        let rising = all.iter().filter(|tear| tear.velocity.y > 0.0).count();
        assert!(
            rising * 4 > all.len(),
            "some tear on their way up: {rising}"
        );
    }

    #[test]
    fn the_sheets_are_laid_from_the_farthest_to_the_nearest() {
        let crowns = [
            crown(0.4, 0.3),
            Crown {
                at: AT + Vec3::Z * 3.0,
                ..crown(5.0, 0.2)
            },
        ];
        let (vertices, _) = mesh(crowns.iter(), EYE);
        let far: Vec<f32> = vertices
            .chunks(SHEET)
            .map(|sheet| Vec3::from(sheet[SHEET / 2].pos).distance(EYE))
            .collect();
        assert!(far.len() >= 6);
        assert!(
            far.windows(2).all(|pair| pair[0] >= pair[1] - 0.6),
            "{far:?}"
        );
        assert!(far[0] > far[far.len() - 1] + 2.0);
    }

    #[test]
    fn a_sheet_is_wound_the_way_its_corners_face() {
        let (vertices, indices) = mesh([crown(0.4, 0.25)].iter(), EYE);
        let mut folded = 0;
        for triangle in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| vertices[triangle[k] as usize]);
            let (p, q, r) = (Vec3::from(a.pos), Vec3::from(b.pos), Vec3::from(c.pos));
            let wound = (q - p).cross(r - p);
            folded += usize::from(wound.dot(Vec3::from(a.normal)) < -1e-7);
        }
        assert!(folded * 20 < indices.len() / 3, "{folded}");
    }

    #[test]
    fn the_shader_reads_the_grain_at_the_scale_the_mesh_writes_it() {
        let wgsl = include_str!("../../../shoal/shoal_render/src/shaders/clear.wgsl");
        let (across, down) = (1.0 / RIDES.x, 1.0 / RIDES.y);
        let rides = format!("const THROWN_RIDES: vec2<f32> = vec2<f32>({across:?}, {down:?});");
        assert!(wgsl.contains(&rides), "{rides}");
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
