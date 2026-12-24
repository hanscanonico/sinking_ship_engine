//! A seat's own arms kept alive between poses; springs stepped at a fixed STEP, frame-rate free.

use crate::arm_move::ArmMove;
use glam::{Quat, Vec3};
use sim::player_state::PlayerBody;
use sim::snapshot_field::{field, Snapshot};
use std::f32::consts::TAU;
use std::ops::{Add, Mul, Sub};

/// Seconds.
pub const STEP: f32 = 1.0 / 240.0;

/// A stall is not a leap.
pub(crate) const MOST_STEPS: u32 = 60;

/// Angular frequencies, radians a second.
pub(crate) const LOOK_SPRING: f32 = 18.0;
pub(crate) const JOLT_SPRING: f32 = 11.0;
pub(crate) const HEAVE_SPRING: f32 = 4.0;

/// Degrees.
pub(crate) const MOST_LAG: f32 = 5.0;

/// m/s down per m/s fallen, the fall clamped between these: a jump's landing (6 m/s) dips ~12 mm.
pub(crate) const LAND_JOLT: f32 = 0.06;
pub(crate) const LAND_FASTEST: f32 = 10.0;
pub(crate) const LAND_SLOWEST: f32 = 1.5;

/// m/s down and back toward the eye; HIT_ROCK in degrees a second.
pub(crate) const HIT_JOLT: Vec3 = Vec3::new(0.0, -0.25, -0.4);
pub(crate) const STAGGER_JOLT: f32 = 1.6;
pub(crate) const HIT_ROCK: f32 = 14.0;

/// Metres toward her low side per radian of lean, and the share of it rolled with; the most.
pub(crate) const HEEL_SHIFT: f32 = 0.04;
pub(crate) const HEEL_MOST_SHIFT: f32 = 0.015;
pub(crate) const HEEL_ROLL: f32 = 0.25;
pub(crate) const HEEL_MOST_ROLL: f32 = 4.0;

/// Metres of the pose (drawn squashed), up and ahead; clocks in cycles a second.
pub(crate) const DRIFT: Vec3 = Vec3::new(0.0, 0.004, 0.0025);
pub(crate) const DRIFT_HZ: [f32; 4] = [0.27, 0.19, 0.23, 0.17];

pub(crate) trait Springy:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self>
{
}

impl<T> Springy for T where
    T: Copy + Default + Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>
{
}

/// Critically damped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spring<V> {
    pub value: V,
    pub velocity: V,
    pub frequency: f32,
}

impl<V: Springy> Spring<V> {
    pub fn at(value: V, frequency: f32) -> Spring<V> {
        Spring {
            value,
            velocity: V::default(),
            frequency,
        }
    }

    /// Solved exactly, so one long step is as two half ones.
    pub fn step(&mut self, target: V, seconds: f32) {
        let w = self.frequency;
        let off = self.value - target;
        let carried = self.velocity + off * w;
        let fade = (-w * seconds).exp();
        self.value = target + (off + carried * seconds) * fade;
        self.velocity = (self.velocity - carried * (w * seconds)) * fade;
    }

    pub fn kick(&mut self, by: V) {
        self.velocity = self.velocity + by;
    }
}

/// The rest carried to the next frame; past MOST_STEPS it is dropped.
pub fn steps(pending: &mut f32, seconds: f32) -> u32 {
    let total = *pending + seconds.max(0.0);
    // A hair's allowance, so 1/30 s is eight steps of 1/240 s however it rounds.
    let whole = ((total / STEP) + 1e-3).floor().max(0.0) as u32;
    if whole > MOST_STEPS {
        *pending = 0.0;
        return MOST_STEPS;
    }
    *pending = (total - whole as f32 * STEP).max(0.0);
    whole
}

/// 0 to 1, deterministic.
pub(crate) fn seeded(seat: i32, which: u32) -> f32 {
    let mut x = (seat as u32)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(which.wrapping_mul(0x85EB_CA6B))
        ^ 0x27D4_EB2F;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ease {
    InOut,
    Out,
    /// A strike's overshoot and follow-through: how far past (1.7 about a tenth).
    Back(f32),
}

impl Ease {
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::InOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
                }
            }
            Ease::Out => 1.0 - (1.0 - t).powi(3),
            Ease::Back(past) => {
                let u = t - 1.0;
                1.0 + (past + 1.0) * u * u * u + past * u * u
            }
        }
    }
}

