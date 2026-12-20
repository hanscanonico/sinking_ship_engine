//! A stair 2.8 m long up 2 m: ten steps, each 0.28 m deep, their tops 0.1, 0.3 … 1.9 m up.

use drawing::foot_floor;
use sim::rect2::Rect2;
use sim::ship_ramp::{RampAxis, ShipRamp};

fn stair(start: f64, end: f64) -> ShipRamp {
    ShipRamp {
        area: Rect2::from_xywh(10.0, -0.6, 2.8, 1.2),
        axis: RampAxis::X,
        start_height: start,
        end_height: end,
        ..ShipRamp::default()
    }
}

#[test]
fn a_foot_on_a_stair_has_the_top_of_the_step_drawn_under_it() {
    let up = stair(3.0, 5.0);
    for (x, top) in [
        (10.01, 3.1),
        (10.27, 3.1),
        (10.29, 3.3),
        (11.4, 3.9),
        (12.79, 4.9),
    ] {
        let found = foot_floor::tread(&up, x, 0.2).unwrap();
        assert!((found - top).abs() < 1e-4, "at x {x}: {found}, not {top}");
    }

    let down = stair(5.0, 3.0);
    for (x, top) in [(12.79, 3.1), (12.51, 3.3), (10.01, 4.9)] {
        let found = foot_floor::tread(&down, x, 0.2).unwrap();
        assert!((found - top).abs() < 1e-4, "at x {x}: {found}, not {top}");
    }
}

#[test]
fn a_foot_past_a_stairs_ends_has_its_first_or_last_step() {
    let up = stair(3.0, 5.0);
    assert!((foot_floor::tread(&up, 9.8, 0.0).unwrap() - 3.1).abs() < 1e-4);
    assert!((foot_floor::tread(&up, 13.1, 0.0).unwrap() - 4.9).abs() < 1e-4);
}
