//! Water through a side stove in, as drawn (ADR 0322): one thick tongue thrown out, not a sheet.

use crate::axes::point as glam_of;
use crate::maths::{lerp, unit, GRAVITY, GRAVITY_F64};
use crate::pour_plan::Sheet;
use glam::{Vec2, Vec3, Vec4};
use sim::aabb::Aabb;
use sim::vec3::Vec3 as SimVec3;

const RINGS: usize = 42;
const ROUND: usize = 24;
/// Metres: thinner than this it is a needle.
const NEEDLE: f64 = 0.1;
/// How much wider and flatter it is where it lands.
const SPREADS: f32 = 0.45;
const FLATTENS: f32 = 0.45;
/// Shares of its girth its lumps stand out, at its mouth and as it lands.
const LUMPS: Vec2 = Vec2::new(0.1, 0.5);
/// Metres from one lump to the next, down it.
const LUMP_LONG: f32 = 0.55;
/// Of its fall's time, as far as it is followed down, and how often its way is looked under.
const FURTHEST: f64 = 1.6;
const LOOKED: i32 = 32;

/// In her ship space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub opening: i32,
    /// The middle of what it comes out of.
    pub mouth: SimVec3,
    pub up: SimVec3,
    /// Out of the side.
    pub forward: SimVec3,
    pub width: f64,
    pub deep: f64,
    /// Metres from its mouth down to the floor under it, and out by when it has fallen so far.
    pub tall: f64,
    pub thrown: f64,
    /// The share of that fall's time it lands after: a floor rises or sinks away as she heels.
    pub lands: f64,
    pub room: Aabb,
    /// Seconds it has run: its lumps ride down it.
    pub clock: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub pos: Vec3,
    pub normal: Vec3,
    /// Its width to its depth there, and the share of its fall behind it.
    pub uv: Vec2,
    /// Its way, and the m/s it falls at: by that the shader tells how long ago it left.
    pub flow: Vec4,
    /// The share of the way round it, from its underside.
    pub round: f32,
    /// m/s.
    pub thrown: f32,
}

impl Body {
    pub fn of(index: usize, sheet: &Sheet, clock: f32) -> Option<Body> {
        let under = sheet.deep * 0.5;
        let tall = sheet.tall - under;
        (sheet.deep > SLIVER * 0.5 && tall > SLIVER).then(|| Body {
            opening: index as i32,
            mouth: sheet.middle + sheet.up * (sheet.tall * 0.5 - under),
            up: sheet.up,
            forward: sheet.normal,
            width: sheet.width,
            deep: sheet.deep,
            tall,
            thrown: sheet.thrown * (tall / sheet.tall).sqrt(),
            lands: 1.0,
            room: sheet.room,
            clock,
        })
    }

    /// `share` of its fall's time after its mouth.
    fn at(&self, share: f64) -> SimVec3 {
        self.mouth + self.forward * (self.thrown * share) - self.up * (self.tall * share * share)
    }

    /// Where it lands.
    pub fn foot(&self) -> SimVec3 {
        self.at(self.lands)
    }

    /// Metres it would have to fall to land as fast.
    pub fn as_tall(&self) -> f64 {
        let head = self.thrown * self.thrown / (4.0 * self.tall.max(0.05));
        self.tall * self.lands * self.lands + head
    }

    /// Ends it at her floor or the water `over` a point (-∞ dry); false: its mouth is drowned.
    pub fn land(&mut self, over: impl Fn(SimVec3) -> Option<f32>) -> bool {
        let whole = *self;
        let floor = self.room.position.y;
        let depth = |share: f64| {
            let at = whole.at(share);
            let water = over(at).map_or(f64::NEG_INFINITY, f64::from);
            water.max(floor - at.y)
        };
        let mut was = depth(0.0);
        if was > 0.0 {
            return false;
        }
        self.lands = FURTHEST;
        for step in 1..=LOOKED {
            let share = FURTHEST * f64::from(step) / f64::from(LOOKED);
            let is = depth(share);
            if is >= 0.0 {
                let past = if was.is_finite() {
                    is / (is - was)
                } else {
                    0.0
                };
                self.lands = share - past * FURTHEST / f64::from(LOOKED);
                break;
            }
            was = is;
        }
        true
    }

