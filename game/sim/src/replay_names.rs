//! How a saved replay is named, and which of them a prune drops. A name starts with when it was
//! recorded, year first, so names sort by time; the moment is passed in, as the sim has no clock.

use crate::sim_math::SimMath;

/// A moment as a calendar has it, for a replay's name and its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// The year.
    pub year: i32,
    /// The month, 1…12.
    pub month: i32,
    /// The day, 1…31.
    pub day: i32,
    /// The hour, 0…23.
    pub hour: i32,
    /// The minute.
    pub minute: i32,
    /// The second.
    pub second: i32,
}

impl Stamp {
    /// A moment in unix seconds, shifted by an offset from UTC in seconds (the client's local time zone; 0 for UTC).
    pub fn of_unix(unix_seconds: i64, offset_seconds: i64) -> Stamp {
        let seconds = unix_seconds + offset_seconds;
        let days = seconds.div_euclid(86_400);
        let of_day = seconds.rem_euclid(86_400);
        // Howard Hinnant's civil_from_days.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        Stamp {
            year: year as i32,
            month: month as i32,
            day: day as i32,
            hour: (of_day / 3600) as i32,
            minute: (of_day / 60 % 60) as i32,
            second: (of_day % 60) as i32,
        }
    }
}

/// How a saved replay is named, and which of them a prune drops. A name starts with when it was
/// recorded, year first, so names sort by time; the moment is passed in, as the sim has no clock.
pub struct ReplayNames;

impl ReplayNames {
    /// The name of a replay recorded at a moment — where the Godot game takes its engine's datetime dictionary — of a ship's match on a seed: yyyy-mm-dd_hh-mm-ss_ship_seed.
    pub fn file_name(at: &Stamp, ship: &str, seed_value: i64) -> String {
        format!(
            "{}-{}-{}_{}-{}-{}_{}_{}",
            Self::padded(at.year, 4),
            Self::padded(at.month, 2),
            Self::padded(at.day, 2),
            Self::padded(at.hour, 2),
            Self::padded(at.minute, 2),
            Self::padded(at.second, 2),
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
