//! How her frame moves, as what hangs or swings aboard her feels it: the world's gravity less
//! her own acceleration at a point of her, in her ship space. A thing hung from her is pulled
//! by what is left — its way says which way it hangs, and how that changes says how it swings:
//! a list leans the pull over her deck, a lurch or a roll shoves what hangs high over her turn's
//! middle one way and then the other.
//!
//! Her acceleration is read off her poses tick by tick (`tick`: the last three, a piece's
//! turn and place in the world at each), as how fast her turn and her place change from one
//! tick to the next and how fast that changes: the same between two ticks, however many frames
//! are drawn between them. A pose that jumps — a seek, a piece breaking away, ticks far apart —
//! shoves no harder than MOST_SHOVE and MOST_SPIN_RATE; ticks further apart than LONGEST_GAP,
//! or one back from the last, start it again. Presentation only, from the poses as drawn.

use crate::maths::GRAVITY;
use glam::{Quat, Vec3};

/// The most of her own acceleration a thing aboard is shoved by, m/s², and the most her turn
/// speeds up or slows, rad/s².
pub(crate) const MOST_SHOVE: f32 = 3.0;
pub(crate) const MOST_SPIN_RATE: f32 = 0.8;

/// Ticks further apart than this, in seconds of the match, are not one motion.
pub(crate) const LONGEST_GAP: f64 = 0.5;

/// Her frame at a tick: when, how it is turned, and where its origin is, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    seconds: f64,
    turn: Quat,
    at: Vec3,
}

/// One frame of hers (her whole ship's, or a piece's once she parts) and how it moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HerMotion {
    samples: Vec<Sample>,
    /// How fast she turns (rad/s about the way given), how fast that changes, and how fast her
    /// origin speeds up, in the world, as the last ticks have it.
    spin: Vec3,
    spin_rate: Vec3,
    shove: Vec3,
}

impl HerMotion {
    pub fn new() -> HerMotion {
        HerMotion::default()
    }

    /// Forgets how she moved: a seek, or her frame changed.
    pub fn clear(&mut self) {
        *self = HerMotion::default();
    }

    /// Her frame at a tick of the match: its turn and its origin in the world. The same tick
    /// again is taken as it is now.
    pub fn tick(&mut self, seconds: f64, turn: Quat, at: Vec3) {
        if let Some(last) = self.samples.last() {
            if seconds == last.seconds {
                self.samples.pop();
            } else if seconds < last.seconds || seconds - last.seconds > LONGEST_GAP {
                self.clear();
            }
        }
        self.samples.push(Sample {
            seconds,
            turn: turn.normalize(),
            at,
        });
        if self.samples.len() > 3 {
            self.samples.remove(0);
        }

        self.spin = Vec3::ZERO;
        self.spin_rate = Vec3::ZERO;
        self.shove = Vec3::ZERO;
        let n = self.samples.len();
        if n >= 2 {
            self.spin = spin(&self.samples[n - 2], &self.samples[n - 1]);
        }
        if n == 3 {
            let [a, b, c] = [self.samples[0], self.samples[1], self.samples[2]];
            let between = ((c.seconds - a.seconds) * 0.5) as f32;
            let before = spin(&a, &b);
            self.spin_rate = ((self.spin - before) / between).clamp_length_max(MOST_SPIN_RATE);
            let speed =
                |from: &Sample, to: &Sample| (to.at - from.at) / (to.seconds - from.seconds) as f32;
            self.shove = ((speed(&b, &c) - speed(&a, &b)) / between).clamp_length_max(MOST_SHOVE);
        }
    }

    /// How fast she turns, rad/s, in the world.
    pub fn spin(&self) -> Vec3 {
        self.spin
    }

    /// How fast her turn speeds up, rad/s², and her origin, m/s², in the world.
    pub fn spin_rate(&self) -> Vec3 {
        self.spin_rate
    }

    pub fn shove(&self) -> Vec3 {
        self.shove
    }

    /// Her turn at a time of the match, between her last two ticks (held at either end); None
    /// before her first.
    pub fn turn_at(&self, seconds: f64) -> Option<Quat> {
        let n = self.samples.len();
        match n {
            0 => None,
            1 => Some(self.samples[0].turn),
            _ => {
                let (a, b) = (&self.samples[n - 2], &self.samples[n - 1]);
                let share = ((seconds - a.seconds) / (b.seconds - a.seconds)).clamp(0.0, 1.0);
                Some(a.turn.slerp(b.turn, share as f32))
            }
        }
    }