    /// Ends it no further on than its first water is, `seconds` after its side gave way.
    pub fn run_for(&mut self, seconds: f64) {
        let falls_for = (2.0 * self.tall / f64::from(GRAVITY)).sqrt();
        self.lands = self.lands.min(seconds / falls_for.max(1e-3));
    }

    /// Rings down it and corners round it: a needle of it is seen no finer.
    fn cut(&self) -> (usize, usize) {
        if self.width < NEEDLE {
            (RINGS / 3, ROUND / 3)
        } else {
            (RINGS, ROUND)
        }
    }

    /// Closed round, its faces out, wound as `MeshBuilder` winds.
    pub fn mesh(&self) -> (Vec<Corner>, Vec<u32>) {
        let (mouth, up, forward) = (
            glam_of(self.mouth),
            glam_of(self.up),
            glam_of(self.forward).normalize_or_zero(),
        );
        let right = up.cross(forward).normalize_or_zero();
        let (tall, thrown) = (self.tall as f32, self.thrown as f32);
        let across = thrown_speed(self.thrown, self.tall) as f32;
        let long = tall.hypot(thrown);
        let (rings, round) = self.cut();
        let mut corners = Vec::with_capacity((rings + 1) * (round + 1));
        for ring in 0..=rings {
            let down_it = ring as f32 / rings as f32;
            let s = self.lands as f32 * down_it;
            let middle = mouth + forward * (thrown * s) - up * (tall * s * s);
            let way = (forward * thrown - up * (2.0 * tall * s)).normalize_or(forward);
            let over = way.cross(right).normalize_or(up);
            let over = if over.dot(up) < 0.0 { -over } else { over };
            let half = Vec2::new(
                self.width as f32 * 0.5 * (1.0 + SPREADS * s),
                self.deep as f32 * 0.5 * (1.0 - FLATTENS * s),
            );
            let falls = falling_speed((tall * s * s) as f64) as f32;
            // A lump keeps its place in the water, so the pattern slides at the water's speed.
            let down = (s * long - self.clock * across.max(1.0)) / LUMP_LONG;
            for step in 0..=round {
                // Begun at its underside, where its picture's two ends meet unseen.
                let share = step as f32 / round as f32;
                let turn = std::f32::consts::TAU * (share - 0.25);
                let (sin, cos) = turn.sin_cos();
                let lump = lumps(Vec2::new(cos * 1.7, sin * 1.7), down);
                let girth = 1.0 + lump * lerp(LUMPS.x, LUMPS.y, s.min(1.0));
                let out = right * (half.x * cos) + over * (half.y * sin);
                corners.push(Corner {
                    pos: middle + out * girth,
                    normal: out,
                    uv: Vec2::new(half.x / half.y, down_it * down_it),
                    flow: way.extend(falls),
                    round: share,
                    thrown: across,
                });
            }
        }
        let row = round + 1;
        let normals: Vec<Vec3> = (0..corners.len())
            .map(|at| {
                let (ring, step) = (at / row, at % row);
                let place = |ring: usize, step: usize| corners[ring * row + step % round].pos;
                let down = place((ring + 1).min(rings), step) - place(ring.saturating_sub(1), step);
                let about = place(ring, step + 1) - place(ring, step + round - 1);
                let out = corners[at].normal;
                let normal = down.cross(about).normalize_or(out);
                normal * out.dot(normal).signum()
            })
            .collect();
        for (corner, normal) in corners.iter_mut().zip(normals) {
            corner.normal = normal;
        }

        let mut triangles = Vec::with_capacity(rings * round * 6);
        let row = row as u32;
        for ring in 0..rings as u32 {
            for step in 0..round as u32 {
                let a = ring * row + step;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                // One way all round: told by a corner's normal, creases between lumps turn inside out.
                triangles.extend([a, b, c, b, d, c]);
            }
        }

        (corners, triangles)
    }
}

