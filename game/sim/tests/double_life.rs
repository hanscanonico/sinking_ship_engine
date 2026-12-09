//! DoubleLifeTests, from the Godot tests/unit/core/test_double_life.gd, test for test. Double life
//! (#307, #310): when the cold meter of a seat that has it runs out in the sea, it fills up again,
//! once, and the bonus is spent — whatever rate the meter drains at. An unspent spare counts as a
//! full meter more of cold left in the last swim; going down with a piece of her that is gone, it
//! saves nobody.

mod common;

use std::sync::Arc;

use common::{bots, deck, matches, sims, sinking};
use indexmap::IndexMap;
use sim::match_state::MatchPhase;
use sim::match_transcript::MatchTranscript;
use sim::player_state::Cause;
use sim::prop_kinds::PropKinds;
use sim::sim_event::EventKind;
use sim::sinking::cell_map::CellMap;
use sim::{InputFrame, MatchConfig, MatchSim, Ticks, Vec2, Vec3};

fn bonus_rules(first: f64) -> sim::BonusRules {
    matches::bonus_rules_of(first, 45.0, 0.0, 2, None)
}

/// So many seats on below_decks' hold with Double life and no bonus to come: seat 0 swimming off
/// her starboard side with so much of its meter left and a Double life, the others on deck.
fn swimming_with_a_spare(cold: f64, seats: i32) -> MatchSim {
    let mut sim = sims::bonus_sim(Some(bonus_rules(600.0)), seats, None, None);
    for seat in 1..seats {
        sims::place(&mut sim, seat, Vec3::new(10.0, 0.0, seat as f64 - 1.0), 0.0);
    }

    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sim.state.seats[0].cold = cold;
    sim.state.seats[0].bonuses = vec![0];
    sim
}

#[test]
fn double_life_fills_the_meter_again_once_and_is_spent() {
    let rules = deck::rules();
    let mut sim = swimming_with_a_spare(Ticks::SECONDS_PER_TICK, 2);
    let events = sims::step_ticks(&mut sim, 1);
    let swimmer = &sim.state.seats[0];
    assert!(!swimmer.is_out(), "its meter ran out, and it is still in");
    assert_eq!(swimmer.cold, rules.cold_meter, "full again");
    assert!(swimmer.bonuses.is_empty(), "the Double life spent");
    let spent = sims::of(&events, EventKind::DoubleLifeSpent);
    assert_eq!(spent.len(), 1, "and says so");
    assert_eq!([spent[0].seat, spent[0].bonus], [0, 0]);
    assert!(sims::of(&events, EventKind::SeatOut).is_empty());
    let mut events = sims::step_ticks(&mut sim, Ticks::from_seconds(rules.cold_meter) - 2);
    assert!(!sim.state.seats[0].is_out(), "a whole meter more");
    events.extend(sims::step_ticks(&mut sim, 4));
    let swimmer = &sim.state.seats[0];
    assert!(swimmer.is_out(), "then out for good: once only");
    assert_eq!(swimmer.out_cause, Cause::Cold);
    assert!(sims::of(&events, EventKind::DoubleLifeSpent).is_empty());
}

