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
//! breathe, and each hand drifts a little on its own; as the eye turns they trail it a few
//! degrees and catch up; they dip as the feet land and jolt back as a hit is taken; and they
//! heave toward her low side as she heels (`arm_life`, its springs). A move's pose comes in by
//! its own curve: a wind-up drawn in and out, the shove struck past its reach and back.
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

use crate::arm_life::{self, ArmLife};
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
    life: ArmLife,
    /// The move whose pose is coming in, what was shown when it began, and seconds since.
    moving: ArmMove,
    from: ArmPose,
    since: f32,
    /// Her deck's up in the world, under the seat.
    deck_up: Vec3,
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

    /// Her deck's up in the world under the seat whose arms are shown next: what they heave
    /// with as she heels. Upright until told.
    pub fn feel_deck(&mut self, up: Vec3) {
        self.deck_up = up;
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
            // A new move's pose comes in over what was shown by its own curve, then holds.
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
    /// were in the world, then sprung back under it, never further than `arm_life::MOST_LAG` —,
    /// jolted, heaved with her deck, dipped and swayed with each footfall of a stride, and
    /// breathing standing still (`arm_poses::ride`).
    fn ride(&mut self, seconds: f32, eye: Mat3) {
        // The eye's turn since, in its own axes: a turn whatever the axes' handedness.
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
        self.moving = arm_move;
        self.since = f32::INFINITY;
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
            frame = arms.show(0, &entry, &entry, 1.0, false, 1.0 / 60.0, 0.0, eye(100.0));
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
        let mut frame = arms.show(0, &rest, &rest, 1.0, false, step, 0.0, Mat3::IDENTITY);
        for _ in 0..120 {
            frame = arms.show(0, &rest, &rest, 1.0, false, step, 0.0, Mat3::IDENTITY);
        }
        let from = frame.pose.left_hand.z;
        let reach = arm_poses::pose(ArmMove::Shove, 0.0).left_hand.z;
        let mut ahead = Vec::new();
        for _ in 0..60 {
            frame = arms.show(0, &shove, &shove, 1.0, false, step, 0.0, Mat3::IDENTITY);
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
        let first = arms.show(4, &entry, &entry, 1.0, false, 0.0, 0.0, Mat3::IDENTITY);
        let mut moved: [f32; 2] = [0.0; 2];
        let mut apart: f32 = 0.0;
        for _ in 0..240 {
            let frame = arms.show(
                4,
                &entry,
                &entry,
                1.0,
                false,
                1.0 / 60.0,
                0.0,
                Mat3::IDENTITY,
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
            arms.show(2, &falling, &falling, 1.0, false, 0.0, 0.0, Mat3::IDENTITY);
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
                    false,
                    1.0 / (30.0 * frames as f32),
                    0.0,
                    Mat3::from_rotation_y(eye.to_radians()),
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