/// -1 to 1, smooth, over a point round it and how far down it.
fn lumps(round: Vec2, down: f32) -> f32 {
    let coarse = noise(Vec3::new(round.x, round.y, down));
    let fine = noise(Vec3::new(round.x * 2.3 + 9.1, round.y * 2.3, down * 2.1));
    (coarse * 1.3 + fine * 0.7) - 1.0
}

/// 0 to 1.
fn noise(at: Vec3) -> f32 {
    let cell = at.floor();
    let share = at - cell;
    let ease = share * share * (Vec3::splat(3.0) - 2.0 * share);
    let mut sum = 0.0;
    for corner in 0..8 {
        let off = Vec3::new(
            (corner & 1) as f32,
            (corner >> 1 & 1) as f32,
            (corner >> 2 & 1) as f32,
        );
        let weight = (Vec3::ONE - off) * (Vec3::ONE - ease) + off * ease;
        let [x, y, z] = (cell + off).to_array().map(|v| v as i64);
        let hashed = unit(23, x * 7_919 + y * 104_729 + z * 1_299_709) as f32;
        sum += hashed * weight.x * weight.y * weight.z;
    }
    sum
}

/// m/s.
pub fn falling_speed(fall: f64) -> f64 {
    (2.0 * GRAVITY_F64 * fall.max(0.0)).sqrt().max(LANDS_LEAST)
}

/// m/s: it crosses its throw in the time it takes to fall.
pub fn thrown_speed(thrown: f64, fall: f64) -> f64 {
    thrown.abs() / (2.0 * fall.max(0.05) / GRAVITY_F64).sqrt()
}

/// Metres: a pour falling less is a line drawn over the waves before it.
pub const SLIVER: f64 = 0.12;

