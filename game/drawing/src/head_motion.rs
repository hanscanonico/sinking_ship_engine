//! The head over the body that carries it: it steps, leans, lands and floats; drawn only.

use crate::arm_poses::{self, RUN_PACE};
use crate::figure_spring::{self, Spring};
use crate::stride::Stride;
use glam::Vec3;
use sim::player_state::PlayerBody;
use std::f32::consts::TAU;

/// Metres it comes down between two footfalls at a run; down only, so it keeps to the eye's room.
pub(crate) const STEP_DIP: f32 = 0.028;
/// Degrees at a run: over onto each foot, and a nod with each.
pub(crate) const STEP_ROLL: f32 = 0.35;
pub(crate) const STEP_NOD: f32 = 0.18;

/// Degrees leaned into a sidestep at a run's pace, and the seconds it takes.
pub(crate) const LEAN: f32 = 1.4;
pub(crate) const LEAN_SECONDS: f32 = 0.35;

/// m/s fallen: no landing under the first, the whole of one at the second.
pub(crate) const LAND_FROM: f32 = 2.5;
pub(crate) const LAND_WHOLE: f32 = 10.0;
/// The whole of one: metres down, degrees of nod, and the seconds back up.
pub(crate) const LAND_DIP: f32 = 0.16;
pub(crate) const LAND_NOD: f32 = 3.0;
pub(crate) const LAND_SECONDS: f32 = 0.45;

/// Degrees a swimmer's head rolls and nods with the sea, and how often (Hz).
pub(crate) const FLOAT_ROLL: f32 = 1.1;
pub(crate) const FLOAT_NOD: f32 = 0.7;
pub(crate) const FLOAT_HZ: [f32; 2] = [0.21, 0.33];

/// Degrees across the lens opens at most, over this many m/s past a run.
pub(crate) const WIDEN: f32 = 7.0;
pub(crate) const WIDEN_OVER: f32 = 6.0;
pub(crate) const WIDEN_SECONDS: f32 = 0.6;

/// What the body does this frame, along its own floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Felt {
    pub body: PlayerBody,
    /// m/s along its floor, and how much of it toward the look's right.
    pub speed: f32,
    pub aside: f32,
    /// m/s down.
    pub falling: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    /// Metres under where the eye stands; never below 0.
    pub lower: f32,
    /// Pitch, yaw and roll in radians, as `ViewKick::offset`.
    pub turn: Vec3,
    /// Degrees across the lens is wider.
    pub widen: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HeadMotion {
    seat: Option<usize>,
    stride: Stride,
    lean: Spring<f32>,
    landing: Spring<f32>,
    widen: Spring<f32>,
    /// 0 to 1, how far it floats rather than stands.
    floating: Spring<f32>,
    clock: f32,
    /// The fastest it fell since it was last on its feet.
    fell: f32,
}

