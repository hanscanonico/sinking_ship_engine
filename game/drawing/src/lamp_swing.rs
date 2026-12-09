//! How her rooms' hanging lamps swing (Unity's `LampSwing`; the Godot game's ShipLamp swing): a
//! damped pendulum pulled toward the world's down as she stands, so a steady list leaves it
//! plumb and a lurch, a turn or her plunge sets it rocking. Every lamp of one piece of her hangs
//! from the same frame and starts at rest, so all of them swing as one: one pendulum a piece,
//! whose hang each lamp is turned by (`ShipLamps::swing`). It rests, and nothing is turned, once
//! it hangs still and she stops turning. A globe hangs in a gallery screwed to her deckhead, so
//! it is drawn tilted off her deckhead's square by no more than MOST_TILT however far she lists.
//! Presentation only, from the poses as drawn.
//!
//! It is stepped in fixed steps (STEP), the time left over carried to the next call, so a
//! frame of 1/30 s swings it as four of 1/120 s do. What pulls it may be the world's down alone
//! (`step`) or the pull a thing aboard feels where it hangs (`step_felt`, `her_motion`): the
//! world's gravity less her own acceleration there, so a roll speeding up or a lurch swings it
//! as hard as it shoves its deckhead.
//!
//! A lamp hung on a cord or a stem (`on_cord`) swings as a pendulum of its length does: STIFFNESS
//! is a pendulum's of some 0.38 m.
//!
//! **Client glue.** The client swings each of her hanging lamps near the eye on its own
//! (`lamp_hang`, the client's `swinging`), stepped one STEP of the match's clock at a time
//! under what is felt where it hangs; `ShipLamps::swing` keeps Unity's one pendulum for her
//! whole ship.

use crate::maths::GRAVITY;
use glam::{Quat, Vec3};

/// How hard the hang pulls back toward plumb, and how fast a swing dies, per second.
pub(crate) const STIFFNESS: f32 = 26.0;
pub const DAMPING: f32 = 1.4;

/// Below this a swing, and how far it hangs off plumb, are still.
pub(crate) const STILL: f32 = 2e-3;

/// The step it is swung by, in seconds: a frame is stepped in as many as it holds, the rest
/// carried to the next.
pub const STEP: f32 = 1.0 / 120.0;

/// The longest a call steps it by, in seconds: a stall does not fling it.
pub(crate) const LONGEST: f32 = 0.5;

/// How far a lamp is drawn tilted off her deckhead's square at the most, in degrees.
pub(crate) const MOST_TILT: f32 = 14.0;

/// One pendulum: where it hangs and how fast that turns, in the space of the frame it hangs from.
#[derive(Clone, Copy, Debug)]
pub struct LampSwing {
    hang: Vec3,
    swing: Vec3,
    resting: bool,
    started: bool,
    /// Seconds given it not yet stepped: less than a STEP.
    left: f32,
    /// How hard its hang pulls back toward plumb, per second squared: STIFFNESS, or a
    /// pendulum's of its length (`on_cord`).
    stiffness: f32,
}

impl Default for LampSwing {
    fn default() -> Self {
        LampSwing {
            hang: Vec3::NEG_Y,
            swing: Vec3::ZERO,
            resting: true,
            started: false,
            left: 0.0,
            stiffness: STIFFNESS,
        }
    }
}

impl LampSwing {
    /// One whose pivot is so far over its weight's middle (metres): it swings as a pendulum
    /// that long, slower the longer it hangs.
    pub(crate) fn on_cord(length: f32) -> LampSwing {
        LampSwing {
            stiffness: GRAVITY / length.max(0.05),
            ..LampSwing::default()
        }
    }

    pub fn hang(&self) -> Vec3 {
        self.hang
    }

    pub fn swinging(&self) -> Vec3 {
        self.swing
    }

    /// Whether it hangs still: nothing to turn till its down moves.
    pub fn resting(&self) -> bool {
        self.resting
    }

    /// Steps it by so many seconds toward a down — the world's, in the frame it hangs from —;
    /// false when it rests and has nothing new to show. The first down it is given it hangs at,
    /// still.
    pub fn step(&mut self, down: Vec3, seconds: f32) -> bool {
        self.step_felt(down.normalize_or_zero() * GRAVITY, seconds)
    }

    /// Steps it by so many seconds under what pulls it where it hangs (m/s², in the frame it
    /// hangs from: `HerMotion::felt`); false when it rests and has nothing new to show. The
    /// first pull it is given it hangs plumb to, still.
    pub fn step_felt(&mut self, felt: Vec3, seconds: f32) -> bool {
        let pull = felt / GRAVITY;
        let down = pull.normalize_or_zero();
        if !self.started {
            self.started = true;
            self.hang = down;
            self.resting = true;
            self.left = 0.0;
            return true;
        }

        if self.resting && (down - self.hang).length() < STILL {
            self.left = 0.0;
            return false;
        }

        self.resting = false;
        let mut hang = self.hang;
        let mut swing = self.swing;
        // Steps counted whole, a hair's leeway kept for the sums' rounding.
        let given = self.left + seconds.clamp(0.0, LONGEST);
        let steps = (given / STEP + 1e-3).floor();
        let left = (given - steps * STEP).max(0.0);
        for _ in 0..steps as u32 {
            // Only the pull square to the hang turns it; its swing is kept square to it too.
            let mut towards = pull - hang;
            towards -= hang * towards.dot(hang);
            swing += ((towards * self.stiffness) - (swing * DAMPING)) * STEP;
            hang = (hang + (swing * STEP)).normalize_or_zero();
            swing -= hang * swing.dot(hang);
        }
        self.left = left;

        if swing.length() < STILL && (down - hang).length() < STILL {
            hang = down;
            swing = Vec3::ZERO;
            self.resting = true;
            self.left = 0.0;
        }

        self.hang = hang;
        self.swing = swing;
        true
    }

