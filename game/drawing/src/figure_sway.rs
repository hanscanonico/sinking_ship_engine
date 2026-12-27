//! How a figure carries itself over its clips, drawn only: upright as she heels, lean, recoil.

use crate::figure_move::FigureMove;
use crate::figure_spring::{self, Spring};
use crate::maths::{smoothstep, GRAVITY};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Share of the lean that would stand against its speeding up (`atan(a/g)`) it is drawn with.
pub(crate) const LEAN_SHARE: f32 = 0.45;
pub(crate) const MOST_LEAN: f32 = 14.0 * PI / 180.0;

/// Seconds behind the snapshots its velocity is drawn: the larger, the gentler its lean.
pub(crate) const VELOCITY_SECONDS: f32 = 0.35;
pub(crate) const LEAN_SECONDS: f32 = 0.25;

/// Seconds.
pub(crate) const LEAN_STEP: f32 = 1.0 / 120.0;

/// Most it is turned back from square to her deck toward the world's up.
pub(crate) const MOST_UPRIGHT: f32 = 32.0 * PI / 180.0;
/// Share past her tilt it goes, leaning up her slope.
pub(crate) const UPHILL: f32 = 0.1;
pub(crate) const UPRIGHT_SECONDS: f32 = 0.3;

/// The back's throw at a plain shove's knock of `KNOCK` m/s.
pub(crate) const RECOIL: f32 = 18.0 * PI / 180.0;
pub(crate) const KNOCK: f32 = 8.0;
pub(crate) const RECOIL_PEAK: f32 = 0.16;
pub(crate) const HEAD_PEAK: f32 = 0.2;
pub(crate) const HEAD_RECOIL: f32 = 0.7;
pub(crate) const RECOIL_FOR: f32 = 1.0;
/// How far back a back goes as thrown, and at most past that: clip and recoil together.
pub(crate) const BENDS_EASY: f32 = 14.0 * PI / 180.0;
pub(crate) const BENDS_MORE: f32 = 14.0 * PI / 180.0;
/// The same of a head, neck to crown, off upright.
pub(crate) const HEAD_EASY: f32 = 22.0 * PI / 180.0;
pub(crate) const HEAD_MORE: f32 = 18.0 * PI / 180.0;

/// Metres.
pub(crate) const REGARD_RANGE: f32 = 7.0;
pub(crate) const REGARD_ARC: f32 = 110.0 * PI / 180.0;
pub(crate) const HEAD_YAW: f32 = 70.0 * PI / 180.0;
pub(crate) const HEAD_PITCH: f32 = 30.0 * PI / 180.0;
pub(crate) const HEAD_SECONDS: f32 = 0.3;
pub(crate) const REGARD_FOR: f32 = 2.5;

/// A share of its height.
pub(crate) const HEAD_HEIGHT: f32 = 0.92;

pub(crate) const GLANCE: f32 = 16.0 * PI / 180.0;

/// Seconds falling before it flails, and to flail fully.
pub(crate) const FLAIL_AFTER: f32 = 0.4;
pub(crate) const FLAIL_IN: f32 = 0.5;
pub(crate) const FLAIL_HZ: f32 = 1.7;
pub(crate) const FLAIL_SWING: f32 = 50.0 * PI / 180.0;
pub(crate) const FLAIL_RAISE: f32 = 20.0 * PI / 180.0;
pub(crate) const FLAIL_KICK: f32 = 25.0 * PI / 180.0;

/// Turns in its model's space (+Z ahead, +Y up, +X its left); arms and legs left, right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub spine: Quat,
    pub head: Quat,
    pub arms: [Quat; 2],
    pub legs: [Quat; 2],
}

impl Default for Bend {
    fn default() -> Bend {
        Bend {
            spine: Quat::IDENTITY,
            head: Quat::IDENTITY,
            arms: [Quat::IDENTITY; 2],
            legs: [Quat::IDENTITY; 2],
        }
    }
}

/// In the space its feet are given in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    pub up: Vec3,
    pub regard: Option<Vec3>,
    pub hitter: Option<Vec3>,
}

