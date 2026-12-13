//! Loose bonuses (ADR 0104, 0105, 0113).

use crate::common;

use common::{deck, matches, sims, sinking};
use sim::bonus_kind::BonusKind;
use sim::bonus_plan::BonusPlan;
use sim::bonus_rules::BonusRules;
use sim::bonus_state::BonusState;
use sim::grab_reach::GrabReach;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::seat_rules::SeatRules;
use sim::sim_event::EventKind;
use sim::sinking::sink_timeline::EventKind as PhysicsKind;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

fn loose_rules() -> BonusRules {
    BonusRules {
        knocked_loose: 1,
        knock_flight: 1.5,
        drop_on_out: true,
        ..matches::bonus_rules_of(600.0, 45.0, 0.0, None)
    }
}

fn grabbing(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, InputFrame::GRAB, f64::NAN)
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

/// Seat 0 shoves seat 1, which holds two Double lives, and waits the shove out.
fn shoved_holding_two(rules: BonusRules) -> (MatchSim, Vec<sim::sim_event::SimEvent>) {
    shoved_holding_two_of(rules, 2)
}

/// Any seats past the two stand well aft.
fn shoved_holding_two_of(
    rules: BonusRules,
    seats: i32,
) -> (MatchSim, Vec<sim::sim_event::SimEvent>) {
    let gap = (matches::rules().body_radius * 2.0) + 0.3;
    let mut sim = sims::bonus_sim(Some(rules), seats, None, None);
    for seat in 2..seats {
        sims::place(&mut sim, seat, aft_of_it(seat), 0.0);
    }
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 1, Vec3::new(gap, 0.0, 0.0), 180.0);
    sim.state.seats[1].bonuses = vec![0, 0];
    let shove = sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN);
    let mut events = sims::step_frame(&mut sim, shove, 1);
    events.extend(sims::step_frame(&mut sim, idle(0), 8));
    (sim, events)
}

#[test]
fn a_landed_shove_knocks_a_bonus_loose_along_it() {
    let (mut sim, events) = shoved_holding_two(loose_rules());
    assert_eq!(
        sim.state.seats[1].bonuses,
        vec![0],
        "one of its two knocked out"
    );
    let knocked = sims::of(&events, EventKind::BonusKnockedLoose);
    assert_eq!(knocked.len(), 1, "and says so");
    assert_eq!(
        [knocked[0].seat, knocked[0].credit, knocked[0].bonus],
        [1, 0, 0],
        "out of seat 1's hands by seat 0's shove"
    );
    assert_eq!(sim.state.bonuses.len(), 1, "lying loose");
    let bonus = sim.state.bonuses[0].clone();
    assert_eq!(bonus.spot, -1, "at no spot");
    assert!(bonus.id >= 0, "by an id of its own");
    assert!(!bonus.afloat, "on her deck");
    assert!(
        bonus.pos.x > matches::rules().body_radius * 2.0,
        "thrown on along the shove: {:?}",
        bonus.pos
    );
    assert_eq!(bonus.pos.y, 0.0, "on the deck");

    sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    sims::place(&mut sim, 0, bonus.pos - Vec3::new(0.9, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-6.0, 0.0, 0.0), 0.0);
    sims::step_frame(&mut sim, idle(0), 1);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.seats[0].bonuses, vec![0], "taken off the deck");
    assert_eq!(sims::of(&events, EventKind::BonusTaken)[0].spot, -1);
    assert!(sim.state.bonuses.is_empty());
}

/// As shoved_holding_two, seat 1 bracing; `charge_s` 0 for a quick shove.
fn braced_holding_two(charge_s: f64) -> (MatchSim, Vec<sim::sim_event::SimEvent>) {
    let gap = (matches::rules().body_radius * 2.0) + 0.3;
    let mut sim = sims::bonus_sim(Some(loose_rules()), 2, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 1, Vec3::new(gap, 0.0, 0.0), 180.0);
    sim.state.seats[1].bonuses = vec![0, 0];
    let shove = sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN);
    let brace = sims::frame(1, Vec2::ZERO, InputFrame::BRACE, f64::NAN);
    let holds = 1 + Ticks::from_seconds(charge_s);
    let mut events = sims::step(&mut sim, Some(&sims::frames(&[shove, brace])), holds);
    events.extend(sims::step(
        &mut sim,
        Some(&sims::frames(&[idle(0), brace])),
        8,
    ));
    (sim, events)
}

#[test]
fn a_braced_shove_knocks_nothing_loose() {
    let (sim, events) = braced_holding_two(0.0);
    assert!(
        !sims::of(&events, EventKind::ShoveLanded).is_empty(),
        "the shove landed"
    );
    assert!(sim.state.seats[1].bracing, "on a brace");
    assert_eq!(sim.state.seats[1].bonuses, vec![0, 0], "both kept");
    assert!(sims::of(&events, EventKind::BonusKnockedLoose).is_empty());
    assert!(sim.state.bonuses.is_empty());
}

