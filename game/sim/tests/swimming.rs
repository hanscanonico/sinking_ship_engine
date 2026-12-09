//! C#'s SwimmingTests, test for test (from the Godot tests/unit/core/test_swimming.gd). The sea
//! as a countdown (SH5): swimming, the cold meter, wading and climbing out. A height or a speed
//! the Godot test writes into a body is rounded as its Vector3 holds it (`put`, `lift`).

mod common;

use common::{bots, deck, matches, sims};
use indexmap::IndexMap;
use sim::body_water::BodyWater;
use sim::brawl_rules::BrawlRules;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::{Cause, PlayerAction, PlayerBody, PlayerState};
use sim::rect2::Rect2;
use sim::ship_platform::ShipPlatform;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sim_text::SimText;
use sim::sink_scenario::SinkScenario;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sims::within;

/// Just past the starboard edge of the flat deck, outside its hull.
const OUTSIDE_Z: f64 = 4.6;
const TOWARD_PORT: Vec2 = Vec2::new(0.0, -1.0);

fn rules() -> BrawlRules {
    matches::rules()
}

fn seat(sim: &MatchSim, seat: usize) -> &PlayerState {
    &sim.state.seats[seat]
}

/// A body's feet set at a height, as a Godot Vector3 holds it.
fn put(sim: &mut MatchSim, seat: usize, y: f64) {
    let player = &mut sim.state.seats[seat];
    player.pos = player.pos.with_y(y).held();
}

/// A body's speed upward, as a Godot Vector3 holds it.
fn lift(sim: &mut MatchSim, seat: usize, speed: f64) {
    let player = &mut sim.state.seats[seat];
    player.vel = player.vel.with_y(speed).held();
}

fn step(sim: &mut MatchSim) -> Vec<SimEvent> {
    sims::step_ticks(sim, 1)
}

fn flat(player: &PlayerState) -> f64 {
    Vec2::new(player.vel.x, player.vel.z).held().length()
}

/// Two seats on the flat deck standing a freeboard out of the sea under a sinking: seat 0
/// afloat just outside its starboard edge, seat 1 standing well clear of it.
fn beside_the_deck(freeboard: f64, sinking: Option<SinkScenario>) -> MatchSim {
    let mut sim = sims::sim(2, sinking, Some(sims::low_deck(freeboard)));
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, OUTSIDE_Z), 0.0);
    sim
}

#[test]
fn entering_the_sea_starts_swimming() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 0, Vec3::new(6.0, 0.0, 4.5), 0.0);
    let mut entered = Vec::new();
    for _ in 0..2 * Ticks::RATE {
        entered.extend(sims::of(&step(&mut sim), EventKind::EnteredWater));
        if !entered.is_empty() {
            break;
        }
    }

    assert_eq!(entered.len(), 1, "it went into the sea");
    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Swimming);
    assert_eq!(swimmer.surface, Surfaces::NONE);
    assert!(!swimmer.is_out(), "the sea is no longer a wall");

    // The fall dunks it under before the water floats it back up to rest.
    let mut deepest = f64::INFINITY;
    for _ in 0..2 * Ticks::RATE {
        step(&mut sim);
        deepest = SimMath::min(deepest, seat(&sim, 0).pos.y);
    }

    let swimmer = seat(&sim, 0);
    let sea = sim.pose().water_height(swimmer.pos);
    within(
        swimmer.pos.y,
        sea - rules.swim_depth,
        0.0001,
        "feet swim_depth under",
    );
    assert_eq!(swimmer.vel, Vec3::ZERO, "afloat");
    assert!(
        deepest < sea - rules.swim_depth - 0.2,
        "dunked on the way in"
    );
    assert!(
        swimmer.pos.y + rules.body_height > sea,
        "the head rides above the sea"
    );

    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::DOWN, 0, f64::NAN),
        Ticks::RATE,
    );
    within(
        flat(seat(&sim, 0)),
        rules.swim_speed,
        0.0001,
        "it swims at swim_speed",
    );
}

/// Seat 0 dropped from rest a height over the open sea beside the flat deck; returns the
/// deepest its feet went under the sea and the seconds it took to float back up to rest,
/// infinity when it never did (it went out first).
fn drop_into_the_sea(height: f64) -> [f64; 2] {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let sea = sim.pose().water_height(Vec3::new(0.0, 0.0, 8.0));
    {
        let faller = &mut sim.state.seats[0];
        faller.pos = Vec3::new(0.0, sea + height, 8.0).held();
        faller.vel = Vec3::ZERO;
        faller.body = PlayerBody::Airborne;
        faller.surface = Surfaces::NONE;
    }
    let mut deepest: f64 = 0.0;
    let mut entered = -1;
    let ticks = 4 * Ticks::from_seconds(rules.cold_meter);
    for tick in 0..ticks {
        step(&mut sim);
        let faller = seat(&sim, 0);
        if faller.is_out() {
            break;
        }

        deepest = SimMath::max(deepest, sea - faller.pos.y);
        if entered < 0 && faller.body == PlayerBody::Swimming {
            entered = tick;
        }

        let resting = (faller.pos.y - (sea - rules.swim_depth)).abs() < 0.0001;
        if entered >= 0 && resting && faller.vel.y == 0.0 {
            return [deepest, (tick - entered) as f64 * Ticks::SECONDS_PER_TICK];
        }
    }

    [deepest, f64::INFINITY]
}

#[test]
fn a_high_fall_dunks_no_deeper_than_dunk_depth() {
    let rules = rules();

    // Off a Titanic's boat deck: it surfaces with most of its cold meter to spare.
    let high = drop_into_the_sea(18.0);
    let overshoot = (2.0 * rules.dunk_drag * rules.dunk_depth).sqrt() * Ticks::SECONDS_PER_TICK;
    assert!(
        high[0] < rules.dunk_depth + overshoot + 0.0001,
        "dunked no deeper than the cap: {}",
        high[0]
    );
    assert!(
        high[1] < rules.cold_meter * 0.5,
        "afloat with its meter half full or more: {}",
        high[1]
    );

    // Off a low deck the cap never bites: it dunks as deep as the drag alone takes it.
    let low = drop_into_the_sea(3.0);
    let dunk = 2.0 * rules.gravity * 3.0 / (2.0 * rules.dunk_drag);
    assert!(dunk < rules.dunk_depth, "a 3 m fall stops short of the cap");
    within(low[0], dunk, 0.5, "dunked by the drag alone");
}

