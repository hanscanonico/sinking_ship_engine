//! Your own arms in first person: hung from the eyes, headless (NO_HEAD), casting no shadow.

use crate::arm_life::{self, ArmLife};
use crate::arm_move::ArmMove;
use crate::arm_pose::{mirror, ArmPose};
use crate::arm_poses;
use crate::charge_look;
use crate::figure_moves;
use crate::seat_charge::{Charging, SeatCharge};
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerAction;
use sim::snapshot_field::{field, Snapshot};

/// `eye`: world axes as columns (right, up, forward).
#[derive(Clone, Copy, Debug)]
pub struct ArmsView {
    pub inside: bool,
    pub over_sea: f32,
    pub eye: Mat3,
}

/// A head's scale: none drawn.
pub const NO_HEAD: f32 = 1e-4;

/// Multiplies each slot's tint under the open sea's face.
pub const UNDER_SEA: Vec4 = Vec4::new(0.25, 0.3, 0.32, 1.0);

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

    /// 0 to 1.
    pub soaked: f32,

    /// The arms go on her indoor layers and keep the sea off.
    pub inside: bool,
}

impl ArmsFrame {
    /// Unscaled by the look's height: the sim's body size, hung from eyes at 1.6 m.
    pub fn root(shoulders: Vec3) -> Vec3 {
        arm_poses::SHOULDERS - shoulders
    }

