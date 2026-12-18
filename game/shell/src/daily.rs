//! The day's sinking (ADR 0190): one ship and one seed for everyone, changed at local midnight.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Daily {
    pub day: u32,
    /// Among the fleet's names, as the menu lists them.
    pub ship: usize,
    pub seed: u32,
}

impl Daily {
    /// The same for a day and a fleet wherever it is asked.
    pub fn of(day: u32, fleet: usize) -> Daily {
        let mut x = u64::from(day).wrapping_add(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        Daily {
            day,
            ship: (x % fleet.max(1) as u64) as usize,
            seed: 1 + ((x >> 16) % 2_000_000_000) as u32,
        }
    }
}

/// Days since 1970 by the player's own clock.
pub fn day_of(unix_seconds: i64, offset_seconds: i64) -> u32 {
    (unix_seconds + offset_seconds).div_euclid(86_400).max(0) as u32
}