impl Default for Around {
    fn default() -> Around {
        Around {
            up: Vec3::Y,
            regard: None,
            hitter: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Going {
    pub figure_move: FigureMove,
    pub feet: Vec3,
    pub turn: Quat,
    pub stands: Quat,
    pub height: f32,
    /// With the knock a hit-stop holds back.
    pub velocity: Vec3,
    pub hit: Option<Vec3>,
    pub still: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Swayed {
    pub tilt: Quat,
    pub bend: Bend,
}

#[derive(Clone, Debug)]
pub(crate) struct Sway {
    velocity: Spring<Vec3>,
    lean: Spring<Vec3>,
    upright: Spring<f32>,
    look: Spring<Vec2>,
    flail: Spring<f32>,
    knock: Vec3,
    strength: f32,
    since_hit: f32,
    falling: f32,
    clock: f32,
    phase: f32,
    pace: f32,
    settled: bool,
}

impl Sway {
    pub fn new(seed: u32) -> Sway {
        // The golden angle round, so seats one apart look round and flail far out of step.
        let phase = (seed as f32 * 2.399_963).rem_euclid(TAU);
        Sway {
            velocity: Spring::default(),
            lean: Spring::default(),
            upright: Spring::at(1.0),
            look: Spring::default(),
            flail: Spring::default(),
            knock: Vec3::ZERO,
            strength: 0.0,
            since_hit: f32::MAX,
            falling: 0.0,
            clock: 0.0,
            phase,
            pace: 0.85 + 0.3 * ((seed.wrapping_mul(0x9E37_79B9) >> 8) as f32 / (1 << 24) as f32),
            settled: false,
        }
    }

    /// Shown again, it stands as it is then, nothing carried over.
    pub fn reset(&mut self) {
        self.settled = false;
        self.since_hit = f32::MAX;
        self.falling = 0.0;
    }

    pub fn step(&mut self, going: &Going, around: &Around, seconds: f32) -> Swayed {
        let seconds = seconds.max(0.0);
        let up = going.turn * Vec3::Y;
        let across = |v: Vec3| v - (up * v.dot(up));
        let velocity = across(going.velocity);
        let upright = if stands_up(going.figure_move) {
            1.0
        } else {
            0.0
        };
        if !self.settled {
            self.settled = true;
            self.velocity = Spring::at(velocity);
            self.lean = Spring::default();
            self.upright = Spring::at(upright);
            self.flail = Spring::default();
            self.look = Spring::at(Vec2::ZERO);
        }

        self.clock += seconds;

        // Substepped by `LEAN_STEP` so the lean is much the same at 30 frames a second as at 144.
        let leaning = leans(going.figure_move);
        let steps = ((seconds / LEAN_STEP) - 1e-3).ceil().clamp(1.0, 30.0);
        for _ in 0..steps as usize {
            let step = seconds / steps;
            self.velocity
                .step(velocity, figure_spring::omega(VELOCITY_SECONDS), step);
            let wanted = if leaning {
                lean_of(across(self.velocity.rate))
            } else {
                Vec3::ZERO
            };
            self.lean
                .step(wanted, figure_spring::omega(LEAN_SECONDS), step);
        }

        let tip = across(self.lean.value).clamp_length_max(MOST_LEAN);
        let lean = Quat::from_scaled_axis(up.cross(tip));

        self.upright
            .step(upright, figure_spring::omega(UPRIGHT_SECONDS), seconds);
        let righted = upright_turn(up, around.up, self.upright.value.clamp(0.0, 1.0));
        let tilt = righted * lean;

        if let Some(knock) = going.hit {
            let knock = across(knock);
            let length = knock.length();
            if length > 1e-3 {
                self.knock = knock / length;
                self.strength = (length / KNOCK).clamp(0.4, 1.4);
                self.since_hit = 0.0;
            }
        }

        if self.since_hit < f32::MAX {
            self.since_hit += seconds;
        }

        let to_model = (tilt * going.turn * model_turn()).inverse();
        let mut bend = Bend::default();
        if self.since_hit < RECOIL_FOR {
            let away = to_model * self.knock;
            let back = RECOIL * self.strength * pulse(self.since_hit, RECOIL_PEAK);
            let head = back * HEAD_RECOIL * pulse(self.since_hit, HEAD_PEAK);
            bend.spine = tip_toward(away, back);
            bend.head = tip_toward(away, head);
        }

        // At who shoved it, else the shove coming nearest, else ahead of its turn.
        let eyes = going.feet + ((tilt * up) * going.height * HEAD_HEIGHT);
        let hitter = around.hitter.filter(|_| self.since_hit < REGARD_FOR);
        let aim = hitter
            .and_then(|at| aim_at(to_model * (at - eyes)))
            .or_else(|| around.regard.and_then(|at| aim_at(to_model * (at - eyes))));
        let wanted = match aim {
            Some(aim) => aim,
            None => {
                let mut ahead = Vec2::new(yaw_of(going.turn.inverse() * going.stands), 0.0);
                if going.still {
                    let t = self.clock * self.pace;
                    ahead.x += GLANCE
                        * ((0.6 * (t * 0.31 + self.phase).sin())
                            + (0.4 * (t * 0.53 + self.phase * 1.7).sin()));
                    ahead.y += GLANCE * 0.3 * (t * 0.23 + self.phase * 0.7).sin();
                }
                ahead
            }
        };
        let wanted = Vec2::new(
            wanted.x.clamp(-HEAD_YAW, HEAD_YAW),
            wanted.y.clamp(-HEAD_PITCH, HEAD_PITCH),
        );
        self.look
            .step(wanted, figure_spring::omega(HEAD_SECONDS), seconds);
        let look = Vec2::new(
            self.look.value.x.clamp(-HEAD_YAW, HEAD_YAW),
            self.look.value.y.clamp(-HEAD_PITCH, HEAD_PITCH),
        );
        bend.head = Quat::from_rotation_y(look.x) * Quat::from_rotation_x(look.y) * bend.head;

        self.falling = if going.figure_move == FigureMove::Fall {
            self.falling + seconds
        } else {
            0.0
        };
        let flailing = if self.falling > 0.0 {
            smoothstep(0.0, 1.0, (self.falling - FLAIL_AFTER) / FLAIL_IN)
        } else {
            0.0
        };
        self.flail
            .step(flailing, figure_spring::omega(0.15), seconds);
        let flail = self.flail.value.clamp(0.0, 1.0);
        if flail > 1e-3 {
            let round = (self.clock * TAU * FLAIL_HZ * self.pace) + self.phase;
            let swing = |at: f32| Quat::from_rotation_x(FLAIL_SWING * flail * at.sin());
            bend.arms = [
                swing(round) * Quat::from_rotation_z(FLAIL_RAISE * flail),
                swing(round + PI) * Quat::from_rotation_z(-FLAIL_RAISE * flail),
            ];
            let kick = |at: f32| Quat::from_rotation_x(FLAIL_KICK * flail * at.sin());
            bend.legs = [kick(round + PI * 0.5), kick(round + PI * 1.5)];
        }

        Swayed { tilt, bend }
    }
}

fn leans(figure_move: FigureMove) -> bool {
    matches!(
        figure_move,
        FigureMove::Idle
            | FigureMove::Walk
            | FigureMove::Run
            | FigureMove::Land
            | FigureMove::Stagger
            | FigureMove::Windup
            | FigureMove::Shove
            | FigureMove::Brace
    )
}

fn stands_up(figure_move: FigureMove) -> bool {
    !matches!(figure_move, FigureMove::Crawl | FigureMove::Climb)
}

/// The way its top tips times the angle (radians).
pub(crate) fn lean_of(change: Vec3) -> Vec3 {
    let length = change.length();
    if length < 1e-4 {
        return Vec3::ZERO;
    }

    let angle = ((length / GRAVITY).atan() * LEAN_SHARE).min(MOST_LEAN);
    change * (angle / length)
}

pub(crate) fn upright_turn(body_up: Vec3, world_up: Vec3, share: f32) -> Quat {
    let world_up = world_up.normalize_or(Vec3::Y);
    let axis = body_up.cross(world_up);
    let sine = axis.length();
    if sine < 1e-5 || share <= 0.0 {
        return Quat::IDENTITY;
    }

    let tilt = sine.atan2(body_up.dot(world_up));
    let angle = (tilt * (1.0 + UPHILL)).min(MOST_UPRIGHT) * share;
    Quat::from_axis_angle(axis / sine, angle)
}

/// Radians a back (hips to neck, its model's space) is thrown behind it.
pub fn thrown_back(back: Vec3) -> f32 {
    (-back.z).atan2(back.y)
}

/// How far of `thrown` a back bends.
pub fn bends_back(thrown: f32) -> f32 {
    eased_past(thrown, BENDS_EASY, BENDS_MORE)
}

/// How far of `thrown` a head goes back.
pub fn head_goes_back(thrown: f32) -> f32 {
    eased_past(thrown, HEAD_EASY, HEAD_MORE)
}

fn eased_past(thrown: f32, easy: f32, more: f32) -> f32 {
    let over = (thrown - easy).max(0.0);
    thrown.min(easy) + more * (1.0 - (-over / more).exp())
}

fn tip_toward(way: Vec3, angle: f32) -> Quat {
    let axis = Vec3::Y.cross(way);
    let length = axis.length();
    if length < 1e-5 || angle == 0.0 {
        return Quat::IDENTITY;
    }

    Quat::from_axis_angle(axis / length, angle)
}

/// 0 and at rest as it lands, 1 at `peak` seconds, little a few peaks after.
pub(crate) fn pulse(seconds: f32, peak: f32) -> f32 {
    let t = seconds / peak.max(1e-4);
    let eased = t * (1.0 - t).exp();
    eased * eased
}

fn yaw_of(turn: Quat) -> f32 {
    let ahead = turn * Vec3::X;
    (-ahead.z).atan2(ahead.x)
}

/// (yaw, pitch down positive) in its model's space; none behind it or straight up or down.
fn aim_at(way: Vec3) -> Option<Vec2> {
    let flat = Vec2::new(way.x, way.z).length();
    if flat < 0.05 {
        return None;
    }

    let yaw = way.x.atan2(way.z);
    if yaw.abs() > REGARD_ARC {
        return None;
    }

    Some(Vec2::new(yaw, (-way.y).atan2(flat)))
}

/// The nearest place within `REGARD_RANGE` and `REGARD_ARC` of ahead.
pub fn regard(eyes: Vec3, ahead: Vec3, places: impl IntoIterator<Item = Vec3>) -> Option<Vec3> {
    let ahead = Vec2::new(ahead.x, ahead.z).normalize_or_zero();
    let mut nearest = None;
    let mut best = REGARD_RANGE * REGARD_RANGE;
    for place in places {
        let way = place - eyes;
        let far = way.length_squared();
        if far >= best || far < 1e-4 {
            continue;
        }

        let flat = Vec2::new(way.x, way.z).normalize_or_zero();
        if ahead != Vec2::ZERO && flat != Vec2::ZERO && flat.dot(ahead) < REGARD_ARC.cos() {
            continue;
        }

        best = far;
        nearest = Some(place);
    }
    nearest
}

/// The baked figure faces +Z at rest (ADR 0003); a body facing nowhere faces her bow, +X.
pub(crate) fn model_turn() -> Quat {
    Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seat_figure::angle_between;

    fn going(velocity: Vec3) -> Going {
        Going {
            figure_move: FigureMove::Idle,
            feet: Vec3::ZERO,
            turn: Quat::IDENTITY,
            stands: Quat::IDENTITY,
            height: 1.75,
            velocity,
            hit: None,
            still: false,
        }
    }

    fn up_of(swayed: &Swayed) -> Vec3 {
        swayed.tilt * Vec3::Y
    }

    #[test]
    fn a_back_is_thrown_no_further_than_one_bends() {
        let held = |degrees: f32| {
            let back = Quat::from_rotation_x(-degrees.to_radians()) * Vec3::Y;
            bends_back(thrown_back(back)).to_degrees()
        };
        for ahead in [-90.0, -40.0, 0.0, 13.0] {
            assert!((held(ahead) - ahead).abs() < 1e-3, "as thrown: {ahead}");
        }
        let (some, more, most) = (held(37.0), held(55.0), held(90.0));
        assert!(
            14.0 < some && some < more && more < most,
            "further, less and less"
        );
        assert!(most < 28.0, "{most}");
        let head = |degrees: f32| head_goes_back(degrees.to_radians()).to_degrees();
        assert!((head(20.0) - 20.0).abs() < 1e-3, "as thrown");
        assert!(22.0 < head(45.0) && head(45.0) < head(75.0) && head(90.0) < 40.0);
    }

    #[test]
    fn it_leans_into_speeding_up_and_no_further_than_its_most() {
        let mut sway = Sway::new(3);
        let around = Around::default();
        sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        let mut most: f32 = 0.0;
        let mut toward = Vec3::ZERO;
        for _ in 0..30 {
            let swayed = sway.step(&going(Vec3::new(5.0, 0.0, 0.0)), &around, 1.0 / 60.0);
            let up = up_of(&swayed);
            if up.angle_between(Vec3::Y) > most {
                most = up.angle_between(Vec3::Y);
                toward = up;
            }
        }
        assert!(most > 3f32.to_radians(), "a lean: {}", most.to_degrees());
        assert!(toward.x > 0.0, "forward, the way it speeds up: {toward}");

        let mut sway = Sway::new(3);
        sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        for _ in 0..120 {
            let swayed = sway.step(&going(Vec3::new(0.0, 0.0, 40.0)), &around, 1.0 / 60.0);
            assert!(up_of(&swayed).angle_between(Vec3::Y) <= MOST_LEAN + 1e-4);
        }
        let swayed = sway.step(&going(Vec3::new(0.0, 0.0, 40.0)), &around, 1.0 / 60.0);
        assert!(up_of(&swayed).angle_between(Vec3::Y) < 0.5f32.to_radians());
    }

    #[test]
    fn its_lean_is_much_the_same_at_any_frame_rate() {
        let run = |hz: u32| {
            let mut sway = Sway::new(1);
            let around = Around::default();
            sway.step(&going(Vec3::ZERO), &around, 1.0 / hz as f32);
            let mut seen = Vec::new();
            for frame in 0..hz / 2 {
                let swayed = sway.step(&going(Vec3::new(4.0, 0.0, 1.0)), &around, 1.0 / hz as f32);
                if (frame + 1) % (hz / 10) == 0 {
                    seen.push(up_of(&swayed));
                }
            }
            seen
        };
        let (thirty, a_hundred_and_twenty) = (run(30), run(120));
        assert_eq!(thirty.len(), a_hundred_and_twenty.len());
        for (a, b) in thirty.iter().zip(&a_hundred_and_twenty) {
            assert!(a.angle_between(*b) < 0.4f32.to_radians(), "{a} against {b}");
        }
    }

    #[test]
    fn on_a_heeled_deck_it_stands_up_in_the_world_and_leans_up_her_slope() {
        let heel = 20f32.to_radians();
        let world_up = Quat::from_rotation_x(heel) * Vec3::Y;
        let around = Around {
            up: world_up,
            ..Around::default()
        };
        let mut sway = Sway::new(0);
        let swayed = sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        let up = up_of(&swayed);
        let off = up.angle_between(world_up);
        assert!(off < 3f32.to_radians(), "{}° off upright", off.to_degrees());
        assert!(
            up.angle_between(Vec3::Y) > heel,
            "a little past upright, up her slope"
        );

        let world_up = Quat::from_rotation_x(50f32.to_radians()) * Vec3::Y;
        let turn = upright_turn(Vec3::Y, world_up, 1.0);
        assert!(((turn * Vec3::Y).angle_between(Vec3::Y) - MOST_UPRIGHT).abs() < 1e-4);

        let mut sway = Sway::new(0);
        let mut crawl = going(Vec3::ZERO);
        crawl.figure_move = FigureMove::Crawl;
        let swayed = sway.step(&crawl, &around, 1.0 / 60.0);
        assert!(up_of(&swayed).angle_between(Vec3::Y) < 1e-4);
    }

    #[test]
    fn a_shove_throws_its_back_the_way_it_goes_and_dies_away() {
        let mut sway = Sway::new(5);
        let around = Around::default();
        sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        // Toward her starboard, +Z: facing her bow, that is to its right, its model's -X.
        let mut hit = going(Vec3::ZERO);
        hit.hit = Some(Vec3::new(0.0, 0.0, KNOCK));
        let mut swayed = sway.step(&hit, &around, 1.0 / 60.0);
        for _ in 0..4 {
            swayed = sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        }
        let top = swayed.bend.spine * Vec3::Y;
        assert!(top.x < -0.2, "its back thrown to its right: {top}");
        assert!(swayed.bend.spine.angle_between(Quat::IDENTITY) <= RECOIL * 1.4 + 1e-4);
        for _ in 0..70 {
            swayed = sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        }
        assert_eq!(swayed.bend.spine, Quat::IDENTITY, "gone in a second");
    }

    #[test]
    fn its_head_turns_toward_a_shove_coming_within_its_reach() {
        let mut sway = Sway::new(2);
        // Off its left, ahead (+X her bow, its left her port, -Z).
        let around = Around {
            regard: Some(Vec3::new(2.0, 1.6, -2.0)),
            ..Around::default()
        };
        let mut swayed = sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        for _ in 0..60 {
            swayed = sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        }
        let ahead = swayed.bend.head * Vec3::Z;
        assert!(ahead.x > 0.5, "looking to its left: {ahead}");
        let turned = angle_between(swayed.bend.head, Quat::IDENTITY);
        assert!(turned <= HEAD_YAW.to_degrees() + 1.0, "{turned}°");

        assert!(aim_at(Vec3::new(0.1, 0.0, -1.0)).is_none());
        let places = [
            Vec3::new(5.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.5),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(20.0, 0.0, 0.0),
        ];
        assert_eq!(
            regard(Vec3::ZERO, Vec3::X, places),
            Some(Vec3::new(2.0, 0.0, 0.5))
        );
        assert_eq!(
            regard(Vec3::ZERO, Vec3::X, [Vec3::new(9.0, 0.0, 0.0)]),
            None
        );
    }

    #[test]
    fn a_body_falling_a_while_flails_and_one_standing_does_not() {
        let mut sway = Sway::new(7);
        let around = Around::default();
        let swayed = sway.step(&going(Vec3::ZERO), &around, 1.0 / 60.0);
        assert_eq!(swayed.bend.arms, [Quat::IDENTITY; 2]);
        let mut fall = going(Vec3::new(0.0, -5.0, 0.0));
        fall.figure_move = FigureMove::Fall;
        let mut swayed = sway.step(&fall, &around, 0.2);
        assert_eq!(
            swayed.bend.arms,
            [Quat::IDENTITY; 2],
            "a hop's fall is no flail"
        );
        let mut swung: f32 = 0.0;
        for _ in 0..60 {
            swayed = sway.step(&fall, &around, 1.0 / 60.0);
            swung = swung.max(angle_between(swayed.bend.arms[0], Quat::IDENTITY));
        }
        assert!(swung > 30.0, "its arms go round: {swung}°");
        assert_ne!(swayed.bend.legs, [Quat::IDENTITY; 2]);
    }

    #[test]
    fn it_sways_the_same_every_time() {
        let run = || {
            let mut sway = Sway::new(11);
            let around = Around {
                up: Quat::from_rotation_z(0.2) * Vec3::Y,
                regard: Some(Vec3::new(3.0, 1.0, 1.0)),
                hitter: None,
            };
            (0..90)
                .map(|frame| {
                    let mut g = going(Vec3::new((frame as f32 * 0.1).sin() * 4.0, 0.0, 1.0));
                    g.still = frame > 60;
                    g.hit = (frame == 30).then_some(Vec3::new(-6.0, 0.0, 2.0));
                    sway.step(&g, &around, 0.013 + (frame % 3) as f32 * 0.002)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}