/// ADR 0105's knock stands.
#[test]
fn a_full_charge_through_a_brace_still_knocks_one_loose() {
    let (sim, events) = braced_holding_two(matches::rules().charge_full);
    assert_eq!(sim.state.seats[1].bonuses, vec![0], "one knocked out");
    assert_eq!(sims::of(&events, EventKind::BonusKnockedLoose).len(), 1);
}

#[test]
fn the_reference_rules_knock_nothing_loose() {
    let (sim, events) = shoved_holding_two(matches::bonus_rules_of(600.0, 45.0, 0.0, None));
    assert_eq!(sim.state.seats[1].bonuses, vec![0, 0], "both kept");
    assert!(sims::of(&events, EventKind::BonusKnockedLoose).is_empty());
    assert!(sim.state.bonuses.is_empty());
}

/// Drawn from a stream of the shove's own, so a match replays it alike.
#[test]
fn the_bonus_knocked_loose_is_drawn_alike_each_time() {
    let kinds = vec![matches::double_life(), Arc::new(matches::plain_kind())];
    let rules = BonusRules {
        knocked_loose: 1,
        ..matches::bonus_rules_of(600.0, 45.0, 0.0, Some(kinds))
    };
    let knocked = || {
        let (sim, _) = shoved_holding_two(rules.clone());
        (
            sim.state.seats[1].bonuses.clone(),
            sim.state.bonuses[0].kind,
        )
    };
    let first = knocked();
    assert_eq!(knocked(), first, "seeded");
}

#[test]
fn a_seat_going_out_drops_every_bonus_it_holds() {
    // A kind that keeps no seat in (Double life would), never planned.
    let mut rules = loose_rules();
    rules.kinds.push(Arc::new(matches::plain_kind()));
    rules.odds.push(0.0);
    let mut sim = sims::bonus_sim(Some(rules), 2, None, None);
    sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sim.state.seats[0].bonuses = vec![1, 1];
    sim.state.seats[0].cold = 0.1;
    let events = sims::step_ticks(&mut sim, Ticks::RATE);
    assert!(sim.state.seats[0].is_out(), "the cold takes it");
    assert!(sim.state.seats[0].bonuses.is_empty(), "its hands empty");
    let dropped = sims::of(&events, EventKind::BonusDropped);
    assert_eq!(dropped.len(), 2, "one event a bonus");
    assert!(dropped
        .iter()
        .all(|event| event.seat == 0 && event.bonus == 1));
    assert_eq!(sim.state.bonuses.len(), 2, "both lying where it went out");
    for bonus in &sim.state.bonuses {
        assert!(bonus.afloat, "afloat in the sea");
        assert!((bonus.pos.z - 6.0).abs() < 1.0, "{:?}", bonus.pos);
    }

    let ids: Vec<i32> = sim.state.bonuses.iter().map(|bonus| bonus.id).collect();
    assert_ne!(ids[0], ids[1], "each its own id");
}

/// One at a spot it never takes swimming (bonus_taking.rs).
#[test]
fn a_swimmer_takes_a_bonus_afloat() {
    let mut sim = sims::bonus_sim(Some(loose_rules()), 1, None, None);
    let at = Vec3::new(0.0, 0.0, 6.0);
    let sea = sim.pose().water_height(at);
    let id = sim.state.next_bonus_id();
    sim.state
        .bonuses
        .push(BonusState::loose(0, id, 0, at.with_y(sea), true));
    sims::swim(&mut sim, 0, at - Vec3::new(0.9, 0.0, 0.0), 0.0);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.seats[0].bonuses, vec![0], "taken swimming");
    assert_eq!(sims::of(&events, EventKind::BonusTaken).len(), 1);
    assert!(sim.state.bonuses.is_empty());
}

#[test]
fn a_bonus_afloat_drifts_off_and_is_lost_far_from_her() {
    let rules = BonusRules {
        sea_drift: 2.0,
        adrift_at: 10.0,
        ..loose_rules()
    };
    let mut sim = sims::bonus_sim(Some(rules), 1, None, None);
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let at = Vec3::new(0.0, 0.0, 6.0);
    let sea = sim.pose().water_height(at);
    let id = sim.state.next_bonus_id();
    sim.state
        .bonuses
        .push(BonusState::loose(0, id, 0, at.with_y(sea), true));
    sims::step_ticks(&mut sim, Ticks::RATE);
    assert_eq!(sim.state.bonuses.len(), 1, "afloat a second on");
    let drifted = sim.state.bonuses[0].pos.z;
    assert!(drifted > 7.5, "two metres away from her: {drifted}");
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(10.0));
    assert!(sim.state.bonuses.is_empty(), "lost far off her");
    let lost = sims::of(&events, EventKind::BonusLost);
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].spot, -1, "a loose one");
}

