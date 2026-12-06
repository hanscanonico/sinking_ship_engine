//! FloodOverCapacityTests (from the Godot tests/unit/core/test_flood_over_capacity.gd). No
//! cell keeps water its box cannot hold while the cell over it has room: past its capacity a
//! cell holds only the thin surface's few m³, however its held cells' solve together ends.
//! Where that solve does not close, a pocket of squeezed air one small pipe away must not leave
//! the rest of the group holding each other at one level, the water each should have passed on
//! stuck in its box.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::root;
use crate::flood_tiny_cell::gash;
use sim::shared::Hook;
use sim::sinking::{FloodState, HitDamage, SeaPhysics, SinkStepper};
use sim::{SimMath, Vec3};

const STEP_SECONDS: f64 = 5.0;
const WING_FULL: f64 = 200.0;

/// What the wing holds at the start: three times its box.
const WING_START: f64 = 600.0;
const POCKET_START: f64 = 100.0;

/// A little in the hold, or nothing would hold its head with the wing's.
const HOLD_START: f64 = 50.0;

/// The most a full wing holds past its box here: its thin surface of 1 m², over its ceiling
/// as far as the hold's ceiling stands.
const THIN: f64 = 5.0;

/// A wing tank 2 m deep under a hold 5 m deep, each 10 × 10 m, a hole of half their floor
/// between them; beside both, closed but for a pipe low in its side, a tank whose water stands
/// over that pipe, so its air is trapped. The barge's sea stands at 0.
const WING_LOW: Vec3 = Vec3::new(-5.0, -10.0, -5.0);
const WING_HIGH: Vec3 = Vec3::new(5.0, -8.0, 5.0);
const HOLD_LOW: Vec3 = Vec3::new(-5.0, -8.0, -5.0);
const HOLD_HIGH: Vec3 = Vec3::new(5.0, -3.0, 5.0);
const POCKET_LOW: Vec3 = Vec3::new(5.0, -10.0, -5.0);
const POCKET_HIGH: Vec3 = Vec3::new(10.0, -3.0, 5.0);

#[test]
fn a_cell_over_capacity_gives_it_up_to_the_room_above() {
    let mut stepper = stepper();
    let mut state = overfilled(&mut stepper);
    assert!(
        state.water[0] > stepper.capacity_of(0),
        "the wing starts over its box"
    );
    for _ in 0..4 {
        state = stepper.step(&state, STEP_SECONDS);
    }

    assert!(
        state.water[0] <= WING_FULL + THIN,
        "the wing is back within its box: {:?}",
        state.water[0]
    );
    assert!(
        state.water[1] > WING_START - WING_FULL,
        "and the hold has what it gave up: {:?}",
        state.water[1]
    );
}

#[test]
fn the_water_is_conserved_on_the_way() {
    let mut stepper = stepper();
    let mut state = overfilled(&mut stepper);
    let before = state.total();
    for _ in 0..4 {
        state = stepper.step(&state, STEP_SECONDS);
    }

    assert!(
        SimMath::abs(state.total() - (before + state.sea_given)) <= 1e-6,
        "water is neither made nor lost"
    );
}

fn sea() -> SeaPhysics {
    let mut sea = SeaPhysics::load_default(&root()).expect("the sea");
    sea.attitude = false;
    sea
}

/// A stepper whose solve together never closes (C#'s NeverCloses), so every group of held
/// cells takes the way out it takes on a real ship's kinks.
fn stepper() -> SinkStepper {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, 20.0, 10.0);
    barge.section_length = 100.0;
    barge.cell("wing", WING_LOW, WING_HIGH, 1.0);
    barge.cell("hold", HOLD_LOW, HOLD_HIGH, 1.0);
    barge.cell("pocket", POCKET_LOW, POCKET_HIGH, 1.0);
    barge.vent("hold", Vec3::new(0.0, HOLD_HIGH.y, 0.0), 1.0);
    let hole = Vec3::new(SimMath::sqrt(50.0), 0.0, SimMath::sqrt(50.0));
    barge.openings.push(gash(
        "wide",
        "wing",
        "hold",
        Vec3::new(0.0, WING_HIGH.y, 0.0),
        hole,
    ));
    barge.openings.push(gash(
        "pipe",
        "wing",
        "pocket",
        Vec3::new(POCKET_LOW.x, -9.5, 0.0),
        Vec3::new(0.0, 0.5, 0.5),
    ));
    let mut stepper = SinkStepper::new(
        Arc::new(barge.structure()),
        Arc::new(HitDamage::default()),
        Arc::new(sea()),
    );
    stepper.solve_together_hook = Some(Hook::new(Arc::new(
        |_: &[i32], _: &FloodState, _: &mut [f64], _: f64, _: f64| false,
    )));
    stepper
}

/// The state with the wing over its capacity, as a slip leaves it, and the pocket's air
/// trapped under its water.
fn overfilled(stepper: &mut SinkStepper) -> FloodState {
    let mut state = stepper.start();
    state.water[0] = WING_START;
    state.water[1] = HOLD_START;
    state.water[2] = POCKET_START;
    state.heads[0] = stepper.head(0, WING_START);
    state.heads[1] = stepper.head(1, HOLD_START);
    state.heads[2] = stepper.head(2, POCKET_START);
    state.air[2] = 250.0;
    state
}
