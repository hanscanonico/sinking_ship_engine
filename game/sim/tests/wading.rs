//! WadingTests, from the Godot tests/unit/core/test_wading.gd, test for test. Wading graded by
//! depth: a walk on a wet floor is capped at wade_speed in a film of water, easing to
//! wade_speed_deep as the water over the floor deepens to wade_depth.

use crate::common;

use std::sync::Arc;

use common::{deck, sims, sinking};
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerBody;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::{MatchSim, Ticks, Vec2, Vec3};

#[test]
fn the_rules_hold_a_deep_wade_no_faster_than_a_shallow_one() {
    let rules = deck::rules();
    assert!(rules.problems().is_empty(), "the shipped numbers hold");
    assert!(rules.wade_speed_deep <= rules.wade_speed);
    let mut still = deck::rules();
    still.wade_speed_deep = 0.0;
    assert_eq!(
        still.problems(),
        vec!["brawl rules: wade_speed_deep must be positive".to_string()]
    );
    let mut quick = deck::rules();
    quick.wade_speed_deep = quick.wade_speed + 1.0;
    assert_eq!(
        quick.problems(),
        vec!["brawl rules: wade_speed_deep must not exceed wade_speed".to_string()]
    );
}

/// The planar speed of a lone walker after a second walking toward the bow on the flat deck
/// standing 0.4 out of the sea, flooded so deep, under some rules.
fn wade(rules: &BrawlRules, depth: f64) -> f64 {
    let flooded = sinking::scenario_of(&[[0.0, 0.4 + depth, 0.0, 0.0]], 0.0);
    let mut config = sims::config(1, Some(flooded), 1, Some(sims::low_deck(0.4)));
    config.rules = Arc::new(rules.clone());
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::place(&mut sim, 0, Vec3::new(-4.0, 0.0, 0.0), 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
        Ticks::RATE,
    );
    let walker = &sim.state.seats[0];
    assert_eq!(walker.body, PlayerBody::Grounded, "wading, not swimming");
    SimMath::round_to_single(Vec2::new(walker.vel.x, walker.vel.z).held().length())
}

#[test]
fn deeper_water_drags_a_wade_harder() {
    let mut rules = deck::rules();
    rules.wade_speed_deep = 1.0;
    let film = wade(&rules, 0.02);
    let deep = wade(&rules, 0.25);
    assert!(deep < film, "slower in 0.25 m than in 0.02 m");
    let eased = SimMath::lerp(
        rules.wade_speed,
        rules.wade_speed_deep,
        0.25 / rules.wade_depth,
    );
    assert!(
        (deep - eased).abs() <= 0.0001,
        "eased toward wade_speed_deep by depth"
    );
}

/// The drag on the legs grows with depth (#616): knee-deep, a walk runs at about 60% of a dry one.
#[test]
fn the_shipped_wade_is_slower_deep_than_in_a_film() {
    let rules = deck::rules();
    let film = wade(&rules, 0.02);
    let deep = wade(&rules, 0.29);
    assert!(deep < film, "slower 0.29 m deep than in a film of water");
    let eased = SimMath::lerp(
        rules.wade_speed,
        rules.wade_speed_deep,
        0.29 / rules.wade_depth,
    );
    assert!((deep - eased).abs() <= 0.0001);
}

/// Shin-deep water is a wade, not a swim (#800): a body standing in 0.45 m of water over its floor
/// stays on its feet for longer than a cold meter lasts, and loses no warmth.
#[test]
fn a_body_stands_in_shin_deep_water_without_the_cold() {
    let rules = deck::rules();
    let flooded = sinking::scenario_of(&[[0.0, 0.4 + 0.45, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(1, Some(flooded), Some(sims::low_deck(0.4)));
    sims::place(&mut sim, 0, Vec3::new(-4.0, 0.0, 0.0), 0.0);
    let seconds = rules.cold_meter + 2.0;
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, 0, f64::NAN),
        Ticks::from_seconds(seconds),
    );
    let wader = &sim.state.seats[0];
    assert_eq!(wader.body, PlayerBody::Grounded, "on its feet in 0.45 m");
    assert!(!wader.is_out(), "the cold never took it");
    assert_eq!(wader.cold, rules.cold_meter, "wading is not swimming");
}

/// Where a heeled deck runs down into the sea, a swimmer walking up out of it stands once and stays
/// standing (#777): it finds its feet only where the water is stand_depth deep or less, so the
/// first step up the slope never puts it back in.
#[test]
fn a_swimmer_walking_up_a_heeled_deck_out_of_the_sea_stays_out() {
    let rules = deck::rules();

    // Heeled 14° with the waterline across the middle of the deck: one side under, one dry.
    let heeled = sinking::scenario_of(&[[0.0, 0.4, 0.0, 14.0]], 0.0);
    let mut sim = sims::sim(1, Some(heeled), Some(sims::low_deck(0.4)));
    let pose = sim.pose();
    let low = if pose.water_height(Vec3::new(0.0, 0.0, 3.0))
        > pose.water_height(Vec3::new(0.0, 0.0, -3.0))
    {
        1.0
    } else {
        -1.0
    };
    let start = Vec3::new(-4.0, 0.0, 3.8 * low).held();
    let deep = pose.water_height(start) - start.y;
    assert!(
        deep > rules.wade_depth + 0.1,
        "it starts where the water over the deck swims"
    );
    sims::swim(&mut sim, 0, start, 0.0);
    let up = Vec2::new(0.0, -low);
    let mut stood_in = -1.0;
    let mut back_in = 0;
    for _ in 0..4 * Ticks::RATE {
        for event in sims::step_frame(&mut sim, sims::frame(0, up, 0, f64::NAN), 1) {
            if event.kind == EventKind::ClimbedOut && stood_in < 0.0 {
                let at = sim.state.seats[0].pos;
                stood_in = sim.pose().water_height(at) - at.y;
            } else if event.kind == EventKind::EnteredWater && stood_in >= 0.0 {
                back_in += 1;
            }
        }
    }

    assert!(stood_in >= 0.0, "it got out of the water");
    assert!(
        stood_in < rules.stand_depth,
        "where the water is shallow enough to find its feet"
    );
    assert_eq!(back_in, 0, "and never went back in walking up the slope");
    assert_eq!(sim.state.seats[0].body, PlayerBody::Grounded);
}

/// A swimmer climbing out of the sea onto a deck awash finds its feet only where the water is
/// shallower than stand_depth, as one floating over a floor does (#777): never in water a hair
/// under wade_depth, which the next rise or the next step would swim it in.
#[test]
fn a_swimmer_climbs_out_only_where_the_water_is_stand_depth_shallow() {
    let rules = deck::rules();
    for depth in [
        rules.stand_depth - 0.05,
        (rules.stand_depth + rules.wade_depth) * 0.5,
    ] {
        let awash = sinking::scenario_of(&[[0.0, 0.4 + depth, 0.0, 0.0]], 0.0);
        let mut sim = sims::sim(1, Some(awash), Some(sims::low_deck(0.4)));
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 4.6), 0.0);
        let mut stood = false;
        for _ in 0..3 * Ticks::RATE {
            for event in sims::step_frame(&mut sim, sims::frame(0, Vec2::UP, 0, f64::NAN), 1) {
                stood = stood || event.kind == EventKind::ClimbedOut;
            }
        }

        if depth < rules.stand_depth {
            assert!(stood, "out onto a deck {depth:.2} m awash");
        } else {
            assert!(!stood, "still swimming over a deck {depth:.2} m awash");
            assert_eq!(sim.state.seats[0].body, PlayerBody::Swimming);
        }
    }
}