/// m/s.
pub(crate) const LANDS_LEAST: f64 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pour_plan::ANYWHERE;

    fn body() -> Body {
        Body {
            opening: 0,
            mouth: SimVec3::new(0.0, 1.0, 0.0),
            up: SimVec3::new(0.0, 1.0, 0.0),
            forward: SimVec3::new(0.0, 0.0, 1.0),
            width: 1.8,
            deep: 0.7,
            tall: 1.0,
            thrown: 4.0,
            lands: 1.0,
            room: ANYWHERE,
            clock: 0.0,
        }
    }

    #[test]
    fn it_leaves_its_mouth_level_and_lands_as_far_as_it_is_thrown() {
        let (corners, triangles) = body().mesh();
        let ring = |ring: usize| {
            let from = ring * (ROUND + 1);
            let points = corners[from..from + ROUND].iter().map(|c| c.pos);
            points.sum::<Vec3>() / ROUND as f32
        };
        assert!(ring(0).distance(Vec3::Y) < 0.15, "{}", ring(0));
        assert!(
            ring(RINGS).distance(Vec3::new(0.0, 0.0, 4.0)) < 0.35,
            "{}",
            ring(RINGS)
        );
        assert!(
            ring(RINGS / 2).y > 0.6,
            "level at first, as thrown water is"
        );
        assert_eq!(triangles.len(), RINGS * ROUND * 6);
        assert!(triangles.iter().all(|&i| (i as usize) < corners.len()));
    }

    #[test]
    fn its_faces_look_out_of_it_by_its_lumps() {
        let mut lumpy = body();
        lumpy.clock = 0.7;
        let (corners, _) = lumpy.mesh();
        let row = ROUND + 1;
        for (at, corner) in corners.iter().enumerate() {
            let ring = &corners[at / row * row..][..ROUND];
            let middle = ring.iter().map(|c| c.pos).sum::<Vec3>() / ROUND as f32;
            assert!((corner.normal.length() - 1.0).abs() < 1e-3);
            assert!(corner.normal.dot(corner.pos - middle) > 0.0, "{at}");
        }
        let (from, to) = (&corners[row * 9], &corners[row * 9 + ROUND]);
        assert!(from.pos.distance(to.pos) < 1e-4 && from.normal.distance(to.normal) < 1e-3);
    }

    #[test]
    fn no_face_of_it_is_inside_out_in_the_creases_between_its_lumps() {
        for (deep, tall, thrown) in [(0.7, 1.0, 4.0), (0.5, 2.0, 3.0), (0.9, 2.5, 6.0)] {
            for tick in 0..60 {
                let mut lumpy = body();
                (lumpy.deep, lumpy.tall, lumpy.thrown) = (deep, tall, thrown);
                lumpy.clock = tick as f32 / 30.0;
                let (corners, triangles) = lumpy.mesh();
                let middles: Vec<Vec3> = corners
                    .chunks(ROUND + 1)
                    .map(|ring| ring[..ROUND].iter().map(|c| c.pos).sum::<Vec3>() / ROUND as f32)
                    .collect();
                for face in triangles.as_chunks::<3>().0 {
                    let [a, b, c] = face.map(|i| corners[i as usize].pos);
                    let from_middle = face
                        .map(|i| corners[i as usize].pos - middles[i as usize / (ROUND + 1)])
                        .iter()
                        .sum::<Vec3>();
                    let out = (b - a).cross(c - a).dot(from_middle);
                    assert!(out >= 0.0, "{deep} {tall} {thrown} at {tick}: {face:?}");
                }
            }
        }
    }

    #[test]
    fn its_lumps_ride_down_it_at_its_own_speed() {
        let mut later = body();
        let across = thrown_speed(later.thrown, later.tall) as f32;
        let long = 1.0f32.hypot(4.0);
        // One ring further down is that much later.
        later.clock = long / RINGS as f32 / across;
        let girth = |body: &Body, ring: usize| {
            let from = ring * (ROUND + 1);
            let widest = body.mesh().0[from + ROUND / 4].pos.x;
            widest / (0.9 * (1.0 + SPREADS * ring as f32 / RINGS as f32)) - 1.0
        };
        let share = |ring: usize| lerp(LUMPS.x, LUMPS.y, ring as f32 / RINGS as f32);
        let was = girth(&body(), 8) / share(8);
        let is = girth(&later, 9) / share(9);
        assert!((was - is).abs() < 1e-3, "{was} {is}");
    }

    #[test]
    fn risen_water_under_it_shortens_it_and_over_its_mouth_hides_it() {
        let water = |height: f64| move |at: SimVec3| Some((height - at.y) as f32);
        let mut risen = body();
        assert!(risen.land(water(0.5)));
        let foot = risen.foot();
        assert!((foot.y - 0.5).abs() < 0.01 && foot.z < 3.0, "{foot:?}");
        assert!(!risen.land(water(1.1)), "drowned");
        assert!(body().as_tall() > 4.0, "as hard as a fall of its head");
    }

    #[test]
    fn its_first_water_runs_out_of_the_hole_at_its_own_speed() {
        let front = |seconds: f64| {
            let mut young = body();
            young.run_for(seconds);
            young.foot().z
        };
        let speed = thrown_speed(body().thrown, body().tall);
        assert!((front(0.1) - 0.1 * speed).abs() < 0.05, "{}", front(0.1));
        assert_eq!(front(9.0), body().foot().z);
    }

    #[test]
    fn a_floor_rising_before_it_as_she_heels_stops_it_short() {
        let mut heeled = body();
        heeled.up = SimVec3::new(0.0, 0.99, 0.14).normalized();
        heeled.forward = SimVec3::new(0.0, -0.14, 0.99).normalized();
        heeled.room = Aabb::new(SimVec3::ZERO, SimVec3::new(9.0, 9.0, 9.0));
        assert!(heeled.land(|_| None));
        assert!(heeled.foot().y.abs() < 0.01, "{:?}", heeled.foot());
        assert!(heeled.lands < 1.0);
        let mut level = body();
        level.room = heeled.room;
        assert!(level.land(|_| Some(f32::NEG_INFINITY)));
        assert!((level.lands - 1.0).abs() < 0.01, "{}", level.lands);
    }
}
