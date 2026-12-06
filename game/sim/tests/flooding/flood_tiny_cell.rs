//! FloodTinyCellTests (from the Godot tests/unit/core/test_flood_tiny_cell.gd). A tiny cell
//! held beside a big room filling from the sea, joined by a wide open hole, as the Titanic's
//! tunnels stand beside their boiler rooms: it follows the room's level. Held for its
//! stiffness it passes what its solve said, not all the room's rise in the step, so its water
//! neither swings each step nor runs past its box and reads as metres of head.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::root;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::{FloodState, HitDamage, SeaPhysics, ShipOpening, SinkStepper};
use sim::{SimMath, Vec3};

/// The room's water at the start: its surface 1.9 m over its floor.
const BIG_START: f64 = 700.0;
const STEPS: i32 = 80;

/// How far a held tiny cell may stand from the room, how much past its box it may go, and how
/// much its water may move in a step, the room rising a few cm: the slips of the solve, in
/// metres and m³.
const LEVEL: f64 = 0.1;
const OVER: f64 = 0.2;
const SWING: f64 = 1.0;

/// The big room, 14 × 26 m, its floor 8 m under the barge's sea, holed to the sea low in its
/// side and vented; the tiny cell abaft it, 2.6 × 1.9 × 2.44 m, its whole after end open.
const BIG_LOW: Vec3 = Vec3::new(0.0, -8.0, -13.0);
const BIG_HIGH: Vec3 = Vec3::new(14.0, 2.0, 13.0);
const TINY_LOW: Vec3 = Vec3::new(-2.6, -8.0, 0.0);
const TINY_HIGH: Vec3 = Vec3::new(0.0, -5.56, 1.9);

#[test]
fn a_tiny_cell_stays_within_its_box() {
    let mut stepper = stepper();
    let mut state = started(&mut stepper);
    let mut most: f64 = 0.0;
    for _ in 0..STEPS {
        state = stepper.advance(&state);
        most = SimMath::max(most, state.water[1]);
    }

    assert!(
        most <= stepper.capacity_of(1) + OVER,
        "within its box by a small slip: {most:?}"
    );
}

#[test]
fn a_tiny_cell_stands_at_the_rooms_level() {
    let mut stepper = stepper();
    let mut state = started(&mut stepper);
    let mut furthest: f64 = 0.0;
    for _ in 0..STEPS {
        state = stepper.advance(&state);
        furthest = SimMath::max(furthest, SimMath::abs(state.heads[1] - state.heads[0]));
    }

    assert!(
        furthest <= LEVEL,
        "no metres of head a slip past its box would read as: {furthest:?}"
    );
}

#[test]
fn a_tiny_cells_water_does_not_swing() {
    let mut stepper = stepper();
    let mut state = started(&mut stepper);
    let mut widest: f64 = 0.0;
    for _ in 0..STEPS {
        let was = state.water[1];
        state = stepper.advance(&state);
        widest = SimMath::max(widest, SimMath::abs(state.water[1] - was));
    }

    assert!(
        widest <= SWING,
        "it rises with the room, not to and fro: {widest:?}"
    );
}

#[test]
fn the_water_is_conserved_on_the_way() {
    let mut stepper = stepper();
    let mut state = started(&mut stepper);
    let before = state.total();
    for _ in 0..STEPS {
        state = stepper.advance(&state);
    }

    assert!(
        SimMath::abs(state.total() - (before + state.sea_given)) <= 1e-6,
        "neither made nor lost"
    );
}

pub fn gash(name: &str, first: &str, second: &str, centre: Vec3, size: Vec3) -> ShipOpening {
    ShipOpening {
        name: name.into(),
        kind: OpeningKind::Gash,
        joins: vec![first.into(), second.into()],
        centre,
        size,
        area: (size.x * size.y) + (size.y * size.z) + (size.x * size.z),
        ..ShipOpening::default()
    }
}

fn stepper() -> SinkStepper {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, 20.0, 10.0);
    barge.section_length = 100.0;
    barge.cell("big", BIG_LOW, BIG_HIGH, 1.0);
    barge.cell("tiny", TINY_LOW, TINY_HIGH, 1.0);
    barge.vent("big", Vec3::new(7.0, BIG_HIGH.y, 0.0), 1.0);
    barge.vent("tiny", Vec3::new(-1.3, TINY_HIGH.y, 1.0), 0.05);
    barge.openings.push(gash(
        "gash",
        "big",
        "sea",
        Vec3::new(7.0, -7.0, BIG_LOW.z),
        Vec3::new(0.18, 0.0, 1.0),
    ));
    barge.openings.push(gash(
        "join",
        "tiny",
        "big",
        Vec3::new(0.0, -6.78, 0.95),
        Vec3::new(0.0, 2.44, 1.9),
    ));
    let mut sea = SeaPhysics::load_default(&root()).expect("the sea");
    sea.attitude = false;
    SinkStepper::new(
        Arc::new(barge.structure()),
        Arc::new(HitDamage::default()),
        Arc::new(sea),
    )
}

fn started(stepper: &mut SinkStepper) -> FloodState {
    let mut state = stepper.start();
    state.water[0] = BIG_START;
    state.heads[0] = stepper.head(0, BIG_START);
    state.water[1] = stepper.volume_at(1, state.heads[0]);
    state.heads[1] = stepper.head(1, state.water[1]);
    state
}