    /// What pulls a thing aboard at a point of her ship space, m/s², in her ship space, her
    /// turned as given: the world's gravity less her acceleration there.
    pub fn felt(&self, turn: Quat, point: Vec3) -> Vec3 {
        let out = turn * point;
        let moving = self.shove + self.spin_rate.cross(out) + self.spin.cross(self.spin.cross(out));
        turn.inverse() * (Vec3::NEG_Y * GRAVITY - moving)
    }
}

/// How fast her turn goes from one tick to the next, rad/s about the way given, in the world:
/// the short way round.
fn spin(from: &Sample, to: &Sample) -> Vec3 {
    let mut between = to.turn * from.turn.inverse();
    if between.w < 0.0 {
        between = -between;
    }
    let (axis, angle) = between.normalize().to_axis_angle();
    if !angle.is_finite() || angle < 1e-7 {
        return Vec3::ZERO;
    }
    axis * (angle / (to.seconds - from.seconds) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: f64 = 1.0 / 30.0;

    #[test]
    fn a_ship_at_rest_pulls_only_down() {
        let mut motion = HerMotion::new();
        for tick in 0..5 {
            motion.tick(
                tick as f64 * TICK,
                Quat::IDENTITY,
                Vec3::new(3.0, -2.0, 1.0),
            );
        }
        let felt = motion.felt(Quat::IDENTITY, Vec3::new(40.0, 10.0, 5.0));
        assert!((felt - Vec3::NEG_Y * GRAVITY).length() < 1e-4, "{felt}");
    }

    #[test]
    fn a_steady_list_leans_the_pull_over_her_deck() {
        let mut motion = HerMotion::new();
        let listed = Quat::from_rotation_x(10f32.to_radians());
        for tick in 0..5 {
            motion.tick(tick as f64 * TICK, listed, Vec3::ZERO);
        }
        let felt = motion.felt(listed, Vec3::new(0.0, 10.0, 0.0));
        let down = listed.inverse() * Vec3::NEG_Y;
        assert!(felt.normalize().angle_between(down) < 1e-4);
        assert!(felt.z.abs() > 1.0, "toward her side: {felt}");
    }

    #[test]
    fn a_roll_speeding_up_shoves_what_hangs_high_over_it() {
        let mut motion = HerMotion::new();
        // Her roll about her length speeding up at 0.2 rad/s².
        for tick in 0..4 {
            let t = tick as f64 * TICK;
            let angle = 0.5 * 0.2 * (t * t) as f32;
            motion.tick(t, Quat::from_rotation_x(angle), Vec3::ZERO);
        }
        assert!(
            (motion.spin_rate().x - 0.2).abs() < 1e-2,
            "{}",
            motion.spin_rate()
        );
        let turn = motion.turn_at(3.0 * TICK).expect("turned");
        let high = motion.felt(turn, Vec3::new(0.0, 15.0, 0.0));
        let low = motion.felt(turn, Vec3::ZERO);
        // α × r: 0.2 × 15 m = 3 m/s² across her at the masthead, none at her origin.
        assert!((high.z - low.z).abs() > 2.5, "{high} {low}");
    }

    #[test]
    fn a_jump_shoves_no_harder_than_its_most() {
        let mut motion = HerMotion::new();
        motion.tick(0.0, Quat::IDENTITY, Vec3::ZERO);
        motion.tick(TICK, Quat::IDENTITY, Vec3::ZERO);
        motion.tick(
            2.0 * TICK,
            Quat::from_rotation_z(1.0),
            Vec3::new(0.0, 30.0, 0.0),
        );
        assert!(motion.shove().length() <= MOST_SHOVE + 1e-4);
        assert!(motion.spin_rate().length() <= MOST_SPIN_RATE + 1e-4);
    }

    #[test]
    fn a_seek_starts_it_again() {
        let mut motion = HerMotion::new();
        for tick in 0..3 {
            motion.tick(
                tick as f64 * TICK,
                Quat::from_rotation_x(tick as f32 * 0.01),
                Vec3::ZERO,
            );
        }
        assert!(motion.spin().length() > 0.0);
        motion.tick(0.0, Quat::IDENTITY, Vec3::ZERO);
        assert_eq!(motion.spin(), Vec3::ZERO);
        assert_eq!(motion.turn_at(5.0), Some(Quat::IDENTITY));
    }
}
