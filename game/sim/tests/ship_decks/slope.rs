//! C#'s SlopeTests, from the Godot tests/unit/core/test_slope.gd, test for test: a body holds
//! on a deck leaning less than its grip angle and slides downhill, in ship space, past it.

use crate::common::{deck, sims};
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::{SimMath, Ticks, Vec2, Vec3};

fn planar(vector: Vec3) -> Vec2 {
    Vec2::new(vector.x, vector.z)
}

/// The ship-plane downhill, as a unit vector, under a sim's pose now.
fn downhill(sim: &MatchSim) -> Vec2 {
    planar(sim.pose().ship_gravity(deck::rules().gravity)).normalized()
}

/// Seat 0's frame sending nothing but a move.
fn frame(seat: i32, move_: Vec2) -> InputFrame {
    sims::frame(seat, move_, 0, f64::NAN)
}

#[test]
fn idle_holds_below_grip_angle() {
    let grip = deck::rules().grip_angle_deg;

    // Past the grip angle neither way on its own, and not together either.
    let leans = [
        Vec2::new(0.0, grip - 1.0),
        Vec2::new(grip - 1.0, 0.0),
        Vec2::new(grip * 0.6, -grip * 0.6),
    ];
    for lean in leans {
        let what = format!("trim {} heel {}", lean.x, lean.y);
        let mut sim = sims::sim(1, Some(sims::tilted(lean.x, lean.y)), None);
        assert!(sim.pose().slope_deg() < grip, "{what}");
        let start = Vec3::new(-8.0, 0.0, 0.0);
        sims::place(&mut sim, 0, start, 0.0);
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO), 3 * Ticks::RATE);
        let player = &sim.state.seats[0];
        assert_eq!(player.pos, start, "{what}: held");
        assert_eq!(player.vel, Vec3::ZERO);
    }
}

#[test]
fn idle_slides_above_grip_angle() {
    let grip = deck::rules().grip_angle_deg;

    // Past it heeled alone, and past it with trim and heel each below it: the combined slope is
    // what counts.
    let leans = [
        Vec2::new(0.0, grip + 2.0),
        Vec2::new(grip - 3.0, grip - 3.0),
    ];
    for lean in leans {
        let what = format!("trim {} heel {}", lean.x, lean.y);
        let mut sim = sims::sim(1, Some(sims::tilted(lean.x, lean.y)), None);
        assert!(sim.pose().slope_deg() > grip, "{what}");
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        let mut previous = 0.0;
        for _ in 0..Ticks::RATE {
            sims::step_frame(&mut sim, frame(0, Vec2::ZERO), 1);
            let speed = planar(sim.state.seats[0].vel).length();
            assert!(speed > previous, "{what}: speeding up");
            previous = speed;
        }

        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "sliding, not falling");
        assert!(
            player.pos.distance_to(Vec3::new(-8.0, 0.0, 0.0)) > 0.1,
            "it slid"
        );
    }
}

#[test]
fn staggered_slides_at_any_tilt() {
    let rules = deck::rules();

    // Seat 0 shoves seat 1 toward the bow, across the slope of a deck heeled by less than the
    // grip angle: an idle body holds there, a staggered one's slide bends downhill.
    for heel in [0.0, 1.0, 5.0, rules.grip_angle_deg - 1.0, -5.0] {
        let mut sim = sims::sim(3, Some(sims::tilted(0.0, heel)), None);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(-6.9, 0.0, 0.0), 180.0);
        let idle_at = Vec3::new(-8.0, 0.0, -2.5);
        sims::place(&mut sim, 2, idle_at, 0.0);
        let mut drift = 0.0;
        for tick in 0..Ticks::RATE {
            let buttons = if tick == 0 { InputFrame::SHOVE } else { 0 };
            let shove = sims::frame(0, Vec2::ZERO, buttons, f64::NAN);
            let frames = sims::frames(&[shove, frame(1, Vec2::ZERO), frame(2, Vec2::ZERO)]);
            sims::step(&mut sim, Some(&frames), 1);
            if sim.state.seats[1].is_staggered() {
                drift = sim.state.seats[1].pos.z;
            }
        }

        assert!(
            sim.state.seats[1].pos.x > -6.0,
            "heel {heel}: the shove landed"
        );
        assert_eq!(
            sim.state.seats[2].pos, idle_at,
            "heel {heel}: the idle body holds"
        );
        if heel == 0.0 {
            assert_eq!(drift, 0.0, "a level deck sends it straight");
        } else {
            assert!(
                drift * SimMath::sign(heel) > 0.0,
                "heel {heel}: the slide bends downhill"
            );
        }
    }
}