#[test]
fn cold_meter_puts_you_out_at_zero() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 8.0), 0.0);
    let mut outs = Vec::new();
    let mut previous = seat(&sim, 0).cold;
    let ticks = 2 * Ticks::from_seconds(rules.cold_meter);
    for _ in 0..ticks {
        outs.extend(sims::of(&step(&mut sim), EventKind::SeatOut));
        let swimmer = seat(&sim, 0);
        if swimmer.is_out() {
            break;
        }

        assert!(swimmer.cold < previous, "it drains every tick in the sea");
        previous = swimmer.cold;
    }

    let swimmer = seat(&sim, 0);
    assert!(swimmer.is_out());
    assert_eq!(swimmer.out_cause, Cause::Cold);
    assert_eq!(swimmer.cold, 0.0);
    assert!((swimmer.out_tick - Ticks::from_seconds(rules.cold_meter)).abs() <= 1);
    assert_eq!(outs[0].seat, 0);
    assert_eq!(outs[0].cause, Cause::Cold);
    assert_eq!(outs[0].place, 2);
    assert!(
        !sim.is_over(),
        "the last one dry plays on to her end (ADR 0056)"
    );
}

#[test]
fn climb_needs_an_edge_within_reach() {
    let rules = rules();
    let climb_ticks = Ticks::from_seconds(rules.climb_time);

    // The deck 0.4 m out of the sea, its railing along this stretch: in reach, and a railing
    // never stops a climb.
    let mut sim = beside_the_deck(0.4, None);
    let climbed = sims::of(
        &sims::step_frame(
            &mut sim,
            sims::frame(0, TOWARD_PORT, 0, f64::NAN),
            climb_ticks + 1,
        ),
        EventKind::ClimbedOut,
    );
    assert_eq!(climbed.len(), 1, "climbed out");
    assert_eq!(climbed[0].tick, climb_ticks, "over climb_time");
    assert_eq!(climbed[0].seat, 0);
    assert_eq!(climbed[0].surface, 0);
    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Grounded);
    assert_eq!(swimmer.pos.y, 0.0, "standing on the deck");
    assert!(
        swimmer.pos.z < 4.0 - rules.body_radius,
        "the whole circle on it"
    );

    // Pressing away from the edge, or toward one out of reach: no climb.
    let mut away = beside_the_deck(0.4, None);
    sims::step_frame(
        &mut away,
        sims::frame(0, Vec2::DOWN, 0, f64::NAN),
        3 * climb_ticks,
    );
    assert_eq!(seat(&away, 0).body, PlayerBody::Swimming, "pressing away");
    let mut high = beside_the_deck(rules.climb_reach + 0.2, None);
    sims::step_frame(
        &mut high,
        sims::frame(0, TOWARD_PORT, 0, f64::NAN),
        3 * climb_ticks,
    );
    assert_eq!(seat(&high, 0).body, PlayerBody::Swimming, "out of reach");
    assert!(!seat(&high, 0).is_climbing());
}

#[test]
fn a_climber_can_be_shoved_back() {
    let rules = rules();
    let mut sim = beside_the_deck(0.4, None);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 3.4), 90.0);
    let toward = sims::frame(0, TOWARD_PORT, 0, f64::NAN);
    let press = sims::frames(&[toward, sims::frame(1, Vec2::ZERO, 0, f64::NAN)]);
    sims::step(&mut sim, Some(&press), 4);
    assert!(seat(&sim, 0).is_climbing(), "it started up");
    let cold = seat(&sim, 0).cold;
    sims::step(
        &mut sim,
        Some(&sims::frames(&[
            toward,
            sims::frame(1, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        ])),
        1,
    );
    let mut knocked = Vec::new();
    let ticks = Ticks::from_seconds(rules.climb_time);
    for _ in 0..ticks {
        let events = sims::step(&mut sim, Some(&press), 1);
        knocked.extend(sims::of(&events, EventKind::KnockedBackIn));
        assert!(
            sims::of(&events, EventKind::ClimbedOut).is_empty(),
            "it never got up"
        );
        if !knocked.is_empty() {
            break;
        }
    }

    assert_eq!(knocked.len(), 1, "the shove landed on the climb");
    assert_eq!(knocked[0].seat, 0);
    assert_eq!(knocked[0].credit, 1);
    let climber = seat(&sim, 0);
    assert!(!climber.is_climbing());
    assert_eq!(climber.body, PlayerBody::Swimming);
    assert!(climber.is_staggered());
    within(
        climber.cold,
        cold - rules.climb_penalty,
        0.0001,
        "climb_penalty colder, held in the stop",
    );
    sims::step(
        &mut sim,
        Some(&sims::frames(&[
            sims::frame(0, Vec2::ZERO, 0, f64::NAN),
            sims::frame(1, Vec2::ZERO, 0, f64::NAN),
        ])),
        Ticks::RATE,
    );
    let climber = seat(&sim, 0);
    let sea = sim.pose().water_height(climber.pos);
    assert!(climber.pos.y < sea, "back in the sea");
    assert!(climber.pos.z > 4.0, "off the edge it was climbing");
}

#[test]
fn cold_regenerates_slowly_on_deck() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sim.state.seats[0].cold = 1.0;
    sims::step_ticks(&mut sim, Ticks::RATE);
    within(
        seat(&sim, 0).cold,
        1.0 + rules.cold_regen,
        0.0001,
        "cold_regen a second",
    );
    sim.state.seats[0].cold = rules.cold_meter - 0.01;
    sims::step_ticks(&mut sim, Ticks::RATE);
    assert_eq!(
        seat(&sim, 0).cold,
        rules.cold_meter,
        "never past a full meter"
    );

    // Back in the sea before the meter has refilled, it lasts only what it got back.
    sim.state.seats[0].cold = 1.0 + rules.cold_regen;
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 8.0), 0.0);
    sims::step_ticks(&mut sim, Ticks::from_seconds(1.0 + rules.cold_regen) + 1);
    assert!(
        seat(&sim, 0).is_out(),
        "a second dunking soon after the first is shorter"
    );
}

