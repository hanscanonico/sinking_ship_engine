//! Your own arms in first person: hung from the eyes, headless (NO_HEAD), casting no shadow.

use crate::arm_life::{self, ArmLife};
use crate::arm_move::ArmMove;
use crate::arm_pose::{mirror, ArmPose};
use crate::arm_poses;
use crate::charge_look;
use crate::eye::EYE_HEIGHT;
use crate::figure_moves;
use crate::seat_charge::{Charging, SeatCharge};
use crate::stride::Stride;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use sim::brawl_rules::BrawlRules;
use sim::snapshot_field::{field, Snapshot};

/// `eye`: world axes as columns (right, up, forward).
#[derive(Clone, Copy, Debug)]
pub struct ArmsView {
    pub inside: bool,
    pub over_water: f32,
    pub eye: Mat3,
}

/// What a seat walks at: the way it faces the seat, in the world, and metres to it from the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub toward: Vec3,
    pub away: f32,
}

/// How squarely (a cosine) a wall must be ahead of the eye for hands to meet it.
const SQUARELY: f32 = 0.6;

impl Wall {
    /// The way it faces the eye, on the level: x right, y ahead. None beside or behind it.
    fn ahead(&self, eye: Mat3) -> Option<Vec2> {
        let level = (eye.z_axis * eye.y_axis.y) - (eye.y_axis * eye.z_axis.y);
        let toward = Vec2::new(self.toward.dot(eye.x_axis), self.toward.dot(level));
        let toward = toward.try_normalize()?;
        (toward.y < -SQUARELY).then_some(toward)
    }
}

/// The lifebuoy a seat holds: its middle from the eye, its up and its facing, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldRing {
    pub middle: Vec3,
    pub up: Vec3,
    pub facing: Vec3,
}

/// Seconds the hands take to stop trailing the eye once on a ring, which does not trail it.
const HOLD_TIME: f32 = 0.08;

/// Seconds a shove's hands take to go after a chest that moves.
const FOLLOW_TIME: f32 = 0.08;

/// A head's scale: none drawn.
pub const NO_HEAD: f32 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmsFrame {
    pub seat: i32,
    pub arm_move: ArmMove,

    /// In the holder's space (the eye's axes, unsquashed).
    pub pose: ArmPose,

    /// In the eye's axes: trailing the eye, scaled by the squash.
    pub holder: Mat4,
    pub squash: f32,

    /// Elbow targets in the holder's space: left, right.
    pub hints: [Vec3; 2],

    /// The arms go on her indoor layers and keep the sea off.
    pub inside: bool,
}

pub fn hint(left: bool, wrist: Vec3) -> Vec3 {
    let bend = if left {
        arm_poses::LEFT_ELBOW
    } else {
        mirror(arm_poses::LEFT_ELBOW)
    };
    arm_poses::shoulder(left).lerp(wrist, 0.5) + (bend.normalize() * 0.3)
}

#[derive(Clone, Debug)]
pub struct FirstPersonArms {
    rules: Option<BrawlRules>,
    charge: SeatCharge,
    squash: f32,
    lowered: f32,
    shown: ArmPose,
    posed: bool,
    stroke: f32,
    stride: Stride,
    breathing: f32,
    life: ArmLife,
    moving: ArmMove,
    from: ArmPose,
    since: f32,
    deck_up: Vec3,
    wall: Option<Wall>,
    edge: Option<f32>,
    ring: Option<HeldRing>,
    chest: Option<Vec3>,
    /// In the eye's axes: the chest this shove went to, kept once it has flown out of reach.
    struck: Option<Vec3>,
    /// Share of the way to hands that go with the ring they hold.
    holding: f32,
    eye_was: Mat3,
    eye_seen: bool,
    shown_now: bool,
    holder: Mat4,
}