#[test]
fn slide_runs_downhill_in_ship_space() {
    // Bow down and listing to port together: downhill is neither along nor across.
    let mut sim = sims::sim(1, Some(sims::tilted(10.0, -12.0)), None);
    let start = Vec3::new(-8.0, 0.0, 1.0);
    sims::place(&mut sim, 0, start, 0.0);
    let height_before = sim.pose().world_height(start);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO), Ticks::RATE);
    let pos = sim.state.seats[0].pos;
    let moved = planar(pos - start);
    let downhill = downhill(&sim);
    assert!(moved.length() > 0.1, "it slid");
    assert!(moved.angle_to(downhill).abs() <= 0.001, "straight downhill");
    assert!(downhill.x > 0.0, "toward the low bow");
    assert!(downhill.y < 0.0, "and the low port side");
    assert!(
        sim.pose().world_height(pos) < height_before,
        "and lower in the world"
    );
}

#[test]
fn walking_uphill_outpaces_the_slide() {
    let rules = deck::rules();
    let mut sim = sims::sim(2, Some(sims::tilted(rules.grip_angle_deg + 4.0, 0.0)), None);
    let walker_from = Vec3::new(10.0, 0.0, 2.0);
    let idler_from = Vec3::new(-10.0, 0.0, -2.0);
    sims::place(&mut sim, 0, walker_from, 0.0);
    sims::place(&mut sim, 1, idler_from, 0.0);
    let uphill = -downhill(&sim);
    let seconds = 2.0;
    let frames = sims::frames(&[frame(0, uphill), frame(1, Vec2::ZERO)]);
    sims::step(&mut sim, Some(&frames), Ticks::from_seconds(seconds));
    let walked = planar(sim.state.seats[0].pos - walker_from).dot(uphill);
    let slid = planar(sim.state.seats[1].pos - idler_from).dot(uphill);
    assert!(slid < 0.0, "standing still, the deck takes you down");
    assert!(
        walked > rules.walk_speed * seconds * 0.9,
        "walking up, you climb near full speed"
    );
    assert!(sim.pose().world_height(sim.state.seats[0].pos) > sim.pose().world_height(walker_from));
}

#[test]
fn heel_sign_decides_which_rail_you_slide_to() {
    let rules = deck::rules();
    let area = deck::layout("flat_deck").platforms[0].area;
    let lean = rules.grip_angle_deg + 4.0;
    let rail_to = [
        (lean, area.end().y - rules.body_radius),
        (-lean, area.position.y + rules.body_radius),
    ];
    for (heel, rail) in rail_to {
        let mut sim = sims::sim(1, Some(sims::tilted(0.0, heel)), None);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO), 4 * Ticks::RATE);
        let player = &sim.state.seats[0];
        assert_eq!(
            player.body,
            PlayerBody::Grounded,
            "heel {heel}: held by the rail"
        );
        sims::within(
            player.pos.z,
            rail,
            0.0001,
            &format!("heel {heel}: against its rail"),
        );
        sims::within(player.pos.x, -8.0, 0.0001, "straight across");
        sims::within(player.vel.z, 0.0, 0.0001, "no speed left into the rail");
    }
}