#[test]
fn wading_slows_and_deep_water_swims() {
    let rules = rules();
    let mut bodies = Vec::new();
    let mut speeds = Vec::new();
    let mut colds = Vec::new();
    for sink in [0.4 + rules.stand_depth, 0.4 + rules.wade_depth + 0.6] {
        // Alone: with the whole deck awash, two swimmers would be the sea's to settle.
        let flooded = sims::scenario_of(&[[0.0, sink, 0.0, 0.0]], 0.0);
        let mut sim = sims::sim(1, Some(flooded), Some(sims::low_deck(0.4)));
        sims::place(&mut sim, 0, Vec3::new(-4.0, 0.0, 0.0), 0.0);
        sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
            Ticks::RATE,
        );
        let walker = seat(&sim, 0);
        bodies.push(walker.body);
        speeds.push(flat(walker));
        colds.push(walker.cold);
    }

    assert_eq!(bodies[0], PlayerBody::Grounded, "wading under wade_depth");
    let wade = sim::sim_math::SimMath::lerp(
        rules.wade_speed,
        rules.wade_speed_deep,
        rules.stand_depth / rules.wade_depth,
    );
    within(
        speeds[0],
        wade,
        0.0001,
        "slowed to the wade speed of its depth",
    );
    assert_eq!(colds[0], rules.cold_meter, "wading is not swimming");
    assert_eq!(bodies[1], PlayerBody::Swimming, "swimming past wade_depth");
    within(speeds[1], rules.swim_speed, 0.0001, "swim speed");
    assert!(colds[1] < rules.cold_meter);
}

#[test]
fn swimmers_cannot_shove() {
    let mut sim = sims::sim(2, None, None);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 8.0), 90.0);
    sims::swim(&mut sim, 1, Vec3::new(0.0, 0.0, 8.9), -90.0);
    let presses = [
        InputFrame::SHOVE,
        0,
        InputFrame::BRACE,
        InputFrame::SHOVE,
        0,
        InputFrame::JUMP,
    ];
    for buttons in presses {
        let events = sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, buttons, f64::NAN), 4);
        let swimmer = seat(&sim, 0);
        assert_eq!(swimmer.action, PlayerAction::Idle, "no windup");
        assert!(!swimmer.bracing, "no brace");
        assert!(sims::of(&events, EventKind::ShoveLanded).is_empty());
        assert_eq!(
            swimmer.body,
            PlayerBody::Swimming,
            "no jump out of the water"
        );
        assert!(!swimmer.jumped);
    }

    assert!(!seat(&sim, 1).is_staggered(), "and nobody pushed");
}

#[test]
fn a_shove_still_pushes_a_swimmer() {
    // A deck awash enough that a body on it can reach the swimmer beside it.
    let mut sim = beside_the_deck(0.2, None);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 3.4), 90.0);
    sims::step_frame(
        &mut sim,
        sims::frame(1, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    sims::step_frame(&mut sim, sims::frame(1, Vec2::ZERO, 0, f64::NAN), 5);
    let swimmer = seat(&sim, 0);
    assert!(swimmer.is_staggered(), "the shove landed");
    assert_eq!(swimmer.last_hit_by, 1);
    assert_eq!(swimmer.body, PlayerBody::Swimming);
    assert!(sims::sent(swimmer).y > 0.0, "sent away from the deck");
    sims::step_frame(
        &mut sim,
        sims::frame(1, Vec2::ZERO, 0, f64::NAN),
        Ticks::RATE,
    );
    assert!(seat(&sim, 0).pos.z > OUTSIDE_Z + 1.0);
}

#[test]
fn a_swimmer_frozen_in_a_hit_stop_holds_its_cold() {
    let mut sim = beside_the_deck(0.2, None);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 3.4), 90.0);
    let mut frame = sims::frame(1, Vec2::ZERO, InputFrame::SHOVE, f64::NAN);
    let mut landed = false;
    for _ in 0..Ticks::RATE {
        let cold = seat(&sim, 0).cold;
        landed = !sims::of(
            &sims::step_frame(&mut sim, frame, 1),
            EventKind::ShoveLanded,
        )
        .is_empty();
        frame = sims::frame(1, Vec2::ZERO, 0, f64::NAN);
        if landed {
            assert_eq!(seat(&sim, 0).cold, cold, "held on the tick the shove lands");
            break;
        }
    }

    assert!(landed, "the shove landed");
    assert!(seat(&sim, 0).is_frozen());
    let held = seat(&sim, 0).cold;
    while seat(&sim, 0).is_frozen() {
        sims::step_frame(&mut sim, frame, 1);
        if seat(&sim, 0).is_frozen() {
            assert_eq!(seat(&sim, 0).cold, held, "held through the stop");
        }
    }

    assert!(
        seat(&sim, 0).cold < held,
        "and draining again the tick it ends"
    );
}

#[test]
fn a_shove_on_a_climber_knocks_it_back_in_through_the_hit_stop() {
    let mut sim = beside_the_deck(0.4, None);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 3.4), 90.0);
    let toward = sims::frame(0, TOWARD_PORT, 0, f64::NAN);
    let press = sims::frames(&[toward, sims::frame(1, Vec2::ZERO, 0, f64::NAN)]);
    sims::step(&mut sim, Some(&press), 4);
    assert!(seat(&sim, 0).is_climbing(), "it started up");
    let mut frames = sims::frames(&[
        toward,
        sims::frame(1, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
    ]);
    let mut knocked = Vec::new();
    for _ in 0..Ticks::RATE {
        knocked = sims::of(
            &sims::step(&mut sim, Some(&frames), 1),
            EventKind::KnockedBackIn,
        );
        frames = press.clone();
        if !knocked.is_empty() {
            break;
        }
    }

    assert_eq!(
        knocked.len(),
        1,
        "knocked back in on the tick the shove lands"
    );
    let climber = seat(&sim, 0);
    assert!(climber.is_frozen(), "the hit stops it");
    assert!(!climber.is_climbing(), "its climb is over at once");
    assert_eq!(climber.vel, Vec3::ZERO, "held still");
    assert!(
        sims::sent(climber).y > 0.0,
        "the knock waits, away from the deck"
    );
    let at = climber.pos;
    while seat(&sim, 0).is_frozen() {
        sims::step(&mut sim, Some(&press), 1);
        assert!(
            !seat(&sim, 0).is_climbing(),
            "pressing on starts no climb in the stop"
        );
        assert_eq!(seat(&sim, 0).pos, at, "nor moves it");
    }

    sims::step(&mut sim, Some(&press), 1);
    assert!(
        seat(&sim, 0).vel.z > 0.0,
        "the knock lands as the stop ends"
    );
    sims::step_ticks(&mut sim, 5);
    let climber = seat(&sim, 0);
    assert_eq!(climber.body, PlayerBody::Swimming);
    assert!(climber.pos.z > at.z, "back out into the sea");
}

