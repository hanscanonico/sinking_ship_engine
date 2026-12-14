//! What C4's tests share: a match made as the Unity tests make one.

#![allow(dead_code, reason = "each test takes its own part of what they share")]

use sim::data::{DataFiles, SinkingLoaders};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_sim::MatchSim;
use sim::sink_scenario::SinkScenario;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::must_sink::Choice;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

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

/// The scenarios these tests' seeds were timed on, frozen (ADR 0117, 0146).
fn reference_scenario(name: &str) -> SinkScenario {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sim/tests/fixtures/reference"
    );
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(root);
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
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
    let rules = rules();
    let named = if ship.is_empty() { "steamer" } else { ship };
    let mut scenario = Arc::new(reference_scenario(&format!("{named}_open_sea")));
    if fast {
        scenario = MatchConfig::quickened(Some(&scenario), rules.fast_clock).expect("quickened");
    }
    let config = choices.config(&rules, Some(&scenario)).expect("a config");
    let mut config = Arc::into_inner(config).expect("its only holder");
    baked_once(&mut config, &format!("{ship}|{seed}|{fast}"));
    let config = Arc::new(config);
    let schedule = config.schedule();
    (config, schedule)
}

/// Her sinking baked by the first config made of the same choices, then taken.
fn baked_once(config: &mut MatchConfig, key: &str) {
    static CHOSEN: OnceLock<Mutex<BTreeMap<String, Arc<Choice>>>> = OnceLock::new();
    let chosen = CHOSEN.get_or_init(Default::default);
    let kept = chosen
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(key)
        .cloned();
    match kept {
        Some(kept) => assert!(config.take_sinking(kept), "nothing under way yet"),
        None => {
            if let Some(baked) = config.sinking() {
                let mut chosen = chosen.lock().unwrap_or_else(|p| p.into_inner());
                chosen.insert(key.to_owned(), baked);
            }
        }
    }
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
