//! A shove coming and a bonus worn, drawn on one person: hands glowing, sparks off the fists,
//! speed lines, a band round the chest per bonus; its own seeded particles. A person's holder
//! has a body's axes (ahead +X, up +Y, right +Z); a seat's own arms' holder has the eye's.

use crate::charge_look::{self, Band};
use crate::maths::{lerp_colour, linear, Draws};
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use sim::player_state::PlayerAction;

/// A charge's ember and its white-hot core (the Godot game's ArtPalette.CHARGE and CHARGE_CORE).
pub(crate) const HOT: Vec4 = Vec4::new(1.0, 0.416, 0.078, 1.0);
pub(crate) const CORE: Vec4 = Vec4::new(1.0, 0.94, 0.76, 1.0);

/// How bright glowing hands, sparks and speed lines are on the screen at their fullest, before
/// tonemapping, whatever the exposure.
pub const HANDS_BRIGHT: f32 = 3.0;
pub const SPARKS_BRIGHT: f32 = 4.0;
pub(crate) const LINES_BRIGHT: f32 = 1.2;

/// A spark: how many stream off each point a second at an empty charge and a full one, the
/// share of them flying at an empty one, how far up and back each flies a second, in metres,
/// give or take, and how wide it is.
pub(crate) const SPARKS_PER_SECOND: f32 = 22.0;
pub(crate) const SPARKS_PER_SECOND_FULL: f32 = 41.0;
pub(crate) const SPARKS_FROM: f32 = 0.3;
pub(crate) const SPARK_RISE: f32 = 0.6;
pub(crate) const SPARK_BACK: f32 = 0.36;
pub(crate) const SPARK_WIDTH: f32 = 0.022;

/// A spark's streak as a share of the Godot game's, and of that before a seat's own eye.
pub(crate) const STREAK: f32 = 0.5;
pub(crate) const OWN_STREAK: f32 = 0.25;

/// A spark's life, in seconds, at an empty charge and a full one.
pub(crate) const SPARK_LIFE: f32 = 0.55;
pub(crate) const SPARK_LIFE_FULL: f32 = 0.3;

/// A speed line: how many a second, how far behind the chest each starts, how fast it runs
/// back, m/s, and its life; how long it is at a charge's full walk; how wide; and how far under
/// and over the chest, and to each side, they run.
pub(crate) const LINES_PER_SECOND: f32 = 13.0;
pub(crate) const LINE_FROM: f32 = 0.3;
pub(crate) const LINE_SPEED: f32 = 2.0;
pub(crate) const LINE_LIFE: f32 = 0.45;
pub(crate) const LINE_LENGTH: f32 = 0.55;
pub(crate) const LINE_WIDTH: f32 = 0.02;
pub(crate) const LINE_LOW: f32 = -0.85;
pub(crate) const LINE_HIGH: f32 = 0.2;
pub(crate) const LINE_SIDE: f32 = 0.35;

/// A bonus's band: its share of the way up the spine from hips to neck, metres ahead of the
/// spine, each next band BAND_STEP lower; its half-widths, thickness and depth (m); its glow in
/// nits for full white.
pub(crate) const BAND_AT: f32 = 0.66;
pub(crate) const BAND_AHEAD: f32 = 0.05;
pub(crate) const BAND_STEP: f32 = 0.15;
pub(crate) const BAND_ACROSS: f32 = 0.205;
pub(crate) const BAND_FRONT: f32 = 0.155;
pub(crate) const BAND_THICK: f32 = 0.016;
pub(crate) const BAND_DEEP: f32 = 0.055;
pub const BAND_GLOW: f32 = 40.0;
/// Many kinds worn: the lowest share up the spine a band may sit at, and how much of the room
/// between two bands' middles one may fill, so every kind shows apart (ADR 0112).
pub(crate) const BAND_LOWEST: f32 = 0.08;
pub(crate) const BAND_FILL: f32 = 0.85;
const BAND_SEGMENTS: usize = 40;

/// The most sparks and lines in the air at once.
pub(crate) const MOST_SPARKS: usize = 400;
pub(crate) const MOST_OWN_SPARKS: usize = 200;
pub(crate) const MOST_LINES: usize = 40;

/// One spark or speed line in the air, in its holder's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub life: f32,
    pub start_size: f32,
}

impl Particle {
    /// How wide it is drawn now, by its curve over its life (a spark's `shrinking`, a line's
    /// `swelling`).
    pub fn size(&self, curve: &[(f32, f32)]) -> f32 {
        self.start_size * curve_at(curve, (self.age / self.life).clamp(0.0, 1.0))
    }