/// With deck_spots, at her spawns, where she has no bonus spot at all.
#[test]
fn a_bonus_comes_to_her_open_deck() {
    let off = matches::bonus_rules_of(1.0, 45.0, 0.0, None);
    let on = BonusRules {
        deck_spots: true,
        ..off.clone()
    };
    let flat = || Some(deck::layout("flat_deck"));
    let mut spotless = sims::bonus_sim(Some(off), 1, flat(), None);
    let events = sims::step_ticks(&mut spotless, Ticks::from_seconds(1.5));
    assert!(
        sims::of(&events, EventKind::BonusCame).is_empty(),
        "spots only: none comes"
    );
    let mut sim = sims::bonus_sim(Some(on), 1, flat(), None);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(1.5));
    let came = sims::of(&events, EventKind::BonusCame);
    assert_eq!(came.len(), 1, "on her open deck");
    assert_eq!(came[0].spot, -1);
    let bonus = &sim.state.bonuses[0];
    assert!(
        sim.config
            .ship
            .spawns
            .iter()
            .any(|spawn| spawn.distance_to(bonus.pos) < 1e-9),
        "at one of her spawns: {:?}",
        bonus.pos
    );
    assert!(!bonus.afloat);
}

/// While too few float alongside her.
#[test]
fn late_on_a_bonus_comes_afloat_alongside_her() {
    let rules = BonusRules {
        sea_from: 0.0,
        sea_least: 2,
        sea_off: 3.0,
        ..matches::bonus_rules_of(1.0, 1.0, 0.0, None)
    };
    let mut sim = sims::bonus_sim(Some(rules), 1, None, None);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(3.5));
    assert_eq!(
        sims::of(&events, EventKind::BonusCame).len(),
        3,
        "three planned"
    );
    let afloat = sim
        .state
        .bonuses
        .iter()
        .filter(|bonus| bonus.afloat)
        .count();
    assert_eq!(afloat, 2, "two afloat alongside her, the rules' least");
    assert_eq!(
        sim.state
            .bonuses
            .iter()
            .filter(|bonus| bonus.spot == 0)
            .count(),
        1,
        "and then the hold's spot"
    );
}

/// From a stream of their own, so the planned ones stay as they were.
#[test]
fn her_hull_parting_spills_bonuses_round_the_cut() {
    let layout = Arc::new(sinking::weak());
    let schedule = sinking::breaking_schedule(&layout);
    let timeline = schedule.timeline().expect("a physical sinking");
    let parted: Vec<i32> = timeline
        .events
        .iter()
        .filter(|event| event.kind == PhysicsKind::Parted)
        .map(|event| schedule.physics_tick(event.seconds))
        .collect();
    assert!(!parted.is_empty(), "she parts");
    let none = matches::bonus_rules_of(1.0, 45.0, 0.0, None);
    let certain = BonusRules {
        spill_parted: 1.0,
        spill_most: 1,
        ..none.clone()
    };
    let plan = |rules: BonusRules| {
        let rules = Arc::new(rules);
        BonusPlan::drawn(Some(&rules), 7, 1.0, schedule.end_tick()).spilled(
            Some(&rules),
            7,
            &schedule,
        )
    };
    assert!(plan(none.clone()).spills.is_empty(), "no chance, no spill");
    let spilled = plan(certain.clone());
    let ticks: Vec<i32> = spilled.spills.iter().map(|spill| spill.tick).collect();
    assert_eq!(ticks, parted, "one at each parting");
    assert_eq!(
        spilled.ticks,
        plan(none).ticks,
        "the plan's own draws alike"
    );
    let again = plan(certain);
    assert_eq!(
        format!("{:?}", again.spills),
        format!("{:?}", spilled.spills),
        "seeded"
    );
}

/// Loose where it falls, or lost off her.
#[test]
fn a_spill_comes_loose_on_its_tick() {
    let rules = BonusRules {
        spill_parted: 1.0,
        spill_most: 3,
        ..matches::bonus_rules_of(6000.0, 45.0, 0.0, None)
    };
    let config = Arc::new(sinking::breaking(1, Some(Arc::new(rules))));
    let mut sim = MatchSim::create(&config);
    let spills = sim.bonus_plan().spills.clone();
    assert!(!spills.is_empty(), "her parting spills");
    let first = spills[0].tick;
    let before = first - sim.state.tick;
    sims::step_ticks(&mut sim, before);
    let events = sims::step_ticks(&mut sim, 1);
    let came = sims::of(&events, EventKind::BonusCame);
    let lost = sims::of(&events, EventKind::BonusLost);
    let due = spills.iter().filter(|spill| spill.tick == first).count();
    assert_eq!(came.len() + lost.len(), due, "each come or lost");
    assert!(came.iter().all(|event| event.spot == -1), "loose");
    let loose = sim
        .state
        .bonuses
        .iter()
        .filter(|bonus| bonus.spot == -1)
        .count();
    assert_eq!(loose, came.len(), "lying loose");
}

