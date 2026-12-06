//! How her rooms' hanging lamps swing (Unity's `LampSwing`; the Godot game's ShipLamp swing): a
//! damped pendulum pulled toward the world's down as she stands, so a steady list leaves it
//! plumb and a lurch, a turn or her plunge sets it rocking. Every lamp of one piece of her hangs
//! from the same frame and starts at rest, so all of them swing as one: one pendulum a piece,
//! whose hang each lamp is turned by (`ShipLamps::swing`). It rests, and nothing is turned, once
//! it hangs still and she stops turning. A globe hangs in a gallery screwed to her deckhead, so
//! it is drawn tilted off her deckhead's square by no more than MOST_TILT however far she lists.
//! Presentation only, from the poses as drawn.
//!
//! **Client glue.** `ShipLamps` steps it; the client hands `ShipLamps::swing` the world's down in
//! her ship space (her node's inverse rotation × −Y).

use glam::{Quat, Vec3};

/// How hard the hang pulls back toward plumb, and how fast a swing dies, per second.
pub const STIFFNESS: f32 = 26.0;
pub const DAMPING: f32 = 1.4;

/// Below this a swing, and how far it hangs off plumb, are still.
pub const STILL: f32 = 2e-3;

/// The longest step it is stepped by at once, in seconds: a slow frame is stepped in several.
pub const LONGEST_STEP: f32 = 1.0 / 60.0;

/// How far a lamp is drawn tilted off her deckhead's square at the most, in degrees.
pub const MOST_TILT: f32 = 14.0;

/// One pendulum: where it hangs and how fast that turns, in the space of the frame it hangs from.
#[derive(Clone, Copy, Debug)]
pub struct LampSwing {
    hang: Vec3,
    swing: Vec3,
    resting: bool,
    started: bool,
}

impl Default for LampSwing {
    fn default() -> Self {
        LampSwing {
            hang: Vec3::NEG_Y,
            swing: Vec3::ZERO,
            resting: true,
            started: false,
        }
    }
}

impl LampSwing {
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
        let down = down.normalize_or_zero();
        if !self.started {
            self.started = true;
            self.hang = down;
            self.resting = true;
            return true;
        }

        if self.resting && (down - self.hang).length() < STILL {
            return false;
        }

        self.resting = false;
        let mut hang = self.hang;
        let mut swing = self.swing;
        let mut seconds = seconds;
        while seconds > 0.0 {
            let step = seconds.min(LONGEST_STEP);
            seconds -= step;
            swing += (((down - hang) * STIFFNESS) - (swing * DAMPING)) * step;
            hang = (hang + (swing * step)).normalize_or_zero();
        }

        if swing.length() < STILL && (down - hang).length() < STILL {
            hang = down;
            swing = Vec3::ZERO;
            self.resting = true;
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
            fast.step(down, LONGEST_STEP);
        }

        slow.step(down, LONGEST_STEP * 30.0);
        assert!(angle(fast.hang(), slow.hang()) < 0.01);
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
