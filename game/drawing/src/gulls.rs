//! Gulls wheeling about her by day, and those on her rails that take off from who comes near.

use crate::axes;
use crate::end_deck;
use crate::maths::unit;
use crate::ship_looks::{self, Trade};
use glam::{Mat3, Mat4, Quat, Vec3};
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use std::f32::consts::TAU;

pub const BODY: &str = "gull_body";
pub const WING: &str = "gull_wing";
pub const TIP: &str = "gull_wing_tip";
pub const PERCHED: &str = "gull_perched";

/// tools/models/deck_life.py: the shoulder off the body's middle, the wrist off the shoulder.
const SHOULDER: Vec3 = Vec3::new(0.05, 0.035, 0.0);
const WRIST: Vec3 = Vec3::new(0.34, 0.042, 0.0);
/// Over life: a gull of her true size is lost against the sky.
const SIZE: f32 = 1.25;
const BEATS: f32 = 2.6;

/// One bird's round, level axes at the waterline's height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub middle: Vec3,
    /// Half as wide along her, and athwart.
    pub reach: [f32; 2],
    /// Seconds a round.
    pub round: f32,
    pub phase: f32,
    /// 1 or -1, the way it goes round.
    pub hand: f32,
    /// Over her, so it keeps over what of her rises as she goes down.
    pub over: bool,
}

/// A bird's parts in the world: its body, then each wing and its tip, port before starboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bird {
    pub body: Mat4,
    pub wings: [Mat4; 2],
    pub tips: [Mat4; 2],
}

fn birds(trade: Trade) -> (usize, usize) {
    match trade {
        Trade::None => (0, 0),
        Trade::Fishing => (11, 5),
        Trade::Harbour => (5, 3),
        Trade::Excursion => (7, 4),
        Trade::Sail => (4, 2),
        Trade::Cargo => (6, 4),
        Trade::Liner => (12, 6),
    }
}

/// Rounds off her sides, so none crosses her however she lies, and some over her highest.
pub fn wheeling(layout: &ShipLayout, waterline: f32) -> Vec<Wheel> {
    let (count, _) = birds(ship_looks::of(&layout.resource_name).trade);
    let Some(hull) = layout
        .platforms
        .iter()
        .map(|p| p.area)
        .reduce(|a, b| a.merge(b))
    else {
        return Vec::new();
    };
    let deck = layout
        .platforms
        .iter()
        .map(|p| p.height)
        .fold(0.0, f64::max) as f32
        - waterline;
    let top = layout.blockers.iter().map(|b| b.top).fold(0.0, f64::max) as f32 - waterline;
    let (aft, long) = (hull.position.x as f32, hull.size.x as f32);
    let half = (hull.size.y * 0.5) as f32;
    (0..count as i64)
        .map(|bird| {
            let part = |stream: u32| unit(stream, bird) as f32;
            let reach = 5.0 + 6.0 * part(11);
            let high = bird % 3 == 2;
            let side = if bird % 2 == 0 { 1.0 } else { -1.0 };
            // Most of them keep to her after half, over her wash.
            let along = aft + long * part(12).powf(1.4);
            let (off, height) = if high {
                (side * half * part(13), top + 3.0 + 7.0 * part(14))
            } else {
                (
                    side * (half + reach + 2.5 + 5.0 * part(13)),
                    3.0 + (deck + 4.0) * part(14),
                )
            };
            Wheel {
                middle: Vec3::new(along, height, off),
                reach: [reach * (1.3 + part(15)), reach],
                round: 11.0 + reach * 0.9,
                phase: part(16) * TAU,
                hand: if part(17) < 0.5 { 1.0 } else { -1.0 },
                over: high,
            }
        })
        .collect()
}

/// Seconds between one bird's chances to cry, and the share of them it takes.
const CHANCE: f32 = 12.0;
const TAKEN: f32 = 0.22;

impl Wheel {
    /// Where it cries from, if it does between two moments of the sea's clock (ADR 0188).
    pub fn cries(&self, then: f32, now: f32, lift: f32) -> Option<Vec3> {
        let cry_in = |slot: f32| {
            let roll = ((slot * 12.9898 + self.phase * 78.233).sin() * 43_758.547)
                .fract()
                .abs();
            let moment = (slot + roll / TAKEN) * CHANCE;
            (roll < TAKEN && then < moment && moment <= now).then_some(moment)
        };
        let (first, last) = ((then / CHANCE).floor(), (now / CHANCE).floor());
        let moment = cry_in(last).or_else(|| cry_in(first).filter(|_| first < last))?;
        Some(self.at(moment) + Vec3::Y * if self.over { lift } else { 0.0 })
    }

