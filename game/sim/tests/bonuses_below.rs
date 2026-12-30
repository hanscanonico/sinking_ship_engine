//! Bonuses lying in her low rooms from the start, till the water has them (ADR 0610).

use crate::common;

use std::collections::BTreeSet;
use std::sync::Arc;

use common::{matches, sims};
use sim::bonus_rules::BonusRules;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::ship_bonus_spot::FromStart;
use sim::ship_layout::ShipLayout;
use sim::sim_event::EventKind;
use sim::ticks::Ticks;

const FLEET: [(&str, i32); 7] = [
    ("barque", 8),
    ("ferry", 10),
    ("freighter", 12),
    ("steamer", 8),
    ("titanic", 16),
    ("trawler", 8),
    ("tug", 6),
];

fn fleets(ship: &str, seats: i32, seed: i32) -> Arc<MatchConfig> {
    let args = MatchArgs::parse(&[
        format!("--ship={ship}"),
        format!("--seats={seats}"),
        format!("--seed={seed}"),
        format!("--data={}", matches::root()),
    ]);
    let mut problems = Vec::new();
    RunMatch::chosen_config(&args, &mut problems)
        .unwrap_or_else(|| panic!("{ship}: {}", problems.join("; ")))
}

/// Double life alone, one to two seats, none of the plan's for ten minutes.
fn below_rules() -> BonusRules {
    BonusRules {
        below_per_seat: 0.5,
        below_odds: vec![1.0],
        ..matches::bonus_rules_of(600.0, 45.0, 0.0, None)
    }
}

/// Holds under the flat deck, each with a spot used from the start as given.
fn holds(uses: &[FromStart]) -> ShipLayout {
    let mut layout = sims::below_decks(uses.len() as i32);
    for (spot, &from_start) in layout.bonus_spots.iter_mut().zip(uses) {
        spot.from_start = from_start;
    }
    layout
}

fn spots(sim: &MatchSim) -> Vec<i32> {
    let mut lain: Vec<i32> = sim.state.bonuses.iter().map(|bonus| bonus.spot).collect();
    lain.sort_unstable();
    lain
}

#[test]
fn every_ship_starts_with_a_bonus_below_to_two_seats() {
    for (ship, seats) in FLEET {
        for seed in 1..=3 {
            let sim = MatchSim::create(&fleets(ship, seats, seed));
            let marked = &sim.config.ship.bonus_spots;
            let lain = spots(&sim);
            assert_eq!(lain.len() as i32, (seats + 1) / 2, "{ship}, seed {seed}");
            let apart: BTreeSet<i32> = lain.iter().copied().collect();
            assert_eq!(apart.len(), lain.len(), "{ship}: one to a spot");
            for bonus in &sim.state.bonuses {
                let spot = &marked[bonus.spot as usize];
                let room = &sim.config.ship.rooms[spot.room as usize];
                assert_ne!(spot.from_start, FromStart::No, "{ship}: {}", room.name);
                assert!(!room.crawl_space, "{ship}: {} is crawled in", room.name);
                assert!(room.floor_height < -2.0, "{ship}: {} is low", room.name);
                assert_eq!(bonus.pos, spot.point);
                assert!(bonus.from_the_start(&sim.config.ship));
            }
        }
    }
}

#[test]
fn they_lie_there_by_the_seed() {
    let lain = |seed| {
        let sim = MatchSim::create(&fleets("steamer", 8, seed));
        let bonuses = sim.state.bonuses.iter();
        bonuses.map(|b| (b.spot, b.kind)).collect::<Vec<_>>()
    };
    assert_eq!(lain(5), lain(5));
    assert_ne!(lain(5), lain(6));
}

#[test]
fn an_odd_seat_rounds_up_and_no_rule_lays_none() {
    let count = |rules, seats| {
        let layout = Some(holds(&[FromStart::Also; 3]));
        let sim = sims::bonus_sim(Some(rules), seats, layout, None);
        sim.state.bonuses.len()
    };
    assert_eq!(count(below_rules(), 1), 1);
    assert_eq!(count(below_rules(), 5), 3);
    assert_eq!(count(below_rules(), 8), 3, "as many as she has spots");
    let none = matches::bonus_rules_of(600.0, 45.0, 0.0, None);
    assert_eq!(count(none, 8), 0);
}

#[test]
fn a_room_the_water_is_soon_in_gets_none() {
    let laid = |dry: f64| {
        let rules = BonusRules {
            below_dry: dry,
            ..below_rules()
        };
        let layout = holds(&[FromStart::Also]);
        let sim = sims::bonus_sim(Some(rules), 2, Some(layout), Some(sims::flooding(10.0)));
        sim.state.bonuses.len()
    };
    assert_eq!(laid(5.0), 1, "dry till after it");
    assert_eq!(laid(20.0), 0, "wet before it");
}

#[test]
fn the_water_takes_one_nobody_fetched() {
    let layout = holds(&[FromStart::Also]);
    let flood = Some(sims::flooding(10.0));
    let mut sim = sims::bonus_sim(Some(below_rules()), 2, Some(layout), flood);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(9.0));
    assert!(sims::of(&events, EventKind::BonusLost).is_empty());
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(3.0));
    assert_eq!(sims::of(&events, EventKind::BonusLost).len(), 1);
    assert!(sim.state.bonuses.is_empty(), "lost, not afloat");
}

#[test]
fn it_is_told_once_as_play_begins() {
    let config = fleets("tug", 6, 1);
    let start = config.countdown_ticks;
    let mut sim = MatchSim::create(&config);
    let events = sims::step_ticks(&mut sim, start + 60);
    let told = sims::of(&events, EventKind::BonusesBelow);
    assert_eq!(told.iter().map(|e| e.tick).collect::<Vec<_>>(), [start]);
    let came = sims::of(&events, EventKind::BonusCame);
    assert!(came.is_empty(), "none told one by one");

    let mut sim = sims::bonus_sim(Some(below_rules()), 2, None, None);
    let events = sims::step_ticks(&mut sim, 60);
    let told = sims::of(&events, EventKind::BonusesBelow);
    assert!(told.is_empty(), "nor with none to tell of");
}

#[test]
fn the_supply_comes_to_no_spot_of_the_start_alone() {
    let rules = matches::bonus_rules_of(1.0, 1.0, 0.0, None);
    let uses = [FromStart::No, FromStart::Also, FromStart::Only];
    let mut sim = sims::bonus_sim(Some(rules), 1, Some(holds(&uses)), None);
    sims::step_ticks(&mut sim, Ticks::from_seconds(10.0));
    assert_eq!(spots(&sim), [0, 1]);
}
