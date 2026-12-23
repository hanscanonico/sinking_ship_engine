//! A lift carries whoever stands in it; its gates hold everybody else out of its shaft (ADR 0392).

use crate::common;

use std::sync::Arc;

use common::bots::{self, BotMatch};
use common::{deck, sims};
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::ship_blocker::ShipBlocker;
use sim::ship_lift::ShipLift;
use sim::ship_platform::ShipPlatform;
use sim::{InputFrame, Rect2, ShipLayout, SimMath, Ticks, Vec2, Vec3};

const UPPER: f64 = 3.0;
const GATE_X: f64 = 4.125;
const HEAD: f64 = 2.125;
const PIT: f64 = 0.0625;

/// In the car, and a stride before its gate.
const INSIDE: Vec2 = Vec2 { x: 3.0, y: 0.0 };
const BEFORE: Vec2 = Vec2 { x: 5.0, y: 0.0 };

fn at(place: Vec2, height: f64) -> Vec3 {
    Vec3::new(place.x, height, place.y)
}

fn wall(x0: f64, x1: f64, z0: f64, z1: f64, bottom: f64, top: f64) -> ShipBlocker {
    ShipBlocker {
        area: Rect2::from_xywh(x0, z0, x1 - x0, z1 - z0),
        bottom,
        top,
        ..ShipBlocker::default()
    }
}

/// Two decks, a shaft from x 2 to 4 and z -1 to 1 through the upper one, its gates forward.
fn tower() -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    let floor = |name: &str, area: Rect2, height: f64| ShipPlatform {
        name: name.to_string(),
        area,
        height,
        slab: true,
        ..ShipPlatform::default()
    };
    layout.platforms = vec![floor("pit", Rect2::from_xywh(2.0, -1.0, 2.0, 2.0), -PIT)];
    for (name, height) in [("lower", 0.0), ("upper", UPPER)] {
        layout.platforms.extend([
            floor(name, Rect2::from_xywh(4.0, -10.0, 16.0, 20.0), height),
            floor(name, Rect2::from_xywh(-10.0, -10.0, 12.0, 20.0), height),
            floor(name, Rect2::from_xywh(2.0, -10.0, 2.0, 9.0), height),
            floor(name, Rect2::from_xywh(2.0, 1.0, 2.0, 9.0), height),
        ]);
    }

    layout.ramps.clear();
    layout.railings.clear();
    layout.ladders.clear();
    layout.props.clear();
    layout.rooms.clear();
    layout.bonus_spots.clear();
    layout.spawns = vec![at(BEFORE, 0.0), Vec3::new(8.0, 0.0, 0.0)];
    layout.blockers = vec![ShipBlocker {
        name: "lift".to_string(),
        ..wall(2.0, 4.0, -1.0, 1.0, -PIT, UPPER)
    }];
    for low in [0.0, UPPER] {
        let top = low + UPPER;
        layout.blockers.extend([
            wall(1.75, 2.0, -1.25, 1.25, low, top),
            wall(2.0, 4.0, -1.25, -1.0, low, top),
            wall(2.0, 4.0, 1.0, 1.25, low, top),
            wall(4.0, 4.25, -1.25, -0.5, low, top),
            wall(4.0, 4.25, 0.5, 1.25, low, top),
            wall(4.0, 4.25, -0.5, 0.5, low + HEAD, top),
        ]);
    }

    layout.lifts = vec![ShipLift {
        name: "lift".to_string(),
        landings: vec![0.0, UPPER],
        from: Vec2::new(GATE_X, -0.5),
        to: Vec2::new(GATE_X, 0.5),
        gate_height: HEAD,
        ahead: 0.0,
    }];
    assert_eq!(layout.problems(1), Vec::<String>::new());
    layout
}

fn lift() -> ShipLift {
    tower().lifts.remove(0)
}

#[test]
fn a_deck_level_with_its_car_in_its_shaft_is_a_problem() {
    let mut layout = tower();
    layout.platforms[0].height = 0.0;
    assert_eq!(
        layout.problems(1),
        ["ship: lift's car stops level with pit in its shaft"]
    );
}

/// The tick a round's `part`th stand has its gate wholly open.
fn open_at(part: i32) -> i32 {
    (part * lift().round() / 2) + ShipLift::SLIDE
}

fn sim_at(tick: i32, seats: i32, layout: ShipLayout) -> MatchSim {
    let mut sim = sims::sim(seats, None, Some(layout));
    sim.state.tick = tick;
    let pose = sim.pose();
    sim.surfaces.borrow_mut().honour(&pose, None, None, false);
    sim
}