impl FirstPersonArms {
    pub fn new(rules: Option<BrawlRules>) -> FirstPersonArms {
        FirstPersonArms {
            rules,
            charge: SeatCharge::new(true, 0),
            squash: arm_poses::SQUASH,
            lowered: 0.0,
            shown: arm_poses::pose(ArmMove::AtRest, 0.0),
            posed: false,
            stroke: 0.0,
            stride: Stride::default(),
            breathing: 0.0,
            life: ArmLife::new(0),
            moving: ArmMove::AtRest,
            from: arm_poses::pose(ArmMove::AtRest, 0.0),
            since: 0.0,
            deck_up: Vec3::Y,
            wall: None,
            edge: None,
            ring: None,
            chest: None,
            struck: None,
            holding: 0.0,
            eye_was: Mat3::IDENTITY,
            eye_seen: false,
            shown_now: false,
            holder: Mat4::IDENTITY,
        }
    }

    /// In the holder's space.
    pub fn charge(&self) -> &SeatCharge {
        &self.charge
    }

    pub fn shown(&self) -> bool {
        self.shown_now
    }

    pub fn hide(&mut self) {
        self.charge.hide();
        self.shown_now = false;
        self.posed = false;
        self.eye_seen = false;
    }

    /// World up of her deck under the seat: the arms heave with it as she heels.
    pub fn feel_deck(&mut self, up: Vec3) {
        self.deck_up = up;
    }

    /// The wall it walks at, if any: hands at rest come up onto it.
    pub fn feel_wall(&mut self, wall: Option<Wall>) {
        self.wall = wall;
    }

    /// Climbing over an edge and by no ladder: metres it stands over the floor climbed to.
    pub fn feel_edge(&mut self, edge: Option<f32>) {
        self.edge = edge;
    }

    /// The lifebuoy it holds, if any: its hands stay on it whatever else they would do but strike.
    pub fn feel_ring(&mut self, ring: Option<HeldRing>) {
        self.ring = ring;
    }

    /// From the eye, in the world, the chest a shove would land on, if any: its hands go to it.
    pub fn feel_chest(&mut self, chest: Option<Vec3>) {
        self.chest = chest;
    }