/// The spare drains at whatever rate the meter does: a ring's in its hands, or the trapped air's
/// its head is in.
#[test]
fn the_spare_drains_at_whatever_rate_the_meter_does() {
    let rules = deck::rules();
    let ring_rate = PropKinds::new(&deck::root())
        .named("lifebuoy")
        .expect("a lifebuoy")
        .sea_cold_rate;
    let ringed = deck::crated(
        vec![deck::lifebuoy(Vec3::ZERO, -1)],
        Some(sims::below_decks(1)),
    );
    let mut sim = sims::bonus_sim(Some(bonus_rules(600.0)), 2, Some(ringed), None);
    sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sims::hand(&mut sim, 0, 0);
    sim.state.seats[0].bonuses = vec![0];
    sim.state.seats[0].cold = Ticks::SECONDS_PER_TICK * ring_rate;
    sims::step_ticks(&mut sim, 1);
    assert_eq!(
        sim.state.seats[0].cold, rules.cold_meter,
        "with a ring: full again"
    );
    sims::step_ticks(&mut sim, Ticks::RATE);
    assert!(
        (rules.cold_meter - sim.state.seats[0].cold - ring_rate).abs() <= 0.0001,
        "at the ring's rate"
    );

    let steamer = deck::layout("steamer");
    let mut config = sims::config(2, None, 1, Some(steamer.clone()));
    config.bonus_rules = Some(Arc::new(bonus_rules(600.0)));
    let mut trapped = MatchSim::create(&Arc::new(config));
    let full = vec![1.0];
    let flooded: IndexMap<&str, Vec<f64>> = IndexMap::from([
        ("hold", full.clone()),
        ("hold_bilge", full.clone()),
        ("hold_wing_p", full.clone()),
        ("hold_wing_s", full.clone()),
        ("forepeak", full),
        ("hold_fwd_top", vec![0.2, 0.8]),
        ("engine_room", vec![-1.0]),
    ]);
    bots::hold(&mut trapped, &bots::flooded(&steamer, 1.0, &flooded));
    sims::place(&mut trapped, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::swim(&mut trapped, 0, Vec3::new(13.5, 0.0, 0.0), 0.0);
    trapped.state.seats[0].bonuses = vec![0];
    trapped.state.seats[0].cold = Ticks::SECONDS_PER_TICK * rules.pocket_cold_rate;
    sims::step_ticks(&mut trapped, 1);
    assert_eq!(
        trapped.state.seats[0].cold, rules.cold_meter,
        "in trapped air: full again"
    );
    sims::step_ticks(&mut trapped, Ticks::RATE);
    let in_air = &trapped.state.seats[0];
    let head = (in_air.pos + (Vec3::UP * rules.head_height()).held()).held();
    assert!(
        trapped.pose().in_pocket(head),
        "its head in the trapped air"
    );
    let in_air = &trapped.state.seats[0];
    assert!(
        (rules.cold_meter - in_air.cold - rules.pocket_cold_rate).abs() <= 0.0001,
        "at the air's rate"
    );
}

/// The last swim (MatchVerdict.by_the_cold) goes to the most cold left, and places by it: an
/// unspent spare counts as a full meter more. With every deck under, a swimmer on a low meter with
/// a Double life outlasts one on a fuller meter without; and where two spares tie for the most,
/// all go out, the places by the cold each had left with its spare.
#[test]
fn an_unspent_spare_counts_as_a_full_meter_more_in_the_last_swim() {
    // Her sinking over from the first tick: past her plunge, a lone seat left has outlasted her.
    let rows = [[0.0, 5.0, 0.0, 0.0]];
    let mut duel = sims::config_over(
        2,
        sinking::scenario_of(&rows, 0.0),
        1,
        Some(sims::below_decks(1)),
    );
    duel.bonus_rules = Some(Arc::new(bonus_rules(600.0)));
    let mut sim = MatchSim::create(&Arc::new(duel));
    sims::swim(&mut sim, 0, Vec3::new(-6.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 1, Vec3::new(6.0, 0.0, 0.0), 0.0);
    sim.state.seats[0].cold = 3.0;
    sim.state.seats[1].cold = 1.0;
    sim.state.seats[1].bonuses = vec![0];
    let events = sims::step_ticks(&mut sim, 1);
    assert_eq!(
        sim.state.phase,
        MatchPhase::Ended,
        "the last swim is over at once"
    );
    assert_eq!(sim.state.winner(), 1, "1 s and a spare meter outlast 3 s");
    assert_eq!([sim.state.seats[0].place, sim.state.seats[1].place], [2, 1]);
    assert!(
        sims::of(&events, EventKind::DoubleLifeSpent).is_empty(),
        "never spent"
    );

    let mut three = sims::config(
        3,
        Some(sinking::scenario_of(&rows, 0.0)),
        1,
        Some(sims::below_decks(1)),
    );
    three.bonus_rules = Some(Arc::new(bonus_rules(600.0)));
    let mut tied = MatchSim::create(&Arc::new(three));
    for seat in 0..3 {
        sims::swim(
            &mut tied,
            seat,
            Vec3::new(-6.0 + (seat as f64 * 6.0), 0.0, 0.0),
            0.0,
        );
    }

    tied.state.seats[0].cold = 3.0;
    for seat in [1, 2] {
        tied.state.seats[seat].cold = 1.0;
        tied.state.seats[seat].bonuses = vec![0];
    }

    sims::step_ticks(&mut tied, 1);
    assert_eq!(
        tied.state.winner(),
        -1,
        "two spares tie for the most: the sea's draw"
    );
    let places = [
        tied.state.seats[0].place,
        tied.state.seats[1].place,
        tied.state.seats[2].place,
    ];
    assert_eq!(
        places,
        [3, 1, 1],
        "placed by the cold each had left, spares and all"
    );
}

/// Inside a piece of her on the tick it is gone, a seat goes with her: Double life does not save
/// it, is not spent, and places it no higher than a seat going down beside it on a meter as full,
/// without one.
#[test]
fn double_life_does_not_help_a_seat_going_down_with_her() {
    let mut config = MatchConfig::from_rules(&matches::match_rules("default"), 2, 4, "", None);
    let mut given = (*config.scenario).clone();
    given.explicit_hit = Some(Arc::new(sinking::hit("fast")));
    config.scenario = Arc::new(given);
    let mut sim = MatchSim::create(&Arc::new(config));
    let gone = sim.schedule.gone_tick();
    sim.state.tick = gone - 1;
    sim.state.phase = MatchPhase::Live;
    sims::place(&mut sim, 0, Vec3::new(1.5, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(1.5, 0.0, 1.2), 0.0);
    sims::swim(&mut sim, 2, Vec3::new(0.0, 0.0, 12.0), 0.0);
    sims::swim(&mut sim, 3, Vec3::new(0.0, 0.0, -12.0), 0.0);
    for seat in [0, 1] {
        let at = sim.state.seats[seat].pos;
        assert_ne!(
            sim.pose().cell_at(at),
            CellMap::NONE,
            "seat {seat} is inside her"
        );
    }

    sim.state.seats[0].bonuses = vec![0];
    let events = sims::step_ticks(&mut sim, 2);
    let spared = &sim.state.seats[0];
    let bare = &sim.state.seats[1];
    for inside in [spared, bare] {
        assert!(inside.is_out(), "seat {} goes with her", inside.seat);
        assert_eq!(inside.out_cause, Cause::WithHer);
        assert_eq!(inside.out_tick, gone);
    }

    assert_eq!(
        spared.cold, bare.cold,
        "both on full meters, dry inside her"
    );
    assert_eq!(
        spared.place, bare.place,
        "they share a place: the spare counts for nothing"
    );
    assert!(spared.bonuses.is_empty(), "its bonus gone with it");
    assert!(
        sims::of(&events, EventKind::DoubleLifeSpent).is_empty(),
        "never spent"
    );
}

/// `make match` tells the bonuses (#310): one coming aboard — its kind's title and its spot — who
/// took it, and a Double life spent.
#[test]
fn the_transcript_tells_a_bonus_coming_taken_and_spent() {
    let mut sim = sims::bonus_sim(Some(bonus_rules(1.0)), 2, None, None);
    sims::place(&mut sim, 0, sims::by_hold_spot(0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
    let mut told = MatchTranscript::new();
    told.bonuses(&sim.config);
    told.add(&sims::step_ticks(&mut sim, Ticks::from_seconds(1.5)));
    told.add(&sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::GRAB, f64::NAN),
        1,
    ));
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sim.state.seats[0].cold = Ticks::SECONDS_PER_TICK;
    told.add(&sims::step_ticks(&mut sim, 1));
    let text = told.text();
    let lines: Vec<&str> = text.split('\n').collect();
    assert!(
        lines.contains(&"00:01.0 Double life aboard · spot 0"),
        "one came"
    );
    assert!(
        lines.contains(&"00:01.5 seat 0 takes Double life · spot 0"),
        "who took it"
    );
    assert!(
        lines.contains(&"00:01.5 seat 0's Double life spent"),
        "and spent it"
    );
}

/// Without one, the same swimmer goes out as its meter runs out, as it always has.
#[test]
fn a_seat_without_double_life_goes_out_as_its_meter_runs_out() {
    let mut sim = swimming_with_a_spare(Ticks::SECONDS_PER_TICK, 2);
    sim.state.seats[0].bonuses = Vec::new();
    let events = sims::step_ticks(&mut sim, 1);
    assert!(sim.state.seats[0].is_out());
    assert!(sims::of(&events, EventKind::DoubleLifeSpent).is_empty());
}
