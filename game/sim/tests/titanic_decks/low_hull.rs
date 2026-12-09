//! TitanicLowHullTests (from the Godot tests/unit/core/test_titanic_low_hull.gd): her low hull off
//! her plates (#395): Plate V's tank top reads her side, Fig. 22 draws her bilge under it, and
//! the reading holds her displacement to the inquiry's.

use std::sync::OnceLock;

use crate::common::flooding;
use sim::sinking::ShipStructure;
use sim::Vec2;

const FT: f64 = 0.3048;

/// Her keel and tank top, as her generator lays them; the tank top's plan is true this far over
/// its floor.
const KEEL: f64 = -19.8125;
const TANK_TOP: f64 = KEEL + (5.25 * FT);
const TANK_TOP_CUT: f64 = 3.75;
const LOAD_WATERLINE: f64 = -30.5 * FT;

/// A section stands for up to its length: her side between them is read linearly.
const TRACE_MARGIN: f64 = 0.3;

/// Fig. 22's half breadth at her tank top's height.
const MIDSHIP_AT_TANK_TOP: f64 = 12.9;

/// The inquiry's 52 310 long tons at 34 ft 7 in (BOT), as cubic metres of her sea.
const LOAD_VOLUME: f64 = 53149e3 / 1025.0;
const LOAD_SHARE: f64 = 0.015;

/// Each space's x and half breadth off the tank top's trace (tools/titanic_plates/tanktop.py), a
/// room's middle, both sides' mean. Godot keeps each in a Vector2, as 32-bit floats.
fn tank_top_trace() -> [(&'static str, Vec2); 6] {
    [
        ("shaft tunnel, O to N", Vec2::new(-98.9, 5.56).held()),
        ("boiler room 5", Vec2::new(45.6, 13.22).held()),
        ("boiler room 6", Vec2::new(62.3, 11.72).held()),
        ("No. 3 hold", Vec2::new(81.0, 9.9).held()),
        ("No. 2 hold", Vec2::new(89.8, 8.06).held()),
        ("No. 1 hold", Vec2::new(104.1, 4.72).held()),
    ]
}

fn structure() -> &'static ShipStructure {
    static TITANIC: OnceLock<ShipStructure> = OnceLock::new();
    TITANIC.get_or_init(|| flooding::structure("titanic"))
}

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual}, not {expected} within {by}"
    );
}

#[test]
fn her_side_is_the_tank_tops_trace_at_its_cut() {
    let height = TANK_TOP + TANK_TOP_CUT;
    for (space, trace) in tank_top_trace() {
        for way in [1, -1] {
            within(
                structure().half_breadth(trace.x, height, way),
                trace.y,
                TRACE_MARGIN,
                space,
            );
        }
    }
}

#[test]
fn her_bilge_turns_as_her_midship_section_draws_it() {
    let structure = structure();
    within(
        structure.half_breadth(0.0, TANK_TOP, 1),
        MIDSHIP_AT_TANK_TOP,
        0.2,
        "at her tank top",
    );
    assert!(
        structure.half_breadth(0.0, KEEL + 5.8, 1) > 13.9,
        "her full breadth over the turn"
    );
    assert!(
        structure.half_breadth(0.0, KEEL + 0.01, 1) < 10.2,
        "her flat of bottom"
    );
}

#[test]
fn her_side_never_turns_in_as_it_climbs() {
    for x in [-110.0, -94.0, -60.0, 0.0, 62.0, 74.0, 86.0, 98.0, 110.0] {
        let mut below = 0.0;
        for rise in 1..40 {
            let here = structure().half_breadth(x, KEEL + (rise as f64 * 0.5), 1);
            assert!(
                here >= below - 0.02,
                "at x {x:.0}, {:.1} m over her keel",
                rise as f64 * 0.5
            );
            below = here;
        }
    }
}

#[test]
fn she_displaces_the_inquirys_figure_at_her_load_waterline() {
    let structure = structure();
    let mut volume = 0.0;
    let mut x = -130.0;
    while x < 131.0 {
        let mut y = KEEL + 0.05;
        while y < LOAD_WATERLINE {
            volume +=
                (structure.half_breadth(x, y, 1) + structure.half_breadth(x, y, -1)) * 0.1 * 0.5;
            y += 0.1;
        }

        x += 0.5;
    }

    within(
        volume,
        LOAD_VOLUME,
        LOAD_VOLUME * LOAD_SHARE,
        &format!("{volume:.0} m³ at her load waterline, the inquiry's {LOAD_VOLUME:.0}"),
    );
}