#[test]
fn a_swimmer_crosses_a_submerged_deck_edge() {
    // The flat deck's whole edge under the sea, anywhere from too deep to climb out onto to
    // too deep to stand on: swimming in from the open sea, it floats over the edge and onto
    // the deck rather than meeting it as a wall.
    let rules = rules();
    for under in [0.4, 0.7, 1.0] {
        let layout = deck::layout("flat_deck");
        let flooded = sims::scenario_of(&[[0.0, layout.freeboard + under, 0.0, 0.0]], 0.0);
        let mut sim = sims::sim(1, Some(flooded), Some(layout));
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
        sims::step_frame(
            &mut sim,
            sims::frame(0, TOWARD_PORT, 0, f64::NAN),
            2 * Ticks::RATE,
        );
        let swimmer = seat(&sim, 0);
        assert!(
            swimmer.pos.z < 4.0 - rules.body_radius,
            "{under} m under: over the edge"
        );
        assert_eq!(
            swimmer.body,
            PlayerBody::Swimming,
            "{under} m under: still swimming"
        );
        within(
            swimmer.pos.y,
            0.0,
            0.0001,
            &format!("{under} m under: on the flooded deck"),
        );
    }
}

#[test]
fn a_swimmer_under_a_flooding_deck_stays_inside_the_hull() {
    // The steamer's lower deck filling to over the main deck above it: a swimmer in a port
    // cabin, pressed against the hull, swims for the hull side all the while.
    let rules = rules();
    let layout = deck::layout("steamer");
    let rising = sims::scenario_of(
        &[
            [0.0, layout.freeboard - 0.6, 0.0, 0.0],
            [2.0, layout.freeboard + 0.3, 0.0, 0.0],
        ],
        0.0,
    );
    let mut sim = sims::sim(2, Some(rising), Some(layout));
    sims::place(&mut sim, 1, Vec3::new(-18.0, 1.2, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(-11.0, 0.0, -4.25), 0.0);
    sim.state.seats[0].cold = 100.0;
    for _ in 0..3 * Ticks::RATE {
        sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::new(0.0, -1.0), 0, f64::NAN),
            1,
        );
        let swimmer = seat(&sim, 0);
        assert!(
            swimmer.pos.z > -4.7 + rules.body_radius - 0.001,
            "never through the hull"
        );
        assert!(
            swimmer.pos.y + rules.body_height <= 0.0001,
            "its head under the deck"
        );
    }

    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Swimming);
    let sea = sim.pose().water_height(swimmer.pos);
    assert!(
        swimmer.pos.y + rules.body_height < sea,
        "the sea closed over its head"
    );
}

/// The steamer level with the sea a metre over her main deck: her hold, its bilge and wings
/// and her forepeak full; under the forecastle the air trapped in the space over the hold, its
/// water 0.2 m over the hold's open top, its air 0.8 m of sea over the atmosphere's (SH29); her
/// engine room flooding, its air free; seat 1 dry on the bridge.
fn bow_under() -> MatchSim {
    let layout = deck::layout("steamer");
    let mut sim = sims::sim(2, None, Some(layout.clone()));
    let full = vec![1.0];
    let waters: IndexMap<&str, Vec<f64>> = IndexMap::from([
        ("hold", full.clone()),
        ("hold_bilge", full.clone()),
        ("hold_wing_p", full.clone()),
        ("hold_wing_s", full.clone()),
        ("forepeak", full),
        ("hold_fwd_top", vec![0.2, 0.8]),
        ("engine_room", vec![-1.0]),
    ]);
    let pose = bots::flooded(&layout, 1.0, &waters);
    bots::hold(&mut sim, &pose);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sim
}

/// Whether a seat's head is in trapped air under a sim's pose.
fn breathes_pocket_air(sim: &MatchSim, seat: usize) -> bool {
    let player = &sim.state.seats[seat];
    sim.pose()
        .in_pocket((player.pos + (Vec3::UP * rules().head_height())).held())
}

#[test]
fn swimmer_surfaces_in_a_pocket() {
    // Deep in the flooded hold under the forecastle, it floats up through the hold's open top
    // into the pocket over it and rests at that water, not the sea's.
    let rules = rules();
    let mut sim = bow_under();
    sims::swim(&mut sim, 0, Vec3::new(13.5, 0.0, 0.0), 0.0);
    put(&mut sim, 0, -2.4);
    sim.state.seats[0].cold = 100.0;
    sims::step_ticks(&mut sim, 3 * Ticks::RATE);
    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Swimming);
    within(
        swimmer.pos.y,
        0.2 - rules.swim_depth,
        0.0001,
        "afloat at the pocket's water",
    );
    assert!(breathes_pocket_air(&sim, 0), "its head in the trapped air");
    assert!(
        swimmer.pos.y + rules.body_height < 1.8,
        "under the forecastle deck"
    );
}

