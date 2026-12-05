//! Her stairs, each put together for one ramp of her layout to its own rise, run and width
//! (Unity's `StairFittings`): treads as wide as the stair between two stringers, each tread's
//! top at the height the ramp has under its middle — what a body walks is the ramp, and the
//! treads keep to it within half a step —; a stringer down each side, leant to the stair's
//! pitch and cut off at the floor it stands on and the deck it reaches; and a handrail on
//! stanchions up each side. Where people live it is joinery — wooden treads over closed
//! risers, wooden stringers, brass rails —, in the open air planks on white iron, and in her
//! working spaces a ladder-way of chequer plate on dark iron. Two ramps of one flight side by
//! side share no stringer and no rail between them. All of it stands inside the ramp's own
//! rectangle. The sizes are the models' (tools/models/stairs.py).
//!
//! Only her body's side of it is here: which ramps share a side (`shared`) and which of her
//! blockers are a flight's side rails her body leaves out where her stairs are dressed
//! (`is_side_rail`, ShipDrawing::body). `Dress`, which places the models through the
//! `Fittings` family's kit and stretcher, waits for package C2's `Fittings`.

use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::{RampAxis, ShipRamp};

pub const TREAD: &str = "stair_tread";
pub const PLATE_TREAD: &str = "stair_plate_tread";

/// The highest step, and the going a shallow stair is given steps for.
pub const STEP_RISE: f64 = 0.2;
pub const GOING: f64 = 0.28;

/// A tread model's depth with its nosing, how much of a tread lies under the next, and how
/// thick it is.
pub const TREAD_DEEP: f32 = 0.28;
pub const LAP: f32 = 0.025;
pub const TREAD_THICK: f32 = 0.04;

/// How far in from the stair's edge its treads start, and its stanchions and rails stand.
pub const WEB: f32 = 0.06;
pub const POST: f32 = 0.028;

/// How high over the pitch line the two rails run, how far from each end of the run the first
/// and last stanchions stand, and how far apart at the most.
pub const MID_RAIL: f32 = 0.45;
pub const TOP_RAIL: f32 = 0.90;
pub const END_POST: f32 = 0.12;
pub const POST_SPACING: f32 = 1.1;

/// Whether a ramp's side — its far one across, or its near one — lies along another ramp of
/// the same flight: one that runs beside it between the same two heights.
pub fn shared(layout: &ShipLayout, ramp: &ShipRamp, far: bool) -> bool {
    let along_x = ramp.axis == RampAxis::X;
    let edge = match (along_x, far) {
        (true, true) => ramp.area.end().y,
        (true, false) => ramp.area.position.y,
        (false, true) => ramp.area.end().x,
        (false, false) => ramp.area.position.x,
    };
    for other in &layout.ramps {
        if std::ptr::eq(other, ramp)
            || other.axis != ramp.axis
            || (other.start_height - ramp.start_height).abs() > 0.01
            || (other.end_height - ramp.end_height).abs() > 0.01
        {
            continue;
        }

        let theirs = match (along_x, far) {
            (true, true) => other.area.position.y,
            (true, false) => other.area.end().y,
            (false, true) => other.area.position.x,
            (false, false) => other.area.end().x,
        };
        let (from, mine, length, own) = if along_x {
            (
                other.area.position.x,
                ramp.area.position.x,
                other.area.size.x,
                ramp.area.size.x,
            )
        } else {
            (
                other.area.position.y,
                ramp.area.position.y,
                other.area.size.y,
                ramp.area.size.y,
            )
        };
        if (theirs - edge).abs() < 0.02 && (from - mine).abs() < 0.02 && (length - own).abs() < 0.02
        {
            return true;
        }
    }

    false
}

/// A flight's side rail is no thicker than this, lies this near its ramp's side, and stands
/// this far over the ramp's slope at its middle at the least and the most.
pub const RAIL_THICK: f64 = 0.15;
pub const RAIL_NEAR: f64 = 0.15;
pub const RAIL_OVER_LEAST: f64 = 0.6;
pub const RAIL_OVER_MOST: f64 = 1.6;

/// Whether a blocker is one of a flight's side rails (the Godot game's
/// ShipArt.FLIGHT_SIDE_RAIL, which its data names and this port's does not): a thin box along
/// a ramp's long side, within its run, its top a rail's height over the ramp's slope there —
/// the stepped boxes that hold a body on a stair, a step of them to each stretch of it. The
/// stair's own handrail stands at that side (Dress), so they are not drawn where her stairs
/// are: a saw of black and white steps over every deck stair.
pub fn is_side_rail(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    if blocker.shape != BlockerShape::Box {
        return false;
    }

    let area = blocker.area;
    for ramp in &layout.ramps {
        let along_x = ramp.axis == RampAxis::X;
        let flight = ramp.area;
        let pick = |x: f64, y: f64| if along_x { x } else { y };
        let thick = pick(area.size.y, area.size.x);
        let from = pick(area.position.x, area.position.y);
        let to = pick(area.end().x, area.end().y);
        let run_from = pick(flight.position.x, flight.position.y);
        let run_to = pick(flight.end().x, flight.end().y);
        let low = pick(area.position.y, area.position.x);
        let high = pick(area.end().y, area.end().x);
        let near = pick(flight.position.y, flight.position.x);
        let far = pick(flight.end().y, flight.end().x);
        if thick > RAIL_THICK
            || from < run_from - 0.05
            || to > run_to + 0.05
            || ((high - near).abs() > RAIL_NEAR && (low - far).abs() > RAIL_NEAR)
        {
            continue;
        }

        let middle = area.get_center();
        let over = blocker.top - ramp.height_at(middle.x, middle.y);
        if (RAIL_OVER_LEAST..=RAIL_OVER_MOST).contains(&over) {
            return true;
        }
    }

    false
}
