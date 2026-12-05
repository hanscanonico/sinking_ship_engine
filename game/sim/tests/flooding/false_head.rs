//! FalseHeadTests (from the Godot tests/unit/core/test_false_head.gd). A wall gives way to the
//! water's true push (SinkFailures). A cell's head over its ceiling is water past its box on
//! the thin surface there, so a slip of a few m³ reads as metres of head: true only where a
//! surface somewhere in her stands that high to drive it.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::root;
use sim::shared::{Hook, Shared};
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::{
    FloodState, HitDamage, SeaPhysics, ShipOpening, SinkAir, SinkFailures, SinkStepper,
};
use sim::Vec3;

const COLLAPSE_HEAD: f64 = 3.0;

/// Three tanks over the barge's sea, which stands at 0: "tall" beside "wet" beside "dry", a
/// shut door between wet and dry, up from their floor. Each tank 10 × 10 m.
const FLOOR: f64 = 1.0;
const CEILING: f64 = 3.0;
const TALL_CEILING: f64 = 12.0;

/// A slip of wet's: 5 m³ over its 200, on its 1 m² of thin surface.
const WET: f64 = 205.0;

/// A room higher up her, dry: its floor over wet's ceiling and the door's collapse head.
const LOFT_FLOOR: f64 = 6.0;
const LOFT_CEILING: f64 = 8.0;

/// A pocket squeezed past anything that drives it: wet's air reading PUSH m of sea.
const PUSH: f64 = 50.0;

#[test]
fn a_slip_past_the_box_bursts_nothing() {
    let mut stepper = stepper();
    let mut state = stepper.start();
    state.water[0] = WET;
    assert!(
        stepper.head(0, WET) > FLOOR + COLLAPSE_HEAD,
        "it reads over the door's head"
    );
    assert!(
        !bursts(&mut stepper, &mut state),
        "yet nothing drives it: the door holds"
    );
}

#[test]
fn a_full_cell_a_surface_stands_over_still_bursts() {
    let mut stepper = stepper();
    let mut state = stepper.start();
    state.water[0] = WET;

    // Tall's surface over wet's head: the same head is true now.
    state.water[2] = 900.0;
    assert!(
        stepper.head(2, 900.0) > stepper.head(0, WET),
        "a surface higher still"
    );
    assert!(bursts(&mut stepper, &mut state), "the door gives way");
}

#[test]
fn a_dry_rooms_floor_is_no_surface_to_drive_a_slip() {
    let mut stepper = stepper();
    let mut state = stepper.start();
    state.water[0] = WET;
    let loft_floor = LOFT_FLOOR;
    assert!(
        loft_floor > FLOOR + COLLAPSE_HEAD,
        "the loft's floor stands over the door's head"
    );
    assert!(
        stepper.head(3, 0.0) < stepper.ceiling_of(3),
        "dry, it reads its floor"
    );
    assert!(
        !bursts(&mut stepper, &mut state),
        "no water there, so nothing drives the slip"
    );
}

#[test]
fn a_pocket_pushes_no_higher_than_anything_drives_it() {
    let mut stepper = stepper();
    squeeze(&stepper);
    let mut state = stepper.start();
    state.water[0] = 100.0;
    assert!(
        !bursts(&mut stepper, &mut state),
        "over the sea, its water alone stands there"
    );
}

#[test]
fn a_pocket_under_the_sea_pushes_as_far_as_the_sea_does() {
    let mut stepper = stepper();
    squeeze(&stepper);
    let mut state = stepper.start();
    state.water[0] = 100.0;
    state.sea = FLOOR + COLLAPSE_HEAD + 1.0;
    assert!(
        bursts(&mut stepper, &mut state),
        "the sea truly stands that high: the door gives way"
    );
}

fn stepper() -> SinkStepper {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, 20.0, 10.0);
    barge.section_length = 250.0;
    barge.cell(
        "wet",
        Vec3::new(0.0, FLOOR, 0.0),
        Vec3::new(10.0, CEILING, 10.0),
        1.0,
    );
    barge.cell(
        "dry",
        Vec3::new(10.0, FLOOR, 0.0),
        Vec3::new(20.0, CEILING, 10.0),
        1.0,
    );
    barge.cell(
        "tall",
        Vec3::new(-10.0, FLOOR, 0.0),
        Vec3::new(0.0, TALL_CEILING, 10.0),
        1.0,
    );
    barge.cell(
        "loft",
        Vec3::new(0.0, LOFT_FLOOR, 0.0),
        Vec3::new(10.0, LOFT_CEILING, 10.0),
        1.0,
    );
    let door = ShipOpening {
        name: "door".into(),
        kind: OpeningKind::Door,
        joins: vec!["wet".into(), "dry".into()],
        centre: Vec3::new(10.0, FLOOR + 1.0, 5.0),
        size: Vec3::new(0.0, 2.0, 1.0),
        starts: OpeningStart::Shut,
        collapse_head: COLLAPSE_HEAD,
        ..ShipOpening::default()
    };
    let mut sea = SeaPhysics::load_default(&root()).expect("the sea");
    sea.attitude = false;
    sea.air = false;
    barge.openings.push(door);
    SinkStepper::new(
        Arc::new(barge.structure()),
        Arc::new(HitDamage::default()),
        Arc::new(sea),
    )
}

/// Puts a squeezed pocket in the place of the failures' air, as the Godot test sets the
/// failures' own _air (SinkFailures::put_air; C# reaches the private field by its name).
fn squeeze(stepper: &SinkStepper) {
    let mut pocket = SinkAir::new(&SeaPhysics::load_default(&root()).expect("the sea"));
    pocket.lift_hook = Some(Hook::new(Arc::new(
        |cell: i32, _other: i32, _heads: &[f64]| {
            if cell == 0 {
                PUSH
            } else {
                0.0
            }
        },
    )));
    stepper
        .failures()
        .expect("the failures stage is on")
        .borrow_mut()
        .put_air(Shared::new(pocket));
}

/// Whether the door has given way at a state, its heads worked out from its water.
fn bursts(stepper: &mut SinkStepper, state: &mut FloodState) -> bool {
    for cell in 0..state.water.len() {
        state.heads[cell] = stepper.head(cell as i32, state.water[cell]);
    }

    stepper.pressures(state);
    let mut next = state.copy();
    let failures = stepper.failures().expect("the failures stage is on");
    failures.borrow_mut().follow(state, &mut next, 1.0, stepper);
    let door = stepper
        .opening_names()
        .iter()
        .position(|name| name == "door")
        .expect("the door");
    next.opened[door] >= SinkFailures::GAVE_WAY
}