    /// `alpha` of the way from `then` to `now`; `seconds` since the last frame.
    pub fn show(
        &mut self,
        seat: i32,
        then: &Snapshot,
        now: &Snapshot,
        alpha: f32,
        seconds: f32,
        view: ArmsView,
    ) -> ArmsFrame {
        let ArmsView {
            inside,
            over_water,
            eye,
        } = view;
        let velocity = field(then, "vel")
            .as_vec3()
            .lerp(field(now, "vel").as_vec3(), alpha as f64);
        let speed = ((velocity.x * velocity.x) + (velocity.z * velocity.z)).sqrt() as f32;
        let pitch = Vec2::new(eye.y_axis.y, eye.z_axis.y);
        let wall = self
            .wall
            .and_then(|wall| Some((wall.ahead(eye)?, wall.away)));
        let arm_move = match (arm_poses::of(now), wall) {
            (ArmMove::AtRest | ArmMove::Swim | ArmMove::Spread | ArmMove::Stagger, _)
                if self.ring.is_some() =>
            {
                ArmMove::Carry
            }
            (ArmMove::AtRest | ArmMove::Swim, Some(_)) => ArmMove::Press,
            (arm_move, _) => arm_move,
        };
        let stroke = if speed >= figure_moves::SWIM_FROM as f32 {
            arm_poses::STROKE_SECONDS
        } else {
            arm_poses::TREAD_SECONDS
        };
        self.stroke = if arm_move == ArmMove::Swim {
            crate::seat_figure::repeat(self.stroke + (seconds / stroke), 1.0)
        } else {
            0.0
        };

        let pace = if arm_poses::walks(arm_move) {
            arm_poses::pace(speed)
        } else {
            0.0
        };
        self.stride.step(pace, self.posed, seconds);
        self.breathing =
            crate::seat_figure::repeat(self.breathing + seconds, arm_poses::BREATH_SECONDS);
        if !self.posed || self.life.seat() != seat {
            self.life = ArmLife::new(seat);
        }
        self.life.feel(then, now);
        let mut wanted = arm_poses::pose(arm_move, self.stroke);
        if arm_move == ArmMove::AtRest {
            wanted = arm_poses::swung(&wanted, self.stride.at, self.stride.pace);
        }
        if arm_move == ArmMove::Climb && field(now, "climb").as_i32() > 0 {
            let feet = [then, now].map(|entry| field(entry, "pos").as_vec3().y);
            let feet = feet[0] + ((feet[1] - feet[0]) * alpha as f64);
            let top = (field(now, "climb_to").as_vec3().y - feet) as f32 - EYE_HEIGHT;
            wanted = match self.edge {
                Some(over) => arm_poses::mounting(top + over, pitch),
                None => arm_poses::climbing(top, pitch),
            };
        }
        if let (ArmMove::Press, Some((toward, away))) = (arm_move, wall) {
            wanted = arm_poses::pressing(toward, away, pitch);
        }
        if let (ArmMove::Carry, Some(ring)) = (arm_move, self.ring) {
            let to_eye = eye.transpose();
            wanted =
                arm_poses::carrying(to_eye * ring.middle, to_eye * ring.up, to_eye * ring.facing);
        }
        self.struck = match (arm_move, self.struck, self.chest) {
            (ArmMove::Shove, Some(was), Some(chest)) => {
                let left = (-seconds.max(0.0) / FOLLOW_TIME).exp();
                Some(eye.transpose() * chest + (was - eye.transpose() * chest) * left)
            }
            (ArmMove::Shove, None, Some(chest)) => Some(eye.transpose() * chest),
            (ArmMove::Shove, was, None) => was,
            _ => None,
        };
        if let Some(chest) = self.struck {
            wanted = arm_poses::landing(chest);
        }
        let holds = if arm_move == ArmMove::Carry { 1.0 } else { 0.0 };
        self.holding = if self.posed {
            holds + ((self.holding - holds) * (-seconds.max(0.0) / HOLD_TIME).exp())
        } else {
            holds
        };
        if matches!(arm_move, ArmMove::AtRest | ArmMove::Brace) {
            let [left, right] = self.life.drifted(self.stride.pace);
            wanted = wanted.swung(left, right);
        }

        if !self.posed {
            self.life.settle(eye.inverse() * self.deck_up);
        }
        self.ride(seconds, eye);
        let easing = 1.0 - (-seconds / arm_poses::blend(arm_move)).exp();
        let size = arm_poses::size_of(arm_move, inside, over_water);
        let lowered = arm_poses::short_of(arm_move, inside, over_water, size);
        if self.posed {
            if arm_move != self.moving {
                self.moving = arm_move;
                self.from = self.shown;
                self.since = 0.0;
            }
            self.since += seconds.max(0.0);
            let (ease, length) = arm_life::coming(arm_move);
            self.shown = if self.since < length {
                ArmPose::toward(&self.from, &wanted, ease.at(self.since / length))
            } else {
                wanted
            };
            self.squash += (size - self.squash) * easing.clamp(0.0, 1.0);
            self.lowered += (lowered - self.lowered) * easing.clamp(0.0, 1.0);
        } else {
            self.moving = arm_move;
            self.since = f32::INFINITY;
            self.shown = wanted;
            self.squash = size;
            self.lowered = lowered;
        }

        self.posed = true;
        let charge = field(now, "charge").as_i32();
        let fill = match &self.rules {
            Some(rules) => charge_look::filled(now, rules),
            None if charge > 0 => 1.0,
            None => 0.0,
        };
        let fists = [self.shown.left_hand, self.shown.right_hand];
        self.charge.show(
            Charging {
                action: charge_look::action(now),
                charge,
                fill,
                moving: 0.0,
            },
            seconds,
            &fists,
            None,
        );
        self.frame(seat, arm_move, inside)
    }

