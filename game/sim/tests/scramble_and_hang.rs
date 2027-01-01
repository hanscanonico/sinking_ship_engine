//! Scrambling up steep faces and catching railings and deck edges (ADR 0106), on the flat deck.

use crate::common;

use common::bots::BotMatch;
use common::{bots, deck, matches, sims};
use sim::hang_holds::HangHolds;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::movement::Movement;
use sim::player_state::PlayerBody;
use sim::rect2::Rect2;
use sim::ship_platform::ShipPlatform;
use sim::ship_railing::ShipRailing;
use sim::sim_math::SimMath;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const GRAB: i32 = InputFrame::GRAB;

fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

fn tilted(trim_deg: f64, heel_deg: f64) -> MatchSim {
    sims::sim(
        2,
        Some(sims::tilted(trim_deg, heel_deg)),
        Some(deck::layout("flat_deck")),
    )
}

/// A unit vector in the deck plane.
fn uphill(sim: &MatchSim) -> Vec2 {
    let gravity = sim.pose().ship_gravity(sim.config.rules.gravity);
    -Vec2::new(gravity.x, gravity.z).normalized()
}

fn gone(sim: &mut MatchSim, way: Vec2, input: InputFrame, ticks: i32) -> f64 {
    let from = sim.state.seats[0].pos;
    sims::step_frame(sim, input, ticks);
    let moved = sim.state.seats[0].pos - from;
    Vec2::new(moved.x, moved.z).dot(way)
}

/// On a dry deck.
fn pace_at(slope: f64) -> f64 {
    let rules = matches::rules();
    let steep = (slope - rules.stand_limit_deg) / (rules.brace_holds_to - rules.stand_limit_deg);
    SimMath::lerp(rules.scramble_pace_low, rules.scramble_pace_high, steep)
}

#[test]
fn the_shipped_numbers_scramble_slower_the_steeper_and_hang_slower_than_a_walk() {
    let rules = matches::rules();
    assert!(rules.problems().is_empty(), "{:?}", rules.problems());
    assert!(rules.scramble_and_hang, "on in every match of ours");
    assert!(rules.scramble_pace_high < rules.scramble_pace_low);
    let mut slower = matches::rules();
    slower.scramble_pace_high = slower.scramble_pace_low + 0.1;
    assert!(!slower.problems().is_empty(), "a steeper face is no faster");
}

#[test]
fn a_seat_holding_grab_scrambles_up_a_face_slower_the_steeper_it_is() {
    let mut paces = Vec::new();
    for heel in [38.0, 45.0, 52.0] {
        let mut sim = tilted(0.0, heel);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 1.0), 0.0);
        let up = uphill(&sim);
        gone(&mut sim, up, frame(0, up, GRAB), Ticks::RATE / 4);
        let second = gone(&mut sim, up, frame(0, up, GRAB), Ticks::RATE);
        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "{heel}°: on its feet");
        assert!(player.scrambling, "{heel}°: scrambling");
        assert!(
            (second - pace_at(heel)).abs() < 0.02,
            "{heel}°: {second} m up in a second, not {}",
            pace_at(heel)
        );
        paces.push(second);

        let mut walked = tilted(0.0, heel);
        sims::place(&mut walked, 0, Vec3::new(-8.0, 0.0, 1.0), 0.0);
        let slid = gone(&mut walked, up, frame(0, up, 0), Ticks::RATE / 2);
        assert!(slid < 0.0, "{heel}°: walking up without Grab, it slides");
        assert!(!walked.state.seats[0].scrambling);
    }

    assert!(paces[0] > paces[1] && paces[1] > paces[2], "{paces:?}");
}

