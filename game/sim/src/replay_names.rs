//! How a saved replay is named, and which of them a prune drops (R3, #211). A name starts with
//! when the replay was recorded, year first, so names sort as the replays were played; the
//! moment is passed in — no clock in the sim.
//!
//! Ported from the C# `ReplayNames.cs`.

use crate::sim_math::SimMath;

/// How a saved replay is named, and which of them a prune drops (R3, #211). A name starts with when the replay was recorded, year first, so names sort as the replays were played; the moment is passed in — no clock in the sim.
pub struct ReplayNames;

impl ReplayNames {
    /// The name of a replay recorded at a moment — its year, month, day, hour, minute and second, where the Godot game takes its engine's datetime dictionary — of a ship's match on a seed: yyyy-mm-dd_hh-mm-ss_ship_seed.
    pub fn file_name(
        year: i32,
        month: i32,
        day: i32,
        hour: i32,
        minute: i32,
        second: i32,
        ship: &str,
        seed_value: i64,
    ) -> String {
        format!(
            "{}-{}-{}_{}-{}-{}_{}_{}",
            Self::padded(year, 4),
            Self::padded(month, 2),
            Self::padded(day, 2),
            Self::padded(hour, 2),
            Self::padded(minute, 2),
            Self::padded(second, 2),
            ship,
            seed_value
        )
    }

    /// Of paths, the ones past the newest keep by their names' dates, newest first; a path whose name carries no date is kept whatever the count.
    pub fn to_prune(paths: &[String], keep: i32) -> Vec<String> {
        let mut dated: Vec<String> = paths
            .iter()
            .filter(|path| Self::dated(Self::file_of(path)))
            .cloned()
            .collect();
        // C#'s StringComparer.Ordinal: UTF-16 code units, which the names' ASCII dates
        // order as Rust's bytes do.
        dated.sort();
        dated.reverse();
        let from = SimMath::max_i32(keep, 0) as usize;
        dated.iter().skip(from).cloned().collect()
    }

    /// Whether a name starts with a yyyy-mm-dd_hh-mm-ss date.
    fn dated(name: &str) -> bool {
        const SHAPE: &[u8; 19] = b"0000-00-00_00-00-00";
        let glyphs: Vec<char> = name.chars().take(19).collect();
        if glyphs.len() < 19 {
            return false;
        }

        for (glyph, expected) in glyphs.iter().zip(SHAPE.iter()) {
            let expected = *expected as char;
            let digit = glyph.is_ascii_digit();
            if (expected == '0') != digit || (expected != '0' && *glyph != expected) {
                return false;
            }
        }

        true
    }

    /// A path's last part: its file's name, past the last slash of either kind.
    fn file_of(path: &str) -> &str {
        match path.rfind(['/', '\\']) {
            Some(slash) => &path[slash + 1..],
            None => path,
        }
    }

    /// A number written with at least so many digits (.NET's "0000" format).
    fn padded(value: i32, digits: usize) -> String {
        if value < 0 {
            format!("-{:0digits$}", value.unsigned_abs())
        } else {
            format!("{value:0digits$}")
        }
    }
}
