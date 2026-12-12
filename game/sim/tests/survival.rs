//! SurvivalTests (Godot tests/unit/core/test_survival.gd): the last seat in wins as it is left
//! alone and plays on for nothing (ADR 0107); places are the order seats go out in. The data
//! hashes pinned are the sim's own, taken again when the default data moves.

use crate::common;

use std::sync::Arc;

use common::{deck, matches, sims, sinking, snapshots};
use sim::input_log::InputLog;
use sim::input_source::IdleSource;
use sim::match_runner::MatchRunner;
use sim::match_stats::MatchStats;
use sim::match_transcript::MatchTranscript;
use sim::player_state::Cause;
use sim::sim_event::EventKind;
use sim::{MatchConfig, MatchSim, Vec3};

/// The default match's data hash of input logs of format 1: survival's, its ending's (ADR 0107),
/// so no log of format 1 plays; taken again with the bonus supply (ADR 0104), scrambling and
/// holds (ADR 0106) and the six powers (ADR 0109), so no replay from before any of them plays.
const DEFAULT_HASH: &str = "32504f68bd5a8cc4d2cf3be7250556fe2f31a7cb88ee3da319746049bcd8eafc";

/// The same, with her sea and grid taken in (ADR 0057): what a log is held to now.
const DEFAULT_HASH_WITH_SEA: &str =
    "9616252eb482cfb378111730a355978cfd4b216cd34f57d22a6b360933c7e99f";

/// The default match's hash as logs were held to it before a match was won at one seat left
/// (ADR 0107): with the sea, without the rule.
const HASH_BEFORE_THE_WIN: &str =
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

/// A log recorded while a lone seat played on to her end for its win is refused, not played to
/// another result (ADR 0107).
#[test]
fn a_replay_refuses_a_log_recorded_before_the_win_at_one_left() {
    let config = from_rules("default");
    let mut before = InputLog::new(Some(&config), 0);
    before.data_hash = HASH_BEFORE_THE_WIN.to_string();
    assert!(!before.matches(&config));
    assert_ne!(config.data_hash(), HASH_BEFORE_THE_WIN);
}

/// The match is won the tick one seat is left in (ADR 0107): placed first then, and play goes
/// on to her end, the result as it was.
#[test]
fn the_last_seat_in_wins_then_and_plays_on_to_her_end() {
    let mut sim = duel();
    let end = sim.schedule.end_tick();
    let mut events = Vec::new();
    while !sim.is_decided() {
        events.extend(sims::step_ticks(&mut sim, 1));
    }

    let won = sim.state.seats[0].out_tick;
    assert!(won < end, "seat 0 goes out to the cold before her end");
    let ended = sims::of(&events, EventKind::MatchEnded);
    assert_eq!(ended.len(), 1, "the match is won once");
    assert_eq!(ended[0].tick, won, "on the tick only one seat is left in");
    assert_eq!(ended[0].seat, 1, "by the seat still in");
    assert_eq!(sim.state.winner(), 1);
    assert_eq!(sim.state.seats[1].place, 1, "placed first then");
    assert_eq!(sim.state.seats[0].place, 2);
    assert!(!sim.is_over(), "and play goes on");
    let mut stats = MatchStats::new(2, sim.config.countdown_ticks);
    stats.add(&events);
    while !sim.is_over() && sim.state.tick <= end + 1 {
        let after = sims::step_ticks(&mut sim, 1);
        assert!(
            sims::of(&after, EventKind::MatchEnded).is_empty(),
            "the win is told once"
        );
        stats.add(&after);
    }

    assert!(sim.is_over(), "over once her sinking is");
    assert_eq!(sim.state.tick, end + 1, "on her end tick");
    assert_eq!(sim.state.winner(), 1);
    assert_eq!(stats.winner, 1);
    assert_eq!(stats.ended_tick, won, "the results are the win's");
    assert_eq!(stats.seats[1].dry_ticks, won - sim.config.countdown_ticks);
}

/// The winner going out after the win costs it nothing: it ends the epilogue, its place kept.
#[test]
fn the_winner_going_out_afterwards_costs_nothing() {
    let mut sim = duel();
    sims::swim(&mut sim, 1, Vec3::new(0.0, 0.0, -10.0), 0.0);
    sim.state.seats[0].cold = 1.0;
    let mut events = Vec::new();
    while !sim.is_over() && sim.state.tick <= sim.schedule.end_tick() {
        events.extend(sims::step_ticks(&mut sim, 1));
    }

    assert!(sim.is_over());
    let ended = sims::of(&events, EventKind::MatchEnded);
    assert_eq!(ended.len(), 1);
    let won = sim.state.seats[0].out_tick;
    assert_eq!(ended[0].tick, won, "won as seat 0 goes out");
    assert_eq!(ended[0].seat, 1);
    let out = sim.state.seats[1].out_tick;
    assert!(
        won < out && out < sim.schedule.end_tick(),
        "the cold takes the winner later, before her end"
    );
    assert_eq!(sim.state.tick, out + 1, "which ends the epilogue");
    let outs = sims::of(&events, EventKind::SeatOut);
    assert_eq!(
        outs.iter().map(|e| (e.seat, e.place)).collect::<Vec<_>>(),
        vec![(0, 2), (1, 1)],
        "the winner's place kept as it goes out"
    );
    assert_eq!(sim.state.winner(), 1, "the win stands");
    assert_eq!(sim.state.seats[1].place, 1);
    let mut stats = MatchStats::new(2, sim.config.countdown_ticks);
    stats.add(&events);
    assert_eq!(stats.winner, 1);
    assert_eq!(stats.seats[1].place, 1);
    assert_eq!(
        stats.seats[1].out_cause,
        Cause::None,
        "still in, as the results say"
    );
    assert_eq!(stats.seats[1].dry_ticks, won - sim.config.countdown_ticks);
    let mut told = MatchTranscript::new();
    told.add(&events);
    let again = MatchSim::from_snapshot(&sim.snapshot(), &sim.config);
    let runner = MatchRunner::new(again, vec![Box::new(IdleSource), Box::new(IdleSource)]);
    told.finish(&runner);
    assert!(
        told.text().contains(&format!(
            "winner seat 1 at {} · played on to ",
            MatchTranscript::clock(won)
        )),
        "{}",
        told.text()
    );
}

/// A match of one seat has nobody to outlast: it plays to her end, or the seat goes out.
#[test]
fn a_match_of_one_seat_is_not_won_at_once() {
    let over = deck::rules().cold_meter + 2.0;
    let config = sims::config_over(
        1,
        sinking::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [over, 0.0, 0.0, 0.0]], 0.0),
        1,
        None,
    );
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step_ticks(&mut sim, 3);
    assert!(!sim.is_decided(), "alone is not won");
    assert_eq!(sim.state.winner(), -1);
    let end = sim.schedule.end_tick();
    while !sim.is_over() && sim.state.tick <= end + 1 {
        sims::step_ticks(&mut sim, 1);
    }

    assert_eq!(sim.state.tick, end + 1, "over at her end");
    assert_eq!(sim.state.winner(), 0, "won by lasting her out");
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