#[test]
fn a_scramble_goes_across_and_down_the_face_at_its_pace() {
    let heel = 45.0;
    let mut sim = tilted(0.0, heel);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, -1.0), 0.0);
    let up = uphill(&sim);
    let across = Vec2::new(-up.y, up.x);
    gone(&mut sim, across, frame(0, across, GRAB), Ticks::RATE / 4);
    let from = sim.state.seats[0].pos;
    let sideways = gone(&mut sim, across, frame(0, across, GRAB), Ticks::RATE);
    let moved = sim.state.seats[0].pos - from;
    assert!(
        (sideways - pace_at(heel)).abs() < 0.02,
        "across: {sideways}"
    );
    assert!(
        Vec2::new(moved.x, moved.z).dot(up).abs() < 0.01,
        "across: no slide"
    );

    let down = -up;
    gone(&mut sim, down, frame(0, down, GRAB), Ticks::RATE / 4);
    let downward = gone(&mut sim, down, frame(0, down, GRAB), Ticks::RATE);
    assert!((downward - pace_at(heel)).abs() < 0.02, "down: {downward}");
}

#[test]
fn a_scramble_spends_stamina_and_with_none_left_slides() {
    let rules = matches::rules();
    let mut sim = tilted(0.0, 45.0);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 1.0), 0.0);
    let up = uphill(&sim);
    gone(&mut sim, up, frame(0, up, GRAB), Ticks::RATE);
    let spent = rules.stamina_max - sim.state.seats[0].stamina;
    assert!(
        (spent - rules.scramble_drain).abs() < rules.scramble_drain * 0.05,
        "a second's scramble spends scramble_drain: {spent}"
    );

    let mut dry = tilted(0.0, 45.0);
    sims::place(&mut dry, 0, Vec3::new(-8.0, 0.0, 1.0), 0.0);
    dry.state.seats[0].stamina = 0.0;
    dry.state.seats[0].exhausted = true;
    let slid = gone(&mut dry, up, frame(0, up, GRAB), Ticks::RATE / 2);
    assert!(slid < -0.2, "run dry, it slides: {slid}");
    assert!(!dry.state.seats[0].scrambling);
}

/// 0.25 m deep: at 30° it scrambles up, at 38° it is past the wet brace's hold and slides.
#[test]
fn water_on_the_deck_lowers_the_faces_a_seat_scrambles_up() {
    const FREEBOARD: f64 = 0.4;
    let rules = matches::rules();
    let depth = 0.25;
    assert!(30.0 > rules.wet_angle(rules.stand_limit_deg, depth));
    assert!(30.0 < rules.wet_angle(rules.brace_holds_to, depth));
    assert!(38.0 > rules.wet_angle(rules.brace_holds_to, depth));
    assert!(38.0 < rules.brace_holds_to, "dry, it would scramble at 38°");
    for (heel, climbs) in [(30.0, true), (38.0, false)] {
        let sinking = sims::scenario_of(&[[0.0, FREEBOARD, 0.0, heel]], 0.0);
        let mut sim = sims::sim(1, Some(sinking), Some(sims::low_deck(FREEBOARD)));
        let pose = sim.pose();
        let mut at = Vec3::INF;
        let mut z = -3.5;
        while z < 3.5 {
            let point = Vec3::new(-8.0, 0.0, z).held();
            if (pose.water_height(point) - depth).abs() < 0.01 {
                at = point;
                break;
            }

            z += 0.005;
        }

        assert!(at != Vec3::INF, "{heel}°: the sea {depth} m deep somewhere");
        sims::place(&mut sim, 0, at, 0.0);
        let up = uphill(&sim);
        let went = gone(&mut sim, up, frame(0, up, GRAB), 5);
        assert_eq!(sim.state.seats[0].scrambling, climbs, "{heel}°");
        assert_eq!(went > 0.0, climbs, "{heel}°: {went} m up");
    }
}