#[test]
fn swimmer_waits_in_a_pocket_longer_than_the_cold_meter() {
    let rules = rules();
    let mut sim = bow_under();
    sims::swim(&mut sim, 0, Vec3::new(13.5, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut sim, Ticks::from_seconds(rules.cold_meter + 1.0));
    assert!(!seat(&sim, 0).is_out(), "a full meter and more, still in");
    let lasts = rules.cold_meter / rules.pocket_cold_rate;
    assert!(
        lasts > rules.cold_meter + 1.0,
        "the meter lasts longer there"
    );
    let ticks = Ticks::from_seconds(lasts);
    for _ in 0..ticks {
        step(&mut sim);
        if seat(&sim, 0).is_out() {
            break;
        }
    }

    let swimmer = seat(&sim, 0);
    assert!(swimmer.is_out(), "but the cold takes it in the end");
    assert_eq!(swimmer.out_cause, Cause::Cold);
    assert!(
        (swimmer.out_tick - Ticks::from_seconds(lasts)).abs() <= 1,
        "at the pocket rate: {}",
        swimmer.out_tick
    );
}

#[test]
fn pocket_rate_applies_only_with_the_head_in_trapped_air() {
    // Four swimmers, a second each: in the pocket, under the flooded hold's deck, in the
    // engine room's free air over its water, and in the open sea.
    let rules = rules();
    let places = [
        "in the pocket",
        "under the hold's deck",
        "in free air over the engine room's water",
        "in the open sea",
    ];
    let points = [
        Vec3::new(13.5, 0.0, 0.0).held(),
        Vec3::new(7.0, -1.9, 0.0).held(),
        Vec3::new(-2.0, -2.0, 3.0).held(),
        Vec3::new(0.0, 0.0, 8.0).held(),
    ];
    for (place, point) in places.iter().zip(points) {
        let mut sim = bow_under();
        sims::swim(&mut sim, 0, point, 0.0);

        // Under a full cell's deck its head is pressed against the deck, under water.
        let y = SimMath::min(seat(&sim, 0).pos.y, point.y);
        put(&mut sim, 0, y);
        sims::step_ticks(&mut sim, Ticks::RATE);
        let rate = if *place == "in the pocket" {
            rules.pocket_cold_rate
        } else {
            1.0
        };
        let swimmer = seat(&sim, 0);
        assert_eq!(swimmer.body, PlayerBody::Swimming, "{place}");
        assert_eq!(
            breathes_pocket_air(&sim, 0),
            *place == "in the pocket",
            "{place}"
        );
        within(
            rules.cold_meter - swimmer.cold,
            rate,
            0.0001,
            &format!("{place}: {rate} a second"),
        );
    }
}

#[test]
fn swimmer_crosses_a_flooded_doorway_to_the_next_pocket() {
    // The sea 2.4 m over her main deck: the deckhouse's rooms flooded over their door
    // lintels, 2.1 m up, each trapping the air between them and its ceiling. From the hall's
    // pocket a swimmer ducks under the saloon door's lintel and surfaces in the saloon's.
    let rules = rules();
    let layout = deck::layout("steamer");
    let mut sim = sims::sim(2, None, Some(layout.clone()));
    let mut rooms: IndexMap<&str, Vec<f64>> = IndexMap::new();
    for room in ["deckhouse_hall", "saloon", "deckhouse_cabins"] {
        rooms.insert(room, vec![2.25, 0.15]);
    }

    bots::hold(&mut sim, &bots::flooded(&layout, 2.4, &rooms));
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(-1.5, 0.0, 2.15), 0.0);
    sim.state.seats[0].cold = 100.0;

    // Under the ceiling, as it would float up to it.
    put(&mut sim, 0, 0.5);
    sims::step_ticks(&mut sim, Ticks::RATE);
    let cells = sim.pose().cells.clone().expect("cells");
    let structure = layout.structure.clone().expect("a structure");
    assert_eq!(
        cells.cell_at(seat(&sim, 0).pos),
        structure.cell_named("deckhouse_hall")
    );
    assert!(breathes_pocket_air(&sim, 0), "in the hall's pocket");
    let mut lowest = seat(&sim, 0).pos.y;
    let press = sims::frame(0, Vec2::RIGHT, 0, f64::NAN);
    for _ in 0..2 * Ticks::RATE {
        sims::step_frame(&mut sim, press, 1);
        lowest = SimMath::min(lowest, seat(&sim, 0).pos.y);
    }

    sims::step_ticks(&mut sim, Ticks::RATE);
    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Swimming);
    assert!(swimmer.pos.x > rules.body_radius, "through the doorway");
    assert_eq!(
        cells.cell_at(swimmer.pos),
        structure.cell_named("saloon"),
        "in the saloon"
    );
    assert!(lowest + rules.body_height <= 2.1, "ducked under the lintel");
    assert!(
        breathes_pocket_air(&sim, 0),
        "surfaced in the saloon's pocket"
    );
}

#[test]
fn swimmer_climbs_onto_a_dry_face_in_a_pocket() {
    // The deckhouse hall's air held as a pocket by the pose, its water half a metre deep, and
    // a bench in it 0.75 m up — test data: the steamer upright has no dry face in a pocket, an
    // upturned hull's old floors are its (SH32). A swimmer beside the bench climbs onto it as
    // onto a deck edge, stands dry there, and its meter refills.
    let rules = rules();
    let mut layout = deck::layout("steamer");
    layout.platforms.push(ShipPlatform {
        name: "bench".into(),
        area: Rect2::from_xywh(-3.0, -3.0, 1.0, 1.0),
        height: 0.75,
        ..ShipPlatform::default()
    });
    let mut sim = sims::sim(2, None, Some(layout.clone()));
    let waters: IndexMap<&str, Vec<f64>> = IndexMap::from([("deckhouse_hall", vec![0.5, 1.9])]);
    bots::hold(&mut sim, &bots::flooded(&layout, 2.4, &waters));
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(-2.5, 0.0, -1.5), 0.0);
    sim.state.seats[0].cold = 2.0;

    // Its feet on the hall's floor, the water too shallow to float it.
    put(&mut sim, 0, 0.0);
    sims::step_ticks(&mut sim, Ticks::RATE / 2);
    assert_eq!(seat(&sim, 0).body, PlayerBody::Swimming);
    assert!(breathes_pocket_air(&sim, 0), "in the hall's pocket");
    let climbed = sims::of(
        &sims::step_frame(
            &mut sim,
            sims::frame(0, TOWARD_PORT, 0, f64::NAN),
            Ticks::RATE,
        ),
        EventKind::ClimbedOut,
    );
    assert_eq!(climbed.len(), 1, "climbed out");
    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Grounded);
    assert_eq!(
        deck::name_of(&layout, swimmer.surface),
        "bench",
        "onto the bench"
    );
    within(
        swimmer.pos.y,
        0.75,
        0.0001,
        "standing dry over the pocket's water",
    );
    let cold = swimmer.cold;
    sims::step_ticks(&mut sim, Ticks::RATE);
    within(
        seat(&sim, 0).cold,
        cold + rules.cold_regen,
        0.0001,
        "refilling as on any deck",
    );
}