    fn ride(&mut self, seconds: f32, eye: Mat3) {
        // In the eye's own axes: a turn whatever their handedness.
        let turned = if self.eye_seen && seconds > 0.0 {
            Quat::from_mat3(&(eye.inverse() * self.eye_was)).normalize()
        } else {
            Quat::IDENTITY
        };
        self.life
            .advance(seconds, turned, eye.inverse() * self.deck_up);

        self.eye_was = eye;
        self.eye_seen = true;
        let (offset, roll) = arm_poses::ride(self.stride.at, self.stride.pace, self.breathing);
        let turn = self.life.turn() * Quat::from_rotation_z((roll + self.life.roll()).to_radians());
        self.holder = Mat4::from_rotation_translation(
            turn.slerp(Quat::IDENTITY, self.holding),
            (offset + self.life.offset()) * (1.0 - self.holding),
        );
    }

    fn frame(&mut self, seat: i32, arm_move: ArmMove, inside: bool) -> ArmsFrame {
        self.shown_now = true;
        let (_, turn, offset) = self.holder.to_scale_rotation_translation();
        ArmsFrame {
            seat,
            arm_move,
            pose: self.shown,
            holder: Mat4::from_scale_rotation_translation(
                Vec3::splat(self.squash),
                turn,
                offset - Vec3::Y * self.lowered,
            ),
            squash: self.squash,
            hints: [
                hint(true, self.shown.left_hand),
                hint(false, self.shown.right_hand),
            ],
            inside,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::player_state::PlayerAction;
    use sim::player_state::PlayerState;

    fn angle(turn: Quat) -> f32 {
        crate::seat_figure::angle_between(turn, Quat::IDENTITY)
    }

    #[test]
    fn the_arms_trail_the_eye_as_it_turns_and_settle_under_it() {
        let entry = PlayerState::new(0).to_dict();
        let mut arms = FirstPersonArms::new(None);
        let eye = |degrees: f32| Mat3::from_rotation_y(degrees.to_radians());
        arms.show(
            0,
            &entry,
            &entry,
            1.0,
            1.0 / 60.0,
            ArmsView {
                inside: false,
                over_water: 0.0,
                eye: eye(70.0),
            },
        );
        let frame = arms.show(
            0,
            &entry,
            &entry,
            1.0,
            1.0 / 60.0,
            ArmsView {
                inside: false,
                over_water: 0.0,
                eye: eye(100.0),
            },
        );
        let (_, turn, _) = frame.holder.to_scale_rotation_translation();
        let trailing = angle(turn);
        assert!(trailing > 1.0, "the arms keep up with a turn at once");
        assert!(
            trailing <= arm_life::MOST_LAG + 0.01,
            "the arms are left behind a turn"
        );
        let (axis, by) = turn.to_axis_angle();
        assert!(
            axis.y * by < 0.0,
            "behind the turn: back toward where the eye was"
        );
        let mut frame = frame;
        for _ in 0..60 {
            frame = arms.show(
                0,
                &entry,
                &entry,
                1.0,
                1.0 / 60.0,
                ArmsView {
                    inside: false,
                    over_water: 0.0,
                    eye: eye(100.0),
                },
            );
        }

        let (_, turn, _) = frame.holder.to_scale_rotation_translation();
        assert!(angle(turn) < 0.5, "the arms settle under the eye");
    }

    #[test]
    fn a_shoves_hands_go_to_the_chest_it_lands_on_and_stay_there_once_it_is_gone() {
        let shove = {
            let mut seat = PlayerState::new(0);
            seat.action = PlayerAction::Active;
            seat.to_dict()
        };
        let rest = PlayerState::new(0).to_dict();
        let step = |arms: &mut FirstPersonArms, entry: &Snapshot, chest: Option<Vec3>| {
            arms.feel_chest(chest);
            let view = ArmsView {
                inside: false,
                over_water: 0.0,
                eye: Mat3::from_rotation_y(0.5),
            };
            arms.show(0, entry, entry, 1.0, 1.0 / 60.0, view)
        };
        let middle = |frame: &ArmsFrame| {
            let palms = frame.pose.left_hand + frame.pose.right_hand;
            palms * 0.5 + Vec3::Y * 0.09
        };
        let thrown = arm_poses::pose(ArmMove::Shove, 0.0);
        for seen in [Vec3::new(-0.25, -0.35, 0.9), Vec3::new(0.1, -0.4, 0.8)] {
            let chest = Mat3::from_rotation_y(0.5) * seen;
            let mut arms = FirstPersonArms::new(None);
            step(&mut arms, &rest, Some(chest));
            for _ in 0..12 {
                step(&mut arms, &shove, Some(chest));
            }
            for _ in 0..6 {
                let frame = step(&mut arms, &shove, None);
                let off = middle(&frame).normalize().dot(seen.normalize());
                assert!(off > 0.995, "{seen}: hands at {}", middle(&frame));
            }
            for _ in 0..40 {
                step(&mut arms, &rest, None);
            }
            let mut frame = step(&mut arms, &shove, None);
            for _ in 0..30 {
                frame = step(&mut arms, &shove, None);
            }
            assert_eq!(frame.pose, thrown, "at nobody it is thrown straight ahead");
        }
    }

    #[test]
    fn a_shove_strikes_past_its_reach_and_settles_back_on_it() {
        let rest = PlayerState::new(0).to_dict();
        let mut seat = PlayerState::new(0);
        seat.action = PlayerAction::Active;
        let shove = seat.to_dict();
        let mut arms = FirstPersonArms::new(None);
        let step = 1.0 / 120.0;
        let mut frame = arms.show(
            0,
            &rest,
            &rest,
            1.0,
            step,
            ArmsView {
                inside: false,
                over_water: 0.0,
                eye: Mat3::IDENTITY,
            },
        );
        for _ in 0..120 {
            frame = arms.show(
                0,
                &rest,
                &rest,
                1.0,
                step,
                ArmsView {
                    inside: false,
                    over_water: 0.0,
                    eye: Mat3::IDENTITY,
                },
            );
        }
        let from = frame.pose.left_hand.z;
        let reach = arm_poses::pose(ArmMove::Shove, 0.0).left_hand.z;
        let mut ahead = Vec::new();
        for _ in 0..60 {
            frame = arms.show(
                0,
                &shove,
                &shove,
                1.0,
                step,
                ArmsView {
                    inside: false,
                    over_water: 0.0,
                    eye: Mat3::IDENTITY,
                },
            );
            ahead.push((frame.pose.left_hand.z - from) / (reach - from));
        }
        let most = ahead.iter().copied().fold(0.0, f32::max);
        assert!(most > 1.04 && most < 1.15, "past its reach by {most}");
        assert!(
            (ahead.last().unwrap() - 1.0).abs() < 1e-3,
            "settled on it: {}",
            ahead.last().unwrap()
        );
        // Not at an even pace: most of the way in the first fifth of its time.
        let fifth = (arm_life::coming(ArmMove::Shove).1 * 0.2 / step) as usize;
        assert!(ahead[fifth] > 0.4, "{ahead:?}");
    }

    #[test]
    fn the_fists_at_rest_are_not_each_others_mirror() {
        let rest = arm_poses::pose(ArmMove::AtRest, 0.0);
        assert!((mirror(rest.left_hand) - rest.right_hand).length() > 0.01);
        assert!(mirror(rest.left_palm).dot(rest.right_palm) < 0.999);
        assert_ne!(rest.left_fist, rest.right_fist);
        assert!(
            rest.left_fist >= 0.95 && rest.right_fist >= 0.95,
            "closed tight"
        );

        // And at rest each hand drifts on its own clock.
        let entry = PlayerState::new(4).to_dict();
        let mut arms = FirstPersonArms::new(None);
        let first = arms.show(
            4,
            &entry,
            &entry,
            1.0,
            0.0,
            ArmsView {
                inside: false,
                over_water: 0.0,
                eye: Mat3::IDENTITY,
            },
        );
        let mut moved: [f32; 2] = [0.0; 2];
        let mut apart: f32 = 0.0;
        for _ in 0..240 {
            let frame = arms.show(
                4,
                &entry,
                &entry,
                1.0,
                1.0 / 60.0,
                ArmsView {
                    inside: false,
                    over_water: 0.0,
                    eye: Mat3::IDENTITY,
                },
            );
            let left = frame.pose.left_hand - first.pose.left_hand;
            let right = frame.pose.right_hand - first.pose.right_hand;
            moved[0] = moved[0].max(left.length());
            moved[1] = moved[1].max(right.length());
            apart = apart.max((left - mirror(right)).length());
        }
        assert!(moved.iter().all(|&m| m > 0.002 && m < 0.012), "{moved:?}");
        assert!(apart > 0.002, "the two in step");
    }

    #[test]
    fn the_arms_ride_alike_at_any_frame_rate() {
        // Landing on a listing deck as the eye turns: frames of a 30th and of a 120th.
        let mut seat = PlayerState::new(2);
        seat.body = sim::player_state::PlayerBody::Airborne;
        seat.vel = sim::vec3::Vec3::new(0.0, -6.0, 0.0);
        let falling = seat.to_dict();
        seat.body = sim::player_state::PlayerBody::Grounded;
        seat.vel = sim::vec3::Vec3::ZERO;
        let landed = seat.to_dict();
        let run = |frames: usize| {
            let mut arms = FirstPersonArms::new(None);
            arms.feel_deck(Vec3::new(0.1, 1.0, 0.0));
            arms.show(
                2,
                &falling,
                &falling,
                1.0,
                0.0,
                ArmsView {
                    inside: false,
                    over_water: 0.0,
                    eye: Mat3::IDENTITY,
                },
            );
            arms.feel_deck(Vec3::new(0.25, 1.0, 0.0));
            let mut seen = Vec::new();
            let mut eye = 0.0f32;
            for frame in 1..=frames * 12 {
                // The eye turns 3° a 30th of a second.
                eye += 3.0 / frames as f32;
                let shown = arms.show(
                    2,
                    &falling,
                    &landed,
                    1.0,
                    1.0 / (30.0 * frames as f32),
                    ArmsView {
                        inside: false,
                        over_water: 0.0,
                        eye: Mat3::from_rotation_y(eye.to_radians()),
                    },
                );
                if frame % frames == 0 {
                    seen.push(shown.holder);
                }
            }
            seen
        };
        let slow = run(1);
        let fast = run(4);
        assert_eq!(slow.len(), fast.len());
        for (a, b) in slow.iter().zip(&fast) {
            let (_, ta, oa) = a.to_scale_rotation_translation();
            let (_, tb, ob) = b.to_scale_rotation_translation();
            assert!((oa - ob).length() < 1e-4, "{oa} {ob}");
            assert!(angle(ta * tb.inverse()) < 0.02, "{ta} {tb}");
        }
    }

    #[test]
    fn a_stroke_in_the_open_sea_is_drawn_large() {
        let mut seat = PlayerState::new(0);
        seat.body = sim::player_state::PlayerBody::Swimming;
        let entry = seat.to_dict();
        let mut arms = FirstPersonArms::new(None);
        let frame = arms.show(
            0,
            &entry,
            &entry,
            1.0,
            0.016,
            ArmsView {
                inside: false,
                over_water: 0.3,
                eye: Mat3::IDENTITY,
            },
        );
        assert_eq!(frame.arm_move, ArmMove::Swim);
        assert!(frame.squash > arm_poses::SQUASH);
        let inside = arms.show(
            0,
            &entry,
            &entry,
            1.0,
            10.0,
            ArmsView {
                inside: true,
                over_water: 0.3,
                eye: Mat3::IDENTITY,
            },
        );
        assert!(inside.squash < frame.squash, "a wall within reach");
    }

    #[test]
    fn a_climbers_hands_hold_their_rungs_by_turns_as_it_rises() {
        use crate::ship_drawing::RUNG_SPACING;
        let level = glam::Vec2::X;
        let step = 0.01;
        let mut held = [0, 0];
        let mut neither = 0;
        let rises = 300;
        for rise in 0..rises {
            // From 4 m under the deck's edge to 1 m under it.
            let top = 4.0 - (rise as f32 * step);
            let [a, b] = [top, top - step].map(|top| arm_poses::climbing(top, level));
            let still = [
                b.left_hand.y - a.left_hand.y,
                b.right_hand.y - a.right_hand.y,
            ]
            .map(|moved| (moved + step).abs() < 1e-4);
            for (count, still) in held.iter_mut().zip(still) {
                *count += i32::from(still);
            }
            neither += i32::from(!still[0] && !still[1]);
            for (hand, still) in [a.left_hand, a.right_hand].iter().zip(still) {
                let rungs = (top - hand.y - 0.07) / RUNG_SPACING;
                assert!(!still || (rungs - rungs.round()).abs() < 0.01, "{rungs}");
                assert!((-0.4..0.2).contains(&hand.y), "within the arm's reach");
            }
        }
        assert!(held.iter().all(|&count| count > rises / 2), "{held:?}");
        assert_eq!(neither, 0, "a hand is always on a rung");
    }

    #[test]
    fn a_climbers_hands_stay_on_the_rungs_as_the_eye_looks_up() {
        let [level, up] = [0.0f32, 0.5]
            .map(|pitch| arm_poses::climbing(2.0, glam::Vec2::new(pitch.cos(), pitch.sin())));
        let back = Quat::from_rotation_x(-0.5) * up.left_hand;
        assert!((back - level.left_hand).length() < 1e-5, "{back}");
        assert!(up.left_hand.y < level.left_hand.y);
    }

    #[test]
    fn hands_climbing_over_an_edge_go_up_to_it_and_stay_on_it() {
        let level = glam::Vec2::X;
        let mut last = arm_poses::mounting(1.0, level);
        for rise in 1..150 {
            let top = 1.0 - (rise as f32 * 0.01);
            let pose = arm_poses::mounting(top, level);
            for (hand, before) in [
                (pose.left_hand, last.left_hand),
                (pose.right_hand, last.right_hand),
            ] {
                assert!((hand - before).length() < 0.03, "a jump at {top}: {hand}");
                // On it from where it is in reach to where it leaves the picture.
                if (-0.4..=0.1).contains(&top) {
                    assert!((hand.y - top - 0.06).abs() < 1e-4, "{hand} at {top}");
                }
                assert!(top < 0.24 || hand.y <= 0.12, "{hand} at {top}");
            }
            last = pose;
        }
        assert!(last.left_palm.y < -0.9, "palms down on it");
    }

    #[test]
    fn hands_at_rest_come_up_flat_onto_the_wall_ahead() {
        let entry = PlayerState::new(0).to_dict();
        let look = |eye: Mat3, toward: Vec3| {
            let mut arms = FirstPersonArms::new(None);
            arms.feel_wall(Some(Wall { toward, away: 0.4 }));
            let view = ArmsView {
                inside: false,
                over_water: 0.0,
                eye,
            };
            arms.show(0, &entry, &entry, 1.0, 1.0 / 60.0, view)
        };
        // Turned 20 degrees from it, and looking 20 down: both hands as far off it all the same.
        for eye in [
            Mat3::IDENTITY,
            Mat3::from_rotation_y(0.35),
            Mat3::from_rotation_x(0.35),
        ] {
            let frame = look(eye, Vec3::NEG_Z);
            assert_eq!(frame.arm_move, ArmMove::Press);
            for (hand, palm) in [
                (frame.pose.left_hand, frame.pose.left_palm),
                (frame.pose.right_hand, frame.pose.right_palm),
            ] {
                let (hand, palm) = (eye * hand, eye * palm);
                assert!((hand.z - 0.35).abs() < 1e-3, "{hand}");
                assert!(palm.dot(Vec3::Z) > 0.999, "{palm}");
            }
        }
        let beside = look(Mat3::IDENTITY, Vec3::X);
        assert_eq!(beside.arm_move, ArmMove::AtRest, "a wall beside it");
        let behind = look(Mat3::IDENTITY, Vec3::Z);
        assert_eq!(behind.arm_move, ArmMove::AtRest, "a wall behind it");
    }

    #[test]
    fn hands_on_a_ring_stay_on_it_at_a_wall_in_the_air_and_as_the_eye_turns() {
        let ring = HeldRing {
            middle: Vec3::new(0.0, -0.48, 0.32),
            up: Vec3::Y,
            facing: Vec3::Z,
        };
        let mut aloft = PlayerState::new(0);
        aloft.body = sim::player_state::PlayerBody::Airborne;
        let mut arms = FirstPersonArms::new(None);
        arms.feel_wall(Some(Wall {
            toward: Vec3::NEG_Z,
            away: 0.4,
        }));
        arms.feel_ring(Some(ring));
        for (seat, turned) in [(PlayerState::new(0), 0.0), (aloft, 0.3)] {
            let entry = seat.to_dict();
            for frame in 0..60 {
                let eye = Mat3::from_rotation_x(turned * frame as f32 / 60.0);
                let view = ArmsView {
                    inside: false,
                    over_water: 0.0,
                    eye,
                };
                let shown = arms.show(0, &entry, &entry, 1.0, 1.0 / 60.0, view);
                assert_eq!(shown.arm_move, ArmMove::Carry);
                if frame < 40 {
                    continue;
                }
                let unsquashed = shown.holder * Mat4::from_scale(Vec3::splat(1.0 / shown.squash));
                for (wrist, fingers) in [
                    (shown.pose.left_hand, shown.pose.left_fingers),
                    (shown.pose.right_hand, shown.pose.right_fingers),
                ] {
                    let knuckles = eye * unsquashed.transform_point3(wrist + fingers * 0.09);
                    let off = knuckles.distance(ring.middle);
                    assert!((off - 0.3).abs() < 5e-3, "{off} from its middle");
                }
            }
        }
        arms.feel_ring(None);
        let entry = PlayerState::new(0).to_dict();
        let view = ArmsView {
            inside: false,
            over_water: 0.0,
            eye: Mat3::IDENTITY,
        };
        let let_go = arms.show(0, &entry, &entry, 1.0, 1.0 / 60.0, view);
        assert_eq!(let_go.arm_move, ArmMove::Press, "let go: the wall's again");
    }

    #[test]
    fn a_swimmers_hands_leave_the_stroke_for_the_wall_that_stops_it() {
        let mut seat = PlayerState::new(0);
        seat.body = sim::player_state::PlayerBody::Swimming;
        let entry = seat.to_dict();
        let mut arms = FirstPersonArms::new(None);
        let mut at = |wall: Option<Vec3>| {
            arms.feel_wall(wall.map(|toward| Wall { toward, away: 0.4 }));
            let view = ArmsView {
                inside: true,
                over_water: 0.2,
                eye: Mat3::IDENTITY,
            };
            arms.show(0, &entry, &entry, 1.0, 1.0, view)
        };
        assert_eq!(at(None).arm_move, ArmMove::Swim);
        let stopped = at(Some(Vec3::NEG_Z));
        assert_eq!(stopped.arm_move, ArmMove::Press);
        assert!((stopped.pose.left_hand.z - 0.35).abs() < 1e-3);
        assert_eq!(at(Some(Vec3::Z)).arm_move, ArmMove::Swim, "one behind it");
    }

    #[test]
    fn hidden_arms_are_not_shown() {
        let mut seat = PlayerState::new(0);
        seat.action = PlayerAction::Active;
        let entry = seat.to_dict();
        let mut arms = FirstPersonArms::new(None);
        arms.show(
            0,
            &entry,
            &entry,
            1.0,
            0.016,
            ArmsView {
                inside: false,
                over_water: 0.0,
                eye: Mat3::IDENTITY,
            },
        );
        assert!(arms.shown());
        arms.hide();
        assert!(!arms.shown());
    }
}