/// Trimmed 40°, her side railings run down the slope.
fn sliding_by_a_railing() -> (MatchSim, Vec2) {
    let mut sim = tilted(40.0, 0.0);
    sims::place(&mut sim, 0, Vec3::new(-6.0, 0.0, 3.3), 0.0);
    let down = -uphill(&sim);
    assert!(down.x.abs() > 0.99, "down the deck's length");
    let slid = gone(&mut sim, down, frame(0, Vec2::ZERO, 0), Ticks::RATE / 3);
    assert!(slid > 0.3, "sliding: {slid}");
    assert!(sims::sent(&sim.state.seats[0]).length() > 1.0);
    (sim, down)
}

#[test]
fn a_seat_sliding_down_the_deck_catches_a_railing_and_stops() {
    let (mut sim, down) = sliding_by_a_railing();
    let z = sim.state.seats[0].pos.z;
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    let player = &sim.state.seats[0];
    assert_eq!(
        player.hang,
        HangHolds::railing(2),
        "the starboard rail, aft"
    );
    assert_eq!(player.body, PlayerBody::Grounded, "held from the deck");
    assert!(
        (player.pos.z - z).abs() < 1e-6,
        "its arm reaches the rail from where it was"
    );
    let held = gone(&mut sim, down, frame(0, Vec2::ZERO, 0), Ticks::RATE);
    assert_eq!(held, 0.0, "it slides no more");
    assert!(sim.state.seats[0].is_hanging());
}

#[test]
fn a_hanging_seat_goes_hand_over_hand_along_its_railing() {
    let (mut sim, down) = sliding_by_a_railing();
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    let z = sim.state.seats[0].pos.z;
    let rules = matches::rules();
    let up = -down;
    let went = gone(&mut sim, up, frame(0, up, 0), Ticks::RATE);
    assert!(
        (went - rules.hang_speed).abs() < 0.02,
        "up the rail at hang_speed: {went}"
    );
    let player = &sim.state.seats[0];
    assert!(player.is_hanging());
    assert!((player.pos.z - z).abs() < 1e-6, "as far off the rail");
    let across = gone(
        &mut sim,
        Vec2::new(0.0, -1.0),
        frame(0, Vec2::new(0.0, -1.0), 0),
        10,
    );
    assert!(across.abs() < 1e-9, "off the rail's line it does not go");
}

#[test]
fn grab_again_lets_go_and_the_seat_slides_on() {
    let (mut sim, down) = sliding_by_a_railing();
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), 5);
    assert!(sim.state.seats[0].is_hanging());
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    assert!(!sim.state.seats[0].is_hanging(), "let go");
    let slid = gone(&mut sim, down, frame(0, Vec2::ZERO, GRAB), Ticks::RATE / 2);
    assert!(slid > 0.2, "Grab still held, it slides on: {slid}");
    assert!(!sim.state.seats[0].is_hanging(), "held is no press");
}

#[test]
fn a_seat_standing_on_a_level_deck_catches_nothing() {
    let mut sim = tilted(0.0, 0.0);
    sims::place(&mut sim, 0, Vec3::new(-6.0, 0.0, 3.5), 0.0);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    assert!(!sim.state.seats[0].is_hanging());
}

/// Past the starboard rail, off a level deck 3 m out of the sea.
fn falling_past(x: f64, feet: f64) -> MatchSim {
    let mut sim = tilted(0.0, 0.0);
    sims::fly(
        &mut sim,
        0,
        Vec3::new(x, feet, 4.5),
        Vec3::new(0.0, -1.0, 0.0),
    );
    sim
}

/// Grab pressed, then drawn to its hold a reach a tick at most, never at once (ADR 0366).
fn caught(sim: &mut MatchSim) {
    let mut from = sim.state.seats[0].pos;
    let mut pressed = GRAB;
    for tick in 0..8 {
        sims::step_frame(sim, frame(0, Vec2::ZERO, pressed), 1);
        pressed = 0;
        let player = &sim.state.seats[0];
        assert!(player.is_hanging(), "tick {tick}: caught");
        let reach = (player.pos - from).length();
        assert!(reach < Movement::REACH_STEP + 1e-9, "tick {tick}: {reach}");
        from = player.pos;
    }
}