impl HeadMotion {
    /// `strength` 0 (still) to 1, the view kick's setting; another seat's head starts still.
    pub fn step(&mut self, seat: usize, felt: &Felt, strength: f32, seconds: f32) -> Head {
        let fresh = self.seat != Some(seat);
        if fresh {
            *self = HeadMotion {
                seat: Some(seat),
                ..HeadMotion::default()
            };
        }
        let grounded = felt.body == PlayerBody::Grounded;
        let swims = felt.body == PlayerBody::Swimming;
        let pace = if grounded {
            arm_poses::pace(felt.speed)
        } else {
            0.0
        };
        self.stride.step(pace, !fresh, seconds);
        self.land(grounded, swims, felt.falling);

        let leaned = if grounded {
            (felt.aside / RUN_PACE).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let fast = if swims {
            0.0
        } else {
            ((felt.speed.max(felt.falling) - RUN_PACE) / WIDEN_OVER).clamp(0.0, 1.0)
        };
        let lean = self
            .lean
            .step(leaned, figure_spring::omega(LEAN_SECONDS), seconds);
        let widen = self
            .widen
            .step(fast, figure_spring::omega(WIDEN_SECONDS), seconds);
        let landing = self
            .landing
            .step(0.0, figure_spring::omega(LAND_SECONDS), seconds)
            .max(0.0);
        let floating = self
            .floating
            .step(f32::from(swims), figure_spring::omega(1.0), seconds);
        self.clock += seconds;

        let turn = self.stride.at * TAU;
        let pace = self.stride.pace;
        let float = |hz: f32| (self.clock * hz * TAU).sin() * floating;
        let pitch = -STEP_NOD * pace * (2.0 * turn).sin() - LAND_NOD * landing
            + FLOAT_NOD * float(FLOAT_HZ[1]);
        let roll = STEP_ROLL * pace * turn.sin() - LEAN * lean + FLOAT_ROLL * float(FLOAT_HZ[0]);
        let dip = STEP_DIP * pace * (0.5 - 0.5 * (2.0 * turn).cos());
        let strength = strength.clamp(0.0, 1.0);
        Head {
            lower: (dip + LAND_DIP * landing) * strength,
            turn: Vec3::new(pitch.to_radians(), 0.0, roll.to_radians()) * strength,
            widen: WIDEN * widen * strength,
        }
    }

    fn land(&mut self, grounded: bool, swims: bool, falling: f32) {
        if !grounded {
            // The sea takes a fall: no landing on a deck after it.
            self.fell = if swims { 0.0 } else { self.fell.max(falling) };
            return;
        }
        let hard = ((self.fell - LAND_FROM) / (LAND_WHOLE - LAND_FROM)).clamp(0.0, 1.0);
        self.fell = 0.0;
        if hard > 0.0 {
            // A critically damped spring struck at `v` peaks at v / (e omega).
            let omega = figure_spring::omega(LAND_SECONDS);
            self.landing.rate += hard * omega * std::f32::consts::E;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn felt(body: PlayerBody, speed: f32, aside: f32, falling: f32) -> Felt {
        Felt {
            body,
            speed,
            aside,
            falling,
        }
    }

    fn run(head: &mut HeadMotion, felt: &Felt, strength: f32, seconds: f32) -> Vec<Head> {
        (0..(seconds / FRAME).round() as usize)
            .map(|_| head.step(0, felt, strength, FRAME))
            .collect()
    }

    #[test]
    fn a_body_standing_still_holds_its_head_still() {
        let still = felt(PlayerBody::Grounded, 0.0, 0.0, 0.0);
        for head in run(&mut HeadMotion::default(), &still, 1.0, 2.0) {
            assert_eq!(head, Head::default());
        }
    }

    #[test]
    fn a_run_dips_twice_a_stride_and_only_ever_down() {
        let running = felt(PlayerBody::Grounded, RUN_PACE, 0.0, 0.0);
        let heads = run(&mut HeadMotion::default(), &running, 1.0, 3.0);
        assert!(heads
            .iter()
            .all(|h| (0.0..=STEP_DIP + 1e-5).contains(&h.lower)));
        let most = heads.iter().map(|h| h.lower).fold(0.0, f32::max);
        assert!(most > 0.9 * STEP_DIP, "{most}");
        let footfalls = heads
            .windows(3)
            .filter(|w| w[1].lower > w[0].lower && w[1].lower >= w[2].lower)
            .count();
        // RUN_PACE over STRIDE_LENGTH strides a second, two steps each, for 3 s.
        assert!((8..=9).contains(&footfalls), "{footfalls}");
    }

    #[test]
    fn it_leans_into_a_sidestep_and_comes_back() {
        let mut head = HeadMotion::default();
        let right = felt(PlayerBody::Airborne, 0.0, 0.0, 0.0);
        head.step(0, &right, 1.0, FRAME);
        let strafing = felt(PlayerBody::Grounded, RUN_PACE, RUN_PACE, 0.0);
        let leaned = run(&mut head, &strafing, 1.0, 1.0);
        let mean = leaned[30..].iter().map(|h| h.turn.z).sum::<f32>() / 30.0;
        assert!((mean.to_degrees() + LEAN).abs() < 0.3, "{mean}");
        let still = felt(PlayerBody::Grounded, 0.0, 0.0, 0.0);
        let after = run(&mut head, &still, 1.0, 2.0);
        assert!(after.last().unwrap().turn.length() < 1e-3);
    }

    #[test]
    fn a_fall_is_landed_as_hard_as_it_was_and_a_step_down_not_at_all() {
        let peak = |falling: f32| {
            let mut head = HeadMotion::default();
            head.step(
                0,
                &felt(PlayerBody::Airborne, 0.0, 0.0, falling),
                1.0,
                FRAME,
            );
            let still = felt(PlayerBody::Grounded, 0.0, 0.0, 0.0);
            let heads = run(&mut head, &still, 1.0, 2.0);
            assert!(heads.last().unwrap().lower < 1e-3, "back up");
            heads.iter().map(|h| h.lower).fold(0.0, f32::max)
        };
        assert_eq!(peak(LAND_FROM), 0.0);
        let (jump, fall) = (peak(6.0), peak(40.0));
        assert!(jump > 0.03 && jump < fall, "{jump} {fall}");
        assert!(fall <= LAND_DIP * 1.01 && fall > LAND_DIP * 0.9, "{fall}");
    }

    #[test]
    fn the_sea_takes_a_fall() {
        let mut head = HeadMotion::default();
        head.step(0, &felt(PlayerBody::Airborne, 0.0, 0.0, 12.0), 1.0, FRAME);
        head.step(0, &felt(PlayerBody::Swimming, 0.0, 0.0, 0.0), 1.0, FRAME);
        let still = felt(PlayerBody::Grounded, 0.0, 0.0, 0.0);
        assert!(run(&mut head, &still, 1.0, 1.0)
            .iter()
            .all(|h| h.lower == 0.0));
    }

    #[test]
    fn the_lens_opens_past_a_run_and_never_under_it() {
        let mut head = HeadMotion::default();
        let running = felt(PlayerBody::Grounded, RUN_PACE, 0.0, 0.0);
        assert!(run(&mut head, &running, 1.0, 1.0)
            .iter()
            .all(|h| h.widen == 0.0));
        let sliding = felt(PlayerBody::Grounded, 30.0, 0.0, 0.0);
        let widest = run(&mut head, &sliding, 1.0, 3.0).last().unwrap().widen;
        assert!((widest - WIDEN).abs() < 0.05, "{widest}");
    }

    #[test]
    fn the_view_kick_setting_at_nought_holds_it_still_and_another_seat_starts_afresh() {
        let mut head = HeadMotion::default();
        let sliding = felt(PlayerBody::Grounded, 12.0, 6.0, 0.0);
        for at in run(&mut head, &sliding, 0.0, 1.0) {
            assert_eq!((at.lower, at.turn.length(), at.widen), (0.0, 0.0, 0.0));
        }
        let still = felt(PlayerBody::Grounded, 0.0, 0.0, 0.0);
        assert_eq!(head.step(5, &still, 1.0, FRAME), Head::default());
    }

    #[test]
    fn it_moves_alike_whatever_the_frame_rate() {
        let strafing = felt(PlayerBody::Grounded, 9.0, 3.0, 0.0);
        let after = |frames: usize| {
            let mut head = HeadMotion::default();
            let mut last = Head::default();
            for _ in 0..frames {
                last = head.step(0, &strafing, 1.0, 1.0 / frames as f32);
            }
            last
        };
        let (slow, fast) = (after(30), after(240));
        assert!((slow.widen - fast.widen).abs() < 0.02);
        assert!((slow.turn - fast.turn).length() < 2e-3);
    }
}
