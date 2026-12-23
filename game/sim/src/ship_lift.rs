//! A lift: its car goes its round from landing to landing until her power fails (ADR 0392).

use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::ship_power::Power;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// Its car is the box blocker of its name, whose top is the car's floor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShipLift {
    pub name: String,
    /// The decks it stops at, lowest first.
    pub landings: Vec<f64>,
    /// The line its gates slide along, jamb to jamb up an axis; each gate's two leaves meet midway.
    pub from: Vec2,
    pub to: Vec2,
    pub gate_height: f64,
    /// Share of its round gone as the match begins.
    pub ahead: f64,
}

/// Where a lift's car is at a tick, and its gates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftPose {
    pub floor: f64,
    /// The landing whose gate is not shut; every other one's is.
    pub landing: Option<usize>,
    /// How far shut that gate is.
    pub shut: f64,
}

impl LiftPose {
    /// Its gate open wide enough, or nearly, for a body to be on its way through.
    pub fn lets_through(&self) -> bool {
        self.landing.is_some() && self.shut < 0.25
    }

    pub fn gate_shut(&self, landing: usize) -> f64 {
        if self.landing == Some(landing) {
            self.shut
        } else {
            1.0
        }
    }
}

/// A stop and the way on from it.
struct Leg {
    from: usize,
    to: usize,
    /// Ticks since it came to `from`.
    since: i32,
    /// Ticks from `from` to `to`.
    way: i32,
}

impl ShipLift {
    /// Mean metres a second between two landings.
    pub const PACE: f64 = 1.0;

    /// Metres a second midway between them, as it is eased off and in.
    pub const BEST: f64 = 1.5 * Self::PACE;

    /// Ticks a gate takes to open or to shut.
    pub const SLIDE: i32 = Ticks::RATE;

    /// Ticks a gate stands open.
    pub const OPEN: i32 = 4 * Ticks::RATE;

    /// A lift that never fails.
    pub const NEVER: i32 = i32::MAX;

    /// Her lean past which a car would jam in its guides (est.).
    pub const LEAN_DEG: f64 = 10.0;

    /// Metres of water over its lowest landing a lift stops at.
    const ANKLE: f64 = 0.1;

    /// Ticks at a landing, its gate opening and shutting included.
    const STOP: i32 = Self::OPEN + (2 * Self::SLIDE);

    /// Ticks from its lowest landing up to its highest and back.
    pub fn round(&self) -> i32 {
        (0..self.legs())
            .map(|leg| Self::STOP + self.way(self.stop(leg), self.stop(leg + 1)))
            .sum()
    }

    /// Without power from `fails` on, it stands at the last landing it came to, its gate open.
    pub fn pose_at(&self, tick: i32, fails: i32) -> LiftPose {
        if fails != Self::NEVER {
            let last = self.leg_at(fails);
            let since = tick - (fails - last.since);
            if since >= 0 {
                return LiftPose {
                    floor: self.landings[last.from],
                    landing: Some(last.from),
                    shut: 1.0 - Self::slid(since),
                };
            }
        }

        let leg = self.leg_at(tick);
        let away = leg.since - Self::STOP;
        if away < 0 {
            let shutting = Self::slid(leg.since - Self::SLIDE - Self::OPEN);
            return LiftPose {
                floor: self.landings[leg.from],
                landing: Some(leg.from),
                shut: SimMath::max(1.0 - Self::slid(leg.since), shutting),
            };
        }

        let share = away as f64 / leg.way as f64;
        let eased = share * share * (3.0 - (2.0 * share));
        LiftPose {
            floor: SimMath::lerp(self.landings[leg.from], self.landings[leg.to], eased),
            landing: None,
            shut: 1.0,
        }
    }

    /// Generators lighting every landing, its pit dry and her lean short of LEAN_DEG.
    pub fn runs(&self, pose: &ShipPose, shaft: Vec2) -> bool {
        let over = |deck: f64| Vec3::new(shaft.x, deck + Self::ANKLE, shaft.y);
        let main = Power::Main as i32;
        pose.slope_deg() < Self::LEAN_DEG
            && self
                .landings
                .iter()
                .all(|&deck| pose.lit_at(over(deck)) == main)
            && pose.above_water_held(over(self.landings[0])) > 0.0
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let rises = self.landings.windows(2).all(|pair| pair[1] > pair[0]);
        if self.landings.len() < 2 || !rises {
            found.push(format!("{}'s landings do not rise", self.name));
        }

        let along = self.to - self.from;
        let straight = along.x == 0.0 || along.y == 0.0;
        if !straight || along.x + along.y <= 0.0 || self.gate_height <= 0.0 {
            found.push(format!("{}'s gates run along no axis", self.name));
        }

        found
    }