/// The shove struck fast past its reach; rest after it slow, so it follows through.
pub fn coming(arm_move: ArmMove) -> (Ease, f32) {
    match arm_move {
        ArmMove::Windup => (Ease::InOut, 0.1),
        ArmMove::Charge => (Ease::InOut, 0.16),
        ArmMove::Shove => (Ease::Back(1.7), 0.12),
        ArmMove::Stagger => (Ease::Back(1.0), 0.14),
        ArmMove::Brace => (Ease::Out, 0.14),
        ArmMove::Spread => (Ease::Out, 0.18),
        ArmMove::Climb => (Ease::InOut, 0.25),
        ArmMove::Press | ArmMove::Carry => (Ease::Out, 0.22),
        ArmMove::Swim => (Ease::InOut, 0.3),
        ArmMove::AtRest => (Ease::InOut, 0.32),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ArmLife {
    seat: i32,
    pending: f32,
    /// The trail behind the eye: a scaled axis in radians, in the eye's axes.
    look: Spring<Vec3>,
    /// The eye's turn not yet taken by a step.
    turning: Vec3,
    /// Metres in the eye's axes.
    jolt: Spring<Vec3>,
    heave: Spring<Vec3>,
    /// Degrees about the eye's forward (a hit's rock too).
    roll: Spring<f32>,
    /// Left up, left ahead, right up, right ahead: a share of the way round.
    drift: [f32; 4],
    /// In the air, last hit's tick, last stagger's.
    felt: Option<(bool, i32, i32)>,
}

impl ArmLife {
    pub fn new(seat: i32) -> ArmLife {
        ArmLife {
            seat,
            pending: 0.0,
            look: Spring::at(Vec3::ZERO, LOOK_SPRING),
            turning: Vec3::ZERO,
            jolt: Spring::at(Vec3::ZERO, JOLT_SPRING),
            heave: Spring::at(Vec3::ZERO, HEAVE_SPRING),
            roll: Spring::at(0.0, HEAVE_SPRING),
            drift: std::array::from_fn(|clock| seeded(seat, clock as u32)),
            felt: None,
        }
    }

    pub fn seat(&self) -> i32 {
        self.seat
    }

    /// Landings and hits since the last entry; the first entry felt only sets where it stands.
    pub(crate) fn feel(&mut self, then: &Snapshot, now: &Snapshot) {
        let body = PlayerBody::from_i32(field(now, "state").as_i32());
        let up = body == Some(PlayerBody::Airborne);
        let down = matches!(body, Some(PlayerBody::Grounded | PlayerBody::Swimming));
        let hit_at = field(now, "last_hit_at").as_i32();
        let staggered_at = field(now, "staggered_at").as_i32();
        if let Some((was_up, was_hit, was_staggered)) = self.felt {
            if was_up && down {
                let fell = (-field(then, "vel").as_vec3().y as f32)
                    .max(-field(now, "vel").as_vec3().y as f32)
                    .clamp(LAND_SLOWEST, LAND_FASTEST);
                self.land(fell);
            }
            if hit_at > was_hit {
                let staggered = staggered_at != was_staggered;
                let side = if (hit_at + self.seat).rem_euclid(2) == 0 {
                    1.0
                } else {
                    -1.0
                };
                self.hit(staggered, side);
            }
        }
        self.felt = Some((up, hit_at, staggered_at));
    }

    /// Heaved at rest as first shown, so they do not swing over from upright.
    pub fn settle(&mut self, deck_up: Vec3) {
        let (shift, roll) = heeled(deck_up);
        self.heave = Spring::at(shift, HEAVE_SPRING);
        self.roll = Spring::at(roll, HEAVE_SPRING);
    }

    /// `fell` in metres a second.
    pub(crate) fn land(&mut self, fell: f32) {
        let speed = fell.clamp(0.0, LAND_FASTEST) * LAND_JOLT;
        self.jolt.kick(Vec3::new(0.0, -speed, -0.25 * speed));
    }

    /// `side` 1 or -1.
    pub fn hit(&mut self, staggered: bool, side: f32) {
        let hard = if staggered { STAGGER_JOLT } else { 1.0 };
        self.jolt.kick(HIT_JOLT * hard);
        self.roll.kick(HIT_ROCK * hard * side);
    }

    /// `eye_turned` in the eye's axes: takes its axes now to where they were last frame.
    pub fn advance(&mut self, seconds: f32, eye_turned: Quat, deck_up: Vec3) {
        // A share a step; a frame too short for a step carries it to the next.
        self.turning = (eye_turned * Quat::from_scaled_axis(self.turning))
            .normalize()
            .to_scaled_axis();
        let (shift, roll) = heeled(deck_up);
        let count = steps(&mut self.pending, seconds);
        if count > 0 {
            let share = Quat::from_scaled_axis(self.turning / count as f32);
            self.turning = Vec3::ZERO;
            for _ in 0..count {
                // Held in the world as the eye turns, then sprung back under it.
                let held = (share * Quat::from_scaled_axis(self.look.value)).normalize();
                self.look.value = held.to_scaled_axis();
                self.look.step(Vec3::ZERO, STEP);
                if self.look.value.length() > MOST_LAG.to_radians() {
                    self.look.value = trail(self.look.value);
                    // Nothing carries it further out than the most.
                    let out = self.look.value.normalize_or_zero();
                    let outward = self.look.velocity.dot(out).max(0.0);
                    self.look.velocity -= out * outward;
                }
                self.jolt.step(Vec3::ZERO, STEP);
                self.heave.step(shift, STEP);
                self.roll.step(roll, STEP);
            }
        }

        for (clock, hz) in self.drift.iter_mut().zip(DRIFT_HZ) {
            *clock = (*clock + seconds.max(0.0) * hz).rem_euclid(1.0);
        }
    }

    pub fn turn(&self) -> Quat {
        Quat::from_scaled_axis(self.look.value)
    }

    /// Metres in the eye's axes.
    pub fn offset(&self) -> Vec3 {
        self.jolt.value + self.heave.value
    }

    /// Degrees.
    pub(crate) fn roll(&self) -> f32 {
        self.roll.value
    }

    /// Left and right: in full at rest, none at a run's pace.
    pub(crate) fn drifted(&self, pace: f32) -> [Vec3; 2] {
        let still = (1.0 - pace).clamp(0.0, 1.0);
        let wave = |clock: f32| (clock * TAU).sin();
        let hand =
            |up: f32, ahead: f32| Vec3::new(0.0, DRIFT.y * wave(up), DRIFT.z * wave(ahead)) * still;
        [
            hand(self.drift[0], self.drift[1]),
            hand(self.drift[2], self.drift[3]),
        ]
    }
}

fn trail(turn: Vec3) -> Vec3 {
    let most = MOST_LAG.to_radians();
    let angle = turn.length();
    if angle > most {
        turn * (most / angle)
    } else {
        turn
    }
}

/// Metres toward the low side (and ahead, if down that way), and degrees rolled with her.
pub fn heeled(deck_up: Vec3) -> (Vec3, f32) {
    if deck_up.length_squared() < 1e-8 {
        return (Vec3::ZERO, 0.0);
    }
    let up = deck_up.normalize();
    let aside = up.x.atan2(up.y);
    let ahead = up.z.atan2(up.y);
    let shift = Vec3::new(
        (HEEL_SHIFT * aside).clamp(-HEEL_MOST_SHIFT, HEEL_MOST_SHIFT),
        0.0,
        (HEEL_SHIFT * ahead).clamp(-HEEL_MOST_SHIFT, HEEL_MOST_SHIFT),
    );
    // A deck whose up leans to the right is down on the right: the arms roll right side down.
    let roll = (-HEEL_ROLL * aside.to_degrees()).clamp(-HEEL_MOST_ROLL, HEEL_MOST_ROLL);
    (shift, roll)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::player_state::PlayerState;

    #[test]
    fn a_spring_settles_on_its_target_without_passing_it() {
        let mut spring = Spring::at(0.0f32, 10.0);
        let mut last = 0.0;
        for _ in 0..240 {
            spring.step(1.0, STEP);
            assert!(spring.value <= 1.0 + 1e-6, "past it: {}", spring.value);
            assert!(spring.value >= last - 1e-6, "back: {}", spring.value);
            last = spring.value;
        }
        assert!((spring.value - 1.0).abs() < 1e-3, "{}", spring.value);
        assert!(spring.velocity.abs() < 1e-2);
    }

    #[test]
    fn a_kicked_spring_goes_out_once_and_comes_back() {
        let mut spring = Spring::at(Vec3::ZERO, JOLT_SPRING);
        spring.kick(Vec3::new(0.0, -1.0, 0.0));
        let mut deepest: f32 = 0.0;
        for _ in 0..480 {
            spring.step(Vec3::ZERO, STEP);
            deepest = deepest.min(spring.value.y);
            assert!(spring.value.y <= 1e-6, "swung past its rest");
        }
        // A critically damped spring kicked at v goes out v / (e w) at most.
        let wanted = 1.0 / (std::f32::consts::E * JOLT_SPRING);
        assert!((deepest + wanted).abs() < 1e-3, "{deepest} {wanted}");
        assert!(spring.value.length() < 1e-4);
    }

    #[test]
    fn one_long_step_is_as_many_short_ones() {
        let mut long = Spring::at(Vec3::new(0.3, -0.2, 0.0), 9.0);
        long.kick(Vec3::new(1.0, 0.5, -2.0));
        let mut short = long;
        long.step(Vec3::ONE, 0.1);
        for _ in 0..10 {
            short.step(Vec3::ONE, 0.01);
        }
        assert!((long.value - short.value).length() < 1e-5);
        assert!((long.velocity - short.velocity).length() < 1e-4);
    }

    #[test]
    fn a_frame_is_cut_into_whole_steps_and_the_rest_carried() {
        let mut pending = 0.0;
        assert_eq!(steps(&mut pending, 1.0 / 30.0), 8);
        assert!(pending.abs() < 1e-6);
        let taken: u32 = (0..4).map(|_| steps(&mut pending, 1.0 / 120.0)).sum();
        assert_eq!(taken, 8);
        let taken: u32 = (0..10).map(|_| steps(&mut pending, 1.0 / 144.0)).sum();
        assert!((16..=17).contains(&taken), "{taken}");
        assert_eq!(
            steps(&mut pending, 5.0),
            MOST_STEPS,
            "a stall is not a leap"
        );
        assert_eq!(pending, 0.0);
    }

    fn lived(frames: usize, seconds: f32) -> ArmLife {
        let mut life = ArmLife::new(3);
        life.land(6.0);
        life.hit(true, 1.0);
        let deck = Vec3::new(0.2, 1.0, -0.1);
        for _ in 0..frames {
            life.advance(seconds, Quat::IDENTITY, deck);
        }
        life
    }

    #[test]
    fn a_frame_of_a_30th_moves_them_as_four_of_a_120th() {
        for frames in [1, 3, 10] {
            let slow = lived(frames, 1.0 / 30.0);
            let fast = lived(frames * 4, 1.0 / 120.0);
            assert!((slow.offset() - fast.offset()).length() < 1e-5);
            assert!((slow.roll() - fast.roll()).abs() < 1e-4);
            assert!(slow.turn().angle_between(fast.turn()) < 1e-5);
            for (a, b) in slow.drifted(0.0).iter().zip(fast.drifted(0.0)) {
                assert!((*a - b).length() < 1e-6);
            }
        }
        // And at a frame rate whose frames are not whole steps, near enough.
        let odd = lived(144, 1.0 / 144.0);
        let even = lived(240, 1.0 / 240.0);
        assert!((odd.offset() - even.offset()).length() < 1e-4);
    }

    #[test]
    fn a_landing_dips_the_arms_by_how_hard_it_was_and_they_come_back() {
        let deepest = |fell: f32| {
            let mut life = ArmLife::new(0);
            life.land(fell);
            let mut deepest: f32 = 0.0;
            for _ in 0..60 {
                life.advance(1.0 / 60.0, Quat::IDENTITY, Vec3::Y);
                deepest = deepest.min(life.offset().y);
            }
            assert!(life.offset().length() < 1e-3, "back under the eye");
            -deepest
        };
        let jump = deepest(6.0);
        assert!(
            (0.008..0.016).contains(&jump),
            "a jump's landing dips {jump}"
        );
        assert!(deepest(3.0) < jump);
        assert!(
            deepest(100.0) < 0.025,
            "never more than a couple of centimetres"
        );
    }

    #[test]
    fn a_landing_and_a_hit_are_felt_once_from_the_entries() {
        let mut seat = PlayerState::new(1);
        seat.body = PlayerBody::Airborne;
        seat.vel = sim::vec3::Vec3::new(0.0, -6.0, 0.0);
        let falling = seat.to_dict();
        seat.body = PlayerBody::Grounded;
        seat.vel = sim::vec3::Vec3::ZERO;
        let landed = seat.to_dict();
        let mut life = ArmLife::new(1);
        life.feel(&falling, &falling);
        assert_eq!(life.jolt.velocity, Vec3::ZERO, "the first entry only sets");
        life.feel(&falling, &landed);
        let kicked = life.jolt.velocity;
        assert!(kicked.y < -0.3, "{kicked}");
        life.feel(&falling, &landed);
        assert_eq!(life.jolt.velocity, kicked, "felt once");

        seat.last_hit_at = 40;
        seat.staggered_at = 40;
        let hit = seat.to_dict();
        life.feel(&landed, &hit);
        assert!(life.jolt.velocity.z < kicked.z, "sent back toward the eye");
        assert!(life.roll.velocity.abs() > 1.0, "rocked");
        let rocked = life.roll.velocity;
        life.feel(&hit, &hit);
        assert_eq!(life.roll.velocity, rocked, "felt once");
    }

    #[test]
    fn the_arms_trail_a_turn_no_further_than_the_most_and_catch_up() {
        let mut life = ArmLife::new(0);
        let turned = Quat::from_rotation_y(30f32.to_radians());
        life.advance(1.0 / 60.0, turned, Vec3::Y);
        let trailing = life.turn().angle_between(Quat::IDENTITY).to_degrees();
        assert!(trailing > 1.0 && trailing <= MOST_LAG + 1e-3, "{trailing}");
        for _ in 0..60 {
            life.advance(1.0 / 60.0, Quat::IDENTITY, Vec3::Y);
        }
        assert!(life.turn().angle_between(Quat::IDENTITY).to_degrees() < 0.05);
    }

    #[test]
    fn on_a_listing_deck_the_arms_heave_toward_her_low_side_and_roll_with_her() {
        // Her deck's up leaning right: she is down on the right.
        let deck = Quat::from_rotation_z(-10f32.to_radians()) * Vec3::Y;
        assert!(deck.x > 0.0);
        let (shift, roll) = heeled(deck);
        assert!(shift.x > 0.0 && shift.x <= HEEL_MOST_SHIFT, "{shift}");
        assert!((-HEEL_MOST_ROLL..0.0).contains(&roll), "{roll}");
        assert_eq!(heeled(Vec3::Y), (Vec3::ZERO, 0.0));
        let steep = heeled(Quat::from_rotation_z(-60f32.to_radians()) * Vec3::Y);
        assert!(steep.0.x <= HEEL_MOST_SHIFT && steep.1 >= -HEEL_MOST_ROLL);

        // A lurch: the arms come over late and settle where she lies.
        let mut life = ArmLife::new(0);
        life.advance(0.1, Quat::IDENTITY, deck);
        assert!(life.offset().x < shift.x * 0.5, "late");
        for _ in 0..180 {
            life.advance(1.0 / 60.0, Quat::IDENTITY, deck);
        }
        assert!((life.offset() - shift).length() < 1e-4);
        assert!((life.roll() - roll).abs() < 1e-2);
    }

    #[test]
    fn each_hand_drifts_a_few_millimetres_on_its_own() {
        let mut life = ArmLife::new(5);
        let mut most: f32 = 0.0;
        let mut apart: f32 = 0.0;
        for _ in 0..600 {
            life.advance(1.0 / 60.0, Quat::IDENTITY, Vec3::Y);
            let [left, right] = life.drifted(0.0);
            most = most.max(left.length()).max(right.length());
            apart = apart.max((left - right).length());
        }
        assert!(most <= DRIFT.length() + 1e-6 && most > 0.002, "{most}");
        assert!(apart > 0.002, "the two hands out of step");
        assert_eq!(life.drifted(1.0), [Vec3::ZERO; 2], "none at a run");
        // Each seat's own, the same every time.
        assert_eq!(ArmLife::new(5), ArmLife::new(5));
        assert_ne!(ArmLife::new(5).drift, ArmLife::new(6).drift);
    }

    #[test]
    fn a_strike_comes_in_past_its_reach_and_back_the_rest_never_past() {
        let most = |ease: Ease| {
            (0..=100)
                .map(|t| ease.at(t as f32 / 100.0))
                .fold(0.0, f32::max)
        };
        for arm_move in ArmMove::ALL {
            let (ease, seconds) = coming(arm_move);
            assert!(seconds > 0.05 && seconds < 0.4, "{arm_move:?}");
            assert_eq!(ease.at(0.0), 0.0);
            assert!((ease.at(1.0) - 1.0).abs() < 1e-6, "{arm_move:?}");
            if !matches!(arm_move, ArmMove::Shove | ArmMove::Stagger) {
                assert!(most(ease) <= 1.0 + 1e-6, "{arm_move:?}");
            }
        }
        let strike = most(coming(ArmMove::Shove).0);
        assert!((1.05..1.15).contains(&strike), "{strike}");
        // Out of its last pose fast, not linearly: half way in a fifth of its time.
        assert!(coming(ArmMove::Shove).0.at(0.2) > 0.5);
        // A wind-up eases in and out: slow at either end.
        let windup = coming(ArmMove::Windup).0;
        assert!(windup.at(0.1) < 0.05 && windup.at(0.9) > 0.95);
    }
}
