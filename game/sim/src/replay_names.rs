//! How a saved replay is named, and which of them a prune drops (R3, #211). A name starts with
//! when the replay was recorded, year first, so names sort as the replays were played; the
//! moment is passed in — no clock in the sim.
//!
//! Ported from the C# `ReplayNames.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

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
        todo!()
    }

    /// Of paths, the ones past the newest keep by their names' dates, newest first; a path whose name carries no date is kept whatever the count.
    pub fn to_prune(paths: &[String], keep: i32) -> Vec<String> {
        todo!()
    }
}
