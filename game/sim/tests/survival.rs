//! SurvivalTests, from the Godot tests/unit/core/test_survival.gd. Survival (#60), the goal every
//! match plays for since the battle royale went (ADR 0056): everyone tries to stay in as long as
//! possible while she sinks, so a lone seat left plays on until her sinking is over — end_tick()
//! — or until it goes out; the places are still the order seats go out in. The data hash is the
//! sim's own (MatchConfig::data_hash): the text it hashes is not the Godot walk's, so the hashes
//! pinned here are the sim's, taken again whenever the default match's data moves.

mod common;

use std::sync::Arc;

use common::{deck, matches, sims, sinking, snapshots};
use sim::input_log::InputLog;
use sim::sim_event::EventKind;
use sim::{MatchConfig, MatchSim, Vec3};

/// The default match's data hash of input logs of format 1, as the sim describes her data:
/// survival's, as it was before the battle royale went, so a replay recorded for survival then
/// plays still.
const DEFAULT_HASH: &str = "6b76e169f50bd2197d99fdc4f1011f531c25003dac43970b03f0bca795a6180e";

/// The same, with her sea and grid taken in (ADR 0057): what a log is held to now.
const DEFAULT_HASH_WITH_SEA: &str =
    "eb5f893757a62e672c553556503c046da3c03edecf0846f08898aaa67dd361b0";

/// The battle royale's hash of the same data, before it went.
const BATTLE_ROYALE_HASH: &str = "384faf457647cb0e63750f20e1392ee224fd50109101c90f5124a499a5c5a26d";

fn from_rules(name: &str) -> MatchConfig {
    MatchConfig::from_rules(&matches::match_rules(name), 1701, 0, "", None)
}

/// Two seats on the flat deck, her sinking over 2 s past a whole cold meter: seat 0 swims, out by
/// the cold a meter in; seat 1 stands on deck.
fn duel() -> MatchSim {
    let over = deck::rules().cold_meter + 2.0;
    let config = sims::config_over(
        2,
        sinking::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [over, 0.0, 0.0, 0.0]], 0.0),
        1,
        None,
    );
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::place(&mut sim, 1, Vec3::ZERO, 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 10.0), 0.0);
    sim
}

#[test]
fn the_default_hash_is_survivals() {
    let config = from_rules("default");
    assert_eq!(config.data_hash_before_sea(), DEFAULT_HASH);
    assert_eq!(config.data_hash(), DEFAULT_HASH_WITH_SEA);
}

#[test]
fn a_replay_refuses_a_log_recorded_under_the_battle_royale() {
    let config = from_rules("default");
    let mut royale = InputLog::new(Some(&config), 0);
    royale.data_hash = BATTLE_ROYALE_HASH.to_string();
    assert!(!royale.matches(&config));
    assert!(InputLog::new(Some(&config), 0).matches(&config));
}

#[test]
fn a_lone_seat_plays_on_until_her_sinking_is_over() {
    let mut sim = duel();
    let end = sim.schedule.end_tick();
    let mut events = Vec::new();
    while !sim.is_over() && sim.state.tick <= end + 1 {
        events.extend(sims::step_ticks(&mut sim, 1));
    }

    assert!(sim.is_over());
    let ended = sims::of(&events, EventKind::MatchEnded);
    assert_eq!(ended.len(), 1, "the match ends once");
    assert_eq!(ended[0].tick, end, "on the tick her sinking is over");
    assert_eq!(ended[0].seat, 1, "won by the seat still in");
    assert_eq!(sim.state.winner(), 1);
    assert_eq!(sim.state.seats[1].place, 1, "the last one in places first");
    assert_eq!(sim.state.seats[0].place, 2);
}

#[test]
fn a_lone_seat_going_out_sooner_ends_it_then() {
    let mut sim = duel();
    sims::swim(&mut sim, 1, Vec3::new(0.0, 0.0, -10.0), 0.0);
    sim.state.seats[0].cold = 1.0;
    let mut events = Vec::new();
    while !sim.is_over() && sim.state.tick <= sim.schedule.end_tick() {
        events.extend(sims::step_ticks(&mut sim, 1));
    }

    let ended = sims::of(&events, EventKind::MatchEnded);
    assert_eq!(ended.len(), 1);
    assert!(
        sim.state.seats[1].out_tick < sim.schedule.end_tick(),
        "the cold takes it first"
    );
    assert_eq!(
        ended[0].tick, sim.state.seats[1].out_tick,
        "as the last seat goes out"
    );
    assert_eq!(ended[0].seat, -1, "with nobody left in");
    assert_eq!(sim.state.seats[1].place, 1, "the last one out places first");
    assert_eq!(sim.state.seats[0].place, 2);
}

#[test]
fn seats_out_on_the_same_tick_share_places_and_end_it() {
    let mut sim = duel();
    sims::swim(&mut sim, 1, Vec3::new(0.0, 0.0, -10.0), 0.0);
    let mut events = Vec::new();
    while !sim.is_over() && sim.state.tick <= sim.schedule.end_tick() {
        events.extend(sims::step_ticks(&mut sim, 1));
    }

    assert!(sim.is_over());
    assert_eq!(
        sim.state.seats[0].out_tick, sim.state.seats[1].out_tick,
        "together, by the cold"
    );
    assert_eq!(sim.state.seats[0].place, 1);
    assert_eq!(sim.state.seats[1].place, 1, "a shared place");
    assert_eq!(sims::of(&events, EventKind::MatchEnded).len(), 1);
}

#[test]
fn a_survival_match_continues_exactly_from_its_snapshot() {
    let mut sim = duel();
    let mut played = vec![sim.snapshot()];
    while !sim.is_over() {
        sims::step_ticks(&mut sim, 1);
        played.push(sim.snapshot());
    }

    let gone = sim.state.seats[0].out_tick as usize;
    for start in [0, gone - 3, gone, gone + 7, played.len() - 4] {
        let mut resumed = MatchSim::from_snapshot(&played[start], &sim.config);
        for (tick, expected) in played.iter().enumerate().skip(start + 1) {
            resumed.step(&[None, None]);
            assert!(
                snapshots::same(&resumed.snapshot(), expected),
                "from tick {start} diverged at tick {tick}"
            );
        }

        assert!(
            resumed.is_over(),
            "from tick {start} it ends as the match did"
        );
    }
}
