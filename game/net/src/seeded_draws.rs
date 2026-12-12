//! Draws from a seeded `SimRng` (the Unity port's `SeededDraws`): the same seed, the same
//! draws. A few of its outputs give its state away, and with it every draw to come, so it
//! never draws a room code on a server others play on.

use crate::draws::Draws;
use sim::sim_rng::SimRng;

pub struct SeededDraws {
    rng: SimRng,
}

impl SeededDraws {
    pub fn new(rng: SimRng) -> SeededDraws {
        SeededDraws { rng }
    }
}

impl Draws for SeededDraws {
    fn below(&mut self, count: i32) -> i32 {
        self.rng.randi_range(0, count - 1)
    }

    fn u32(&mut self) -> i64 {
        i64::from(self.rng.randi())
    }
}

#[cfg(test)]
mod tests {
    use super::SeededDraws;
    use crate::draws::Draws;
    use sim::sim_rng::SimRng;

    #[test]
    fn the_same_seed_draws_the_same_within_range() {
        let mut one = SeededDraws::new(SimRng::new(4));
        let mut other = SeededDraws::new(SimRng::new(4));
        for _ in 0..100 {
            let below = one.below(26);
            assert!((0..26).contains(&below));
            assert_eq!(other.below(26), below);
            let word = one.u32();
            assert!((0..1 << 32).contains(&word));
            assert_eq!(other.u32(), word);
        }
    }
}