/// The ferry's crew quarters 0.4 m deep in their own water, the bilge under their floor and
/// the wing tanks past their side walls dry, as her heel pools it there (seed 23, a minute
/// in): a seat off its feet in it lies on the room's floor. Under that floor is another cell,
/// and its water is not the swimmer's: read there, the room's floor was no bottom, the swimmer
/// sank through it, and the deck's edge threw it out sideways, through the room's side wall
/// into the wing tank.
#[test]
fn a_swimmer_in_a_shallow_flooded_room_stays_on_its_floor() {
    let rules = rules();
    let ferry = deck::layout("ferry");
    let structure = ferry.structure.clone().expect("a structure");
    let quarters = structure.cell_named("crew_quarters");
    let floor_height = structure.cells[quarters as usize].low.y;
    let mut sim = sims::sim(2, None, Some(ferry.clone()));
    let waters: IndexMap<&str, Vec<f64>> =
        IndexMap::from([("crew_quarters", vec![floor_height + 0.4])]);
    bots::hold(&mut sim, &bots::flooded(&ferry, -4.0, &waters));
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(-2.4, floor_height, 3.0), 0.0);
    put(&mut sim, 0, floor_height);
    let cells = sim.pose().cells.clone().expect("cells");
    assert_eq!(
        cells.cell_at(seat(&sim, 0).pos),
        quarters,
        "in the crew quarters"
    );
    for tick in 0..Ticks::RATE {
        let before = seat(&sim, 0).pos;
        step(&mut sim);
        let swimmer = seat(&sim, 0);
        let moved = Vec2::new(swimmer.pos.x - before.x, swimmer.pos.z - before.z)
            .held()
            .length();
        assert!(
            moved < rules.body_radius,
            "tick {tick}: never thrown sideways"
        );
        within(
            swimmer.pos.y,
            floor_height,
            0.0001,
            &format!("tick {tick}: on the floor"),
        );
        assert_eq!(
            cells.cell_at(swimmer.pos),
            quarters,
            "tick {tick}: in the room"
        );
    }

    assert_eq!(
        seat(&sim, 0).body,
        PlayerBody::Swimming,
        "too deep to stand in"
    );
}

/// The trawler's working deck half a metre under — too deep to stand in, a seat once off its
/// feet there swims — the wing under it dry (seed 10, 5:40): a seat off its feet in that water
/// swims over the head of the companionway down to the side passage. There its feet are in the
/// wing's cell, which holds no water: it is out of the water over the stair, stands on it and
/// walks down it.
#[test]
fn a_swimmer_carried_over_a_dry_compartment_lands_on_its_floor() {
    let rules = rules();
    let trawler = deck::layout("trawler");
    let mut sim = sims::sim(2, None, Some(trawler.clone()));
    let waters: IndexMap<&str, Vec<f64>> = IndexMap::from([("working_deck", vec![0.5])]);
    bots::hold(&mut sim, &bots::flooded(&trawler, 0.5, &waters));
    sims::place(&mut sim, 1, Vec3::new(9.0, 2.3, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(5.2, 0.0, -2.8), 0.0);
    put(&mut sim, 0, 0.0);
    let stair = sim.surfaces.borrow().ramp_surface(14);
    let passage = deck::platform_named(&trawler, "side passage");
    let passage_height = trawler.platforms[passage as usize].height;
    let aft = sims::frame(0, Vec2::new(-1.0, 0.0), 0, f64::NAN);
    sims::step_frame(&mut sim, aft, 1);
    assert_eq!(
        seat(&sim, 0).body,
        PlayerBody::Swimming,
        "off its feet on the flooded deck"
    );
    for tick in 0..Ticks::RATE {
        let before = seat(&sim, 0).pos.y;
        sims::step_frame(&mut sim, aft, 1);
        let y = seat(&sim, 0).pos.y;
        assert!(y > before - rules.step_height, "tick {tick}: no drop");
        assert!(
            y > passage_height - 0.001,
            "tick {tick}: never under her floors"
        );
    }

    let swimmer = seat(&sim, 0);
    assert_eq!(
        swimmer.body,
        PlayerBody::Grounded,
        "on its feet, out of the water"
    );
    let under = sim
        .surfaces
        .borrow()
        .under(swimmer.pos, rules.step_height, Surfaces::NONE);
    assert!(
        under == stair || under == passage,
        "on the stair or the passage at its foot"
    );
    let wing = trawler
        .structure
        .as_ref()
        .expect("a structure")
        .cell_named("hold_wing_p");
    assert_eq!(
        sim.pose().cell_at(swimmer.pos),
        wing,
        "in the wing, which is dry"
    );
}

/// The trawler's working deck 0.8 m under, the wing under it dry (seed 6, 3:00): a seat
/// swimming on that deck goes down the companionway to the side passage, and stands a step
/// under that deck once it is out of its water (#777).
#[test]
fn a_swimmer_going_down_a_stair_under_a_flooded_deck_stands_a_step_under_it() {
    let rules = rules();
    let trawler = deck::layout("trawler");
    let mut sim = sims::sim(2, None, Some(trawler.clone()));
    let waters: IndexMap<&str, Vec<f64>> = IndexMap::from([("working_deck", vec![0.8])]);
    bots::hold(&mut sim, &bots::flooded(&trawler, 0.8, &waters));
    sims::place(&mut sim, 1, Vec3::new(9.0, 2.3, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(5.2, 0.0, -2.8), 0.0);
    put(&mut sim, 0, 0.0);
    let stair = sim.surfaces.borrow().ramp_surface(14);
    let aft = sims::frame(0, Vec2::new(-1.0, 0.0), 0, f64::NAN);
    let mut ticks = 0;
    while seat(&sim, 0).body == PlayerBody::Swimming && ticks < 3 * Ticks::RATE {
        sims::step_frame(&mut sim, aft, 1);
        ticks += 1;
        assert!(
            seat(&sim, 0).pos.y > -2.0 * rules.step_height,
            "tick {ticks}: on the stair"
        );
    }

    let swimmer = seat(&sim, 0);
    assert_eq!(
        swimmer.body,
        PlayerBody::Grounded,
        "on its feet, out of the water"
    );
    assert_eq!(
        sim.surfaces
            .borrow()
            .under(swimmer.pos, rules.step_height, Surfaces::NONE),
        stair,
        "on the stair"
    );
    assert!(
        swimmer.pos.y < -rules.step_height,
        "a step under the deck's water"
    );

    // What the crate and the railing did to it each time: half a body's radius back up.
    {
        let swimmer = &mut sim.state.seats[0];
        swimmer.pos = swimmer
            .pos
            .with_x(swimmer.pos.x + (0.5 * rules.body_radius))
            .held();
        swimmer.vel = Vec3::ZERO;
    }
    let events = step(&mut sim);
    assert_eq!(
        seat(&sim, 0).body,
        PlayerBody::Grounded,
        "pushed back up a little, on its feet"
    );
    assert_eq!(
        sims::of(&events, EventKind::EnteredWater).len(),
        0,
        "and not in the water"
    );
}

/// That swimmer on the head of the stair, less than a step under the flooded deck, turns back
/// for the deck: it swims up the stair onto the deck, never thrown back down it (#777).
#[test]
fn a_swimmer_on_a_stair_under_a_flooded_deck_swims_back_up_onto_it() {
    let rules = rules();
    let trawler = deck::layout("trawler");
    let mut sim = sims::sim(2, None, Some(trawler.clone()));
    let waters: IndexMap<&str, Vec<f64>> = IndexMap::from([("working_deck", vec![0.8])]);
    bots::hold(&mut sim, &bots::flooded(&trawler, 0.8, &waters));
    sims::place(&mut sim, 1, Vec3::new(9.0, 2.3, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(5.2, 0.0, -2.8), 0.0);
    put(&mut sim, 0, 0.0);
    let stair = sim.surfaces.borrow().ramp_surface(14);
    let head = trawler.ramps[14].area.end().x;
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::new(-1.0, 0.0), 0, f64::NAN),
        Ticks::RATE / 3,
    );
    let swimmer = seat(&sim, 0);
    assert_eq!(
        swimmer.body,
        PlayerBody::Swimming,
        "swimming down the stair"
    );
    assert_eq!(
        sim.surfaces
            .borrow()
            .under(swimmer.pos, rules.step_height, Surfaces::NONE),
        stair,
        "on its head"
    );
    assert!(
        swimmer.pos.y >= -rules.step_height && swimmer.pos.y <= -0.01,
        "less than a step under the deck: {}",
        swimmer.pos.y
    );
    let forward = sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN);
    for tick in 0..Ticks::RATE {
        let before = seat(&sim, 0).pos.x;
        let events = sims::step_frame(&mut sim, forward, 1);
        let swimmer = seat(&sim, 0);
        assert_eq!(
            swimmer.body,
            PlayerBody::Swimming,
            "tick {tick}: in the water"
        );
        assert_eq!(
            sims::of(&events, EventKind::EnteredWater).len(),
            0,
            "tick {tick}: still"
        );
        let moved = (swimmer.pos.x - before).abs();
        assert!(
            moved < 0.5 * rules.body_radius,
            "tick {tick}: thrown nowhere"
        );
    }

    let swimmer = seat(&sim, 0);
    assert!(
        swimmer.pos.x > head + rules.body_radius,
        "past the head of the stair"
    );
    within(swimmer.pos.y, 0.0, 0.0001, "on the deck");
}