#[test]
fn a_falling_seat_catches_a_railing_and_hangs_off_it() {
    let mut sim = falling_past(8.0, -0.2);
    caught(&mut sim);
    let rules = matches::rules();
    let player = &sim.state.seats[0];
    assert_eq!(
        player.hang,
        HangHolds::railing(3),
        "the starboard rail, forward"
    );
    assert_eq!(player.body, PlayerBody::Airborne, "hanging off her");
    assert_eq!(player.pos.y, rules.railing_height - rules.body_height);
    assert!(player.pos.z > 4.0 + rules.body_radius);
    let at = player.pos;
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), Ticks::RATE);
    assert_eq!(sim.state.seats[0].pos, at, "it hangs where it caught");
}

#[test]
fn a_falling_seat_catches_an_open_deck_edge_where_no_rail_runs() {
    let gap = sims::rail_gap(4.0);
    let mut sim = falling_past(gap.x, -1.0);
    caught(&mut sim);
    let player = &sim.state.seats[0];
    assert_eq!(
        player.hang,
        HangHolds::edge(0, 2),
        "her deck's starboard edge"
    );
    assert_eq!(
        player.pos.y,
        -matches::rules().body_height,
        "its hands on the deck"
    );
}

#[test]
fn pressing_onto_the_deck_pulls_a_hanging_seat_up_onto_it() {
    for (what, move_, buttons) in [
        ("pressing onto the deck", Vec2::new(0.0, -1.0), 0),
        ("jumping", Vec2::ZERO, InputFrame::JUMP),
    ] {
        let mut sim = falling_past(8.0, -0.2);
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), 2);
        sims::step_frame(&mut sim, frame(0, move_, buttons), 1);
        assert!(sim.state.seats[0].is_climbing(), "{what}: pulling up");
        let events = sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), Ticks::RATE);
        let player = &sim.state.seats[0];
        assert!(!player.is_hanging(), "{what}: up");
        assert_eq!(player.body, PlayerBody::Grounded, "{what}: on the deck");
        assert_eq!(player.surface, 0);
        assert_eq!(player.pos.y, 0.0);
        assert!(player.pos.z < 4.0, "{what}: inside the rail");
        assert!(
            events
                .iter()
                .any(|event| event.kind == sim::sim_event::EventKind::Landed),
            "{what}: landed on her deck"
        );
    }
}

/// Its feet were read at her main deck's height, and it was stood up there, dry.
#[test]
fn a_seat_hanging_under_her_dry_deck_drops_into_the_sea_that_reaches_it() {
    let rules = matches::rules();
    let mut layout = sims::low_deck(2.0);
    layout.platforms.push(ShipPlatform {
        name: "gallery".into(),
        area: Rect2::from_xywh(-6.0, -1.0, 12.0, 2.0),
        height: -2.0,
        ..ShipPlatform::default()
    });
    layout.railings.push(ShipRailing {
        platform: layout.platforms.len() as i32 - 1,
        from: Vec2::new(-6.0, 1.0),
        to: Vec2::new(6.0, 1.0),
    });
    let rail = HangHolds::railing(layout.railings.len() as i32 - 1);
    let hung = rules.railing_height - rules.body_height - 2.0;
    let off = 1.0 + rules.body_radius + HangHolds::CLEAR;
    let mut sim = sims::sim(2, None, Some(layout));
    sims::fly(&mut sim, 0, Vec3::new(0.0, hung, off), Vec3::ZERO);
    sim.state.seats[0].hang = rail;
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), 1);
    let player = &sim.state.seats[0];
    assert!(!player.is_hanging(), "the sea takes it off its rail");
    assert_eq!(player.body, PlayerBody::Swimming);
    assert!(player.pos.y < -2.0, "where it hung: {}", player.pos.y);
}