fn floor(sim: &MatchSim) -> f64 {
    sim.pose().lifts[0].floor
}

fn walk(sim: &mut MatchSim, way: Vec2, ticks: i32) {
    sims::step_frame(sim, sims::frame(0, way, 0, f64::NAN), ticks);
}

#[test]
fn who_stands_in_it_rides_up_and_walks_out_above() {
    let mut sim = sim_at(open_at(0), 1, tower());
    sims::place(&mut sim, 0, at(BEFORE, 0.0), 0.0);
    walk(&mut sim, Vec2::LEFT, Ticks::RATE);
    assert!(
        sim.state.seats[0].pos.x < 4.0 - 0.4,
        "in through its open gate"
    );
    while sim.state.tick < open_at(1) {
        walk(&mut sim, Vec2::ZERO, 1);
        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "never off its feet");
        assert!(
            SimMath::abs(player.pos.y - floor(&sim)) < 1e-6,
            "tick {}: at {} on a floor at {}",
            sim.state.tick,
            player.pos.y,
            floor(&sim)
        );
    }

    walk(&mut sim, Vec2::RIGHT, Ticks::RATE);
    let player = &sim.state.seats[0];
    assert_eq!(player.pos.y, UPPER);
    assert!(player.pos.x > GATE_X + 0.4, "out through its gate above");
    assert_eq!(
        deck::name_of(sim.surfaces.borrow().layout(), player.surface),
        "upper"
    );
}

#[test]
fn who_stands_in_it_rides_down() {
    let mut sim = sim_at(open_at(1), 1, tower());
    sims::place(&mut sim, 0, at(INSIDE, UPPER), 0.0);
    while sim.state.tick < open_at(2) {
        walk(&mut sim, Vec2::ZERO, 1);
        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded);
        assert!(SimMath::abs(player.pos.y - floor(&sim)) < 1e-6);
    }

    assert_eq!(sim.state.seats[0].pos.y, 0.0);
}

#[test]
fn a_shut_gate_holds_a_body_out_of_the_shaft() {
    let mut sim = sim_at(open_at(0), 1, tower());
    sims::place(&mut sim, 0, at(BEFORE, UPPER), 0.0);
    walk(&mut sim, Vec2::LEFT, 2 * Ticks::RATE);
    let player = &sim.state.seats[0];
    assert_eq!(
        player.pos.y, UPPER,
        "never down the shaft: {:?}",
        player.pos
    );
    assert!(player.pos.x >= GATE_X + deck::rules().body_radius - 0.02);
}

#[test]
fn a_shutting_gate_puts_a_body_to_one_side_of_it() {
    for side in [-0.05, 0.05] {
        let mut sim = sim_at(open_at(0) + ShipLift::OPEN - 1, 1, tower());
        sims::place(&mut sim, 0, Vec3::new(GATE_X + side, 0.0, 0.1), 0.0);
        while sim.state.tick < open_at(1) {
            walk(&mut sim, Vec2::ZERO, 1);
            assert_eq!(sim.state.seats[0].body, PlayerBody::Grounded);
        }

        let player = &sim.state.seats[0];
        let rode = if side < 0.0 { UPPER } else { 0.0 };
        assert_eq!(player.pos.y, rode, "side {side}: {:?}", player.pos);
        assert!((player.pos.x - GATE_X) * SimMath::sign(side) > 0.3);
    }
}

#[test]
fn a_jump_in_it_lands_on_its_floor_under_its_roof() {
    let mut sim = sim_at(open_at(0) + ShipLift::OPEN, 1, tower());
    sims::place(&mut sim, 0, at(INSIDE, 0.0), 0.0);
    let body = deck::rules().body_height;
    let mut airborne = 0;
    while sim.state.tick < open_at(1) {
        // Pressed again and again, not held.
        let press = InputFrame::JUMP * (sim.state.tick % 2);
        sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, press, f64::NAN), 1);
        let player = &sim.state.seats[0];
        airborne += i32::from(player.body == PlayerBody::Airborne);
        let over = player.pos.y - floor(&sim);
        assert!(over > -0.1, "through its floor by {over}");
        assert!(over + body < 2.3 + 0.1, "through its roof: {over}");
    }

    assert!(airborne > 10, "it jumped");
    walk(&mut sim, Vec2::ZERO, Ticks::RATE);
    assert_eq!(sim.state.seats[0].pos.y, UPPER);
}

