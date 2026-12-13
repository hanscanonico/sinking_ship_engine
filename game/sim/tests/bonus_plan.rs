//! The bonus plan (ADR 0104); every hold dry, so a spot is open whenever no bonus lies there.

use crate::common;

use std::collections::BTreeSet;
use std::sync::Arc;

use common::{matches, sims, snapshots};
use sim::bonus_rules::BonusRules;
use sim::match_args::RunMatch;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_transcript::MatchTranscript;
use sim::sim_event::EventKind;
use sim::ticks::Ticks;

/// The tug's seats: she bakes her drawn hit quickest of the fleet.
const TUG_SEATS: i32 = 6;

fn rules_of(first: f64, interval: f64, jitter: f64) -> BonusRules {
    matches::bonus_rules_of(first, interval, jitter, None)
}

fn default_rules() -> BonusRules {
    rules_of(1.0, 45.0, 0.0)
}

#[test]
fn the_first_bonus_comes_aboard_at_its_time() {
    let mut sim = sims::bonus_sim(Some(rules_of(2.0, 45.0, 0.0)), 1, None, None);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(2.0));
    assert!(sim.state.bonuses.is_empty(), "none before its time");
    assert!(sims::of(&events, EventKind::BonusCame).is_empty());
    let events = sims::step_ticks(&mut sim, 1);
    assert_eq!(sim.state.bonuses.len(), 1, "one aboard at its time");
    let bonus = &sim.state.bonuses[0];
    assert_eq!(
        [bonus.planned, bonus.kind, bonus.spot],
        [0, 0, 0],
        "the plan's first, a Double life, at the hold's spot"
    );
    let came = sims::of(&events, EventKind::BonusCame);
    assert_eq!(came.len(), 1, "and says so");
    assert_eq!(
        [came[0].tick, came[0].bonus, came[0].spot],
        [Ticks::from_seconds(2.0), 0, 0]
    );
}

/// Nobody taking any.
fn came(rules: BonusRules, holds: i32, seconds: f64, seed: i64) -> Vec<i32> {
    let mut config = sims::config(
        1,
        Some(sims::calm_until(600.0)),
        seed,
        Some(sims::below_decks(holds)),
    );
    config.bonus_rules = Some(Arc::new(rules));
    came_in(config, seconds)
}

fn came_in(config: MatchConfig, seconds: f64) -> Vec<i32> {
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::step_ticks(&mut sim, Ticks::from_seconds(seconds))
        .iter()
        .filter(|event| event.kind == EventKind::BonusCame)
        .map(|event| event.tick)
        .collect()
}

#[test]
fn each_next_comes_an_interval_on_give_or_take_its_jitter() {
    let even = came(rules_of(1.0, 10.0, 0.0), 9, 45.0, 1);
    assert_eq!(
        even,
        vec![30, 330, 630, 930, 1230],
        "without jitter: the first at its time, then every interval"
    );
    let jittered = came(rules_of(1.0, 10.0, 3.0), 9, 60.0, 1);
    assert!(jittered.len() > 4, "as many, near enough");
    assert_eq!(jittered[0], 30, "the first at its time all the same");
    let mut gaps = BTreeSet::new();
    for index in 1..jittered.len() {
        let gap = jittered[index] - jittered[index - 1];
        assert!(
            gap >= Ticks::from_seconds(7.0) - 1 && gap <= Ticks::from_seconds(13.0) + 1,
            "{index}"
        );
        gaps.insert(gap);
    }

    assert!(gaps.len() > 1, "the jitter moves them apart unevenly");
    assert_eq!(
        came(rules_of(1.0, 10.0, 3.0), 9, 60.0, 1),
        jittered,
        "seeded"
    );
    assert_ne!(
        came(rules_of(1.0, 10.0, 3.0), 9, 60.0, 2),
        jittered,
        "by seed"
    );
}

/// No ceiling on how many lie aboard (ADR 0104).
#[test]
fn every_bonus_planned_comes_while_a_spot_is_open() {
    let mut sim = sims::bonus_sim(
        Some(rules_of(1.0, 2.0, 0.0)),
        1,
        Some(sims::below_decks(3)),
        None,
    );
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(5.5));
    assert_eq!(
        sims::of(&events, EventKind::BonusCame).len(),
        3,
        "the three planned so far, each at a spot of its own"
    );
    assert_eq!(sim.state.bonuses.len(), 3);
    sim.state.bonuses.remove(0);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(2.0));
    let came = sims::of(&events, EventKind::BonusCame);
    assert_eq!(came.len(), 1, "a spot open again, the next planned comes");
    assert_eq!(came[0].tick, Ticks::from_seconds(7.0), "on its own time");
}

#[test]
fn a_bonus_planned_with_no_spot_open_never_comes() {
    let mut sim = sims::bonus_sim(Some(rules_of(1.0, 2.0, 0.0)), 1, None, None);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(5.5));
    assert_eq!(
        sims::of(&events, EventKind::BonusCame).len(),
        1,
        "the one hold's spot taken"
    );
    assert_eq!(sim.state.bonuses.len(), 1);
}