    fn at(&self, seconds: f32) -> Vec3 {
        let turn = self.hand * seconds * TAU / self.round + self.phase;
        self.middle
            + Vec3::new(
                self.reach[0] * turn.cos(),
                0.9 * (0.7 * turn).sin() + 0.5 * (1.9 * turn + self.phase).sin(),
                self.reach[1] * (turn + 0.25 * (0.5 * turn).sin()).sin(),
            )
    }

    /// `lift` metres over its round: what her highest has risen by.
    pub fn bird(&self, seconds: f32, lift: f32) -> Bird {
        const STEP: f32 = 0.08;
        let [then, now, next] = [-STEP, 0.0, STEP].map(|off| self.at(seconds + off));
        let way = next - then;
        let pull = (next + then - 2.0 * now) / (STEP * STEP);
        // It beats its wings in spells, and while it climbs.
        let spell = (seconds * 0.6 + self.phase * 5.0).sin() + way.y / STEP * 0.5;
        let beat = smooth((spell - 0.1) / 0.5);
        Bird::flying(
            now + Vec3::Y * if self.over { lift } else { 0.0 },
            way,
            pull,
            beat,
            seconds * TAU * BEATS + self.phase * 7.0,
        )
    }
}

fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

impl Bird {
    /// Banked into its turn by the `pull` on it; `beat` 0 gliding, 1 beating its wings.
    fn flying(at: Vec3, way: Vec3, pull: Vec3, beat: f32, stroke: f32) -> Bird {
        let ahead = way.normalize_or(Vec3::Z);
        let up = (Vec3::Y * 9.8 + pull).normalize_or(Vec3::Y);
        let left = up.cross(ahead).normalize_or(Vec3::X);
        let turned = Mat3::from_cols(left, ahead.cross(left), ahead);
        let body = Mat4::from_translation(at)
            * Mat4::from_mat3(turned)
            * Mat4::from_scale(Vec3::splat(SIZE));
        let shoulder = 0.14 + beat * 0.62 * stroke.sin();
        let wrist = -0.16 + beat * 0.5 * (stroke - 1.1).sin();
        let side = |hand: f32| {
            let out = Vec3::new(hand, 1.0, 1.0);
            let wing = body
                * Mat4::from_rotation_translation(
                    Quat::from_rotation_z(hand * shoulder),
                    SHOULDER * out,
                );
            let tip = wing
                * Mat4::from_rotation_translation(Quat::from_rotation_z(hand * wrist), WRIST * out);
            (wing, tip)
        };
        let (near, far) = (side(1.0), side(-1.0));
        Bird {
            body,
            wings: [near.0, far.0],
            tips: [near.1, far.1],
        }
    }
}

/// On a rail of hers, its feet on the top bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perch {
    /// Index in `ShipLayout::railings`.
    pub railing: i32,
    /// In her ship space.
    pub feet: Vec3,
    /// Level, from her to the sea.
    pub outward: Vec3,
}

/// Metres apart, and from where a seat starts.
const PERCHES_APART: f64 = 2.2;
const FROM_STARTS: f64 = 4.5;

/// Metres out from a rail a gull must find clear of her decks above: a stair's well is not.
const CLEAR_OUT: [f64; 5] = [0.3, 1.0, 2.5, 5.0, 10.0];

fn open_out(layout: &ShipLayout, at: Vec2, inward: Vec2, deck: f64) -> bool {
    CLEAR_OUT.iter().all(|&out| {
        let past = at - inward * out;
        !layout
            .platforms
            .iter()
            .any(|p| p.height > deck + 0.02 && p.area.has_point(past))
    })
}

