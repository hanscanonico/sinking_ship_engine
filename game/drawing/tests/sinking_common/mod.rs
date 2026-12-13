//! What C4's tests share: a match made as the Unity tests make one.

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

/// Made anew for each caller: a schedule answers one thread at a time. Ship "" for the data's.
pub fn sim(ship: &str, seed: &str) -> (Arc<MatchConfig>, Arc<SinkSchedule>) {
    sim_on(ship, seed, false)
}

pub fn sim_on(ship: &str, seed: &str, fast: bool) -> (Arc<MatchConfig>, Arc<SinkSchedule>) {
    let mut choices = MatchChoices::new();
    choices.ship = ship.into();
    choices.fast = fast;
    let mut choices = choices.with_seed(seed);
    let config = choices.config(&rules(), None).expect("a config");
    let schedule = config.schedule();
    (config, schedule)
}

pub fn match_sim(config: &Arc<MatchConfig>) -> MatchSim {
    MatchSim::create(config)
}

pub fn at_tick(tick: i32) -> Snapshot {
    let mut snapshot = Snapshot::new();
    snapshot.insert("tick".into(), SnapValue::Int(tick));
    snapshot.insert("seats".into(), SnapValue::Records(Arc::new(Vec::new())));
    snapshot
}