/// The trawler dry, the sea a metre under her main deck, and a seat off its feet in the air
/// over her working deck, still on its way up, as one whose water has gone from under it: it
/// falls where it is and lands on the deck under it, as any body in the air.
#[test]
fn a_swimmer_with_no_water_under_it_falls_to_the_floor() {
    let rules = rules();
    let trawler = deck::layout("trawler");
    let mut sim = sims::sim(2, None, Some(trawler.clone()));
    bots::hold(&mut sim, &bots::flooded(&trawler, -1.0, &IndexMap::new()));
    sims::place(&mut sim, 1, Vec3::new(9.0, 2.3, 0.0), 0.0);
    let over = Vec3::new(5.0, 0.6, 0.0).held();
    sims::swim(&mut sim, 0, over, 0.0);
    put(&mut sim, 0, over.y);
    lift(&mut sim, 0, 2.0);
    let deck_surface = deck::platform_named(&trawler, "working deck");
    let deck_height = trawler.platforms[deck_surface as usize].height;
    let working_deck = trawler
        .structure
        .as_ref()
        .expect("a structure")
        .cell_named("working_deck");
    assert_eq!(
        sim.pose().cell_at(seat(&sim, 0).pos),
        working_deck,
        "in a cell of hers, which is dry"
    );
    for tick in 0..Ticks::RATE {
        let before = seat(&sim, 0).pos.y;
        step(&mut sim);
        let swimmer = seat(&sim, 0);
        assert!(
            swimmer.pos.y > before - rules.step_height,
            "tick {tick}: falls, is not put"
        );
        assert!(
            swimmer.pos.y > deck_height - 0.001,
            "tick {tick}: never under the deck"
        );
        assert_ne!(
            swimmer.body,
            PlayerBody::Swimming,
            "tick {tick}: not in the sea"
        );
        let aside = Vec2::new(swimmer.pos.x - over.x, swimmer.pos.z - over.z)
            .held()
            .length();
        within(aside, 0.0, 0.001, &format!("tick {tick}: thrown nowhere"));
    }

    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Grounded, "landed");
    assert_eq!(swimmer.surface, deck_surface, "on the deck under it");
    within(swimmer.pos.y, deck_height, 0.0001, "at its height");
}

/// The trawler dry, and a seat off its feet lying on the lower deck of her fish hold, as one
/// whose water has run out from under it. That deck is 2.2 m down, a height a body's feet keep
/// a hair under (a Vector3 rounds it down): the deck they lie on is still the floor under them.
#[test]
fn a_swimmer_lying_on_a_dry_floor_stands_on_it() {
    let trawler = deck::layout("trawler");
    let lower = deck::platform_named(&trawler, "lower deck");
    let lower_deck = trawler.platforms[lower as usize].height;
    assert!(
        Vec3::new(0.0, lower_deck, 0.0).held().y < lower_deck,
        "feet on it are a hair under"
    );
    for z in [-1.8, -0.8] {
        for sea in [-0.5, -3.0] {
            let trawler = deck::layout("trawler");
            let mut sim = sims::sim(2, None, Some(trawler.clone()));
            bots::hold(&mut sim, &bots::flooded(&trawler, sea, &IndexMap::new()));
            sims::place(&mut sim, 1, Vec3::new(9.0, 2.3, 0.0), 0.0);
            sims::swim(&mut sim, 0, Vec3::new(2.0, lower_deck, z), 0.0);
            put(&mut sim, 0, lower_deck);
            let at = format!(
                "z {}, the sea at {}",
                SimText::fixed(z, 1),
                SimText::fixed(sea, 1)
            );
            assert!(
                !BodyWater::outside(&sim.surfaces.borrow(), &sim.pose(), seat(&sim, 0).pos),
                "{at}: inside her"
            );
            for tick in 0..Ticks::RATE / 2 {
                step(&mut sim);
                within(
                    seat(&sim, 0).pos.y,
                    lower_deck,
                    0.0001,
                    &format!("{at}, tick {tick}: on the deck"),
                );
            }

            let swimmer = seat(&sim, 0);
            assert_eq!(swimmer.body, PlayerBody::Grounded, "{at}: on its feet");
            assert_eq!(
                deck::name_of(&trawler, swimmer.surface),
                "lower deck",
                "{at}: on the deck"
            );
        }
    }
}