/// ADR 0104.
#[test]
fn a_stack_gives_the_whole_of_each() {
    let high = Arc::new(BonusKind {
        jump_height: 1.5,
        ..matches::plain_kind()
    });
    let rules = Arc::new(matches::rules());
    let one = SeatRules::of(&rules, None, Some(&[Arc::clone(&high)][..]));
    let five = SeatRules::of(&rules, None, Some(&vec![high; 5][..]));
    let lift = one.jump_height - rules.jump_height;
    assert!(
        (five.jump_height - (rules.jump_height + (5.0 * lift))).abs() < 1e-9,
        "five lifts: {}",
        five.jump_height
    );
}

/// Out of reach of all the shove throws.
fn aft_of_it(seat: i32) -> Vec3 {
    Vec3::new(-6.0, 0.0, -3.0 + (2.0 * seat as f64))
}

/// ADR 0113.
fn settling_rules() -> BonusRules {
    BonusRules {
        loose_settle: 1.0,
        loser_waits: 3.0,
        knocker_waits: 3.0,
        ..loose_rules()
    }
}

fn until(sim: &mut MatchSim, tick: i32) {
    assert!(sim.state.tick <= tick, "{} is past {tick}", sim.state.tick);
    sims::step_frame(sim, idle(0), tick - sim.state.tick);
}

/// Takes it on the tick after next, the HUD's prompt held to say the same the tick before.
fn takes_it(sim: &mut MatchSim, seat: i32, at: Vec3) -> bool {
    for other in 0..sim.state.seats.len() as i32 {
        if other != seat {
            sims::place(sim, other, aft_of_it(other), 0.0);
        }
    }

    sims::place(sim, seat, at - Vec3::new(0.9, 0.0, 0.0), 0.0);
    sims::step_frame(sim, idle(seat), 1);
    let reach = GrabReach::new(
        Arc::clone(&sim.config.ship),
        Arc::clone(&sim.config.rules),
        sim.config.bonus_rules.clone(),
    );
    let said = reach.would_press(&sim.snapshot(), seat, &sim.surfaces.borrow());
    let events = sims::step_frame(sim, grabbing(seat), 1);
    let took = sims::of(&events, EventKind::BonusTaken)
        .iter()
        .any(|event| event.seat == seat);
    assert_eq!(said.aboard != -1, took, "the prompt says what a press does");
    took
}

/// ADR 0113.
#[test]
fn a_bonus_knocked_loose_settles_before_anyone_takes_it() {
    let (mut sim, _) = shoved_holding_two_of(settling_rules(), 3);
    let bonus = sim.state.bonuses[0].clone();
    assert!(
        bonus.loosed >= 0,
        "knocked loose on a tick: {}",
        bonus.loosed
    );
    assert_eq!(
        [bonus.loser, bonus.knocker],
        [1, 0],
        "from seat 1, by seat 0"
    );
    let settled = bonus.loosed + Ticks::from_seconds(1.0);
    until(&mut sim, settled - 3);
    assert!(!takes_it(&mut sim, 2, bonus.pos), "still settling");
    until(&mut sim, settled - 1);
    assert!(takes_it(&mut sim, 2, bonus.pos), "settled: anyone's");
    assert!(sim.state.bonuses.is_empty());
}

/// So neither takes it straight back (ADR 0113).
#[test]
fn the_two_seats_of_the_shove_wait_longer_for_it() {
    for seat in [0, 1] {
        let (mut sim, _) = shoved_holding_two_of(settling_rules(), 3);
        let bonus = sim.state.bonuses[0].clone();
        let waited = bonus.loosed + Ticks::from_seconds(3.0);
        until(&mut sim, bonus.loosed + Ticks::from_seconds(2.0));
        assert!(!takes_it(&mut sim, seat, bonus.pos), "seat {seat}: waiting");
        until(&mut sim, waited - 1);
        assert!(takes_it(&mut sim, seat, bonus.pos), "seat {seat}: waited");
    }
}

#[test]
fn without_a_settle_a_bonus_knocked_loose_is_taken_at_once() {
    let (mut sim, _) = shoved_holding_two_of(loose_rules(), 3);
    let bonus = sim.state.bonuses[0].clone();
    assert!(takes_it(&mut sim, 2, bonus.pos), "taken at once");
}