    /// `tint`: `FigureLook::tint`.
    pub fn soak(&self, tint: Vec4) -> Vec4 {
        let under = Vec4::ONE.lerp(UNDER_SEA, self.soaked.clamp(0.0, 1.0));
        Vec4::new(tint.x * under.x, tint.y * under.y, tint.z * under.z, tint.w)
    }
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
    soaked: f32,
    shown: ArmPose,
    posed: bool,
    stroke: f32,
    stride: f32,
    pace: f32,
    breathing: f32,
    life: ArmLife,
    moving: ArmMove,
    from: ArmPose,
    since: f32,
    deck_up: Vec3,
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
            soaked: 0.0,
            shown: arm_poses::pose(ArmMove::AtRest, 0.0),
            posed: false,
            stroke: 0.0,
            stride: 0.0,
            pace: 0.0,
            breathing: 0.0,
            life: ArmLife::new(0),
            moving: ArmMove::AtRest,
            from: arm_poses::pose(ArmMove::AtRest, 0.0),
            since: 0.0,
            deck_up: Vec3::Y,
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
            over_sea,
            eye,
        } = view;
        let velocity = field(then, "vel")
            .as_vec3()
            .lerp(field(now, "vel").as_vec3(), alpha as f64);
        let speed = ((velocity.x * velocity.x) + (velocity.z * velocity.z)).sqrt() as f32;
        let arm_move = arm_poses::of(now);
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

        // Eased so a stride starts and dies away rather than snapping.
        let pace = if arm_poses::walks(arm_move) {
            arm_poses::pace(speed)
        } else {
            0.0
        };
        self.pace = if self.posed {
            self.pace + (pace - self.pace) * (1.0 - (-seconds / arm_poses::PACE_EASE).exp())
        } else {
            pace
        };
        let cadence = (0.6 + 0.4 * self.pace) * arm_poses::RUN_PACE / arm_poses::STRIDE_LENGTH;
        let step = if self.pace > 0.01 {
            cadence * seconds
        } else {
            0.0
        };
        self.stride = crate::seat_figure::repeat(self.stride + step, 1.0);
        self.breathing =
            crate::seat_figure::repeat(self.breathing + seconds, arm_poses::BREATH_SECONDS);
        if !self.posed || self.life.seat() != seat {
            self.life = ArmLife::new(seat);
        }
        self.life.feel(then, now);
        let mut wanted = arm_poses::pose(arm_move, self.stroke);
        if arm_move == ArmMove::AtRest {
            wanted = arm_poses::swung(&wanted, self.stride, self.pace);
        }
        if matches!(arm_move, ArmMove::AtRest | ArmMove::Brace) {
            let [left, right] = self.life.drifted(self.pace);
            wanted = wanted.swung(left, right);
        }

        if !self.posed {
            self.life.settle(eye.inverse() * self.deck_up);
        }
        self.ride(seconds, eye);
        let easing = 1.0 - (-seconds / arm_poses::blend(arm_move)).exp();
        let size = arm_poses::size_of(arm_move, inside, over_sea);
        let soaked = if size > arm_poses::SQUASH { 1.0 } else { 0.0 };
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
            self.soaked += (soaked - self.soaked) * easing.clamp(0.0, 1.0);
        } else {
            self.moving = arm_move;
            self.since = f32::INFINITY;
            self.shown = wanted;
            self.squash = size;
            self.soaked = soaked;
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
        let (offset, roll) = arm_poses::ride(self.stride, self.pace, self.breathing);
        self.holder = Mat4::from_rotation_translation(
            self.life.turn() * Quat::from_rotation_z((roll + self.life.roll()).to_radians()),
            offset + self.life.offset(),
        );
    }

    /// Still, for a picture.
    pub fn stage(
        &mut self,
        seat: i32,
        arm_move: ArmMove,
        stroke: f32,
        inside: bool,
        over_sea: f32,
        seconds: f32,
    ) -> ArmsFrame {
        self.holder = Mat4::IDENTITY;
        self.eye_seen = false;
        self.shown = arm_poses::pose(arm_move, stroke);
        self.moving = arm_move;
        self.since = f32::INFINITY;
        self.squash = arm_poses::size_of(arm_move, inside, over_sea);
        self.soaked = if self.squash > arm_poses::SQUASH {
            1.0
        } else {
            0.0
        };
        self.posed = true;

        // A staged charge is full; the rest glow as the part of the shove they draw.
        let action = match arm_move {
            ArmMove::Charge => PlayerAction::Charge,
            ArmMove::Windup => PlayerAction::Windup,
            ArmMove::Shove => PlayerAction::Active,
            _ => PlayerAction::Idle,
        };
        let charged = action == PlayerAction::Charge;
        let fists = [self.shown.left_hand, self.shown.right_hand];
        self.charge.show(
            Charging {
                action,
                charge: i32::from(charged),
                fill: if charged { 1.0 } else { 0.0 },
                moving: 0.0,
            },
            seconds,
            &fists,
            None,
        );
        self.frame(seat, arm_move, inside)
    }

    fn frame(&mut self, seat: i32, arm_move: ArmMove, inside: bool) -> ArmsFrame {
        self.shown_now = true;
        let (_, turn, offset) = self.holder.to_scale_rotation_translation();
        ArmsFrame {
            seat,
            arm_move,
            pose: self.shown,
            holder: Mat4::from_scale_rotation_translation(Vec3::splat(self.squash), turn, offset),
            squash: self.squash,
            hints: [
                hint(true, self.shown.left_hand),
                hint(false, self.shown.right_hand),
            ],
            soaked: self.soaked,
            inside,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
                over_sea: 0.0,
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
                over_sea: 0.0,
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
                    over_sea: 0.0,
                    eye: eye(100.0),
                },
            );
        }

        let (_, turn, _) = frame.holder.to_scale_rotation_translation();
        assert!(angle(turn) < 0.5, "the arms settle under the eye");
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
                over_sea: 0.0,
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
                    over_sea: 0.0,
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
                    over_sea: 0.0,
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
                over_sea: 0.0,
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
                    over_sea: 0.0,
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
                    over_sea: 0.0,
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
                        over_sea: 0.0,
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
    fn a_stroke_in_the_open_sea_is_drawn_large_and_soaked() {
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
                over_sea: 0.3,
                eye: Mat3::IDENTITY,
            },
        );
        assert_eq!(frame.arm_move, ArmMove::Swim);
        assert!(frame.squash > arm_poses::SQUASH);
        assert_eq!(frame.soaked, 1.0);
        let soaked = frame.soak(Vec4::ONE);
        assert!((soaked - UNDER_SEA).length() < 1e-6);
        let inside = arms.show(
            0,
            &entry,
            &entry,
            1.0,
            10.0,
            ArmsView {
                inside: true,
                over_sea: 0.3,
                eye: Mat3::IDENTITY,
            },
        );
        assert!(
            (inside.squash - arm_poses::SQUASH).abs() < 1e-3,
            "inside her, a wall within reach"
        );
    }

    #[test]
    fn a_charge_glows_on_its_own_hands_at_a_quarter() {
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
                over_sea: 0.0,
                eye: Mat3::IDENTITY,
            },
        );
        assert!((arms.charge().hands_glow() - charge_look::OWN_GLOW).abs() < 1e-6);
        arms.hide();
        assert!(!arms.shown());
        assert_eq!(arms.charge().hands_glow(), 0.0);
    }
}