#[test]
fn a_hanging_seat_run_dry_lets_go() {
    let rules = matches::rules();
    let mut sim = falling_past(8.0, -0.2);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    let lasts = Ticks::from_seconds(rules.stamina_max / rules.hang_drain);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), lasts - Ticks::RATE);
    assert!(sim.state.seats[0].is_hanging(), "still holding on");
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), 2 * Ticks::RATE);
    let player = &sim.state.seats[0];
    assert!(!player.is_hanging(), "run dry, it let go");
    assert!(
        player.pos.y < rules.railing_height - rules.body_height - 1.0,
        "and fell"
    );
}

#[test]
fn a_shove_knocks_a_hanging_seat_off() {
    let rules = matches::rules();
    let mut sim = tilted(0.0, 0.0);
    let at = Vec3::new(-6.0, 0.0, 4.0 - rules.body_radius - HangHolds::CLEAR);
    sims::place(&mut sim, 0, at, 0.0);
    sim.state.seats[0].hang = HangHolds::railing(2);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), 2);
    assert!(sim.state.seats[0].is_hanging(), "held from the deck");
    let back = (rules.body_radius * 2.0) + 0.3;
    sims::place(&mut sim, 1, at - Vec3::new(0.0, 0.0, back), 90.0);
    let tap = sims::frames(&[
        frame(0, Vec2::ZERO, 0),
        frame(1, Vec2::ZERO, InputFrame::SHOVE),
    ]);
    let mut events = sims::step(&mut sim, Some(&tap), 1);
    let idle = sims::frames(&[frame(0, Vec2::ZERO, 0), frame(1, Vec2::ZERO, 0)]);
    events.extend(sims::step(
        &mut sim,
        Some(&idle),
        Ticks::from_seconds(rules.shove_windup) + 2,
    ));
    assert!(
        events
            .iter()
            .any(|event| event.kind == sim::sim_event::EventKind::ShoveLanded),
        "the shove lands"
    );
    assert!(!sim.state.seats[0].is_hanging(), "knocked off its rail");
}

#[test]
fn hand_over_hand_on_her_deck_stops_at_her_edge() {
    let rules = matches::rules();
    let mut sim = tilted(0.0, 0.0);
    let at = Vec3::new(-14.0, 0.0, 3.5);
    sims::place(&mut sim, 0, at, 0.0);
    sim.state.seats[0].hang = HangHolds::railing(2);
    let aft = Vec2::new(-1.0, 0.0);
    sims::step_frame(&mut sim, frame(0, aft, 0), 3 * Ticks::RATE);
    let player = &sim.state.seats[0];
    assert!(player.is_hanging(), "still holding on");
    assert_eq!(player.body, PlayerBody::Grounded, "on her deck");
    assert!(
        (player.pos.x - (-15.0 + rules.body_radius)).abs() < 0.02,
        "at her end, its body on her deck: {}",
        player.pos.x
    );
}

/// Its middle alone was held: it went on into her wall to its face, and was thrown out letting go.
#[test]
fn hand_over_hand_on_her_deck_stops_a_bodys_radius_from_her_wall() {
    let rules = matches::rules();
    let mut layout = deck::layout("flat_deck");
    layout.blockers.push(sim::ship_blocker::ShipBlocker {
        area: Rect2::from_xywh(-10.2, 2.0, 0.2, 2.0),
        bottom: 0.0,
        top: 2.0,
        ..sim::ship_blocker::ShipBlocker::default()
    });
    let mut sim = sims::sim(2, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 3.5), 0.0);
    sim.state.seats[0].hang = HangHolds::railing(2);
    let aft = Vec2::new(-1.0, 0.0);
    sims::step_frame(&mut sim, frame(0, aft, 0), 5 * Ticks::RATE);
    let player = &sim.state.seats[0];
    assert!(player.is_hanging(), "still holding on");
    let off = player.pos.x - (-10.0);
    assert!(
        off >= rules.body_radius - 0.06 && off < rules.body_radius + 0.03,
        "a body's radius from her wall: {off}"
    );
    let let_go = frame(0, Vec2::ZERO, GRAB);
    let thrown = gone(&mut sim, Vec2::new(1.0, 0.0), let_go, 2);
    assert!(
        thrown.abs() < 0.06,
        "letting go throws it nowhere: {thrown}"
    );
}