pub fn perches(layout: &ShipLayout, railing_height: f64) -> Vec<Perch> {
    let (_, count) = birds(ship_looks::of(&layout.resource_name).trade);
    let mut found: Vec<(f64, Perch)> = Vec::new();
    for (index, rail) in layout.railings.iter().enumerate() {
        let deck = layout.platforms[rail.platform as usize].height;
        let Some(inward) = end_deck::side_rail(layout, rail.from, rail.to, deck) else {
            continue;
        };
        for third in 0..3 {
            let share = (third as f64 + 0.35 + 0.3 * unit(21, (index * 3 + third) as i64)) / 3.0;
            let at = rail.from + (rail.to - rail.from) * share;
            let quiet = layout
                .spawns
                .iter()
                .filter(|s| (s.y - deck).abs() < 3.0)
                .map(|s| (s.x - at.x).hypot(s.z - at.y))
                .fold(40.0, f64::min);
            if quiet < FROM_STARTS || !open_out(layout, at, inward, deck) {
                continue;
            }
            let drawn = quiet.min(12.0) * (0.4 + unit(22, (index * 3 + third) as i64));
            let perch = Perch {
                railing: index as i32,
                feet: axes::point_of(at.x, deck + railing_height, at.y),
                outward: Vec3::new(-inward.x as f32, 0.0, -inward.y as f32),
            };
            found.push((drawn, perch));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut perches: Vec<Perch> = Vec::new();
    for (_, perch) in found {
        let apart = |other: &Perch| other.feet.distance(perch.feet) as f64 > PERCHES_APART;
        if perches.len() < count && perches.iter().all(apart) {
            perches.push(perch);
        }
    }
    perches
}

/// Metres a seat comes within before it goes, and keeps off before it is back.
const SHY: f32 = 4.0;
const CALM: f32 = 11.0;
/// Seconds its flight off takes, out of sight at its end, and how long it stays away.
const FLIGHT: f32 = 11.0;
const AWAY: f32 = 30.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sitting {
    #[default]
    Still,
    /// Seconds since it went.
    Gone(f32),
    /// Seconds till it lands.
    Back(f32),
}

/// What a bird of her rails is drawn as, in the world: neither while it is away.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub perched: Option<Mat4>,
    pub flying: Option<Bird>,
}

impl Seen {
    fn flying(bird: Bird) -> Seen {
        Seen {
            perched: None,
            flying: Some(bird),
        }
    }
}

impl Perch {
    /// `nearest` metres to a seat; `sound` while its rail stands, dry and near enough level.
    pub fn step(&self, sitting: Sitting, seconds: f32, nearest: f32, sound: bool) -> Sitting {
        match sitting {
            Sitting::Still if nearest < SHY || !sound => Sitting::Gone(0.0),
            Sitting::Still => Sitting::Still,
            Sitting::Gone(for_) => {
                let for_ = for_ + seconds;
                if for_ > AWAY && nearest > CALM && sound {
                    Sitting::Back(FLIGHT)
                } else {
                    Sitting::Gone(for_)
                }
            }
            Sitting::Back(left) if nearest < SHY || !sound => Sitting::Gone(left),
            Sitting::Back(left) if left <= seconds => Sitting::Still,
            Sitting::Back(left) => Sitting::Back(left - seconds),
        }
    }

    /// `piece` takes her ship space to the world.
    pub fn seen(&self, piece: Mat4, sitting: Sitting, seconds: f32) -> Seen {
        let phase = self.feet.x * 1.7;
        match sitting {
            Sitting::Still => {
                let feet = piece.transform_point3(self.feet);
                // It looks about, a jerk at a time, and stands upright whatever her heel.
                let glance = ((seconds * 0.35 + phase).floor() * 2.4).sin();
                let out = piece.transform_vector3(self.outward);
                let turn = out.x.atan2(out.z) + 0.9 * glance;
                Seen {
                    perched: Some(Mat4::from_scale_rotation_translation(
                        Vec3::splat(SIZE),
                        Quat::from_rotation_y(turn),
                        feet,
                    )),
                    flying: None,
                }
            }
            Sitting::Gone(for_) if for_ < FLIGHT => {
                Seen::flying(self.flown(piece, for_, 1.0, seconds))
            }
            Sitting::Back(left) => Seen::flying(self.flown(piece, left, -1.0, seconds)),
            Sitting::Gone(_) => Seen::default(),
        }
    }

    fn flown(&self, piece: Mat4, for_: f32, toward: f32, seconds: f32) -> Bird {
        const STEP: f32 = 0.06;
        let feet = piece.transform_point3(self.feet) + Vec3::Y * 0.2;
        let out = piece.transform_vector3(self.outward);
        let out = Vec3::new(out.x, 0.0, out.z).normalize_or(Vec3::Z);
        let hand = if self.railing % 2 == 0 { 1.0 } else { -1.0 };
        let along = out.cross(Vec3::Y) * hand;
        let at = |t: f32| {
            let t = t.max(0.0);
            feet + out * (2.2 * t + 0.38 * t * t)
                + along * (0.55 * t * t)
                + Vec3::Y * (1.5 * t + 0.12 * t * t - 0.5 * (1.6 * t).sin())
        };
        let way = (at(for_ + STEP) - at(for_)) * toward;
        let beat = 1.0 - 0.6 * smooth((for_ - 5.0) / 3.0);
        Bird::flying(
            at(for_),
            way,
            along * 2.0,
            beat,
            seconds * TAU * 1.3 * BEATS + self.feet.x,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERCH: Perch = Perch {
        railing: 0,
        feet: Vec3::new(2.0, 3.0, 4.0),
        outward: Vec3::Z,
    };

    #[test]
    fn a_wheeling_gull_cries_now_and_then_from_where_it_flies() {
        let wheel = |phase: f32, over: bool| Wheel {
            middle: Vec3::new(10.0, 20.0, 0.0),
            reach: [30.0, 20.0],
            round: 25.0,
            phase,
            hand: 1.0,
            over,
        };
        let cries = |wheel: &Wheel, step: f32, lift: f32| -> Vec<Vec3> {
            let steps = (600.0 / step) as usize;
            (0..steps)
                .filter_map(|n| wheel.cries(n as f32 * step, (n + 1) as f32 * step, lift))
                .collect()
        };
        let mut all = 0;
        for bird in 0..12 {
            let wheel = wheel(bird as f32 * 0.5, false);
            let fine = cries(&wheel, 1.0 / 60.0, 0.0);
            // Each cry comes once, however the frames fall.
            assert_eq!(fine.len(), cries(&wheel, 0.4, 0.0).len(), "bird {bird}");
            for at in &fine {
                let off = (*at - wheel.middle) / Vec3::new(30.0, 1.0, 20.0);
                assert!(off.x.abs() <= 1.01 && off.z.abs() <= 1.01 && off.y.abs() < 1.5);
            }
            all += fine.len();
        }
        // Twelve birds over ten minutes: one about every five seconds, not a colony's din.
        assert!((60..220).contains(&all), "{all} cries");
        let (level, lifted) = (wheel(1.0, false), wheel(1.0, true));
        let (low, high) = (cries(&level, 0.1, 7.0), cries(&lifted, 0.1, 7.0));
        assert!(!low.is_empty() && low.len() == high.len());
        assert!(
            (high[0].y - low[0].y - 7.0).abs() < 1e-4,
            "over her, it rises with her"
        );
        assert_eq!(level.cries(5.0, 5.0, 0.0), None, "a still frame has none");
    }

    #[test]
    fn a_perched_gull_goes_when_a_seat_comes_near_and_is_back_once_it_is_calm() {
        let mut sitting = PERCH.step(Sitting::Still, 0.1, 20.0, true);
        assert_eq!(sitting, Sitting::Still);
        sitting = PERCH.step(sitting, 0.1, 2.0, true);
        assert_eq!(sitting, Sitting::Gone(0.0));
        for _ in 0..400 {
            sitting = PERCH.step(sitting, 0.1, 5.0, true);
        }
        assert!(matches!(sitting, Sitting::Gone(_)), "a seat is near yet");
        for _ in 0..130 {
            sitting = PERCH.step(sitting, 0.1, 20.0, true);
        }
        assert_eq!(sitting, Sitting::Still);
        assert_eq!(PERCH.step(sitting, 0.1, 20.0, false), Sitting::Gone(0.0));
    }

    #[test]
    fn it_flies_off_from_where_it_sat_outward_and_up() {
        let body = |for_: f32| {
            let seen = PERCH.seen(Mat4::IDENTITY, Sitting::Gone(for_), 1.0);
            seen.flying.expect("in flight").body.w_axis.truncate()
        };
        assert!(body(0.0).distance(PERCH.feet) < 0.3);
        assert!(body(3.0).z > 8.0 && body(3.0).y > 5.0, "{:?}", body(3.0));
        let late = PERCH.seen(Mat4::IDENTITY, Sitting::Gone(FLIGHT + 1.0), 1.0);
        assert_eq!(late, Seen::default());
    }

    #[test]
    fn a_gull_flies_head_first_and_banks_into_its_turn() {
        let wheel = Wheel {
            middle: Vec3::new(0.0, 10.0, 0.0),
            reach: [9.0, 9.0],
            round: 14.0,
            phase: 0.4,
            hand: 1.0,
            over: false,
        };
        for second in 0..28 {
            let seconds = second as f32 * 0.5;
            let bird = wheel.bird(seconds, 0.0);
            let way = wheel.at(seconds + 0.05) - wheel.at(seconds);
            assert!(bird.body.z_axis.truncate().dot(way) > 0.0);
            let inward = wheel.middle - wheel.at(seconds);
            let up = bird.body.y_axis.truncate();
            assert!(up.y > 0.5 && up.dot(inward) > 0.0, "{up:?}");
        }
    }
}
