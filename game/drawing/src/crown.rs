//! The sheets of water a fall throws up round itself, and the rings a touch sends out (ADR 0247).

use crate::maths::{lerp, smoothstep, unit, GRAVITY};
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
/// Seconds the rims of holes 0.3 m apart take to eat a sheet, by the root of its metres of water.
const RETRACTS: f32 = 13.5;
/// Share of that time it flies whole.
const WHOLE_FOR: f32 = 0.6;
/// Seconds water fallen back takes to sink into the rest.
const SINKS: f32 = 0.12;
/// How much of `uv1` a metre of a sheet at rest takes, across and down: its grain rides its water.
const RIDES: Vec2 = Vec2::new(0.125, 0.5);
/// Metres a sheet is taken to be long at rest.
const LONG: f32 = 0.6;

/// Seconds a ring runs out over.
pub const RING_SECONDS: f32 = 2.6;

/// Round a heave, from its middle out, and how many of those steps lie within its crest.
const ROUND: usize = 64;
const OUTWARD: usize = 26;
const INWARD: usize = 5;
/// In its crest's breadths: from where within it the steps are close, and how far out it is drawn.
const HEAVE_FINE: f32 = 2.0;
const HEAVE_REACH: f32 = 5.5;
/// Metres a heave's crest stands at most, after the softest fall and the hardest.
const HEAVES: [f32; 2] = [0.05, 0.15];
const HEAVE_RISES: f32 = 0.05;
/// Seconds its crest falls to a third in, and those it is drawn for.
const HEAVE_FALLS: f32 = 0.2;
pub const HEAVE_SECONDS: f32 = 0.32;
/// Its crest's way out, m/s: a ring's (`RING_FAST` in wet_map.wgsl), which it runs out as.
const HEAVE_FAST: f32 = 0.62;
/// Metres its crest is broad at first, broader each second, and how much broader on its outer side.
const HEAVE_BROAD: [f32; 2] = [0.08, 0.25];
const HEAVE_APRON: f32 = 2.2;
/// Metres apart in height under which two falls struck one water.
const ONE_WATER: f32 = 0.2;
/// Metres the water is hollowed round the body, and the seconds it opens in and closes between.
const HOLLOWS: [f32; 2] = [0.04, 0.11];
const HOLLOW_SECONDS: [f32; 3] = [0.04, 0.1, 0.24];
/// Metres of water under which a fall heaves less of it.
const HEAVES_WHOLE: f32 = 0.4;
/// How choppy a heave says her water is at its middle, 0 to 1 (`Flow::Field`).
const HEAVE_CHOPPY: f32 = 0.5;
/// The foam on it at its middle, and the metres it lies out to: as the field whitens a plunge.
const HEAVE_WHITE: f32 = 0.8;
const HEAVE_WHITE_FAR: f32 = 0.45;
/// Seconds between which a heave's own white dies back.
const HEAVE_WHITE_FOR: [f32; 2] = [0.1, 0.24];
/// The share of the way down a sheet from which its water is churned, wholly so at its foot.
const CHURNED_FROM: f32 = 0.25;
/// The share of its water given up to drops by which a sheet is broken white.
const BROKEN_WHITE: f32 = 0.5;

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
    /// Metres of water it struck.
    pub deep: f32,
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
}

struct Parcel {
    at: Vec3,
    velocity: Vec3,
    /// Seconds since it fell back, below 0 while it flies.
    fallen: f32,
    /// Seconds since it left the water.
    flown: f32,
    /// Where it would be had her water not stopped it: its sheet is stretched by these.
    free: Vec3,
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
    /// The share of its water given up to drops.
    given: f32,
    litres: f32,
    flies: bool,
}

/// The share of a sheet's water given up to drops, `flown` seconds in the air and `thick` metres.
fn given(flown: f32, thick: f32) -> f32 {
    let eaten = flown / (RETRACTS * thick.sqrt()).max(1e-3);
    ((eaten - WHOLE_FOR) / (1.0 - WHOLE_FOR)).clamp(0.0, 1.0)
}