    /// How long its streak is drawn, along its velocity: a stretched billboard's length, as
    /// Unity's `velocityScale` stretched it.
    pub fn streak(&self, velocity_scale: f32) -> f32 {
        self.velocity.length() * velocity_scale
    }
}

/// A spark shrinks to nothing over its life: it burns out.
pub const SHRINKING: [(f32, f32); 3] = [(0.0, 0.3), (0.08, 1.0), (1.0, 0.0)];

/// A speed line swells in and thins out again as it runs back.
pub const SWELLING: [(f32, f32); 3] = [(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)];

/// A curve of keys at a time, as Unity's `AnimationCurve` of keys made with flat tangents eases
/// between them.
pub(crate) fn curve_at(keys: &[(f32, f32)], time: f32) -> f32 {
    if time <= keys[0].0 {
        return keys[0].1;
    }

    for pair in keys.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if time <= t1 {
            let s = (time - t0) / (t1 - t0);
            return v0 + (v1 - v0) * (s * s * (3.0 - (2.0 * s)));
        }
    }

    keys[keys.len() - 1].1
}

/// A seat as its charge is drawn: its action, a charge held so many ticks, how full the charge
/// is (0…1), and going at a share of a charge's walk.
#[derive(Clone, Copy, Debug)]
pub struct Charging {
    pub action: PlayerAction,
    pub charge: i32,
    pub fill: f32,
    pub moving: f32,
}

/// The charge drawn on one person.
#[derive(Clone, Debug)]
pub struct SeatCharge {
    own: bool,
    random: Draws,
    action: PlayerAction,
    since: f32,
    glow: f32,
    heat: f32,
    sparks_owed: f32,
    lines_owed: f32,
    next: usize,
    flowing: bool,
    worn: Vec<Band>,

    /// The sparks and the lines in the air, in the holder's space.
    pub sparks: Vec<Particle>,
    pub lines: Vec<Particle>,

    /// How long the sparks' and the lines' streaks are drawn for their speed (`Particle::streak`).
    pub sparks_scale: f32,
    pub lines_scale: f32,

    /// The emissive colours (linear) the sparks and the lines are drawn in now.
    pub sparks_colour: Vec4,
    pub lines_colour: Vec4,
}

