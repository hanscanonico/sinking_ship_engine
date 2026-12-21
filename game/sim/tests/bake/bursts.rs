//! Rooms bursting under pressure (ADR 0311), on barges so broad their tanks barely lift the sea.

use std::sync::Arc;

use crate::common::sinking as data;
use crate::flooding::box_barge::BoxBarge;
use sim::shared::Shared;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::sink_timeline::EventKind;
use sim::sinking::{HitDamage, SeaPhysics, ShipOpening, SinkBake, SinkStepper};
use sim::{SimMath, Vec3};

const FLOOR: f64 = -10.0;
const CEILING: f64 = -5.0;
const HEAD: f64 = 2.0;
const HOURS: f64 = 7200.0;

/// Metres: the timeline's millimetre, and its rounding.
const LANDED: f64 = 3e-3;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        SimMath::abs(actual - expected) <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

#[test]
fn a_dry_room_is_stove_in_by_the_flooded_one_beside_it() {
    let mut bake = sunk(vec![side("burst", 0.0, "dry")], true);
    let (strains, bursts) = (
        when(&bake, EventKind::Straining),
        when(&bake, EventKind::Burst),
    );
    assert!(strains > 0.0, "it strains");
    assert!(bursts > strains, "then bursts");
    assert_eq!(count(&bake, EventKind::Burst), 1, "once");
    assert_eq!(
        count(&bake, EventKind::GaveWay),
        0,
        "told of as a burst alone"
    );
    within(across(&mut bake, bursts), HEAD, LANDED, "at its head");
    within(
        across(&mut bake, strains),
        HEAD * data::sea().strain_share,
        0.05,
        "straining from its share of it",
    );
    let heads = bake.heads();
    let last = heads.len() - 2;
    within(
        heads[last + 1],
        heads[last],
        1e-2,
        "the water in it is level",
    );
}

#[test]
fn it_bursts_the_one_way_only() {
    let bake = sunk(vec![side("burst", 0.0, "wet")], true);
    assert_eq!(count(&bake, EventKind::Burst), 0, "pressed shut, it holds");
    assert_eq!(count(&bake, EventKind::Straining), 0, "and strains none");
}

#[test]
fn a_room_that_burst_is_relieved_and_bursts_no_more() {
    let both = vec![side("burst", 3.0, "dry"), side("burst_too", -3.0, "dry")];
    let bake = sunk(both, true);
    assert_eq!(count(&bake, EventKind::Burst), 1, "one of the two");
}

#[test]
fn without_pressure_nothing_bursts() {
    let bake = sunk(vec![side("burst", 0.0, "dry")], false);
    assert_eq!(count(&bake, EventKind::Burst), 0);
    assert_eq!(count(&bake, EventKind::Straining), 0);
}

#[test]
fn squeezed_air_tears_the_deck_over_it_and_the_sea_fills_the_room() {
    let whole = squeezed(false);
    let torn = squeezed(true);
    assert_eq!(count(&whole, EventKind::Burst), 0, "no pressure, no burst");
    assert_eq!(count(&torn, EventKind::Burst), 1, "its deck tears");
    let filled = |bake: &mut SinkBake| *bake.heads().last().expect("a head") - FLOOR;
    let (mut whole, mut torn) = (whole, torn);
    within(filled(&mut whole), 2.18, 0.01, "its air held the water off");
    assert!(
        filled(&mut torn) >= CEILING - FLOOR,
        "its air gone, full to its ceiling"
    );
}

/// A tank flooding from its bottom beside a dry one.
fn sunk(bursts: Vec<ShipOpening>, pressure: bool) -> SinkBake {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, 20.0, 10.0);
    barge.section_length = 250.0;
    let (low, high) = (Vec3::new(0.0, FLOOR, -5.0), Vec3::new(10.0, 0.0, 5.0));
    let along = Vec3::new(10.0, 0.0, 0.0);
    barge.cell("wet", low, high, 1.0);
    barge.cell("dry", low + along, high + along, 1.0);
    barge.hole("wet", Vec3::new(5.0, FLOOR, 0.0), 0.1, true);
    barge.openings.extend(bursts);
    let mut sea = data::sea();
    sea.air = false;
    baked(barge, sea, pressure)
}

/// A closed tank under the sea, holed at its floor, its deckhead to tear.
fn squeezed(pressure: bool) -> SinkBake {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, 20.0, 10.0);
    barge.section_length = 250.0;
    let (low, high) = (Vec3::new(-5.0, FLOOR, -5.0), Vec3::new(5.0, CEILING, 5.0));
    barge.cell("room", low, high, 1.0).leak_area = 0.0;
    barge.hole("room", Vec3::new(0.0, FLOOR, 0.0), 0.1, true);
    barge.openings.push(ShipOpening {
        name: "burst".to_string(),
        joins: vec!["room".to_string(), "sky".to_string()],
        centre: Vec3::new(0.0, CEILING, 0.0),
        size: Vec3::new(1.4, 0.0, 0.5),
        opens_toward: "sky".to_string(),
        ..burst()
    });
    baked(barge, data::sea(), pressure)
}

fn baked(barge: BoxBarge, mut sea: SeaPhysics, pressure: bool) -> SinkBake {
    sea.attitude = false;
    sea.pressure = pressure;
    let sea = Arc::new(sea);
    let structure = Arc::new(barge.structure());
    for opening in &structure.openings {
        assert_eq!(opening.problems(), Vec::<String>::new());
    }

    let stepper = SinkStepper::new(structure, Arc::new(HitDamage::default()), Arc::clone(&sea));
    let mut bake = SinkBake::new(Shared::new(stepper), sea, HOURS, None);
    bake.run(SinkBake::EVERY_STEP);
    bake
}

/// In the wall between the two.
fn side(name: &str, z: f64, toward: &str) -> ShipOpening {
    ShipOpening {
        name: name.to_string(),
        joins: vec!["dry".to_string(), "wet".to_string()],
        centre: Vec3::new(10.0, FLOOR + 0.5, z),
        size: Vec3::new(0.0, 1.0, 1.0),
        opens_toward: toward.to_string(),
        ..burst()
    }
}

fn burst() -> ShipOpening {
    ShipOpening {
        kind: OpeningKind::Burst,
        starts: OpeningStart::Shut,
        collapse_head: HEAD,
        ..ShipOpening::default()
    }
}

fn when(bake: &SinkBake, kind: EventKind) -> f64 {
    let events = bake.events();
    let found = events.iter().find(|happened| happened.kind == kind);
    found.map_or(-1.0, |happened| happened.seconds)
}

fn count(bake: &SinkBake, kind: EventKind) -> usize {
    let events = bake.events();
    events
        .iter()
        .filter(|happened| happened.kind == kind)
        .count()
}

fn across(bake: &mut SinkBake, seconds: f64) -> f64 {
    let state = bake
        .times()
        .iter()
        .position(|&time| time == seconds)
        .unwrap_or_else(|| panic!("a state stands at {seconds} s"));
    let heads = bake.heads();
    SimMath::max(heads[state * 2], FLOOR) - SimMath::max(heads[state * 2 + 1], FLOOR)
}