/// 1 at the middle of a sheet's width, 0 at its two sides.
fn middle(across: f32) -> f32 {
    1.0 - (2.0 * across - 1.0).powi(2)
}

fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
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
        let flown = (age - self.starts - down * LEAVES).max(0.0);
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
        let free = way * FROM + level * flown + Vec3::Y * (up - 0.5 * GRAVITY * flown) * flown;
        Parcel {
            at: free.with_y(free.y.max(-0.05)),
            free,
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
        let free = |i: usize, j: usize| parcels[j * wide + i].free;
        let mut points = Vec::with_capacity(parcels.len());
        for (k, parcel) in parcels.iter().enumerate() {
            let (i, j) = (k % wide, k / wide);
            let (west, east) = (i.saturating_sub(1), (i + 1).min(ACROSS));
            let (north, south) = (j.saturating_sub(1), (j + 1).min(DOWN));
            let over = (at(east, j) - at(west, j)) * (ACROSS as f32 / (east - west) as f32);
            let under = (at(i, south) - at(i, north)) * (DOWN as f32 / (south - north) as f32);
            let area = over.cross(under).length();
            let stretched = ((free(east, j) - free(west, j))
                * (ACROSS as f32 / (east - west) as f32))
                .cross((free(i, south) - free(i, north)) * (DOWN as f32 / (south - north) as f32))
                .length();
            let down = j as f32 / DOWN as f32;
            let share = lerp(0.6, 1.4, down);
            let sunk = (parcel.fallen / SINKS).clamp(0.0, 1.0);
            let across = i as f32 / ACROSS as f32;
            let sides = lerp(SIDES, 1.0, middle(across) / 0.4);
            let litres = self.litres * share * sides / (ACROSS * DOWN) as f32;
            let whole = (self.litres * 1e-3 * share / area.max(1e-6)).min(THICKEST);
            // Thin water is torn to drops sooner than thick: by how it has stretched, not its age.
            let thin = (self.litres * 1e-3 * share / stretched.max(1e-6)).min(THICKEST);
            let given = given(parcel.flown, thin);
            let kept = sides * (1.0 - sunk) * (1.0 - given);
            // Its rim itself has none: the shader tears it ragged there, over its cord.
            let (film, cord) = match j {
                0 => (0.0, 0.0),
                1 => (whole * kept, CORD * (whole * kept / (1.5 * TEARS)).min(1.0)),
                _ => (whole * kept, 0.0),
            };
            points.push(Point {
                at: parcel.at,
                velocity: parcel.velocity,
                normal: over.cross(under).normalize_or(Vec3::Y),
                along: under.normalize_or(Vec3::NEG_Y),
                thick: film + cord,
                given,
                leans: Vec2::ZERO,
                litres,
                flies: parcel.fallen < 0.0,
            });
        }
        // Per metre of it at rest, as its grain is laid (`rides`): the shader steps along that.
        let (over, under) = (self.span() / ACROSS as f32, LONG / DOWN as f32);
        let leans: Vec<Vec2> = (0..points.len())
            .map(|k| {
                let (i, j) = (k % wide, k / wide);
                let (west, east) = (i.saturating_sub(1), (i + 1).min(ACROSS));
                let (north, south) = (j.saturating_sub(1), (j + 1).min(DOWN));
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

    /// Metres its rim is long at rest.
    fn span(&self) -> f32 {
        (self.wide * FROM * 2.0).min(0.9)
    }

    fn rides(&self, across: f32, down: f32) -> [u16; 2] {
        let ride = Vec2::new(
            self.slot as f32 + 0.05 + across * self.span(),
            self.seed / 50.0 + down * LONG,
        );
        let ride = (ride * RIDES * 65535.0).min(Vec2::splat(65535.0));
        [ride.x as u16, ride.y as u16]
    }

    /// One face: the shader draws it from either side (`thrown_face`).
    fn add(&self, crown: &Crown, vertices: &mut Vec<DrawVertex>, indices: &mut Vec<u32>) {
        let row = ACROSS as u32 + 1;
        let first = vertices.len() as u32;
        let root = Vec3::Y * crown.rooted(self);
        for (k, point) in self.stood(crown.age).iter().enumerate() {
            let (i, j) = (k % row as usize, k / row as usize);
            // Its length says how churned its water is there, 1 to 2 (`thrown_face`).
            let beaten = smoothstep(CHURNED_FROM, 1.0, j as f32 / DOWN as f32);
            let churned = beaten.max(smoothstep(0.0, BROKEN_WHITE, point.given));
            let along = point.along * (1.0 + churned);
            vertices.push(DrawVertex {
                pos: (crown.at + point.at + root).into(),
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
        self.starts + LEAVES + 2.0 * self.rise * (1.0 + FINGERS * 1.3) / GRAVITY + SINKS
    }
}

impl Crown {
    /// Three to six of them, the more the harder the fall, thrown mostly the way the body went.
    fn sheets(&self) -> impl Iterator<Item = Sheet> + '_ {
        let key = (self.seed * 1000.0) as i64 * 8;
        let draw = move |stream: u32, sheet: usize| unit(stream, key + sheet as i64) as f32;
        let count = (3 + (draw(90, 7) * (1.0 + 3.0 * self.hard)) as usize).min(SHEETS_MOST);
        let level = Vec2::new(self.velocity.x, self.velocity.z);
        let heading = level.y.atan2(level.x);
        let pull = (level.length() / 4.0).min(0.6);
        let sector = TAU / count as f32;
        let turn = draw(91, 7) * TAU;
        (0..count).map(move |k| {
            let round = turn + (k as f32 + lerp(0.2, 0.8, draw(92, k))) * sector;
            let off = wrapped(round - heading);
            let ahead = 0.5 + 0.5 * off.cos();
            let thrown = lerp(1.0, lerp(0.55, 1.5, ahead), pull / 0.6);
            let size = lerp(0.75, 1.25, draw(93, k)) * thrown;
            Sheet {
                round: heading + off * (1.0 - pull * (1.0 - off.abs() / PI)),
                wide: sector * lerp(0.85, 1.25, draw(94, k)),
                rise: lerp(RISES[0], RISES[1], self.hard) * size,
                out: lerp(OUT[0], OUT[1], self.hard) * lerp(0.6, 1.3, draw(95, k)) * thrown,
                lean: lerp(-0.5, 0.5, draw(96, k)),
                fans: lerp(0.3, 1.1, draw(97, k)),
                starts: 0.02 * draw(98, k),
                litres: lerp(LITRES[0], LITRES[1], self.hard) * size,
                seed: draw(99, k) * 40.0,
                slot: k,
            }
        })
    }

    pub fn lasts(&self) -> f32 {
        let sheets = self.sheets().map(|sheet| sheet.lasts()).fold(0.0, f32::max);
        sheets.max(HEAVE_SECONDS)
    }

    /// Metres her water stands over its level at `off` from the middle, x and z.
    pub fn heaved(&self, off: Vec2) -> f32 {
        self.heaved_at(off, self.age)
    }

    /// A crest running out, and a hollow round the body that closes behind it.
    fn heaved_at(&self, off: Vec2, age: f32) -> f32 {
        if age >= HEAVE_SECONDS {
            return 0.0;
        }
        let far = off.length();
        let round = off.y.atan2(off.x);
        let wave = |count: f32, by: f32| (round * count + self.seed * by).sin();
        let level = Vec2::new(self.velocity.x, self.velocity.z);
        let ahead = 0.5 + 0.5 * (round - level.y.atan2(level.x)).cos();
        let pull = (level.length() / 4.0).min(0.6);
        let thrown = lerp(1.0, lerp(0.55, 1.5, ahead), pull / 0.6);
        let uneven = 1.0
            + 0.3 * wave(2.0, 1.3)
            + 0.2 * wave(3.0, 2.9)
            + 0.14 * wave(5.0, 4.7)
            + 0.1 * wave(9.0, 7.1);
        let (crest, broad, stands) = ridge(age);
        // No circle: its crest wanders in and out round it.
        let from_crest = far - crest * (1.0 + 0.12 * wave(3.0, 5.3) + 0.08 * wave(7.0, 0.7));
        let slope = if from_crest > 0.0 { HEAVE_APRON } else { 1.0 };
        let whole = (self.deep / HEAVES_WHOLE).min(1.0);
        let most = lerp(HEAVES[0], HEAVES[1], self.hard) * whole * (FROM / crest).sqrt();
        let ring =
            most * stands * uneven * thrown * (-(from_crest / (broad * slope)).powi(2)).exp();
        let open = smoothstep(0.0, HOLLOW_SECONDS[0], age)
            * (1.0 - smoothstep(HOLLOW_SECONDS[1], HOLLOW_SECONDS[2], age));
        let hollow = lerp(HOLLOWS[0], HOLLOWS[1], self.hard).min(0.6 * self.deep)
            * open
            * (1.0 - smoothstep(0.35 * crest, 0.95 * crest, far));
        let left = 1.0 - smoothstep(0.4 * HEAVE_SECONDS, HEAVE_SECONDS, age);
        (ring - hollow) * left
    }

    /// Metres from its middle each ring of a heave's corners lies: close across its crest.
    fn rings(&self) -> [f32; OUTWARD + 1] {
        let (crest, broad, _) = ridge(self.age);
        let within = (crest - HEAVE_FINE * broad).max(0.08);
        std::array::from_fn(|j| {
            if j < INWARD {
                lerp(0.03, within, j as f32 / INWARD as f32)
            } else {
                let share = (j - INWARD) as f32 / (OUTWARD - INWARD) as f32;
                lerp(within, crest + HEAVE_REACH * broad, share)
            }
        })
    }

    /// Metres from its middle its heave is drawn out to.
    fn heaves_to(&self) -> f32 {
        let (crest, broad, _) = ridge(self.age);
        crest + HEAVE_REACH * broad
    }

    /// How much of its heave there is `far` metres from its middle: none at its edge, none at its end.
    fn heave_kept(&self, far: f32) -> f32 {
        let (crest, broad, _) = ridge(self.age);
        let ends = smoothstep(0.5 * HEAVE_REACH, HEAVE_REACH, (far - crest) / broad);
        (1.0 - ends) * (1.0 - smoothstep(0.5 * HEAVE_SECONDS, HEAVE_SECONDS, self.age))
    }

    /// The foam and the chop her water is beaten to `far` metres from its middle.
    fn beaten(&self, far: f32) -> Vec2 {
        let (crest, broad, stood) = ridge(self.age);
        let side = if far > crest { HEAVE_APRON } else { 1.5 };
        let near = (-((far - crest) / (side * broad)).powi(2)).exp();
        // Broken on its crest: a smooth one mirrors as glass.
        let on_crest = near * (2.0 * stood).min(1.0);
        // White where it was struck and while it breaks: her water's own foam lies there after.
        let breaks = 1.0 - smoothstep(HEAVE_WHITE_FOR[0], HEAVE_WHITE_FOR[1], self.age);
        let white = HEAVE_WHITE * breaks * (-(far / HEAVE_WHITE_FAR).powi(2)).exp().max(on_crest);
        Vec2::new(white, HEAVE_CHOPPY.max(on_crest)) * self.heave_kept(far)
    }

    /// Its heave's corners, a ring of them for each step out: one water with the `others` it meets.
    fn heaves(&self, others: &[&Crown]) -> Vec<DrawVertex> {
        let rings = self.rings();
        let level = Vec2::new(self.at.x, self.at.z);
        let theirs = |off: Vec2| {
            others
                .iter()
                .map(move |other| (other, level + off - Vec2::new(other.at.x, other.at.z)))
        };
        let mut stands = Vec::with_capacity(ROUND * (OUTWARD + 1));
        for far in rings {
            for i in 0..ROUND {
                let off = Vec2::from_angle(i as f32 * TAU / ROUND as f32) * far;
                let high = theirs(off).fold(self.heaved(off), |high, (other, from)| {
                    high + other.heaved(from)
                });
                stands.push(Vec3::new(off.x, high, off.y));
            }
        }
        let at = |i: usize, j: usize| stands[j * ROUND + i % ROUND];
        let mut corners = Vec::with_capacity(stands.len());
        for (j, far) in rings.into_iter().enumerate() {
            for i in 0..ROUND {
                let (inner, outer) = (j.saturating_sub(1), (j + 1).min(OUTWARD));
                let out = at(i, outer) - at(i, inner);
                let about = at(i + 1, j) - at(i + ROUND - 1, j);
                let off = Vec2::new(at(i, j).x, at(i, j).z);
                let beaten = theirs(off).fold(self.beaten(far), |beaten, (other, from)| {
                    beaten.max(other.beaten(from.length()))
                });
                corners.push(DrawVertex {
                    pos: (self.at + at(i, j)).into(),
                    normal: about.cross(out).normalize_or(Vec3::Y).into(),
                    tangent: [0.0, 0.0, 0.0, self.heave_kept(far)],
                    uv: beaten.into(),
                    uv1: [0, 0],
                });
            }
        }
        corners
    }

    /// Metres over her water's level a sheet left it at: the heave's height under it, then.
    fn rooted(&self, sheet: &Sheet) -> f32 {
        let left = (sheet.starts + 0.5 * LEAVES).min(self.age);
        self.heaved_at(Vec2::from_angle(sheet.round) * FROM, left)
    }

    /// Where its sheets tear in the next `seconds`: thinned under `TEARS` while still in the air.
    pub fn torn(&self, seconds: f32) -> Vec<Tear> {
        let mut torn = Vec::new();
        for sheet in self.sheets() {
            let (before, after) = (sheet.stood(self.age), sheet.stood(self.age + seconds));
            let root = Vec3::Y * self.rooted(&sheet);
            for (was, now) in before.iter().zip(&after) {
                if was.thick >= TEARS && now.thick < TEARS && now.flies {
                    torn.push(Tear {
                        at: self.at + now.at + root,
                        velocity: now.velocity,
                        litres: now.litres,
                    });
                }
            }
        }
        torn
    }
}

/// A heave's crest at `age`: metres from the middle, how broad, its share of its height.
fn ridge(age: f32) -> (f32, f32, f32) {
    (
        FROM + HEAVE_FAST * age,
        HEAVE_BROAD[0] + HEAVE_BROAD[1] * age,
        smoothstep(0.0, HEAVE_RISES, age) * (-age / HEAVE_FALLS).exp(),
    )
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

/// Her water heaved round each crown, in the world: its faces from the farthest to the nearest.
pub fn heave<'a>(
    crowns: impl Iterator<Item = &'a Crown>,
    eye: Vec3,
) -> (Vec<DrawVertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut faces: Vec<(f32, [u32; 4])> = Vec::new();
    let heaving: Vec<&Crown> = crowns.filter(|crown| crown.age < HEAVE_SECONDS).collect();
    for (k, crown) in heaving.iter().enumerate() {
        let meets = |other: &&Crown| {
            (other.at.y - crown.at.y).abs() < ONE_WATER
                && other.at.distance(crown.at) < other.heaves_to() + crown.heaves_to()
        };
        let others: Vec<&Crown> = (heaving.iter().enumerate())
            .filter(|(other, _)| *other != k)
            .map(|(_, other)| *other)
            .filter(meets)
            .collect();
        let first = vertices.len() as u32;
        vertices.extend(crown.heaves(&others));
        let round = ROUND as u32;
        for j in 0..OUTWARD as u32 {
            for i in 0..round {
                let (a, b) = (first + j * round + i, first + j * round + (i + 1) % round);
                let corners = [a, b, b + round, a + round];
                let middle: Vec3 = corners
                    .iter()
                    .map(|&k| Vec3::from(vertices[k as usize].pos))
                    .sum();
                faces.push(((middle / 4.0).distance_squared(eye), corners));
            }
        }
    }
    faces.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut indices = Vec::with_capacity(faces.len() * 6);
    for (_, [a, b, c, e]) in faces {
        indices.extend_from_slice(&[a, b, c, a, c, e]);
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
            deep: 0.5,
        }
    }

    /// Where a heave's ring stands highest along x, and how high.
    fn crest(crown: &Crown) -> (f32, f32) {
        (20..200)
            .map(|k| k as f32 * 0.01)
            .map(|far| (far, crown.heaved(Vec2::X * far)))
            .fold(
                (0.0, f32::MIN),
                |most, now| if now.1 > most.1 { now } else { most },
            )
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
            assert!(heights[heights.len() - 1] > 1.1 * heights[0], "{heights:?}");
            counts.push(sheets.len());
        }
        counts.dedup();
        assert!(
            counts.len() > 5,
            "the count changes from fall to fall: {counts:?}"
        );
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
                (0.7 * thrown..thrown).contains(&all_left),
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
    fn a_sheet_is_churned_at_its_foot_and_where_it_breaks() {
        let churned = |vertex: &DrawVertex| {
            Vec3::new(vertex.tangent[0], vertex.tangent[1], vertex.tangent[2]).length() - 1.0
        };
        for sheet in drawn(&crown(0.4, 0.1)) {
            for i in 0..=ACROSS {
                let (rim, foot) = (churned(&sheet[i]), churned(&sheet[DOWN * (ACROSS + 1) + i]));
                assert!(rim.abs() < 1e-4, "{rim}");
                assert!((foot - 1.0).abs() < 1e-4, "{foot}");
                let middle = churned(&sheet[(DOWN / 2) * (ACROSS + 1) + i]);
                assert!(middle > 0.05 && middle < 0.8, "{middle}");
            }
        }
        let later = drawn(&crown(0.4, 0.34));
        let rims = later.iter().flat_map(|sheet| &sheet[..=ACROSS]);
        let broken = rims.filter(|rim| churned(rim) > 0.9).count();
        assert!(
            broken > ACROSS,
            "its rims breaking a third of a second on: {broken}"
        );
        let wgsl = include_str!("../../../shoal/shoal_render/src/shaders/clear.wgsl");
        assert!(
            wgsl.contains("length(i.tangent.xyz) - 1.0"),
            "the shader reads it there"
        );
    }

    #[test]
    fn a_heave_is_white_where_it_was_struck_and_while_it_breaks() {
        let foam = |age: f32, ring: usize| {
            let (vertices, _) = heave([crown(0.4, age)].iter(), EYE);
            vertices[ring * ROUND].uv[0]
        };
        assert!(foam(0.05, 0) > 0.6, "{}", foam(0.05, 0));
        assert!(foam(0.05, OUTWARD) < 0.01, "none at its edge");
        let rings = crown(0.4, 0.05).rings();
        let (crest, broad, _) = ridge(0.05);
        let on_crest = rings.iter().position(|&far| far >= crest).unwrap();
        assert!(foam(0.05, on_crest) > 0.4, "white on its crest");
        assert!(rings.windows(2).all(|pair| pair[1] > pair[0]), "{rings:?}");
        assert!(rings[on_crest] - rings[on_crest - 1] < 0.4 * broad);
        assert!(foam(0.2, 0) < 0.5 * foam(0.05, 0), "dying back");
        assert!((0..=OUTWARD).all(|ring| foam(0.25, ring) == 0.0));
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
    fn a_thin_sheet_is_given_up_to_drops_sooner_than_a_thick_one() {
        let sheet = crown(0.4, 0.0).sheets().next().unwrap();
        let thick = Sheet {
            litres: 4.0 * sheet.litres,
            ..sheet
        };
        let middle = (DOWN / 2) * (ACROSS + 1) + ACROSS / 2;
        let torn_at = |sheet: &Sheet| {
            (1..80).map(|k| k as f32 / 200.0).find(|&flown| {
                let point = &sheet.stood(sheet.starts + 0.5 * LEAVES + flown)[middle];
                point.flies && point.thick < TEARS
            })
        };
        let thin = torn_at(&sheet).expect("torn in the air");
        assert!((0.1..0.35).contains(&thin), "{thin}");
        // The thick one may fall back whole.
        assert!(torn_at(&thick).is_none_or(|thick| thick > thin + 0.1));
        // Half a millimetre of water: whole for a sixth of a second, gone in under a third.
        assert_eq!(given(0.15, 0.0005), 0.0);
        assert!((0.3..0.8).contains(&given(0.25, 0.0005)));
        assert_eq!(given(0.31, 0.0005), 1.0);
        assert!(given(0.25, 0.0002) > given(0.25, 0.0005));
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
    fn her_water_heaves_round_a_fall_hollows_at_its_middle_and_lies_flat_again() {
        let struck = crown(0.4, 0.1);
        let (far, high) = crest(&struck);
        assert!((0.2..0.4).contains(&far), "{far}");
        assert!((0.06..0.3).contains(&high), "{high}");
        assert!(struck.heaved(Vec2::ZERO) < -0.03, "hollowed round the body");
        assert!(struck.heaved(Vec2::X * 2.5).abs() < 1e-4);
        assert!(
            crown(0.4, 0.22).heaved(Vec2::ZERO).abs() < 0.02,
            "closed again"
        );
        for k in 0..30 {
            let off = Vec2::new(k as f32 * 0.05, 0.3);
            assert_eq!(crown(0.4, HEAVE_SECONDS).heaved(off), 0.0);
        }
        let soft = Crown {
            hard: 0.25,
            ..struck
        };
        assert!(crest(&soft).1 < 0.7 * high);
        let shallow = Crown {
            deep: 0.16,
            ..struck
        };
        assert!(crest(&shallow).1 < 0.6 * high);
        assert!(
            shallow.heaved(Vec2::ZERO) > -0.16,
            "no deeper than its water"
        );
    }

    #[test]
    fn a_heave_is_higher_one_side_than_another_and_ahead_of_a_moving_body() {
        let struck = crown(0.4, 0.1);
        let round: Vec<f32> = (0..12)
            .map(|k| Vec2::from_angle(k as f32 * TAU / 12.0) * crest(&struck).0)
            .map(|off| struck.heaved(off))
            .collect();
        let (low, high) = round.iter().fold((f32::MAX, f32::MIN), |(low, high), &h| {
            (low.min(h), high.max(h))
        });
        assert!(low > 0.0 && high > 1.4 * low, "{round:?}");
        let moving = Crown {
            velocity: Vec3::X * 4.0,
            ..struck
        };
        let (ahead, behind) = (
            moving.heaved(Vec2::X * 0.27),
            moving.heaved(Vec2::X * -0.27),
        );
        let still = struck.heaved(Vec2::X * 0.27) - struck.heaved(Vec2::X * -0.27);
        assert!(ahead - behind > still + 0.02, "{ahead} {behind} {still}");
    }

    #[test]
    fn a_heave_runs_out_as_the_first_of_its_rings() {
        let (early, late) = (crest(&crown(0.4, 0.06)).0, crest(&crown(0.4, 0.26)).0);
        let fast = (late - early) / 0.2;
        assert!((fast - HEAVE_FAST).abs() < 0.15, "{fast}");
        assert!(crest(&crown(0.4, 0.26)).1 < 0.3 * crest(&crown(0.4, 0.06)).1);
        let wgsl = include_str!("../../../shoal/shoal_render/src/shaders/wet_map.wgsl");
        let rings = format!("const RING_FAST: f32 = {HEAVE_FAST:?};");
        assert!(wgsl.contains(&rings), "{rings}");
    }

    #[test]
    fn a_heave_is_her_water_raised_and_ends_in_it_at_its_edge() {
        let struck = crown(0.4, 0.1);
        let (vertices, indices) = heave([struck].iter(), EYE);
        assert_eq!(vertices.len(), ROUND * (OUTWARD + 1));
        assert_eq!(indices.len(), ROUND * OUTWARD * 6);
        let (mut highest, mut lowest) = (f32::MIN, f32::MAX);
        for (k, vertex) in vertices.iter().enumerate() {
            let over = vertex.pos[1] - AT.y;
            let off = Vec2::new(vertex.pos[0] - AT.x, vertex.pos[2] - AT.z);
            assert!((over - struck.heaved(off)).abs() < 1e-5);
            assert!(vertex.normal[1] > 0.3, "{:?}", vertex.normal);
            let kept = vertex.tangent[3];
            if k / ROUND == OUTWARD {
                assert_eq!(kept, 0.0, "none of it at its edge");
                assert!(over.abs() < 2e-3, "{over}");
            } else if k / ROUND < OUTWARD / 2 {
                assert_eq!(kept, 1.0);
            }
            assert!((0.0..=1.0).contains(&vertex.uv[1]));
            highest = highest.max(over);
            lowest = lowest.min(over);
        }
        assert!(highest > 0.03 && lowest < -0.03, "{lowest} to {highest}");
        for triangle in indices.chunks(3) {
            let [p, q, r] = [0, 1, 2].map(|k| Vec3::from(vertices[triangle[k] as usize].pos));
            assert!((q - p).cross(r - p).y >= 0.0, "wound to face up");
        }
        let (none, _) = heave([crown(0.4, HEAVE_SECONDS)].iter(), EYE);
        assert!(none.is_empty());
    }

    #[test]
    fn two_heaves_that_meet_are_one_water() {
        let old = crown(0.4, 0.2);
        let new = Crown {
            at: old.at + Vec3::new(0.3, 0.0, 0.1),
            seed: 0.7,
            ..crown(0.4, 0.1)
        };
        let off = |crown: &Crown, vertex: &DrawVertex| {
            Vec2::new(vertex.pos[0] - crown.at.x, vertex.pos[2] - crown.at.z)
        };
        let (vertices, _) = heave([old, new].iter(), EYE);
        let each = ROUND * (OUTWARD + 1);
        assert_eq!(vertices.len(), 2 * each);
        for (k, vertex) in vertices.iter().enumerate() {
            let both = old.heaved(off(&old, vertex)) + new.heaved(off(&new, vertex));
            assert!((vertex.pos[1] - old.at.y - both).abs() < 1e-5, "{k}");
            let foams = old.beaten(off(&old, vertex).length()).x;
            assert!(
                vertex.uv[0] >= foams - 1e-6,
                "{k}: as white as the old one's water"
            );
        }
        let alone = heave([new].iter(), EYE).0;
        let differs = |k: usize| (alone[k].pos[1] - vertices[each + k].pos[1]).abs() > 5e-3;
        assert!((0..each).any(differs), "the old one's water under the new");
        let below = Crown {
            at: old.at - Vec3::Y * 2.8,
            ..new
        };
        let apart = heave([old, below].iter(), EYE).0;
        let lone = heave([old].iter(), EYE).0;
        assert!(
            (0..each).all(|k| apart[k].pos == lone[k].pos),
            "a deck apart"
        );
    }

    #[test]
    fn a_heaves_faces_are_laid_from_the_farthest_to_the_nearest() {
        let crowns = [
            crown(0.4, 0.2),
            Crown {
                at: AT + Vec3::Z * 3.0,
                ..crown(5.0, 0.1)
            },
        ];
        let (vertices, indices) = heave(crowns.iter(), EYE);
        let far: Vec<f32> = indices
            .chunks(6)
            .map(|face| {
                let corners = [face[0], face[1], face[2], face[5]];
                let at = |k: u32| Vec3::from(vertices[k as usize].pos);
                (corners.into_iter().map(at).sum::<Vec3>() / 4.0).distance(EYE)
            })
            .collect();
        assert!(far.windows(2).all(|pair| pair[0] >= pair[1] - 1e-4));
        assert!(far[0] > far[far.len() - 1] + 2.0);
    }

    #[test]
    fn a_sheet_leaves_the_water_where_the_heave_stands() {
        let struck = crown(0.4, 0.06);
        let (far, high) = crest(&struck);
        assert!((far - FROM).abs() < 0.08, "{far}");
        let feet: Vec<f32> = drawn(&struck)
            .iter()
            .map(|sheet| sheet[DOWN * (ACROSS + 1) + ACROSS / 2].pos[1] - AT.y)
            .collect();
        let mean = feet.iter().sum::<f32>() / feet.len() as f32;
        assert!(mean > 0.4 * high && mean < 1.6 * high, "{feet:?} on {high}");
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
