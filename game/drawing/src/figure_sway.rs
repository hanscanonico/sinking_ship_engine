//! How a figure carries itself over what its clips do — drawn only, nothing of it fed back
//! (D5), and nothing of it from Unity's, which stood each figure as its clips had it:
//!
//! - It stands up in the world, not square to her deck: as she heels and trims, a body on her
//!   deck is turned back toward the world's up (a little past it, leaning up the slope), as far
//!   as `MOST_UPRIGHT`; past that the rest of her tilt is its own. A crawler or a climber keeps
//!   to what it is on.
//! - It leans into its speeding up and slowing down and into its turns (the same thing: its
//!   velocity's change), as far as `MOST_LEAN`: its velocity across its frame drawn after the
//!   snapshots' by a critically damped spring (`figure_spring`), whose rate is the change.
//! - A shove landing on it throws its back and then its head the way the shove goes, and dies
//!   away within a second; a body falling a while windmills its arms and kicks.
//! - Its head turns, within a neck's reach, toward who shoved it last for a while after, else
//!   the nearest shove coming within reach of it (`regard`), else ahead of a turn the body is
//!   still making; and on a body standing about, it looks round now and then, each seat by its
//!   own seed.
//!
//! Each frame the figure's root is turned about a pivot (`Swayed::tilt`: about its feet, or its
//! collar afloat) and its pose bent (`Bend`), in its model's own space, by the client after its
//! clips are blended. Everything goes by the seconds given and the snapshots, nothing else.

use crate::figure_move::FigureMove;
use crate::figure_spring::{self, Spring};
use crate::maths::{smoothstep, GRAVITY};
use crate::seat_figure::model_turn;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// The share of the lean a body speeding up so would need to stand against it (`atan(a/g)`)
/// it is drawn with, and the most it leans, radians.
pub(crate) const LEAN_SHARE: f32 = 0.45;
pub(crate) const MOST_LEAN: f32 = 14.0 * PI / 180.0;

/// Seconds its velocity is drawn after the snapshots' in (the larger, the gentler its lean),
/// and its lean after its velocity's change.
pub(crate) const VELOCITY_SECONDS: f32 = 0.35;
pub(crate) const LEAN_SECONDS: f32 = 0.25;

/// The longest step its lean is drawn on in, seconds.
pub(crate) const LEAN_STEP: f32 = 1.0 / 120.0;

/// The most a body is turned back from square to her deck toward the world's up, radians; a
/// share further than her tilt it goes, leaning up her slope; and the seconds it takes to stand
/// up from a crawl or a climb.
pub(crate) const MOST_UPRIGHT: f32 = 32.0 * PI / 180.0;
pub(crate) const UPHILL: f32 = 0.1;
pub(crate) const UPRIGHT_SECONDS: f32 = 0.3;

/// How far a shove throws its back at the most (radians, a plain shove's knock `KNOCK` m/s
/// throwing it once), how soon after it lands the back is furthest and the head after it, how
/// far the head is thrown of the back's, and how long the whole is drawn for.
pub(crate) const RECOIL: f32 = 18.0 * PI / 180.0;
pub(crate) const KNOCK: f32 = 8.0;
pub(crate) const RECOIL_PEAK: f32 = 0.08;
pub(crate) const HEAD_PEAK: f32 = 0.13;
pub(crate) const HEAD_RECOIL: f32 = 0.7;
pub(crate) const RECOIL_FOR: f32 = 1.0;

/// How far off a shove coming is looked at, metres; how far round from ahead a head turns to
/// look (radians), and how far it turns and nods doing so; its seconds to turn; how long after
/// a shove it looks at who shoved it.
pub(crate) const REGARD_RANGE: f32 = 7.0;
pub(crate) const REGARD_ARC: f32 = 110.0 * PI / 180.0;
pub(crate) const HEAD_YAW: f32 = 70.0 * PI / 180.0;
pub(crate) const HEAD_PITCH: f32 = 30.0 * PI / 180.0;
pub(crate) const HEAD_SECONDS: f32 = 0.3;
pub(crate) const REGARD_FOR: f32 = 2.5;

/// Where its eyes are, a share of its height up it.
pub(crate) const HEAD_HEIGHT: f32 = 0.92;

/// How far a body standing about looks round, radians.
pub(crate) const GLANCE: f32 = 16.0 * PI / 180.0;

/// Seconds a body falls before it flails and before it flails fully; strokes a second its arms
/// go round; how far they swing, how far out, and how far its legs kick, radians.
pub(crate) const FLAIL_AFTER: f32 = 0.4;
pub(crate) const FLAIL_IN: f32 = 0.5;
pub(crate) const FLAIL_HZ: f32 = 1.7;
pub(crate) const FLAIL_SWING: f32 = 50.0 * PI / 180.0;
pub(crate) const FLAIL_RAISE: f32 = 20.0 * PI / 180.0;
pub(crate) const FLAIL_KICK: f32 = 25.0 * PI / 180.0;