    fn slid(ticks: i32) -> f64 {
        SimMath::clamp(ticks as f64 / Self::SLIDE as f64, 0.0, 1.0)
    }

    fn legs(&self) -> usize {
        2 * (self.landings.len() - 1)
    }

    /// The landing a leg of its round starts at: up to the highest, then down again.
    fn stop(&self, leg: usize) -> usize {
        let leg = leg % self.legs();
        if leg < self.landings.len() {
            leg
        } else {
            self.legs() - leg
        }
    }

    fn way(&self, from: usize, to: usize) -> i32 {
        let metres = SimMath::abs(self.landings[to] - self.landings[from]);
        SimMath::max_i32(Ticks::from_seconds(metres / Self::PACE), 1)
    }

    fn leg_at(&self, tick: i32) -> Leg {
        let round = self.round();
        let ahead = SimMath::floor_to_int(self.ahead * round as f64);
        let mut since = (tick + ahead).rem_euclid(round);
        let mut leg = 0;
        loop {
            let (from, to) = (self.stop(leg), self.stop(leg + 1));
            let way = self.way(from, to);
            if since < Self::STOP + way {
                return Leg {
                    from,
                    to,
                    since,
                    way,
                };
            }

            since -= Self::STOP + way;
            leg += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ShipLift;
    use crate::sim_math::SimMath;
    use crate::vec2::Vec2;

    fn lift(ahead: f64) -> ShipLift {
        ShipLift {
            name: "lift".to_string(),
            landings: vec![-6.0, -3.0, 0.0, 2.75],
            from: Vec2::new(1.0, -0.5),
            to: Vec2::new(1.0, 0.5),
            gate_height: 2.0,
            ahead,
        }
    }

    #[test]
    fn it_stops_at_every_landing_up_and_down_again() {
        let lift = lift(0.0);
        let mut stops = Vec::new();
        for tick in 0..=lift.round() {
            let pose = lift.pose_at(tick, ShipLift::NEVER);
            if let Some(landing) = pose.landing {
                assert_eq!(pose.floor, lift.landings[landing], "level with its deck");
                if stops.last() != Some(&landing) {
                    stops.push(landing);
                }
            }
        }

        assert_eq!(stops, [0, 1, 2, 3, 2, 1, 0]);
    }

    #[test]
    fn a_gate_is_open_only_where_the_car_stands() {
        let lift = lift(0.3);
        let mut before = lift.pose_at(0, ShipLift::NEVER);
        for tick in 1..lift.round() {
            let pose = lift.pose_at(tick, ShipLift::NEVER);
            for (landing, &deck) in lift.landings.iter().enumerate() {
                if pose.gate_shut(landing) < 1.0 {
                    assert_eq!(pose.floor, deck, "tick {tick}");
                }

                let slid = SimMath::abs(pose.gate_shut(landing) - before.gate_shut(landing));
                assert!(slid <= 1.0 / ShipLift::SLIDE as f64 + 1e-9, "tick {tick}");
            }

            let gone = SimMath::abs(pose.floor - before.floor);
            assert!(
                gone <= 1.6 * ShipLift::PACE / 30.0,
                "{gone} m in tick {tick}"
            );
            before = pose;
        }
    }

    #[test]
    fn no_failure_catches_it_between_two_landings() {
        let lift = lift(0.0);
        for fails in 0..lift.round() {
            let mut before = lift.pose_at(fails - lift.round(), fails);
            for tick in (fails - lift.round())..(fails + (2 * lift.round())) {
                let pose = lift.pose_at(tick, fails);
                assert!(SimMath::abs(pose.floor - before.floor) < 0.06);
                if tick >= fails + ShipLift::SLIDE {
                    let landing = pose.landing.expect("it stands at a landing");
                    assert_eq!((pose.floor, pose.shut), (lift.landings[landing], 0.0));
                }

                if tick > fails + ShipLift::SLIDE {
                    assert_eq!(pose, before, "it never moves again");
                }

                before = pose;
            }
        }
    }

    #[test]
    fn a_lift_without_a_way_up_is_a_problem() {
        assert!(lift(0.0).problems().is_empty());
        let mut flat = lift(0.0);
        flat.landings = vec![1.0];
        flat.to = flat.from;
        assert_eq!(flat.problems().len(), 2);
    }
}
