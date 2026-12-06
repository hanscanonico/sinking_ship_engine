//! Your own arms in first person (D14; Unity's `FirstPersonArms`, the Godot game's
//! FirstPersonArms): the sleeves and hands of the seat looked out of, on that seat's own person
//! dressed as its look has it (`FigureLook::on_arms`: its body, its coat and its cuffs; its
//! skin), hung from the eyes by its shoulders and held upright under them, so only sleeves and
//! hands come into view. It is posed from the seat's two snapshot entries (D5) and drives
//! nothing, in poses of its own framed for the eye (`arm_poses`): each hand put at its wrist's
//! place by the humanoid's own reach, its elbow hanging down (`hint`), its fingers closed or
//! spread (`arms_job`), over the person's standing clip (Idle at 0). Its head is drawn at
//! nothing (NO_HEAD), and it casts no shadow.
//!
//! It rides the body under it: its fists pump with a stride and the arms dip at each footfall
//! and sway with it, at the pace the seat goes across the deck, eased in and out; standing they
//! breathe; and as the eye turns they trail it a few degrees and catch up.
//!
//! It is drawn squashed toward the eye (`arm_poses::SQUASH`); swimming in the open sea as large
//! as brings its hands under the sea's face (`arm_poses::size_of`), the sea's colour laid over
//! theirs (UNDER_SEA). A shove coming shows on its hands at a quarter of the glow (`SeatCharge`,
//! own), its sparks off its fists away from the eye.
//!
//! What the client draws, each frame: the person of `ArmsFrame::seat`'s look, its root at
//! `ArmsFrame::root` in the holder; the holder at `ArmsFrame::holder` in the eye's axes (x
//! right, y up, z ahead: `arm_pose`); each wrist reached to the pose's hand, turned so its
//! fingers point and its palm faces the pose's ways, its elbow toward `ArmsFrame::hints`.

use crate::arm_move::ArmMove;
use crate::arm_pose::{mirror, ArmPose};
use crate::arm_poses;
use crate::charge_look;
use crate::figure_moves;
use crate::seat_charge::SeatCharge;
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerAction;
use sim::snapshot_field::{field, Snapshot};

/// The share of its size a head is drawn at: none.
pub const NO_HEAD: f32 = 1e-4;

/// The colour the arms take under the open sea's face: it multiplies each slot's own tint.
pub const UNDER_SEA: Vec4 = Vec4::new(0.25, 0.3, 0.32, 1.0);

/// The arms as drawn this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmsFrame {
    /// The seat whose arms they are: its look (`FigureLook::new(seat)`) dresses them.
    pub seat: i32,
    pub arm_move: ArmMove,

    /// The pose, in the holder's space (the eye's axes, unsquashed).
    pub pose: ArmPose,

    /// The holder in the eye's axes: ridden and trailing the eye, scaled by the squash.
    pub holder: Mat4,
    pub squash: f32,

    /// Where each elbow is drawn toward, in the holder's space: left, right.
    pub hints: [Vec3; 2],

    /// How far the sea's colour lies over the arms, 0 to 1 (`soak`).
    pub soaked: f32,

    /// Whether the eye is inside her: the arms are on her indoor layers and keep the sea off.
    pub inside: bool,
}

impl ArmsFrame {
    /// Where the person's root stands in the holder: its shoulders, as the person stands (its
    /// middle `shoulders` from its root — the upper arms' middle at rest, read off the figure),
    /// at `arm_poses::SHOULDERS`. Hung from eyes at the sim's 1.6 m, the arms are those of a
    /// body of the sim's size, whoever it is: unscaled by its look's height.
    pub fn root(shoulders: Vec3) -> Vec3 {
        arm_poses::SHOULDERS - shoulders
    }