impl SeatCharge {
    /// The charge of one person — or, `own`, of a seat's own arms — its random stream seeded.
    pub fn new(own: bool, seed: i32) -> SeatCharge {
        SeatCharge {
            own,
            random: Draws::from_state(
                (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D,
            ),
            action: PlayerAction::Idle,
            since: 0.0,
            glow: -1.0,
            heat: -1.0,
            sparks_owed: 0.0,
            lines_owed: 0.0,
            next: 0,
            flowing: false,
            worn: Vec::new(),
            sparks: Vec::new(),
            lines: Vec::new(),
            sparks_scale: 0.0,
            lines_scale: 0.0,
            sparks_colour: Vec4::ZERO,
            lines_colour: Vec4::ZERO,
        }
    }

    /// How much of the skin's own colour its glow is given off through: all of it on a seat's
    /// own arms, under its eye, none on a person seen across a room.
    pub fn through_skin(&self) -> f32 {
        if self.own {
            1.0
        } else {
            0.0
        }
    }

    /// How brightly the hands glow now, 0…1 of their fullest.
    pub fn hands_glow(&self) -> f32 {
        self.glow.max(0.0)
    }

    /// The emissive colour (linear) of the skin's slots now: warm white going toward a charge's
    /// ember as it fills, so bright.
    pub fn hands_emissive(&self) -> Vec4 {
        linear(lerp_colour(CORE, HOT, 0.25 + (0.5 * self.heat.max(0.0))))
            * (HANDS_BRIGHT * self.hands_glow())
    }

    /// The bands worn now, in order down the chest: each its kind and copies.
    pub fn bands(&self) -> &[Band] {
        &self.worn
    }

    fn random(&mut self) -> f32 {
        self.random.share()
    }

    /// Shows a seat charging as `charging` says, so many seconds after the last frame: the hands'
    /// glow (a share on its own arms), sparks off `points` (fists; shoulders too but on its own
    /// arms) and lines behind `chest`.
    pub fn show(&mut self, charging: Charging, seconds: f32, points: &[Vec3], chest: Option<Vec3>) {
        let Charging {
            action,
            charge,
            fill,
            moving,
        } = charging;
        if action != self.action {
            self.action = action;
            self.since = 0.0;
        } else {
            self.since += seconds;
        }

        let own_share = if self.own { charge_look::OWN_GLOW } else { 1.0 };
        self.glow = charge_look::glow(action, self.since) * own_share;
        self.heat = if charge_look::sparks(action, charge) {
            fill
        } else {
            0.0
        };
        let sparks = charge_look::sparks(action, charge);
        if !sparks && !self.flowing {
            return;
        }

        if sparks {
            self.stream(fill, moving, seconds, points, chest);
        } else {
            self.sparks_owed = 0.0;
            self.lines_owed = 0.0;
        }

        // What has flown goes on to its end, and then nothing is stepped until a charge again.
        for flying in [&mut self.sparks, &mut self.lines] {
            for particle in flying.iter_mut() {
                particle.position += particle.velocity * seconds;
                particle.age += seconds;
            }

            flying.retain(|particle| particle.age < particle.life);
        }

        self.flowing = sparks || !self.sparks.is_empty() || !self.lines.is_empty();
    }

    /// Draws none of it: a person not drawn, its hands cold and nothing in the air.
    pub fn hide(&mut self) {
        self.glow = 0.0;
        self.heat = 0.0;
        self.sparks.clear();
        self.lines.clear();
        self.flowing = false;
        self.action = PlayerAction::Idle;
    }

    /// Wears a band round the chest for each kind of bonus a seat has, deeper for its copies
    /// (`charge_look::bands`); the bands of kinds no longer held come off. Their colours are
    /// their kinds' marks (`band_colours`).
    pub fn wear(&mut self, held: impl IntoIterator<Item = i32>) {
        self.worn = charge_look::bands(held);
    }

    fn stream(
        &mut self,
        fill: f32,
        moving: f32,
        seconds: f32,
        points: &[Vec3],
        chest: Option<Vec3>,
    ) {
        if points.is_empty() {
            return;
        }

        // Sparks: a share of them at an empty charge, all at a full one, faster and longer.
        let share = SPARKS_FROM + (1.0 - SPARKS_FROM) * fill;
        let half = if self.own { 0.5 } else { 1.0 };
        let rate = (SPARKS_PER_SECOND + (SPARKS_PER_SECOND_FULL - SPARKS_PER_SECOND) * fill)
            * share
            * points.len() as f32
            * half;
        let life = SPARK_LIFE + (SPARK_LIFE_FULL - SPARK_LIFE) * fill;
        let speed = 1.0 / life;
        let most = if self.own {
            MOST_OWN_SPARKS
        } else {
            MOST_SPARKS
        };
        self.sparks_owed += rate * seconds;
        while self.sparks_owed >= 1.0 {
            self.sparks_owed -= 1.0;
            let at = points[self.next % points.len()];
            self.next += 1;
            let lift = 0.7 + (0.6 * self.random());
            let lateral = self.random() - 0.5;
            let flight = if self.own {
                // Off a seat's own fists: up and out to its side, a little ahead, never back
                // through its eye. The eye's axes: right +X, up +Y, ahead +Z.
                let outward = if at.x >= 0.0 { 1.0 } else { -1.0 };
                (Vec3::Y * SPARK_RISE * 2.0 * lift)
                    + (Vec3::X * outward * SPARK_BACK * (0.4 + lateral + 0.5))
                    + (Vec3::Z * 0.15)
            } else {
                // A standing body's axes: ahead +X, up +Y, its right +Z.
                (Vec3::Y * SPARK_RISE * 2.5 * lift) - (Vec3::X * SPARK_BACK * 2.5)
                    + (Vec3::Z * lateral)
            };
            let spark_life = life * (0.8 + (0.4 * self.random()));
            let streak = if self.own { OWN_STREAK } else { 1.0 };
            let size = SPARK_WIDTH * streak * (0.7 + (0.6 * self.random()));
            if self.sparks.len() < most {
                self.sparks.push(Particle {
                    position: at,
                    velocity: flight * 0.4 * speed,
                    age: 0.0,
                    life: spark_life,
                    start_size: size,
                });
            }
        }

        // Its streak's length, half the Godot game's — a mote, not a bolt —, longer as the charge
        // fills; and shorter still before the eye.
        let streak = if self.own { OWN_STREAK } else { STREAK };
        self.sparks_scale = streak * (0.03 + (0.04 * fill)) / (0.4 * speed);
        self.sparks_colour =
            linear(lerp_colour(HOT, CORE, 0.25 * fill) * (SPARKS_BRIGHT * (0.6 + (0.4 * fill))));
        let chest = match chest {
            Some(chest) if !self.own && moving > 0.05 => chest,
            _ => {
                self.lines_owed = 0.0;
                return;
            }
        };

        self.lines_owed += LINES_PER_SECOND * seconds;
        while self.lines_owed >= 1.0 {
            self.lines_owed -= 1.0;
            let height = LINE_LOW + (LINE_HIGH - LINE_LOW) * self.random();
            let side = (self.random() - 0.5) * 2.0 * LINE_SIDE;
            if self.lines.len() < MOST_LINES {
                self.lines.push(Particle {
                    position: Vec3::new(chest.x - LINE_FROM, chest.y + height, side),
                    velocity: -Vec3::X * LINE_SPEED,
                    age: 0.0,
                    life: LINE_LIFE,
                    start_size: LINE_WIDTH,
                });
            }
        }

        self.lines_scale = LINE_LENGTH * moving / LINE_SPEED;
        self.lines_colour =
            linear(lerp_colour(CORE, HOT, 0.4) * (LINES_BRIGHT * moving * (0.4 + (0.6 * fill))));
    }

    /// Hangs each band worn round the body as posed now: up the hips-to-neck line as far as a
    /// chest is (`band_rows`), square to it and facing `ahead`, so it stays round the chest of a
    /// body bent, crawling or swimming. Transforms of `band_mesh` in the points' space.
    pub fn hang(&self, hips: Vec3, neck: Vec3, ahead: Vec3, scale: f32) -> Vec<Mat4> {
        let up = neck - hips;
        if self.worn.is_empty() || up.length_squared() < 1e-6 {
            return Vec::new();
        }

        let along = up.normalize();
        let level = ahead - along * ahead.dot(along);
        let forward = if level.length_squared() > 1e-6 {
            level.normalize()
        } else {
            ahead.normalize()
        };
        let side = along.cross(forward).normalize();
        let forward = side.cross(along);
        let turn = Quat::from_mat3(&Mat3::from_cols(side, along, forward));
        let before = forward * (BAND_AHEAD * scale);
        let depths: Vec<f32> = self.worn.iter().map(Band::depth).collect();
        band_rows(&depths, up.length())
            .into_iter()
            .map(|(share, deep)| {
                let middle = hips + up * share;
                Mat4::from_scale_rotation_translation(
                    Vec3::new(1.0, deep, 1.0),
                    turn,
                    middle + before,
                )
            })
            .collect()
    }
}

/// Where each band sits up a spine `spine` long (a share of hips to neck), and how deep it is
/// drawn (times BAND_DEEP) for its `depths`: BAND_STEP apart where they fit, as Unity's; closer
/// to BAND_LOWEST for more; past that all thinner alike, so none touch and copies still show.
pub fn band_rows(depths: &[f32], spine: f32) -> Vec<(f32, f32)> {
    let Some(&first) = depths.first() else {
        return Vec::new();
    };

    // The room each pair of neighbours needs between their middles, in metres.
    let needs: Vec<f32> = depths
        .windows(2)
        .map(|pair| (pair[0] + pair[1]) * 0.5 * BAND_DEEP / BAND_FILL)
        .collect();
    let room = (BAND_AT - BAND_LOWEST) * spine.max(1e-3);
    let needed: f32 = needs.iter().sum();
    let (gaps, fit): (Vec<f32>, f32) = if needed > room {
        let fit = room / needed;
        (needs.iter().map(|need| need * fit).collect(), fit)
    } else {
        let stepped: Vec<f32> = needs
            .iter()
            .map(|need| need.max(BAND_STEP * spine))
            .collect();
        if stepped.iter().sum::<f32>() <= room {
            (stepped, 1.0)
        } else {
            let spare = (room - needed) / needs.len() as f32;
            (needs.iter().map(|need| need + spare).collect(), 1.0)
        }
    };
    let mut share = BAND_AT;
    let mut rows = vec![(share, first * fit)];
    for (gap, depth) in gaps.iter().zip(&depths[1..]) {
        share -= gap / spine.max(1e-3);
        rows.push((share, depth * fit));
    }
    rows
}

/// The colour a band of a bonus kind's mark is drawn in, and the emissive colour it gives off.
pub fn band_colours(mark: sim::vec4::Vec4) -> (Vec4, Vec4) {
    let colour = Vec4::new(mark.x as f32, mark.y as f32, mark.z as f32, 1.0);
    (colour, linear(colour) * BAND_GLOW)
}

/// A band: a flat ring round the up axis, elliptical — so wide across (x) and front to back (z)
/// at its outside, so thick inward and so deep —, its middle at the origin. Points, normals and
/// triangles wound counter-clockwise seen from outside.
pub fn band_mesh() -> (Vec<Vec3>, Vec<Vec3>, Vec<u32>) {
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut faces = Vec::new();

    // Four faces round the section: outside, top, inside, bottom; each its own corners, so its
    // edges are sharp.
    for side in 0..4 {
        let first = points.len() as u32;
        for around in 0..=BAND_SEGMENTS {
            let turn = around as f32 * std::f32::consts::TAU / BAND_SEGMENTS as f32;
            let (s, c) = turn.sin_cos();
            let outer = Vec3::new(c * BAND_ACROSS, 0.0, s * BAND_FRONT);
            let inner = Vec3::new(
                c * (BAND_ACROSS - BAND_THICK),
                0.0,
                s * (BAND_FRONT - BAND_THICK),
            );
            let outward = Vec3::new(c / BAND_ACROSS, 0.0, s / BAND_FRONT).normalize();
            let up = Vec3::Y * (BAND_DEEP * 0.5);
            let (a, b, normal) = match side {
                0 => (outer - up, outer + up, outward),
                1 => (outer + up, inner + up, Vec3::Y),
                2 => (inner + up, inner - up, -outward),
                _ => (inner - up, outer - up, -Vec3::Y),
            };
            points.push(a);
            points.push(b);
            normals.push(normal);
            normals.push(normal);
        }

        for around in 0..BAND_SEGMENTS as u32 {
            let a = first + (around * 2);
            let b = a + 2;
            faces.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
        }
    }

    (points, normals, faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hands_glow_as_a_shove_comes_and_cool_after() {
        let mut charge = SeatCharge::new(false, 1);
        charge.show(
            Charging {
                action: PlayerAction::Windup,
                charge: 0,
                fill: 0.0,
                moving: 0.0,
            },
            0.016,
            &[Vec3::ZERO],
            None,
        );
        assert!((charge.hands_glow() - charge_look::WINDUP_GLOW).abs() < 1e-6);
        charge.show(
            Charging {
                action: PlayerAction::Active,
                charge: 0,
                fill: 0.0,
                moving: 0.0,
            },
            0.016,
            &[Vec3::ZERO],
            None,
        );
        assert_eq!(charge.hands_glow(), 1.0);
        charge.show(
            Charging {
                action: PlayerAction::Recovery,
                charge: 0,
                fill: 0.0,
                moving: 0.0,
            },
            0.016,
            &[Vec3::ZERO],
            None,
        );
        charge.show(
            Charging {
                action: PlayerAction::Recovery,
                charge: 0,
                fill: 0.0,
                moving: 0.0,
            },
            0.2,
            &[Vec3::ZERO],
            None,
        );
        assert_eq!(charge.hands_glow(), 0.0, "cooled after the flash");
        assert!(charge.sparks.is_empty(), "no sparks without a charge");
    }

    #[test]
    fn a_charge_streams_sparks_and_its_own_arms_glow_at_a_quarter() {
        let fists = [Vec3::new(0.3, 1.0, 0.2), Vec3::new(0.3, 1.0, -0.2)];
        let mut charge = SeatCharge::new(false, 3);
        let mut own = SeatCharge::new(true, 3);
        for _ in 0..30 {
            charge.show(
                Charging {
                    action: PlayerAction::Charge,
                    charge: 20,
                    fill: 1.0,
                    moving: 1.0,
                },
                1.0 / 60.0,
                &fists,
                Some(Vec3::Y),
            );
            own.show(
                Charging {
                    action: PlayerAction::Charge,
                    charge: 20,
                    fill: 1.0,
                    moving: 0.0,
                },
                1.0 / 60.0,
                &fists,
                None,
            );
        }

        assert!(!charge.sparks.is_empty(), "sparks stream off it");
        assert!(!charge.lines.is_empty(), "and lines once it walks");
        assert!(own.lines.is_empty(), "never lines before its own eye");
        assert!(
            (own.hands_glow() - charge.hands_glow() * charge_look::OWN_GLOW).abs() < 1e-5,
            "its own hands at a quarter"
        );
        assert_eq!(own.through_skin(), 1.0);
        assert!(
            charge.sparks.iter().all(|spark| spark.velocity.x < 0.0),
            "up and back"
        );
        assert!(
            own.sparks.iter().all(|spark| spark.velocity.z > 0.0),
            "away from the eye"
        );

        // Let go, what has flown burns out.
        for _ in 0..60 {
            charge.show(
                Charging {
                    action: PlayerAction::Idle,
                    charge: 0,
                    fill: 0.0,
                    moving: 0.0,
                },
                1.0 / 60.0,
                &fists,
                None,
            );
        }

        assert!(charge.sparks.is_empty() && charge.lines.is_empty());
    }

    #[test]
    fn a_seat_wears_a_band_every_kind_deeper_for_its_copies() {
        let mut charge = SeatCharge::new(false, 0);
        charge.wear([2, 2, 0, 1, 3]);
        let kinds: Vec<i32> = charge.bands().iter().map(|band| band.kind).collect();
        assert_eq!(kinds, [2, 0, 1, 3]);
        assert_eq!(charge.bands()[0].copies, 2);
        let hung = charge.hang(Vec3::ZERO, Vec3::Y, Vec3::X, 1.0);
        assert_eq!(hung.len(), 4);
        let top = hung[0].w_axis.truncate();
        assert!((top - Vec3::new(BAND_AHEAD, BAND_AT, 0.0)).length() < 1e-5);
        assert!(hung[1].w_axis.y < top.y, "each next one under the last");
        let deep = |at: usize| hung[at].y_axis.length();
        assert!(deep(0) > deep(1) * 1.4, "two copies drawn deeper than one");
    }

    #[test]
    fn on_hands_and_feet_the_bands_lie_round_the_spine_as_it_lies() {
        // A scrambler's crawl (ADR 0106): its spine along the face, its belly to the deck.
        let mut charge = SeatCharge::new(false, 0);
        charge.wear([1, 4, 4]);
        let (hips, neck) = (Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.55, 0.6, 0.0));
        let hung = charge.hang(hips, neck, Vec3::NEG_Y, 1.0);
        let along = (neck - hips).normalize();
        for band in &hung {
            let up = band.transform_vector3(Vec3::Y).normalize();
            assert!(up.dot(along) > 0.999, "square to the spine: {up}");
            let middle = band.w_axis.truncate();
            let off = (middle - hips) - along * (middle - hips).dot(along);
            assert!(
                (off.length() - BAND_AHEAD).abs() < 1e-4 && off.y < 0.0,
                "round the spine, toward the belly: {off}"
            );
        }
    }

    #[test]
    fn three_bands_lie_as_they_did_and_eleven_fit_the_chest_apart() {
        let three = band_rows(&[1.0; 3], 0.5);
        for (at, (share, deep)) in three.iter().enumerate() {
            assert!((share - (BAND_AT - BAND_STEP * at as f32)).abs() < 1e-6);
            assert_eq!(*deep, 1.0, "room enough: as Unity's");
        }

        let eleven = band_rows(&[1.0; 11], 0.5);
        assert!(
            (eleven[10].0 - BAND_LOWEST).abs() < 1e-5,
            "the last at the lowest"
        );
        let gap = (eleven[0].0 - eleven[1].0) * 0.5;
        for pair in eleven.windows(2) {
            let (upper, lower) = (pair[0], pair[1]);
            let reach = (upper.1 + lower.1) * 0.5 * BAND_DEEP;
            assert!(reach < gap, "no two touch: {reach} of {gap} m");
        }

        let mixed = band_rows(&[3.0, 1.0, 1.0, 1.0, 1.0, 1.0], 0.5);
        assert!(mixed[0].1 > mixed[1].1 * 2.9, "the copies still show");
        assert!(band_rows(&[], 0.5).is_empty());
    }

    #[test]
    fn the_band_faces_outward() {
        let (points, normals, faces) = band_mesh();
        for triangle in faces.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| points[triangle[k] as usize]);
            let normal = normals[triangle[0] as usize];
            assert!((b - a).cross(c - a).dot(normal) > 0.0);
        }
    }

    #[test]
    fn a_spark_burns_out_and_a_line_swells_and_thins() {
        assert!((curve_at(&SHRINKING, 0.0) - 0.3).abs() < 1e-6);
        assert!((curve_at(&SHRINKING, 0.08) - 1.0).abs() < 1e-6);
        assert_eq!(curve_at(&SHRINKING, 1.0), 0.0);
        assert!((curve_at(&SWELLING, 0.5) - 1.0).abs() < 1e-6);
    }
}