#[test]
fn a_shove_passes_between_two_in_it_at_any_height() {
    let sim = sim_at(open_at(0) + (4 * Ticks::RATE) + 60, 2, tower());
    let height = floor(&sim);
    assert!(height > 0.5 && height < UPPER - 0.5, "between two decks");
    let rules = deck::rules();
    let blocked = |from: Vec3, to: Vec3| {
        sim.surfaces
            .borrow()
            .blocked(from, to, rules.body_height, rules.step_height)
    };
    let (aft, forward) = (Vec3::new(2.5, height, 0.0), Vec3::new(3.5, height, 0.0));
    assert!(!blocked(aft, forward));
    assert!(blocked(forward, at(BEFORE, 0.0)), "never through its gate");
}

#[test]
fn a_bot_in_it_stands_till_its_gate_opens_and_walks_out() {
    let mut sim = sim_at(open_at(0) + ShipLift::OPEN + ShipLift::SLIDE, 2, tower());
    sims::place(&mut sim, 0, at(INSIDE, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(12.0, UPPER, 5.0), 0.0);
    let mut played = BotMatch::new(sim, bots::bot());
    while played.sim.state.tick < open_at(1) - ShipLift::SLIDE {
        played.step();
        let at = played.seat().pos;
        assert!(SimMath::abs(at.x - INSIDE.x) < 0.1, "walked to {at:?}");
    }

    let out = played.until(3.0, |sim| sim.state.seats[0].pos.x > GATE_X + 0.4);
    assert!(out, "still at {:?}", played.seat().pos);
    assert_eq!(played.seat().pos.y, UPPER);
}

#[test]
fn a_bot_waits_at_its_gate_for_a_seat_that_comes_down_in_it() {
    let lands = open_at(2) - ShipLift::SLIDE;
    let mut sim = sim_at(lands - 20, 2, tower());
    let low = floor(&sim);
    assert!(low > 0.1, "still coming down");
    sims::place(&mut sim, 0, Vec3::new(7.0, 0.0, 0.0), 180.0);
    sims::place(&mut sim, 1, at(INSIDE, low), 0.0);
    let profile = bots::goes_at_anyone(bots::tier("normal"));
    let mut played = BotMatch::new(sim, Arc::new(profile));
    let mut waited = 0;
    while !played.sim.pose().lifts[0].lets_through() {
        played.step();
        let near = played.seat().pos.x - GATE_X;
        assert!(near > 0.4, "never against its bars, {near} m off");
        waited += i32::from(near < 1.2);
    }

    assert!(waited > 5, "it saw the seat through them and came");
    let met = played.until(2.0, |sim| {
        let (bot, other) = (&sim.state.seats[0], &sim.state.seats[1]);
        bot.pos.distance_to(other.pos) < 1.3
    });
    assert!(met, "never in at it: {:?}", played.seat().pos);
}

#[test]
fn a_chair_in_it_rides() {
    let layout = deck::crated(vec![sims::chair(at(INSIDE, 0.0), 0.0)], Some(tower()));
    let mut sim = sim_at(open_at(0), 1, layout);
    sims::place(&mut sim, 0, Vec3::new(8.0, 0.0, 5.0), 0.0);
    let mut highest: f64 = 0.0;
    while sim.state.tick < open_at(2) {
        walk(&mut sim, Vec2::ZERO, 1);
        let chair = &sim.state.props[0];
        assert!(
            SimMath::abs(chair.pos.y - floor(&sim)) < 0.02,
            "at {} on a floor at {}",
            chair.pos.y,
            floor(&sim)
        );
        highest = SimMath::max(highest, chair.pos.y);
    }

    assert_eq!(highest, UPPER);
}

#[test]
fn it_stands_for_good_where_her_lean_stops_it() {
    let leans = Ticks::to_seconds(lift().round() * 2);
    let rows = [
        [0.0, -10.0, 0.0, 0.0],
        [leans, -10.0, 0.0, 0.0],
        [leans + 1.0, -10.0, 0.0, 12.0],
        [sims::HELD, -10.0, 0.0, 12.0],
    ];
    let sinking = sims::scenario_of(&rows, 0.0);
    let sim = sims::sim(1, Some(sinking), Some(tower()));
    let after = Ticks::from_seconds(leans) + (2 * Ticks::RATE);
    let stands = sim.schedule.pose_at(after).lifts[0];
    let landing = stands.landing.expect("at a landing");
    assert_eq!(stands.floor, [0.0, UPPER][landing]);
    for later in 0..300 {
        let pose = sim.schedule.pose_at(after + ShipLift::SLIDE + later);
        assert_eq!(
            (pose.lifts[0].floor, pose.lifts[0].shut),
            (stands.floor, 0.0)
        );
    }
}
