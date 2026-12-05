//! AirTests (from the Godot tests/unit/core/test_air.gd): the air in her cells (SinkAir) — a
//! closed tank 10 m down fills 2.18 m as Boyle has it, a vented one to the sea's level, a
//! pocket leaks at its leak rate, a box upside down traps air under its old floor, and trapped
//! air slows the inflow by its push.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::root;
use sim::sinking::{FloodState, HitDamage, SeaPhysics, SinkAir, SinkStepper};
use sim::{SimMath, Vec3};

/// A barge so broad her own water barely moves the sea up her; a tank's floor and ceiling,
/// and the hole at its floor, in m².
const BROAD: f64 = 1000.0;
const FLOOR: f64 = -10.0;
const CEILING: f64 = -5.0;
const HOLE: f64 = 0.1;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        SimMath::abs(actual - expected) <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

#[test]
fn closed_tank_10_m_down_fills_218_m() {
    let closed = boyle();
    within(closed, 2.18, 0.005, "the research's worked example");
    for seconds in [1.0, 30.0] {
        let mut stepper = tank(
            Vec3::new(-5.0, FLOOR, -5.0),
            Vec3::new(5.0, CEILING, 5.0),
            0.0,
            false,
        );
        let mut state = stepper.start();
        within(
            state.air[0],
            500.0,
            1e-9,
            "sealed: all its air trapped from the start",
        );
        let mut risen = 0.0;
        while state.seconds < 3600.0 {
            state = stepper.step(&state, seconds);
            let fill = state.heads[0] - FLOOR;

            // Down by no more than the solve's own slip over its floor (SinkStepper).
            let slip = SinkStepper::SURPLUS_TOLERANCE / 100.0;
            assert!(
                fill >= risen - slip,
                "never back down at a {seconds} s step (R22)"
            );
            risen = fill;
        }

        within(
            risen,
            closed,
            1e-3,
            &format!("2.18 m of its 5 m at a {seconds} s step"),
        );
        let push = stepper.pressures(&state)[0] - atmosphere();
        within(
            push,
            state.sea - state.heads[0],
            1e-3,
            "its air at the sea's pressure",
        );
    }
}

#[test]
fn vented_cell_fills_to_the_sea_level() {
    // The same tank, reaching 5 m out of the sea, its ceiling's vent clear of it.
    let mut stepper = tank(
        Vec3::new(-5.0, FLOOR, -5.0),
        Vec3::new(5.0, 5.0, 5.0),
        0.0,
        true,
    );
    let start = stepper.start();
    let state = run(&mut stepper, start, 1.0, 3600.0);
    assert_eq!(state.air[0], SinkAir::FREE, "its air goes free");
    within(state.heads[0], state.sea, 1e-3, "to the sea's level");
    assert_eq!(stepper.pressures(&state)[0], 0.0, "and holds no pocket");
}

#[test]
fn pocket_leaks_at_its_leak_rate() {
    // A 1 000 m³ tank under the sea to its ceiling, leaking 10⁻³ m²: the research's pocket
    // that lasts about 2 h (§5b.1).
    let leak = 1e-3;
    let mut stepper = tank(
        Vec3::new(-5.0, -10.0, -5.0),
        Vec3::new(5.0, 0.0, 5.0),
        leak,
        false,
    );
    let start = stepper.start();
    let state = run(&mut stepper, start, 1.0, 600.0);
    let sea = sea();
    let h = atmosphere();
    let push = stepper.pressures(&state)[0] - h;

    // The orifice law for air: Cd a √(2 Δp / ρ) at its own density, as free air — Δp the
    // pocket's pressure over the sea's at its ceiling, here at the surface.
    let over = push - SimMath::max(state.sea - 0.0, 0.0);
    let law = sea.discharge
        * leak
        * SimMath::sqrt(
            2.0 * sea.gravity * over * sea.sea_density / sea.air_density * (h + push) / h,
        );
    let before = state.air[0];
    let after = stepper.step(&state, 1.0);
    within(
        before - after.air[0],
        law,
        law * 1e-6,
        "the orifice law, a second's leak",
    );
    let mut gone = state;
    while gone.air[0] > sea.pocket_least && gone.seconds < 6.0 * 3600.0 {
        gone = stepper.step(&gone, 10.0);
    }

    assert!(gone.air[0] < sea.pocket_least, "it leaks away");
    let hours = gone.seconds / 3600.0;
    assert!((1.5..=2.5).contains(&hours), "in about 2 h: {hours} h");
    within(gone.heads[0], 0.0, 0.01, "the water up to its ceiling");
}

