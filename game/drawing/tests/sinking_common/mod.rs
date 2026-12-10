//! What C4's tests share (water and sinking FX): a match made as the Unity tests'
//! `MatchSim.Create(new MatchChoices { Ship = ship }.WithSeed(seed).Config(rules))`.

#![allow(dead_code, reason = "each test takes its own part of what they share")]

use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_sim::MatchSim;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::sync::{Arc, OnceLock};

pub fn data_root() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").to_owned()
}

fn rules() -> Arc<MatchRules> {
    static RULES: OnceLock<Arc<MatchRules>> = OnceLock::new();
    Arc::clone(RULES.get_or_init(|| {
        Arc::new(
            MatchRules::load(&data_root(), MatchRules::DEFAULT_PATH)
                .unwrap_or_else(|e| panic!("match rules: {e}")),
        )
    }))
}

/// A match on a ship (empty for the match data's) and a seed: its config and its schedule,
/// made anew for each caller (a schedule answers one thread at a time).
pub fn sim(ship: &str, seed: &str) -> (Arc<MatchConfig>, Arc<SinkSchedule>) {
    sim_on(ship, seed, false)
}

/// A match as `sim` makes one, her sinking on the fast clock where `fast` asks it.
pub fn sim_on(ship: &str, seed: &str, fast: bool) -> (Arc<MatchConfig>, Arc<SinkSchedule>) {
    let mut choices = MatchChoices::new();
    choices.ship = ship.into();
    choices.fast = fast;
    let mut choices = choices.with_seed(seed);
    let config = choices.config(&rules(), None).expect("a config");
    let schedule = config.schedule();
    (config, schedule)
}

/// A fresh match of a config, for its snapshots.
pub fn match_sim(config: &Arc<MatchConfig>) -> MatchSim {
    MatchSim::create(config)
}

/// A snapshot holding only its tick and no seats.
pub fn at_tick(tick: i32) -> Snapshot {
    let mut snapshot = Snapshot::new();
    snapshot.insert("tick".into(), SnapValue::Int(tick));
    snapshot.insert("seats".into(), SnapValue::Records(Arc::new(Vec::new())));
    snapshot
}
