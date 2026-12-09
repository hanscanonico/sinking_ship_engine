//! C#'s StairRailingsTests, from the Godot tests/unit/core/test_stair_railings.gd, test for
//! test: a railing holds back a body on a stair beside it, not only one on its own deck (#552),
//! so a body near a stair's head never walks out through the floor's railing along its side.

use std::sync::{Arc, OnceLock};

use crate::common::{deck, sims, sinking};
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_platform::ShipPlatform;
use sim::ship_railing::ShipRailing;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::surfaces::Surfaces;
use sim::{ShipLayout, SimMath, Ticks, Vec2, Vec3};

const F_DECK: f64 = -8.5625;

/// The steamer's after hatch: a stair 1.1 m wide down from the main deck, its head at x -12.85,
/// between railings along both sides of its well; the main deck a step over it to x -12.42.
const HATCH_HEAD: f64 = -12.85;
const HATCH_SIDE: f64 = 0.55;
const HATCH_FOOT: f64 = -9.65;

/// Ramp 70's head on the Titanic's F deck aft of C, and the railing along its starboard side
/// there, which belongs to the floor beside its well.
const RAMP70_HEAD: Vec3 = Vec3::new(78.0, F_DECK, -5.0);
const RAMP70_STARBOARD: f64 = -4.5;
const RAMP70_RAIL_END: f64 = 79.1875;

fn titanic() -> &'static ShipLayout {
    static TITANIC: OnceLock<ShipLayout> = OnceLock::new();
    TITANIC.get_or_init(|| deck::layout("titanic"))
}

fn walking(move_: Vec2) -> sim::InputFrame {
    sims::frame(0, move_, 0, f64::NAN)
}

#[test]
fn a_body_walking_off_a_stairs_side_by_its_head_is_held_by_the_floors_railing() {
    let rules = deck::rules();

    // Two within a step of the deck's height, and one just past it, where the deck's edge held
    // the body already.
    for along in [0.05, 0.25, 0.45] {
        for side in [1.0, -1.0] {
            let mut sim = sims::sim(1, None, Some(deck::layout("steamer")));
            let at = on_stair(&mut sim, Vec3::new(HATCH_HEAD + along, 0.0, 0.0));
            let stair = sim.state.seats[0].surface;
            assert!(
                sim.surfaces.borrow().is_ramp(stair),
                "{at}: set down on the stair"
            );
            sims::step_frame(&mut sim, walking(Vec2::new(0.0, side)), 2 * Ticks::RATE);
            let player = &sim.state.seats[0];
            let named = format!(
                "{along} m down it, walking {}",
                if side > 0.0 { "starboard" } else { "port" }
            );
            assert_eq!(player.body, PlayerBody::Grounded, "{named}");
            assert_eq!(player.surface, stair, "{named}: still on the stair");
            sims::within(
                player.pos.z * side,
                HATCH_SIDE - rules.body_radius,
                0.0001,
                &format!("{named}: held"),
            );
            sims::within(
                player.vel.z,
                0.0,
                0.0001,
                &format!("{named}: no speed into it"),
            );
        }
    }
}

#[test]
fn a_body_walks_off_a_railed_stair_at_its_head_and_foot() {
    // Up the hatch from halfway down and off its head onto the main deck, then from the deck
    // just forward of it down and off its foot onto the deck below: on its middle, and hugging
    // its side.
    let rules = deck::rules();
    for aside in [0.0, HATCH_SIDE - rules.body_radius - 0.02] {
        let mut sim = sims::sim(1, None, Some(deck::layout("steamer")));
        on_stair(
            &mut sim,
            Vec3::new((HATCH_HEAD + HATCH_FOOT) * 0.5, 0.0, aside),
        );
        let turned = walk(&mut sim, Vec2::LEFT);
        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "{aside} aside: up");
        assert!(
            player.pos.x < HATCH_HEAD - rules.body_radius,
            "{aside} aside: off its head"
        );
        sims::within(
            player.pos.y,
            0.0,
            0.0001,
            &format!("{aside} aside: on the main deck"),
        );
        sims::within(
            turned,
            0.0,
            0.0001,
            &format!("{aside} aside: never turned on it"),
        );
        sims::place(&mut sim, 0, Vec3::new(HATCH_HEAD - 0.3, 0.0, aside), 0.0);
        let turned = walk(&mut sim, Vec2::RIGHT);
        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "{aside} aside: down");
        assert!(
            player.pos.x > HATCH_FOOT + rules.body_radius,
            "{aside} aside: off its foot"
        );
        assert!(player.pos.y < -2.5, "{aside} aside: on the deck below");
        sims::within(
            turned,
            0.0,
            0.0001,
            &format!("{aside} aside: never turned on it"),
        );
    }
}

/// Walks seat 0 of a sim a way for a second; how far aside it went while on a stair.
fn walk(sim: &mut MatchSim, way: Vec2) -> f64 {
    let aside = sim.state.seats[0].pos.z;
    let mut turned = 0.0;
    for _ in 0..Ticks::RATE {
        sims::step_frame(sim, walking(way), 1);
        let player = &sim.state.seats[0];
        if sim.surfaces.borrow().is_ramp(player.surface) {
            turned = SimMath::max(
                turned,
                SimMath::abs(SimMath::round_to_single(player.pos.z - aside)),
            );
        }
    }

    turned
}

