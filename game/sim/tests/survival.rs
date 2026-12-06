//! SurvivalTests, from the Godot tests/unit/core/test_survival.gd, test for test. Survival (#60): a
//! second goal beside the battle royale. Everyone tries to stay in as long as possible while she
//! sinks, so a lone seat left plays on until her sinking is over — end_tick() — or until it goes
//! out; the places are still the order seats go out in. The data hash is the sim's own
//! (MatchConfig::data_hash): the text it hashes is not the Godot walk's, so the hash pinned here is
//! the sim's, taken again whenever the default match's data moves.

mod common;

use std::sync::Arc;

use common::{deck, matches, sims, sinking, snapshots};
use sim::input_log::InputLog;
use sim::match_rules::MatchGoal;
use sim::sim_event::EventKind;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::{MatchConfig, MatchSim, Vec3};

/// The default match's data hash, as the sim describes her data.
const BATTLE_ROYALE_HASH: &str = "384faf457647cb0e63750f20e1392ee224fd50109101c90f5124a499a5c5a26d";

fn from_rules(name: &str) -> MatchConfig {
    MatchConfig::from_rules(&matches::match_rules(name), 1701, 0, "", None)
}

/// Two seats on the flat deck, her sinking over 2 s past a whole cold meter: seat 0 swims, out by
/// the cold a meter in; seat 1 stands on deck.
fn duel(goal: MatchGoal) -> MatchSim {
    let over = deck::rules().cold_meter + 2.0;
    let mut config = sims::config(
        2,
        Some(sinking::scenario_of(
            &[[0.0, 0.0, 0.0, 0.0], [over, 0.0, 0.0, 0.0]],
            0.0,
        )),
        1,
        None,
    );
    config.goal = goal;
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::place(&mut sim, 1, Vec3::ZERO, 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 10.0), 0.0);
    sim
}

#[test]
fn the_data_carries_the_goal_onto_the_match() {
    let royale = from_rules("default");
    let survival = from_rules("survival");
    assert_eq!(
        royale.goal,
        MatchGoal::LastStanding,
        "the default stays the battle royale"
    );
    assert_eq!(survival.goal, MatchGoal::Survival);
}

#[test]
fn the_battle_royale_hash_is_unchanged() {
    assert_eq!(from_rules("default").data_hash(), BATTLE_ROYALE_HASH);
}

#[test]
fn a_replay_refuses_a_log_recorded_under_the_other_goal() {
    let royale = from_rules("default");
    let survival = from_rules("survival");
    assert_ne!(
        royale.data_hash(),
        survival.data_hash(),
        "the goal is part of the data"
    );
    assert!(!InputLog::new(Some(&royale), 0).matches(&survival));
    assert!(!InputLog::new(Some(&survival), 0).matches(&royale));
    assert!(InputLog::new(Some(&survival), 0).matches(&survival));
}

#[test]
fn the_same_seed_plays_the_same_until_the_battle_royale_ends() {
    let mut royale = duel(MatchGoal::LastStanding);
    let mut survival = duel(MatchGoal::Survival);
    while !royale.is_over() {
        sims::step_ticks(&mut royale, 1);
        sims::step_ticks(&mut survival, 1);
        if royale.is_over() {
            // On its last tick, alike but for the place the battle royale gives its winner.
            let mut won: Vec<Snapshot> = snapshots::seats(&royale.snapshot())
                .iter()
                .map(|seat| (**seat).clone())
                .collect();
            let zero = match won[1]["place"] {
                SnapValue::Long(_) => SnapValue::Long(0),
                _ => SnapValue::Int(0),
            };
            won[1].insert("place".into(), zero);
            let kept = snapshots::seats(&survival.snapshot());
            assert_eq!(kept.len(), won.len(), "on its last tick");
            for (one, other) in kept.iter().zip(&won) {
                assert!(snapshots::same(one, other), "on its last tick");
            }
        } else {
            assert!(
                snapshots::same(&survival.snapshot(), &royale.snapshot()),
                "the goals part at tick {}",
                royale.state.tick
            );
        }
    }

    let ended = royale.state.tick - 1;
    assert_eq!(
        royale.state.seats[0].out_tick, ended,
        "the battle royale ends as seat 0 goes out"
    );
    assert_eq!(royale.state.winner(), 1);
    assert!(!survival.is_over(), "survival plays on with one seat left");
    assert_eq!(survival.state.seats[0].place, 2);
}

#[test]
fn a_lone_seat_plays_on_until_her_sinking_is_over() {
    let mut sim = duel(MatchGoal::Survival);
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
    let mut sim = duel(MatchGoal::Survival);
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
    let mut sim = duel(MatchGoal::Survival);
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
    let mut sim = duel(MatchGoal::Survival);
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
