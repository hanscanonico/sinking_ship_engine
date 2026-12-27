//! The moments of a match the score marks.

use sim::ticks::Ticks;
use sound::score::Moment;

/// Where the match stands, as the score's moments are told from it.
#[derive(Clone, Copy, Default)]
pub(super) struct Standing {
    pub(super) tick: i32,
    /// The tick of the ice.
    pub(super) hit: Option<i32>,
    pub(super) left: usize,
    /// The seat whose going out is marked, and whether it has.
    pub(super) seat: i32,
    pub(super) out: bool,
}

/// What the score has marked of the match, so that each moment is told once.
#[derive(Default)]
pub(super) struct Turns {
    last: Standing,
    struck: bool,
}

impl Turns {
    /// `tick` is over a second before the last marked: a replay was sought back.
    pub(super) fn sought_back(&self, tick: i32) -> bool {
        tick + Ticks::RATE < self.last.tick
    }

    /// A moment is one lived through: a replay sought past it is not told of it.
    pub(super) fn of(&mut self, now: Standing, lead: f32, pace: f32) -> Option<(Moment, f32)> {
        let last = std::mem::replace(&mut self.last, now);
        let lived = (0..=Ticks::RATE).contains(&(now.tick - last.tick));
        if let Some(hit) = now.hit {
            let within = (hit - now.tick) as f32 / (Ticks::RATE as f32 * pace);
            if !self.struck && within <= lead {
                self.struck = true;
                // A frame or two late is still with the blow.
                return (within > -0.3).then_some((Moment::Struck, within));
            }
            self.struck &= now.tick >= last.tick || within <= lead;
        }
        if !lived {
            return None;
        }
        if last.left > 2 && now.left == 2 {
            return Some((Moment::TwoLeft, 0.0));
        }
        let went = now.out && !last.out && now.seat == last.seat;
        (went && now.left > 2).then_some((Moment::Out, 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_moment_is_told_once_and_only_as_it_is_lived() {
        let mut turns = Turns::default();
        let mut at =
            |tick: i32, left: usize, out: bool| turns.of(standing(tick, left, out), 0.6, 1.0);
        assert_eq!(at(10, 8, false), None);
        assert_eq!(at(20, 8, false), None);
        let (moment, within) = at(282, 8, false).expect("ahead of the ice");
        assert_eq!(moment, Moment::Struck);
        assert!((within - 0.6).abs() < 1e-6);
        assert_eq!(at(300, 8, false), None, "once");
        assert_eq!(at(320, 5, true), Some((Moment::Out, 0.0)));
        assert_eq!(at(330, 2, true), Some((Moment::TwoLeft, 0.0)));
        assert_eq!(at(340, 2, true), None);
        // Sought back to before the ice, then past everything.
        assert_eq!(at(100, 8, false), None);
        assert_eq!(at(9_000, 2, true), None);
    }

    /// Struck at tick 300.
    fn standing(tick: i32, left: usize, out: bool) -> Standing {
        Standing {
            tick,
            hit: Some(300),
            left,
            seat: 0,
            out,
        }
    }

    #[test]
    fn a_replay_run_fast_asks_for_the_ice_as_long_before_it_is_heard() {
        let mut turns = Turns::default();
        assert_eq!(turns.of(standing(200, 8, false), 0.6, 4.0), None);
        let (moment, within) = turns
            .of(standing(228, 8, false), 0.6, 4.0)
            .expect("the ice");
        assert_eq!(moment, Moment::Struck);
        assert!((within - 0.6).abs() < 1e-6, "{within}");
        let slowed = turns.of(standing(230, 8, false), 0.6, 1.0);
        assert_eq!(slowed, None);
        assert_eq!(turns.of(standing(290, 8, false), 0.6, 1.0), None, "once");
    }

    #[test]
    fn a_match_watched_marks_the_watched_seats_going_out_not_a_change_of_eyes() {
        let mut turns = Turns::default();
        let mut watch = |tick: i32, seat: i32, out: bool| {
            let now = Standing {
                seat,
                ..standing(tick, 5, out)
            };
            turns.of(now, 0.6, 1.0)
        };
        assert_eq!(watch(400, 5, false), None);
        assert_eq!(watch(410, 3, true), None, "eyes on a seat long out");
        assert_eq!(watch(420, 5, false), None);
        assert_eq!(watch(430, 5, true), Some((Moment::Out, 0.0)));
    }
}