#[test]
fn a_bonus_comes_to_the_open_spot_its_pick_lands_on() {
    let mut landed = BTreeSet::new();
    for seed in 1..25 {
        let mut config = sims::config(
            1,
            Some(sims::calm_until(600.0)),
            seed,
            Some(sims::below_decks(3)),
        );
        config.bonus_rules = Some(Arc::new(default_rules()));
        let mut sim = MatchSim::create(&Arc::new(config));
        sims::bring_aboard(&mut sim, 1, 0);
        sims::step_ticks(&mut sim, Ticks::from_seconds(1.5));
        assert_eq!(sim.state.bonuses.len(), 2, "seed {seed}: it came");
        landed.insert(sim.state.bonuses[1].spot);
    }

    assert!(!landed.contains(&1), "never where one lies");
    assert!(
        landed.contains(&0) && landed.contains(&2),
        "each open one, by the seed"
    );
}

#[test]
fn no_bonus_comes_without_bonuses_or_spots() {
    let off = sims::config(
        1,
        Some(sims::calm_until(600.0)),
        1,
        Some(sims::below_decks(1)),
    );
    let mut sim = MatchSim::create(&Arc::new(off));
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(3.0));
    assert!(
        sims::of(&events, EventKind::BonusCame).is_empty(),
        "bonuses off"
    );
    let mut spotless = sims::bonus_sim(
        Some(default_rules()),
        1,
        Some(common::deck::layout("flat_deck")),
        None,
    );
    let events = sims::step_ticks(&mut spotless, Ticks::from_seconds(3.0));
    assert!(
        sims::of(&events, EventKind::BonusCame).is_empty(),
        "the flat deck has no spots"
    );
}

/// As many bonuses per sinking as a paced match, each at half the time on a clock twice as fast.
#[test]
fn the_fast_clock_quickens_the_plan() {
    let rules = Arc::new(rules_of(4.0, 10.0, 3.0));
    let mut paced = sims::config(
        1,
        Some(sims::calm_until(600.0)),
        1,
        Some(sims::below_decks(9)),
    );
    paced.bonus_rules = Some(Arc::clone(&rules));
    let quick_sea = MatchConfig::quickened(Some(&Arc::new(sims::calm_until(600.0))), 2.0)
        .expect("a quickened sea");
    let mut fast = sims::config(1, Some((*quick_sea).clone()), 1, Some(sims::below_decks(9)));
    fast.bonus_rules = Some(rules);
    let slow = came_in(paced, 40.0);
    let quick = came_in(fast, 40.0);
    assert_eq!(
        quick[0],
        Ticks::from_seconds(2.0),
        "the first at half its time"
    );
    for (index, (&quick, &slow)) in quick.iter().zip(&slow).enumerate() {
        assert!(
            (quick as f64 - slow as f64 / 2.0).abs() <= 1.0,
            "bonus {index} at half its time"
        );
    }

    assert!(
        quick.len() > slow.len(),
        "more of them by the same match time"
    );
}

/// The plan draws from a stream of its own (SeedStreams' "bonus").
#[test]
fn the_plan_moves_no_other_draw() {
    let mut hits = Vec::new();
    let mut runners = Vec::new();
    for on in [false, true] {
        let mut config =
            MatchConfig::from_rules(&matches::match_rules("default"), 4, TUG_SEATS, "tug", None);

        // Her layout is this config's own, where the Godot test copies the one it shares.
        let mut ship = (*config.ship).clone();
        ship.bonus_spots = Vec::new();
        config.ship = Arc::new(ship);
        config.bonus_rules = on.then(|| Arc::new(rules_of(0.0, 1.0, 0.5)));
        let mut told = MatchTranscript::new();
        told.hit(&config.schedule());
        hits.push(told.text());
        runners.push(RunMatch::bots_only(&Arc::new(config)));
    }

    assert_eq!(hits[1], hits[0], "her sinking: the same hit, drawn alike");
    assert!(
        snapshots::same(&runners[1].snapshot, &runners[0].snapshot),
        "the spawns: the match stream alike"
    );
    for _ in 0..20 * Ticks::RATE {
        runners[0].step();
        runners[1].step();
        assert!(
            snapshots::same(&runners[1].snapshot, &runners[0].snapshot),
            "the bots part at tick {}",
            runners[0].tick()
        );
    }

    assert_eq!(
        runners[1].digest.hex(),
        runners[0].digest.hex(),
        "every bot's draws alike"
    );
}

#[test]
fn no_bonus_is_planned_past_her_sinkings_end() {
    // Not held (sinking::held): its end is what this is about.
    let mut config = sims::config_over(1, sims::calm_until(10.0), 1, Some(sims::below_decks(9)));
    config.bonus_rules = Some(Arc::new(rules_of(1.0, 2.0, 0.0)));
    let mut sim = MatchSim::create(&Arc::new(config));
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(30.0));
    let came = sims::of(&events, EventKind::BonusCame);
    assert_eq!(came.len(), 5, "at 1, 3, 5, 7 and 9 s");
    assert!(came[came.len() - 1].tick <= sim.schedule.end_tick());
}