#[test]
fn a_body_running_across_ramp70s_head_stays_out_of_the_floor_beside_its_well() {
    // From F deck forward of the head and to port of the stair's line, a run diagonally across
    // the head: it meets the railing along the stair's starboard side, and goes on down beside it.
    let rules = deck::rules();
    let mut sim = sims::sim(1, None, Some(titanic().clone()));
    let start = (RAMP70_HEAD + Vec3::new(-0.6, 0.0, -0.6).held()).held();
    sims::place(&mut sim, 0, start, 0.0);
    let beside = {
        let surfaces = sim.surfaces.borrow();
        let head = (RAMP70_HEAD + Vec3::new(0.3, 0.0, 0.0).held()).held();
        let stair = surfaces.under(head, rules.step_height, Surfaces::NONE);
        assert!(surfaces.is_ramp(stair), "ramp 70's head");
        let floor = Vec3::new(78.6, F_DECK, -4.0).held();
        surfaces.under(floor, rules.step_height, Surfaces::NONE)
    };
    let mut along_it = 0;
    for tick in 0..Ticks::RATE {
        let run = Vec2::new(1.0, 1.0).normalized().held();
        sims::step_frame(&mut sim, walking(run), 1);
        let player = &sim.state.seats[0];
        let at = format!("tick {tick} at {}", player.pos);
        assert_ne!(
            player.surface, beside,
            "{at}: never on the floor beside the well"
        );
        if player.pos.x > RAMP70_HEAD.x + rules.body_radius && player.pos.x < RAMP70_RAIL_END {
            let held = RAMP70_STARBOARD - rules.body_radius + 0.0001;
            assert!(
                player.pos.z < held,
                "{at}: on the stair's side of the railing"
            );
            along_it += 1;
        }
    }

    assert!(along_it > 0, "it went down the stair along the railing");
    assert!(
        sim.state.seats[0].pos.y < F_DECK - rules.step_height,
        "below F deck"
    );
}

#[test]
fn a_body_stepping_past_a_stairs_side_railing_from_beside_its_head_is_held() {
    // The Titanic's B deck, at the after second-class entrance's port doorway (#592), drawn
    // small (doorway): from the floor beside the stair's head, walking out at full speed and at
    // half, the railing along the stair's side holds the body on the stair's side of it.
    for start in [Vec3::new(-0.0938, 0.0, 0.6125), Vec3::new(-0.2, 0.0, 1.0)] {
        for pace in [1.0, 0.5] {
            let config = sinking::config(1, None, 1, Some(doorway()));
            let mut sim = MatchSim::create(&Arc::new(config));
            sims::place(&mut sim, 0, start, 0.0);
            for tick in 0..2 * Ticks::RATE {
                sims::step_frame(&mut sim, walking(Vec2::UP * pace), 1);
                let player = &sim.state.seats[0];
                let at = format!("from {start} at {pace}, tick {tick} at {}", player.pos);
                assert_ne!(
                    player.surface, 0,
                    "{at}: never on the deck past the railing"
                );
                assert!(player.pos.z > 0.0, "{at}: on the stair's side of its line");
            }

            assert_eq!(
                sim.state.seats[0].body,
                PlayerBody::Grounded,
                "from {start}: on its feet"
            );
        }
    }
}

/// B deck's port doorway by ramp 16's head, drawn small with the railing's line along z 0: the
/// deck south of the railing, the floor west of the stair's head, the stair down through its
/// well to the floor at its foot, the railing along its south side, and the doorway's jambs.
fn doorway() -> ShipLayout {
    let areas = [
        Rect2::from_xywh(0.0, -3.0, 3.3, 3.0),
        Rect2::from_xywh(-2.0, -3.0, 2.0, 6.0),
        Rect2::from_xywh(3.3, -3.0, 2.0, 6.0),
    ];
    let platforms = areas
        .iter()
        .enumerate()
        .map(|(index, &area)| ShipPlatform {
            area,
            height: if index == 2 { -2.75 } else { 0.0 },
            ..ShipPlatform::default()
        })
        .collect();
    let jambs = [
        Rect2::from_xywh(-2.0, -0.2875, 1.6375, 0.2),
        Rect2::from_xywh(0.7375, -0.2875, 2.5625, 0.2),
    ];
    ShipLayout {
        freeboard: 3.0,
        platforms,
        ramps: vec![ShipRamp {
            area: Rect2::from_xywh(0.0, 0.0, 3.3, 1.0625),
            axis: RampAxis::X,
            start_height: 0.0,
            end_height: -2.75,
            ..ShipRamp::default()
        }],
        blockers: jambs
            .iter()
            .map(|&area| ShipBlocker {
                shape: BlockerShape::Box,
                area,
                top: 2.75,
                ..ShipBlocker::default()
            })
            .collect(),
        railings: vec![ShipRailing {
            platform: 0,
            from: Vec2::new(0.0, 0.0),
            to: Vec2::new(0.7375, 0.0).held(),
        }],
        spawns: vec![Vec3::new(-1.0, 0.0, 2.0)],
        ..ShipLayout::default()
    }
}

/// Sets seat 0 of a sim down on the steamer's after hatch at a point's x/z, its feet on the stair.
fn on_stair(sim: &mut MatchSim, at: Vec3) -> Vec3 {
    let at = at.held();
    let head = Vec3::new(HATCH_HEAD + 0.05, 0.0, 0.0).held();
    let feet = {
        let surfaces = sim.surfaces.borrow();
        let stair = surfaces.under(head, deck::rules().step_height, Surfaces::NONE);
        Vec3::new(at.x, surfaces.height_at(stair, at), at.z).held()
    };
    sims::place(sim, 0, feet, 0.0);
    feet
}
