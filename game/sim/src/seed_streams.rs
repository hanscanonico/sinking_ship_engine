//! A stream per (match seed, key), so one's draws never shift another's (`SeedStreams.cs`, D4).

use crate::godot_hash::GodotHash;
use crate::sim_rng::SimRng;

pub struct SeedStreams;

impl SeedStreams {
    pub fn derive(match_seed: i64, key: &str) -> SimRng {
        let text = format!("{match_seed}:{key}");
        SimRng::new(GodotHash::of(&text) as i64)
    }

    pub fn derive_seat(match_seed: i64, seat: i32) -> SimRng {
        Self::derive(match_seed, &seat.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::SeedStreams;

    #[test]
    fn seed_streams_derive_the_godot_streams() {
        assert_eq!(SeedStreams::derive(1701, "match").randi(), 3750064246);
        assert_eq!(SeedStreams::derive(1701, "sink").randi(), 2232441634);
        assert_eq!(SeedStreams::derive(1701, "bonus").randi(), 1918639955);
        assert_eq!(SeedStreams::derive_seat(1701, 0).randi(), 470219865);
        assert_eq!(SeedStreams::derive_seat(1701, 3).randi(), 2509533441);
        assert_eq!(SeedStreams::derive_seat(1701, 7).randi(), 957775267);
    }

    #[test]
    fn one_streams_draws_never_shift_anothers() {
        let mut sink = SeedStreams::derive(5, "sink");
        let mut matched = SeedStreams::derive(5, "match");
        for _ in 0..100 {
            matched.randi();
        }

        assert_eq!(sink.randi(), SeedStreams::derive(5, "sink").randi());
    }
}