#[test]
fn an_exhausted_seat_catches_nothing() {
    let mut sim = falling_past(8.0, -0.2);
    sim.state.seats[0].stamina = 40.0;
    sim.state.seats[0].exhausted = true;
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    let player = &sim.state.seats[0];
    assert!(!player.is_hanging(), "no hold caught");
    assert!(player.vel.y < -1.0, "still falling: {}", player.vel.y);
}

#[test]
fn a_falling_seat_hangs_from_no_edge_with_a_floor_under_its_hands() {
    let gap = sims::rail_gap(4.0);
    let low = -1.25;
    let mut layout = deck::layout("flat_deck");
    layout.platforms.push(ShipPlatform {
        area: Rect2::new(Vec2::new(gap.x - 1.0, 4.0), Vec2::new(2.0, 2.0)),
        height: low,
        ..Default::default()
    });
    let step_down = layout.platforms.len() as i32 - 1;
    let mut sim = sims::sim(2, Some(sims::tilted(0.0, 0.0)), Some(layout));
    sims::fly(
        &mut sim,
        0,
        Vec3::new(gap.x, -1.0, 4.5),
        Vec3::new(0.0, -1.0, 0.0),
    );
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    assert_eq!(
        sim.state.seats[0].hang, 0,
        "its feet would hang through the floor beside her edge"
    );
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), Ticks::RATE);
    let player = &sim.state.seats[0];
    assert_eq!(player.body, PlayerBody::Grounded, "it lands instead");
    assert_eq!(player.surface, step_down);
    assert_eq!(player.pos.y, low);
}

/// Hung in the tug's stairwell under a wall, a bot stayed till its arms ran dry, 15 s.
#[test]
fn a_bot_with_no_way_up_from_its_hold_drops_to_the_floor_under_it() {
    let mut layout = deck::layout("flat_deck");
    layout.blockers.push(sim::ShipBlocker {
        area: Rect2::from_xywh(-14.0, 3.0, 28.0, 0.5),
        top: 2.5,
        ..sim::ShipBlocker::default()
    });
    layout.platforms.push(ShipPlatform {
        area: Rect2::from_xywh(5.0, 4.05, 6.0, 2.0),
        height: -1.3,
        ..layout.platforms[0].clone()
    });
    let mut sim = sims::sim(1, Some(sims::tilted(0.0, 0.0)), Some(layout));
    sims::fly(
        &mut sim,
        0,
        Vec3::new(8.0, -0.2, 4.5),
        Vec3::new(0.0, -1.0, 0.0),
    );
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    assert!(sim.state.seats[0].is_hanging());

    let mut hung = BotMatch::new(sim, Arc::new(bots::tier("hard")));
    assert!(
        hung.until(4.0, |sim| !sim.state.seats[0].is_hanging()),
        "it hung on"
    );
    for _ in 0..Ticks::RATE {
        hung.step();
        assert!(!hung.seat().is_hanging(), "it caught the same hold again");
    }

    assert_eq!(hung.seat().body, PlayerBody::Grounded);
}

/// Hit as it caught the hold, a seat stayed staggered for as long as it hung, its Grab unheard.
#[test]
fn a_stagger_wears_off_while_a_seat_hangs() {
    let mut sim = falling_past(8.0, -0.2);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    let stagger = Ticks::from_seconds(matches::rules().stagger);
    sim.state.seats[0].stagger_ticks = stagger;
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), stagger);
    assert!(sim.state.seats[0].is_hanging(), "it holds on through it");
    assert_eq!(sim.state.seats[0].stagger_ticks, 0);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
    assert!(!sim.state.seats[0].is_hanging(), "and lets go when told");
}
