//! A foot that comes down stays there till it is lifted or left behind, then steps (ADR 0516).

use glam::Vec3;
use std::f32::consts::PI;

/// Metres over its floor a foot is down under, and up again over.
const DOWN: f32 = 0.045;
const UP: f32 = 0.075;

/// Metres its clip's place gets from a held foot before it steps, and before it waits for no other.
const LEFT: f32 = 0.3;
const FAR: f32 = 0.5;

/// Metres over its clip's place, a body going down a stair, that a held foot is let go at.
const OVER: f32 = 0.12;

/// Metres past which it was put elsewhere, and is there at once.
const GONE: f32 = 1.2;

/// Seconds a step takes, and metres it lifts a foot that was left the whole way.
const STEP: f32 = 0.16;
const LIFT: f32 = 0.09;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Foot {
    /// As its clip has it.
    #[default]
    Free,
    Held(Vec3),
    /// From `off` its clip's place, `lifted` if still down as it was left.
    Stepping {
        off: Vec3,
        lifted: bool,
        on: f32,
    },
}

/// Both feet of a figure, left and right, in the space of the deck they stand on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootHolds {
    feet: [Foot; 2],
    down: [bool; 2],
}

impl FootHolds {
    /// Where each foot goes: `wanted` its clip's place, `over` the metres that is over its floor.
    pub fn step(&mut self, wanted: [Vec3; 2], over: [Option<f32>; 2], seconds: f32) -> [Vec3; 2] {
        let mut goals = wanted;
        for side in 0..2 {
            let to = wanted[side];
            self.down[side] = over[side].is_some_and(|over| {
                let under = if self.down[side] { UP } else { DOWN };
                over < under
            });
            let down = self.down[side];
            let other_steps = matches!(self.feet[1 - side], Foot::Stepping { lifted: true, .. });
            let foot = match self.feet[side] {
                Foot::Free if down => Foot::Held(to),
                Foot::Free => Foot::Free,
                Foot::Held(at) => {
                    let off = at - to;
                    let far = if other_steps { FAR } else { LEFT };
                    let left = off.length() > far || off.y > OVER;
                    if off.length() > GONE {
                        Foot::Free
                    } else if left || !down {
                        let lifted = down;
                        Foot::Stepping {
                            off,
                            lifted,
                            on: 0.0,
                        }
                    } else {
                        Foot::Held(at)
                    }
                }
                Foot::Stepping { off, lifted, on } => {
                    let on = on + seconds / STEP;
                    if on < 1.0 {
                        Foot::Stepping { off, lifted, on }
                    } else if down {
                        Foot::Held(to)
                    } else {
                        Foot::Free
                    }
                }
            };
            self.feet[side] = foot;
            goals[side] = match foot {
                Foot::Free => to,
                Foot::Held(at) => at,
                Foot::Stepping { off, lifted, on } => {
                    let left = 1.0 - on * on * (3.0 - 2.0 * on);
                    let share = (off.length() / LEFT).min(1.0) * f32::from(lifted);
                    to + off * left + Vec3::Y * (LIFT * share * (PI * on).sin())
                }
            };
        }
        goals
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(by: Vec3) -> Vec3 {
        by.with_y(0.0)
    }

    const STEP_OF: f32 = 1.0 / 60.0;
    const APART: Vec3 = Vec3::new(0.0, 0.0, 0.2);

    fn both(at: Vec3) -> [Vec3; 2] {
        [at - APART, at + APART]
    }

    #[test]
    fn a_foot_that_is_down_stays_as_the_body_goes_on_and_eases_back_once_lifted() {
        let mut holds = FootHolds::default();
        let down = [Some(0.0); 2];
        assert_eq!(
            holds.step(both(Vec3::ZERO), down, STEP_OF),
            both(Vec3::ZERO)
        );
        let on = Vec3::X * 0.2;
        assert_eq!(holds.step(both(on), down, STEP_OF), both(Vec3::ZERO));

        // Lifted by its clip, the left goes back to it with no step of its own.
        let up = [Some(0.2), Some(0.0)];
        let raised = both(on).map(|at| at + Vec3::Y * 0.2);
        let mut last = holds.step([raised[0], both(on)[1]], up, STEP_OF)[0];
        assert!(last.x < 0.02, "{last}");
        for _ in 0..12 {
            let now = holds.step([raised[0], both(on)[1]], up, STEP_OF)[0];
            assert!(now.x >= last.x && now.x - last.x < 0.05, "{last} to {now}");
            assert!(now.y >= last.y && now.y - last.y < 0.05, "{last} to {now}");
            last = now;
        }
        assert_eq!(last, raised[0]);
    }

    #[test]
    fn a_body_that_slides_off_steps_after_itself_a_foot_at_a_time_and_lifts_them() {
        let mut holds = FootHolds::default();
        let (mut both_up, mut highest, mut moved) = (0, 0.0_f32, 0.0_f32);
        let mut was = both(Vec3::ZERO);
        for tick in 0..240 {
            let body = Vec3::X * (0.8 * STEP_OF * tick as f32);
            let now = holds.step(both(body), [Some(0.0); 2], STEP_OF);
            let lifted = now.iter().filter(|foot| foot.y > 0.01).count();
            both_up += usize::from(lifted == 2);
            for (foot, was) in now.iter().zip(was) {
                highest = highest.max(foot.y);
                assert!(
                    level(*foot - body).length() < FAR + 0.25,
                    "{foot} of {body}"
                );
                if foot.y == 0.0 && was.y == 0.0 {
                    moved = moved.max(level(*foot - was).length());
                }
            }
            was = now;
        }
        assert_eq!(both_up, 0);
        assert!(highest > LIFT * 0.8, "{highest}");
        assert!(moved < 0.02, "a foot down slid {moved} in a tick");
    }

    /// Its clip's foot goes out over a stairwell, the deck below 2.4 m down.
    #[test]
    fn a_foot_held_at_a_brink_is_never_higher_than_a_step_lifts_it() {
        let mut holds = FootHolds::default();
        holds.step(both(Vec3::ZERO), [Some(0.0); 2], STEP_OF);
        for tick in 0..40 {
            let on = both(Vec3::X * (0.02 * tick as f32));
            let over = Some(if tick < 5 { 0.0 } else { 2.4 });
            for foot in holds.step(on, [over; 2], STEP_OF) {
                assert!((0.0..=LIFT).contains(&foot.y), "{foot} at {tick}");
            }
        }
    }

    #[test]
    fn a_figure_put_elsewhere_has_its_feet_there_at_once_and_none_are_held_over_no_floor() {
        let mut holds = FootHolds::default();
        holds.step(both(Vec3::ZERO), [Some(0.0); 2], STEP_OF);
        let there = both(Vec3::X * 9.0);
        assert_eq!(holds.step(there, [Some(0.0); 2], STEP_OF), there);

        let mut holds = FootHolds::default();
        for tick in 0..30 {
            let at = both(Vec3::X * 0.1 * tick as f32);
            assert_eq!(holds.step(at, [None; 2], STEP_OF), at);
        }
    }
}
