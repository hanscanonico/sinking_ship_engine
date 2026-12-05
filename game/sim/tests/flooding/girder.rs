//! GirderTests (from the Godot tests/unit/core/test_girder.gd), §5b.4 layer 1: her hull as a
//! girder (HullGirder) against the textbook's closed forms — a load in the middle of a girder
//! held up evenly bends it by PL/8 there; a load at one end, held up by a lift that grows toward
//! it as a trimmed box's does, bends it by 4PL/27 a third of the way along from it (Rawson &
//! Tupper); and what no lift meets is taken off along her, so her ends carry none.
//!
//! UniformBoxHasNoBending is here only as far as its first check, her bending at rest measured
//! by HullGirder straight (C# measures SinkStepper.Start()'s state); its second, every state a
//! SinkBake keeps, waits for SinkStepper and SinkBake.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::sea;
use sim::shared::Shared;
use sim::sinking::{Attitude, FloodState, GirderStrength, HullGirder, ShipMotion};

/// A girder cut into this many stations, and the share its moments come within.
const STATIONS: usize = 300;
const WITHIN: f64 = 0.01;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

/// The ends of count even stations along a girder length long.
fn bounds_of(length: f64, count: usize) -> Vec<f64> {
    let mut bounds = vec![0.0; count + 1];
    for (at, bound) in bounds.iter_mut().enumerate() {
        *bound = (-length * 0.5) + (length * at as f64 / count as f64);
    }

    bounds
}

/// The place of the moment furthest from none, the first of equals.
fn worst_of(moments: &[f64]) -> usize {
    let mut worst = 0;
    for at in 0..moments.len() {
        if moments[at].abs() > moments[worst].abs() {
            worst = at;
        }
    }

    worst
}

#[test]
fn uniform_box_has_no_bending_at_rest() {
    // A box barge, her weight spread along her as evenly as her lift, nothing in her: afloat
    // and at rest, every station carries no bending at all.
    let mut barge = BoxBarge::new(40.0, 10.0, 8.0, 4.0, 3.0);
    barge.section_length = 2.0;
    let mut structure = barge.structure();
    structure.strength = Some(Arc::new(GirderStrength {
        hog: 50e6,
        sag: 50e6,
        ..Default::default()
    }));
    let sea = sea();
    let motion = Shared::new(ShipMotion::new(&structure, &sea, 0.0, f64::INFINITY));
    let mut girder = HullGirder::new(&structure, &sea, motion);
    let mut state = FloodState {
        rotation: Attitude::level(),
        sea: 0.0,
        water: vec![0.0; structure.cells.len()],
        ..Default::default()
    };
    girder.measure(&mut state);
    within(state.bending, 0.0, 1e-9, "no bending in her at rest");
}

#[test]
fn load_amidships_gives_pl_over_8() {
    // A girder 40 m long held up evenly, P in its middle: PL/8, sagging, at its middle.
    let length = 40.0;
    let load = 100.0;
    let mut loads = vec![-load / STATIONS as f64; STATIONS];
    loads[(STATIONS / 2) - 1] += load * 0.5;
    loads[STATIONS / 2] += load * 0.5;
    let bounds = bounds_of(length, STATIONS);
    let moments = HullGirder::moments(&bounds, &loads);
    let worst = worst_of(&moments);
    let expected = load * length / 8.0;
    within(
        moments[worst],
        -expected,
        expected * WITHIN,
        "PL/8, sagging",
    );
    within(
        bounds[worst],
        0.0,
        length / STATIONS as f64,
        "at her middle",
    );
    within(moments[0], 0.0, 1e-9, "none at one end");
    within(moments[STATIONS], 0.0, 1e-9, "nor at the other");
}

#[test]
fn load_at_one_end_gives_4pl_over_27_at_two_thirds() {
    // P at the after end, held up by a lift (P/L)(4 − 6x/L), x from that end — the lift of a
    // box trimmed by it, its force and its moment the load's: 4PL/27, hogging, a third of the
    // way from the loaded end, two-thirds of the way from the other.
    let length = 40.0;
    let load = 100.0;
    let bounds = bounds_of(length, STATIONS);
    let mut loads = vec![0.0; STATIONS];
    for station in 0..STATIONS {
        let from = (bounds[station] - bounds[0]) / length;
        let to = (bounds[station + 1] - bounds[0]) / length;

        // The lift on the station: (P/L)(4x − 3x²/L) between its ends, x from the end.
        let lift = load * (((4.0 * to) - (3.0 * to * to)) - ((4.0 * from) - (3.0 * from * from)));
        loads[station] = -lift;
    }

    loads[0] += load;
    let moments = HullGirder::moments(&bounds, &loads);
    let worst = worst_of(&moments);
    let expected = 4.0 * load * length / 27.0;
    within(moments[worst].abs(), expected, expected * WITHIN, "4PL/27");
    let from_far_end = bounds[STATIONS] - bounds[worst];
    within(
        from_far_end,
        length * 2.0 / 3.0,
        length / STATIONS as f64,
        "two-thirds along",
    );
}

#[test]
fn a_load_no_lift_meets_leaves_her_ends_free() {
    // A load her lift does not meet — she is moving, not at rest — is taken off along her:
    // spread as evenly as her weight it only moves her as one and bends no station; a lone
    // load at her bow leaves neither end carrying any.
    let length = 40.0;
    let load = 100.0;
    let bounds = bounds_of(length, STATIONS);
    let even = vec![load / STATIONS as f64; STATIONS];
    let mut worst: f64 = 0.0;
    for moment in HullGirder::moments(&bounds, &even) {
        worst = worst.max(moment.abs());
    }

    within(
        worst,
        0.0,
        load * length * 1e-9,
        "even, no bending anywhere",
    );
    let mut at_bow = vec![0.0; STATIONS];
    at_bow[STATIONS - 1] = load;
    let moments = HullGirder::moments(&bounds, &at_bow);
    within(moments[0], 0.0, load * length * 1e-9, "none at her stern");
    within(
        moments[STATIONS],
        0.0,
        load * length * 1e-9,
        "nor at her bow",
    );
    assert!(
        moments[STATIONS / 2].abs() > load * length * 0.01,
        "but bending between"
    );
}