    /// A slot's tint (`FigureLook::tint`) with the sea's colour laid over it so far.
    pub fn soak(&self, tint: Vec4) -> Vec4 {
        let under = Vec4::ONE.lerp(UNDER_SEA, self.soaked.clamp(0.0, 1.0));
        Vec4::new(tint.x * under.x, tint.y * under.y, tint.z * under.z, tint.w)
    }
}

/// Where an elbow is drawn toward: down from its shoulder, halfway to its wrist.
pub fn hint(left: bool, wrist: Vec3) -> Vec3 {
    let bend = if left {
        arm_poses::LEFT_ELBOW
    } else {
        mirror(arm_poses::LEFT_ELBOW)
    };
    arm_poses::shoulder(left).lerp(wrist, 0.5) + (bend.normalize() * 0.3)
}

/// A seat's own arms, eased from frame to frame.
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
    lag: Quat,
    eye_was: Mat3,
    eye_seen: bool,
    shown_now: bool,
    holder: Mat4,
}

impl FirstPersonArms {
    /// None drawn until a seat's are shown; a charge's fill by the rules where given.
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
            lag: Quat::IDENTITY,
            eye_was: Mat3::IDENTITY,
            eye_seen: false,
            shown_now: false,
            holder: Mat4::IDENTITY,
        }
    }

    /// A shove coming, as the arms show it now: its glow and its sparks, in the holder's space.
    pub fn charge(&self) -> &SeatCharge {
        &self.charge
    }

    /// Whether a seat's arms are drawn now.
    pub fn shown(&self) -> bool {
        self.shown_now
    }

    pub fn hide(&mut self) {
        self.charge.hide();
        self.shown_now = false;
        self.posed = false;
        self.eye_seen = false;
    }

    /// Shows a seat's arms at the moment a share of the way from one of its snapshot entries to
    /// the next, so many seconds on from the last frame, inside her or not, the eye so high over
    /// the sea's face; the eye's axes in the world now (columns: its right, up and forward).
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        seat: i32,
        then: &Snapshot,
        now: &Snapshot,
        alpha: f32,
        inside: bool,
        seconds: f32,
        over_sea: f32,
        eye: Mat3,
    ) -> ArmsFrame {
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

        // The pace eases in and out, so a stride starts and dies away rather than snapping; the
        // stride runs on at the pace's own cadence, a slower step a shorter one.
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
        let mut wanted = arm_poses::pose(arm_move, self.stroke);
        if arm_move == ArmMove::AtRest {
            wanted = arm_poses::swung(&wanted, self.stride, self.pace);
        }

        self.ride(seconds, eye);
        let easing = 1.0 - (-seconds / arm_poses::blend(arm_move)).exp();
        let size = arm_poses::size_of(arm_move, inside, over_sea);
        let soaked = if size > arm_poses::SQUASH { 1.0 } else { 0.0 };
        if self.posed {
            self.shown = ArmPose::lerp(&self.shown, &wanted, easing);
            self.squash += (size - self.squash) * easing.clamp(0.0, 1.0);
            self.soaked += (soaked - self.soaked) * easing.clamp(0.0, 1.0);
        } else {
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
            charge_look::action(now),
            charge,
            fill,
            0.0,
            seconds,
            &fists,
            None,
        );
        self.frame(seat, arm_move, inside)
    }

    /// Rides the arms on the body under them: trailing the eye as it turns — held where they
    /// were in the world, then eased back under it, never further than MOST_LAG —, dipped and
    /// swayed with each footfall of a stride, and breathing standing still (`arm_poses::ride`).
    fn ride(&mut self, seconds: f32, eye: Mat3) {
        if self.eye_seen && seconds > 0.0 {
            // The eye's turn since, in its own axes: a turn whatever the axes' handedness.
            let since = eye.inverse() * self.eye_was;
            let mut lag = (Quat::from_mat3(&since).normalize() * self.lag).normalize();
            lag = lag.slerp(Quat::IDENTITY, 1.0 - (-seconds / arm_poses::LOOK_LAG).exp());
            let (axis, angle) = lag.to_axis_angle();
            let mut degrees = angle.to_degrees();
            if degrees > 180.0 {
                degrees -= 360.0;
            }

            if degrees.abs() > arm_poses::MOST_LAG {
                lag = Quat::from_axis_angle(
                    axis,
                    (degrees.signum() * arm_poses::MOST_LAG).to_radians(),
                );
            }

            self.lag = lag;
        } else {
            self.lag = Quat::IDENTITY;
        }

        self.eye_was = eye;
        self.eye_seen = true;
        let (offset, roll) = arm_poses::ride(self.stride, self.pace, self.breathing);
        self.holder = Mat4::from_rotation_translation(
            self.lag * Quat::from_rotation_z(roll.to_radians()),
            offset,
        );
    }

    /// Shows a seat's arms still in a move's pose, a stroke a share of the way round, the eye so
    /// high over the sea's face: a picture's.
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
        self.squash = arm_poses::size_of(arm_move, inside, over_sea);
        self.soaked = if self.squash > arm_poses::SQUASH {
            1.0
        } else {
            0.0
        };
        self.posed = true;

        // A charge staged is a full one; the rest show the glow of the shove's part they draw.
        let action = match arm_move {
            ArmMove::Charge => PlayerAction::Charge,
            ArmMove::Windup => PlayerAction::Windup,
            ArmMove::Shove => PlayerAction::Active,
            _ => PlayerAction::Idle,
        };
        let charged = action == PlayerAction::Charge;
        let fists = [self.shown.left_hand, self.shown.right_hand];
        self.charge.show(
            action,
            i32::from(charged),
            if charged { 1.0 } else { 0.0 },
            0.0,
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
        arms.show(0, &entry, &entry, 1.0, false, 1.0 / 60.0, 0.0, eye(70.0));
        let frame = arms.show(0, &entry, &entry, 1.0, false, 1.0 / 60.0, 0.0, eye(100.0));
        let (_, turn, _) = frame.holder.to_scale_rotation_translation();
        let trailing = angle(turn);
        assert!(trailing > 1.0, "the arms keep up with a turn at once");
        assert!(
            trailing <= arm_poses::MOST_LAG + 0.01,
            "the arms are left behind a turn"
        );
        let (axis, by) = turn.to_axis_angle();
        assert!(
            axis.y * by < 0.0,
            "behind the turn: back toward where the eye was"
        );
        let mut frame = frame;
        for _ in 0..60 {
            frame = arms.show(0, &entry, &entry, 1.0, false, 1.0 / 60.0, 0.0, eye(100.0));
        }

        let (_, turn, _) = frame.holder.to_scale_rotation_translation();
        assert!(angle(turn) < 0.5, "the arms settle under the eye");
    }

    #[test]
    fn a_stroke_in_the_open_sea_is_drawn_large_and_soaked() {
        let mut seat = PlayerState::new(0);
        seat.body = sim::player_state::PlayerBody::Swimming;
        let entry = seat.to_dict();
        let mut arms = FirstPersonArms::new(None);
        let frame = arms.show(0, &entry, &entry, 1.0, false, 0.016, 0.3, Mat3::IDENTITY);
        assert_eq!(frame.arm_move, ArmMove::Swim);
        assert!(frame.squash > arm_poses::SQUASH);
        assert_eq!(frame.soaked, 1.0);
        let soaked = frame.soak(Vec4::ONE);
        assert!((soaked - UNDER_SEA).length() < 1e-6);
        let inside = arms.show(0, &entry, &entry, 1.0, true, 10.0, 0.3, Mat3::IDENTITY);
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
        arms.show(0, &entry, &entry, 1.0, false, 0.016, 0.0, Mat3::IDENTITY);
        assert!((arms.charge().hands_glow() - charge_look::OWN_GLOW).abs() < 1e-6);
        arms.hide();
        assert!(!arms.shown());
        assert_eq!(arms.charge().hands_glow(), 0.0);
    }
}
