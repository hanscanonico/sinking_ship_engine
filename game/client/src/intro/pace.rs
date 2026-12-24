//! How fast a shot runs her match, and which of its seconds that makes it (ADR 0449).

use serde::Deserialize;

/// Times the match's own.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Pace {
    Even(f64),
    /// By the shot's second, gone between evenly: she hangs, and then gathers way.
    Turns(Vec<[f64; 2]>),
}

impl Default for Pace {
    fn default() -> Pace {
        Pace::Even(1.0)
    }
}

impl Pace {
    pub fn turns(&self) -> bool {
        matches!(self, Pace::Turns(_))
    }

    /// Whether it ever goes on, and its seconds are in order.
    pub fn runs(&self) -> bool {
        match self {
            Pace::Even(pace) => *pace > 0.0,
            Pace::Turns(turns) => {
                let on = turns.iter().all(|&[_, pace]| pace > 0.0);
                on && !turns.is_empty() && turns.windows(2).all(|two| two[0][0] < two[1][0])
            }
        }
    }

    pub fn most(&self) -> f64 {
        match self {
            Pace::Even(pace) => *pace,
            Pace::Turns(turns) => turns.iter().map(|&[_, pace]| pace).fold(0.0, f64::max),
        }
    }

    pub fn at(&self, seconds: f64) -> f64 {
        let turns = match self {
            Pace::Even(pace) => return *pace,
            Pace::Turns(turns) => turns,
        };
        let after = turns.partition_point(|&[at, _]| at <= seconds);
        match (after.checked_sub(1).map(|was| turns[was]), turns.get(after)) {
            (Some([from, slow]), Some(&[to, fast])) => {
                slow + (fast - slow) * (seconds - from) / (to - from)
            }
            (Some([_, pace]), None) | (None, Some(&[_, pace])) => pace,
            (None, None) => 1.0,
        }
    }

    /// Seconds of match gone by at a second of the shot's.
    pub fn ran(&self, seconds: f64) -> f64 {
        let mut ran = 0.0;
        for [from, to] in self.stretches() {
            if seconds <= to {
                return ran + (seconds - from) * (self.at(from) + self.at(seconds)) / 2.0;
            }
            ran += (to - from) * (self.at(from) + self.at(to)) / 2.0;
        }
        ran
    }

    /// The shot's second at which so many of the match's have gone by.
    pub fn second(&self, ran: f64) -> f64 {
        let mut left = ran;
        for [from, to] in self.stretches() {
            let (slow, fast) = (self.at(from), self.at(to));
            let whole = (to - from) * (slow + fast) / 2.0;
            if left <= whole {
                let gathers = if to.is_finite() {
                    (fast - slow) / (to - from)
                } else {
                    0.0
                };
                let then = (slow * slow + 2.0 * gathers * left).max(0.0).sqrt();
                return from + 2.0 * left / (slow + then);
            }
            left -= whole;
        }
        f64::INFINITY
    }

    /// From its first second on, each run between two of its turns, and for ever from the last.
    fn stretches(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        let turns = match self {
            Pace::Even(_) => &[][..],
            Pace::Turns(turns) => turns,
        };
        let ends = turns.iter().map(|&[at, _]| at).filter(|&at| at > 0.0);
        let mut from = 0.0;
        (ends.chain([f64::INFINITY])).map(move |to| [std::mem::replace(&mut from, to), to])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pace(told: &str) -> Pace {
        serde_json::from_str(told).expect("a pace")
    }

    #[test]
    fn a_shot_at_an_even_pace_is_as_many_times_the_match() {
        let even = pace("8");
        assert!(even.runs() && !even.turns());
        assert_eq!(
            (even.at(3.0), even.ran(3.0), even.second(24.0)),
            (8.0, 24.0, 3.0)
        );
        assert_eq!(even.second(-8.0), -1.0, "before it opens");
    }

    #[test]
    fn she_hangs_and_gathers_way_and_the_shots_seconds_go_by_evenly() {
        let hangs = pace("[[0, 2], [2, 2], [6, 10], [9, 10]]");
        assert!(hangs.runs() && hangs.turns());
        assert_eq!((hangs.most(), pace("8").most()), (10.0, 8.0));
        assert_eq!(
            [hangs.at(1.0), hangs.at(4.0), hangs.at(20.0)],
            [2.0, 6.0, 10.0]
        );
        assert_eq!(
            [hangs.ran(2.0), hangs.ran(6.0), hangs.ran(8.0)],
            [4.0, 28.0, 48.0]
        );
        for tenth in -10..150 {
            let second = f64::from(tenth) / 10.0;
            let back = hangs.second(hangs.ran(second));
            assert!((back - second).abs() < 1e-9, "{second} s is {back} s");
        }
    }

    #[test]
    fn a_pace_that_stands_or_goes_back_is_none() {
        for told in ["0", "-1", "[]", "[[0, 1], [2, 0]]", "[[2, 1], [1, 1]]"] {
            assert!(!pace(told).runs(), "{told}");
        }
    }
}
