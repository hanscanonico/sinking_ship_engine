//! FloodTinyPassageTests (from the Godot tests/unit/core/test_flood_tiny_passage.gd). A tiny
//! cell held between two big rooms, its whole ends open to both, as the Titanic's tunnels stand
//! between their boiler rooms: water runs through it from the room filling from the sea to the
//! dry one beyond. Its solve passes the step's water in and on out, and the sweep, turning
//! round every step, reaches the way out first one step in two: there the tiny cell must not
//! give only what it held, then take all the step's water in and stand metres past its box (the
//! Titanic's tunnel 5, 20 m³ in its 11.5 on seed 3, #627).

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::root;
use crate::flood_tiny_cell::gash;
use sim::sinking::{FloodState, HitDamage, SeaPhysics, SinkStepper};
use sim::{SimMath, Vec3};

/// The filling room's water at the start: its surface 1.9 m over its floor.
const FULL_START: f64 = 700.0;
const STEPS: i32 = 60;

/// How much past its box the tiny cell may go: the slip of its solve, in m³.
const OVER: f64 = 0.2;

/// The room filling, 14 × 10 × 26 m, its floor 8 m under the barge's sea, holed to the sea low
/// in its side; the tiny cell abaft it, 2.6 × 2.44 × 1.9 m; the dry room abaft that.
const FULL_LOW: Vec3 = Vec3::new(0.0, -8.0, -13.0);
const FULL_HIGH: Vec3 = Vec3::new(14.0, 2.0, 13.0);
const TINY_LOW: Vec3 = Vec3::new(-2.6, -8.0, 0.0);
const TINY_HIGH: Vec3 = Vec3::new(0.0, -5.56, 1.9);
const DRY_LOW: Vec3 = Vec3::new(-16.6, -8.0, -13.0);
const DRY_HIGH: Vec3 = Vec3::new(-2.6, 2.0, 13.0);

#[test]
fn water_running_through_a_tiny_cell_keeps_it_within_its_box() {
    let mut stepper = stepper(false);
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
fn water_running_through_two_tiny_cells_keeps_both_within_their_boxes() {
    let mut stepper = stepper(true);
    let mut state = started(&mut stepper);
    let mut most: f64 = 0.0;
    for _ in 0..STEPS {
        state = stepper.advance(&state);
        for cell in 0..stepper.capacities().len() as i32 {
            if stepper.cell_name(cell).starts_with("tiny") {
                most = SimMath::max(most, state.water[cell as usize] - stepper.capacity_of(cell));
            }
        }
    }

    assert!(most <= OVER, "within their boxes by a small slip: {most:?}");
}

#[test]
fn water_running_through_a_tiny_cell_is_conserved() {
    let mut stepper = stepper(false);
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

/// With twice, a second tiny cell abaft the first, the dry room abaft that: the sweep turned
/// round reaches both ways out before either way in.
fn stepper(twice: bool) -> SinkStepper {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, 20.0, 10.0);
    barge.section_length = 100.0;
    let shift = if twice {
        Vec3::new(-TINY_HIGH.x + TINY_LOW.x, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 0.0, 0.0)
    };
    barge.cell("full", FULL_LOW, FULL_HIGH, 1.0);
    barge.cell("tiny", TINY_LOW, TINY_HIGH, 1.0);
    barge.cell("dry", DRY_LOW + shift, DRY_HIGH + shift, 1.0);
    barge.vent("full", Vec3::new(7.0, FULL_HIGH.y, 0.0), 1.0);
    barge.vent("tiny", Vec3::new(-1.3, TINY_HIGH.y, 1.0), 0.05);
    barge.vent("dry", Vec3::new(-9.6, DRY_HIGH.y, 0.0) + shift, 1.0);
    barge.openings.push(gash(
        "gash",
        "full",
        "sea",
        Vec3::new(7.0, -7.0, FULL_LOW.z),
        Vec3::new(0.6, 0.0, 1.0),
    ));
    barge.openings.push(gash(
        "in",
        "tiny",
        "full",
        Vec3::new(0.0, -6.78, 0.95),
        Vec3::new(0.0, 2.44, 1.9),
    ));
    let mut last = "tiny";
    if twice {
        barge.cell("tiny_aft", TINY_LOW + shift, TINY_HIGH + shift, 1.0);
        barge.vent("tiny_aft", Vec3::new(-3.9, TINY_HIGH.y, 1.0), 0.05);
        barge.openings.push(gash(
            "between",
            "tiny_aft",
            "tiny",
            Vec3::new(-2.6, -6.78, 0.95),
            Vec3::new(0.0, 2.44, 1.9),
        ));
        last = "tiny_aft";
    }

    barge.openings.push(gash(
        "out",
        "dry",
        last,
        Vec3::new(-2.6, -6.78, 0.95) + shift,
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
    state.water[0] = FULL_START;
    state.heads[0] = stepper.head(0, FULL_START);
    state
}