/// The tug level with the sea at her main deck, dry inside (seed 3, 1:04): a seat in the sea
/// alongside her engine room, past the wall of it and inside her shell's line, has its feet in
/// that cell's box. The cell's want of water is not the swimmer's: it floats at the sea's level.
#[test]
fn a_swimmer_alongside_her_keeps_the_seas_level() {
    let rules = rules();
    let tug = deck::layout("tug");
    let mut sim = sims::sim(2, None, Some(tug.clone()));
    bots::hold(&mut sim, &bots::flooded(&tug, 0.0, &IndexMap::new()));
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(-2.4, -8.0, 4.0), 0.0);
    let afloat = -rules.swim_depth;
    within(seat(&sim, 0).pos.y, afloat, 0.0001, "afloat in the sea");
    let engine_room = tug
        .structure
        .as_ref()
        .expect("a structure")
        .cell_named("engine_room");
    assert_eq!(
        sim.pose().cell_at(seat(&sim, 0).pos),
        engine_room,
        "its feet in the cell's box"
    );
    assert_eq!(
        sim.surfaces
            .borrow()
            .landing(seat(&sim, 0).pos, Surfaces::NONE),
        Surfaces::NONE,
        "and outside its walls"
    );
    for tick in 0..3 * Ticks::RATE {
        step(&mut sim);
        let swimmer = seat(&sim, 0);
        within(
            swimmer.pos.y,
            afloat,
            0.0001,
            &format!("tick {tick}: at the sea's level"),
        );
        assert_eq!(
            swimmer.body,
            PlayerBody::Swimming,
            "tick {tick}: in the sea"
        );
    }
}

/// The flat deck a depth under the sea, a swimmer afloat over it — and, where roof is not
/// infinite, a deck that high over it, wide of it on every side.
fn over_a_sunk_deck(depth: f64, roof: f64) -> MatchSim {
    let mut layout = deck::crated(Vec::new(), None);
    if roof != f64::INFINITY {
        layout.platforms.push(ShipPlatform {
            name: "roof".into(),
            area: Rect2::from_xywh(-2.0, -4.0, 4.0, 8.0),
            height: roof,
            ..ShipPlatform::default()
        });
    }

    let sea = deck::layout("flat_deck").freeboard + depth;
    let sinking = sims::scenario_of(&[[0.0, sea, 0.0, 0.0], [60.0, sea, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(1, Some(sinking), Some(layout));
    sims::swim(&mut sim, 0, Vec3::new(0.3, 0.0, 0.2), 0.0);
    sims::step_ticks(&mut sim, 5);
    sim
}

/// Air going free under a swimmer lifts it at up to blast_speed a pocket, faster than the water
/// floats it (Falls.BlastOn): for as long as it blows the swimmer rises, and a deck over it
/// stops its head as it stops a body's in the air (#791, #792).
#[test]
fn a_swimmer_lifted_under_a_deck_is_stopped_by_it() {
    let rules = rules();
    let roof = 2.6;
    let blown = Ticks::from_seconds(0.6);
    for up in [
        rules.float_speed,
        rules.blast_speed,
        2.0 * rules.blast_speed,
        30.0,
    ] {
        for depth in [1.9, 2.0, 2.2] {
            let mut sim = over_a_sunk_deck(depth, roof);
            let from = seat(&sim, 0).pos;
            let at = format!(
                "lifted at {} m/s in {} m of water",
                SimText::fixed(up, 0),
                SimText::fixed(depth, 1)
            );
            let mut highest = f64::NEG_INFINITY;
            let mut swam = true;
            for tick in 0..2 * Ticks::RATE {
                if tick < blown {
                    lift(&mut sim, 0, up);
                }

                step(&mut sim);
                let swimmer = seat(&sim, 0);
                highest = SimMath::max(highest, swimmer.pos.y);
                swam = swam && swimmer.body == PlayerBody::Swimming;
            }

            let swimmer = seat(&sim, 0);
            assert!(swam, "{at}: in the water throughout");
            assert!(
                highest + rules.body_height <= roof,
                "{at}: its head under the deck"
            );
            assert_eq!(
                Vec2::new(swimmer.pos.x, swimmer.pos.z).held(),
                Vec2::new(from.x, from.z).held(),
                "{at}"
            );
            within(
                swimmer.pos.y,
                from.y,
                0.0001,
                &format!("{at}: back at rest"),
            );
        }
    }
}

/// Under the open sky the same lift carries it up out of the water, to fall back in.
#[test]
fn a_swimmer_lifted_under_the_sky_rises_out_of_the_water() {
    let rules = rules();
    let mut sim = over_a_sunk_deck(2.0, f64::INFINITY);
    let from = seat(&sim, 0).pos;
    let mut highest = f64::NEG_INFINITY;
    for tick in 0..3 * Ticks::RATE {
        if tick < Ticks::from_seconds(0.6) {
            lift(&mut sim, 0, 2.0 * rules.blast_speed);
        }

        step(&mut sim);
        highest = SimMath::max(highest, seat(&sim, 0).pos.y);
    }

    assert!(
        highest > from.y + 2.6,
        "it rose past where a deck would have stood"
    );
    let swimmer = seat(&sim, 0);
    assert_eq!(swimmer.body, PlayerBody::Swimming);
    within(swimmer.pos.y, from.y, 0.0001, "and came back to rest");
}