#[test]
fn upside_down_box_traps_air_under_its_old_floor() {
    // The same box, its hatch in its ceiling, 5 to 10 m under the sea either way up. Upright,
    // the air goes up through the hatch and the sea fills it; upside down, the hatch is under
    // it and the air stays against its old floor, squeezed as the closed tank's is — read from
    // world heights, with no rule for which way up she is.
    let mut upright = box_(Vec3::new(-5.0, -10.0, -5.0), Vec3::new(5.0, -5.0, 5.0));
    let start = upright.start();
    let state = run(&mut upright, start, 1.0, 3600.0);
    assert_eq!(
        upright.pressures(&state)[0],
        0.0,
        "upright: its air goes up the hatch"
    );
    assert!(state.heads[0] > -5.0, "and the sea fills it");
    let mut upturned = box_(Vec3::new(-5.0, 5.0, -5.0), Vec3::new(5.0, 10.0, 5.0));
    let mut turned = upturned.start();
    turned.rotation = vec![1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, -1.0];

    // The sea meets its hatch the moment it is over: a millisecond, then a second a step.
    let first = upturned.step(&turned, 1e-3);
    turned = run(&mut upturned, first, 1.0, 3600.0);
    assert!(turned.air[0] >= 0.0, "upside down: trapped");
    within(
        turned.heads[0] - -10.0,
        boyle(),
        2e-3,
        "against its old floor, as Boyle has it",
    );
}

#[test]
fn trapped_air_slows_the_inflow() {
    // With its water 1 m over its floor, the sea comes into the vented tank by the 9 m head
    // across its hole, and into the closed one by what its squeezed air leaves of it: the
    // orifice law, the pocket's pressure taken off the push.
    let sea = sea();
    let h = atmosphere();
    let mut rates = [0.0; 2];
    for (which, vented) in [true, false].into_iter().enumerate() {
        let top = if vented { 5.0 } else { CEILING };
        let mut stepper = tank(
            Vec3::new(-5.0, FLOOR, -5.0),
            Vec3::new(5.0, top, 5.0),
            0.0,
            vented,
        );
        let mut state = stepper.start();
        while state.heads[0] - FLOOR < 1.0 {
            state = stepper.step(&state, 0.01);
        }

        let mut push = 0.0;
        if !vented {
            push = stepper.pressures(&state)[0] - h;
            let squeezed = (5.0 * h / (CEILING - state.heads[0])) - h;
            within(push, squeezed, 1e-9, "Boyle's law: 5 H / (5 − fill) − H");
        }

        let next = stepper.step(&state, 0.01);
        let rate = next.moved[0] / 0.01;
        let law = sea.discharge
            * HOLE
            * SimMath::sqrt(2.0 * sea.gravity * (state.sea - state.heads[0] - push));
        within(
            SimMath::abs(rate),
            law,
            law * 0.01,
            &format!("vented {vented}: the orifice law"),
        );
        rates[which] = SimMath::abs(rate);
    }

    assert!(
        rates[1] < rates[0] * 0.9,
        "the trapped air holds the sea back"
    );
}

fn sea() -> SeaPhysics {
    let mut sea = SeaPhysics::load_default(&root()).expect("the sea");
    sea.attitude = false;
    sea
}

fn atmosphere() -> f64 {
    let sea = sea();
    sea.air_pressure / (sea.sea_density * sea.gravity)
}

/// A tank from low to high, holed at its floor, leaking some area, vented at its ceiling or
/// not.
fn tank(low: Vec3, high: Vec3, leak: f64, vented: bool) -> SinkStepper {
    let mut barge = BoxBarge::new(BROAD, BROAD, 40.0, 20.0, 10.0);
    barge.section_length = 100.0;
    barge.cell("tank", low, high, 1.0).leak_area = leak;
    let middle = (low + high) * 0.5;
    barge.hole("tank", Vec3::new(middle.x, low.y, middle.z), HOLE, true);
    if vented {
        barge.vent("tank", Vec3::new(middle.x, high.y, middle.z), 0.01);
    }

    SinkStepper::new(
        Arc::new(barge.structure()),
        Arc::new(HitDamage::default()),
        Arc::new(sea()),
    )
}

fn boyle() -> f64 {
    let h = atmosphere();
    ((h + 15.0) - SimMath::sqrt(((h + 15.0) * (h + 15.0)) - 200.0)) * 0.5
}

fn run(stepper: &mut SinkStepper, mut state: FloodState, seconds: f64, span: f64) -> FloodState {
    let until = state.seconds + span;
    while state.seconds < until - 1e-9 {
        state = stepper.step(&state, seconds);
    }

    state
}

/// A box from low to high, a hatch in its ceiling.
fn box_(low: Vec3, high: Vec3) -> SinkStepper {
    let mut barge = BoxBarge::new(BROAD, BROAD, 40.0, 20.0, 10.0);
    barge.section_length = 100.0;
    barge.cell("box", low, high, 1.0);
    let middle = (low + high) * 0.5;
    barge.vent("box", Vec3::new(middle.x, high.y, middle.z), HOLE);
    SinkStepper::new(
        Arc::new(barge.structure()),
        Arc::new(HitDamage::default()),
        Arc::new(sea()),
    )
}