/// What a figure's pose is bent by over its clips, each a turn in its model's own space (+Z
/// ahead, +Y up, +X its left) about the bone it bends at: its back's (spread over its spine,
/// parents first), its head's (its neck and its head), its upper arms' and its thighs' (left,
/// right). None is the identity.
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

/// What is round a figure this frame, in the space its feet are given in: the world's up
/// there, the shove coming nearest it (`regard`), and where who shoved it last stands, if any.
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

/// A figure as its sway is stepped: in what move, its feet, the turn it stands at
/// (`SeatFigure::turn`) and the one it is told to (`stands`), its height, its velocity (the
/// knock a hit-stop holds back, while it holds), a shove's knock landing on it this frame, and
/// whether it stands about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Going {
    pub figure_move: FigureMove,
    pub feet: Vec3,
    pub turn: Quat,
    pub stands: Quat,
    pub height: f32,
    pub velocity: Vec3,
    pub hit: Option<Vec3>,
    pub still: bool,
}

/// A frame's sway: the turn its root is put through about its pivot, and its pose's bend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Swayed {
    pub tilt: Quat,
    pub bend: Bend,
}

/// One figure's sway, between frames.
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
    /// A figure's sway, its own by a seed (its seat).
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

    /// Not drawn: shown again, it stands as it is then, nothing carried over.
    pub fn reset(&mut self) {
        self.settled = false;
        self.since_hit = f32::MAX;
        self.falling = 0.0;
    }

    /// On a frame: how its root is turned and its pose bent.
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

        // Its lean: into its velocity's change, eased in and out. The lean is drawn after a
        // change that moves within the frame, so it is stepped in steps no longer than
        // `LEAN_STEP` whatever the frame's: much the same at 30 frames a second as at 144.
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

        // Stood up in the world.
        self.upright
            .step(upright, figure_spring::omega(UPRIGHT_SECONDS), seconds);
        let righted = upright_turn(up, around.up, self.upright.value.clamp(0.0, 1.0));
        let tilt = righted * lean;

        // A shove landing.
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

        // Its head: at who shoved it, else the shove coming nearest, else ahead of its turn.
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

        // Falling a while, it flails.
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

/// Whether a body in a move leans into its going: on its feet, not aloft, afloat or crawling.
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

/// Whether a body in a move stands up in the world: all but one on what it crawls or climbs.
fn stands_up(figure_move: FigureMove) -> bool {
    !matches!(figure_move, FigureMove::Crawl | FigureMove::Climb)
}

/// The lean into a velocity's change, as the way its top tips times the angle (radians).
pub(crate) fn lean_of(change: Vec3) -> Vec3 {
    let length = change.length();
    if length < 1e-4 {
        return Vec3::ZERO;
    }

    let angle = ((length / GRAVITY).atan() * LEAN_SHARE).min(MOST_LEAN);
    change * (angle / length)
}

/// The turn that brings a body's up toward the world's, a share of the way that it goes.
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

/// The turn tipping a model's up toward a way across it, so far.
fn tip_toward(way: Vec3, angle: f32) -> Quat {
    let axis = Vec3::Y.cross(way);
    let length = axis.length();
    if length < 1e-5 || angle == 0.0 {
        return Quat::IDENTITY;
    }

    Quat::from_axis_angle(axis / length, angle)
}

/// A knock's rise and fall: nothing as it lands, all of it `peak` seconds on, little a few
/// peaks after.
pub(crate) fn pulse(seconds: f32, peak: f32) -> f32 {
    let t = seconds / peak.max(1e-4);
    t * (1.0 - t).exp()
}

/// How far a turn goes round its up (+Y), radians, the long way never.
fn yaw_of(turn: Quat) -> f32 {
    let ahead = turn * Vec3::X;
    (-ahead.z).atan2(ahead.x)
}

/// The head's turn round (yaw, about its model's up) and nod (pitch, down positive) toward a
/// way in its model's space; none for a way behind it, or straight up or down.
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

/// The nearest of some places within `REGARD_RANGE` of a head and round from the way it faces
/// no further than `REGARD_ARC`: what it looks at, of shoves coming.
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

    /// Its up once swayed: where its root's +Y goes.
    fn up_of(swayed: &Swayed) -> Vec3 {
        swayed.tilt * Vec3::Y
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

        // A knock of 40 m/s at once leans it no further than its most, and it stands again.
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
        // Her deck heeled 20° to starboard: the world's up, in her space, leans to port.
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

        // Lolling at 50°, it is righted as far as it goes and no further.
        let world_up = Quat::from_rotation_x(50f32.to_radians()) * Vec3::Y;
        let turn = upright_turn(Vec3::Y, world_up, 1.0);
        assert!(((turn * Vec3::Y).angle_between(Vec3::Y) - MOST_UPRIGHT).abs() < 1e-4);

        // A crawler keeps to her deck.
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
        // Knocked toward her starboard, +Z: facing her bow, that is to its right, its model's -X.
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
        // A shove winding up off its left, ahead (+X her bow, its left her port, -Z).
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

        // One behind it is not looked round at; and the nearest of several within reach is.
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