    /// The turn a lamp is drawn with, off the square of the frame it hangs from: from that
    /// frame's down to its hang, no further than MOST_TILT.
    pub fn turn(&self) -> Quat {
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, self.hang);
        let (axis, angle) = turn.to_axis_angle();
        let mut angle = angle.to_degrees();
        if angle > 180.0 {
            angle -= 360.0;
        }

        if angle.abs() <= MOST_TILT {
            turn
        } else {
            Quat::from_axis_angle(axis, (angle.signum() * MOST_TILT).to_radians())
        }
    }

    /// Hangs it still again at the next down it is given: a replay sought.
    pub fn reset(&mut self) {
        self.started = false;
        self.swing = Vec3::ZERO;
        self.resting = true;
        self.left = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ship_lamps::angle_deg;

    fn heeled(degrees: f32) -> Vec3 {
        // Unity's Vector3.forward is her bow: sim +X.
        Quat::from_axis_angle(Vec3::X, degrees.to_radians()) * Vec3::NEG_Y
    }

    fn angle(a: Vec3, b: Vec3) -> f32 {
        a.angle_between(b).to_degrees()
    }

    #[test]
    fn a_still_ship_leaves_its_lamps_still() {
        let mut swing = LampSwing::default();
        assert!(swing.step(Vec3::NEG_Y, 0.02), "hung, the first time");
        assert_eq!(swing.hang(), Vec3::NEG_Y);
        for _ in 0..100 {
            assert!(!swing.step(Vec3::NEG_Y, 0.02), "nothing to turn");
        }

        assert!(swing.resting());
        assert_eq!(swing.turn(), Quat::IDENTITY);
    }

    #[test]
    fn a_lurch_sets_it_rocking_till_it_hangs_plumb_again() {
        let mut swing = LampSwing::default();
        swing.step(Vec3::NEG_Y, 0.02);
        let down = heeled(10.0);
        let mut most = 0f32;
        let mut seconds = 0f32;
        while !swing.resting() || seconds == 0.0 {
            swing.step(down, 0.02);
            seconds += 0.02;
            most = most.max(angle(Vec3::NEG_Y, swing.hang()));
            assert!(seconds < 15.0, "it comes to rest");
        }

        assert!(most > 12.0, "swinging past plumb");
        assert!(seconds > 2.0, "rocking a while");
        assert!(angle(down, swing.hang()) < 0.01, "plumb at last");
        assert!(!swing.step(down, 0.02), "and still");
    }

    #[test]
    fn a_slow_frame_is_stepped_in_short_steps() {
        let mut fast = LampSwing::default();
        let mut slow = LampSwing::default();
        fast.step(Vec3::NEG_Y, 0.0);
        slow.step(Vec3::NEG_Y, 0.0);
        let down = heeled(10.0);
        for _ in 0..30 {
            fast.step(down, STEP);
        }

        slow.step(down, STEP * 30.0);
        assert!(angle(fast.hang(), slow.hang()) < 0.01);
    }

    #[test]
    fn a_frame_of_a_thirtieth_swings_it_as_four_of_a_hundred_and_twentieth() {
        let mut thirty = LampSwing::default();
        let mut hundred_twenty = LampSwing::default();
        thirty.step(Vec3::NEG_Y, 0.0);
        hundred_twenty.step(Vec3::NEG_Y, 0.0);
        for frame in 0..90 {
            let down = heeled(8.0 * (frame as f32 * 0.1).sin());
            thirty.step(down, 1.0 / 30.0);
            for _ in 0..4 {
                hundred_twenty.step(down, 1.0 / 120.0);
            }
            assert!(
                angle(thirty.hang(), hundred_twenty.hang()) < 0.05,
                "frame {frame}: {} against {}",
                thirty.hang(),
                hundred_twenty.hang()
            );
        }
    }

    #[test]
    fn her_shove_swings_it_and_it_settles_plumb_to_her_heel() {
        let mut swing = LampSwing::default();
        swing.step_felt(Vec3::NEG_Y * GRAVITY, 0.0);
        // A lurch: her deckhead shoved 2 m/s² to starboard for half a second.
        for _ in 0..15 {
            swing.step_felt(Vec3::new(0.0, -GRAVITY, -2.0), 1.0 / 30.0);
        }
        assert!(angle(Vec3::NEG_Y, swing.hang()) > 3.0, "set swinging");
        let down = heeled(6.0);
        let mut seconds = 0.0;
        let mut most = 0f32;
        while !swing.resting() {
            swing.step_felt(down * GRAVITY, 1.0 / 30.0);
            seconds += 1.0 / 30.0;
            most = most.max(angle(down, swing.hang()));
            assert!(seconds < 20.0, "it comes to rest");
        }
        assert!(most < 30.0, "bounded: {most}");
        assert!(angle(down, swing.hang()) < 0.01, "plumb to her heel");
    }

    #[test]
    fn a_deep_list_tilts_it_no_further_than_its_gallery() {
        let mut swing = LampSwing::default();
        swing.step(heeled(35.0), 0.0);
        let tilt = angle_deg(Quat::IDENTITY, swing.turn());
        assert!((tilt - MOST_TILT).abs() < 0.01, "{tilt}");
        let mut little = LampSwing::default();
        little.step(heeled(5.0), 0.0);
        let tilt = angle_deg(Quat::IDENTITY, little.turn());
        assert!(
            (tilt - 5.0).abs() < 0.01,
            "a little list as it hangs: {tilt}"
        );
    }
}
