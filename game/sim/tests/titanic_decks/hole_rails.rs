//! TitanicHoleRailsTests (from the Godot tests/unit/core/test_titanic_hole_rails.gd): the holes
//! her flights leave in her decks are railed round (#486, #489), along each side and across the
//! closed end, by a railing or a wall; the points tried along an edge are Godot's 32-bit ones.

use std::sync::OnceLock;

use crate::common::sinking;
use crate::text::hundredths;
use sim::ship_blocker::BlockerShape;
use sim::ship_ramp::RampAxis;
use sim::sim_math::SimMath;
use sim::{ShipLayout, ShipPlatform, ShipRamp, Vec2};

/// The least a flight climbs to leave a hole a body falls into: what a body steps up.
const FLIGHT_RISE: f64 = 0.35;

/// How far apart along an edge it is tried, how far in from the edge's corners, and how far
/// either side of it.
const STEP: f64 = 0.25;
const INSET: f64 = 0.1;
const OFF: f64 = 0.05;
const SLACK: f64 = 0.01;

/// A wall at least this tall over a deck, standing within LINES of a hole's edge, lines it.
const WALL: f64 = 1.0;
const LINES: f64 = 0.1;

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        sinking::fleet()
            .layout("titanic")
            .unwrap_or_else(|error| panic!("{error}"))
            .expect("the titanic")
    })
}

/// The platforms of hers at a height.
fn decks(height: f64) -> Vec<&'static ShipPlatform> {
    layout()
        .platforms
        .iter()
        .filter(|platform| SimMath::abs(platform.height - height) < SLACK)
        .collect()
}

/// Whether one of some decks holds a ship-plane point.
fn deck_at(decks: &[&ShipPlatform], at: Vec2) -> bool {
    decks.iter().any(|platform| platform.area.has_point(at))
}

/// Whether a railing on a deck at a height runs through a point, along x when along_x, else z.
fn railed(height: f64, at: Vec2, along_x: bool) -> bool {
    let layout = layout();
    for railing in &layout.railings {
        if SimMath::abs(layout.platforms[railing.platform as usize].height - height) >= SLACK {
            continue;
        }

        let a = railing.from;
        let b = railing.to;
        if along_x
            && SimMath::abs(a.y - at.y) < SLACK
            && SimMath::abs(b.y - at.y) < SLACK
            && SimMath::min(a.x, b.x) - SLACK <= at.x
            && at.x <= SimMath::max(a.x, b.x) + SLACK
        {
            return true;
        }

        if !along_x
            && SimMath::abs(a.x - at.x) < SLACK
            && SimMath::abs(b.x - at.x) < SLACK
            && SimMath::min(a.y, b.y) - SLACK <= at.y
            && at.y <= SimMath::max(a.y, b.y) + SLACK
        {
            return true;
        }
    }

    false
}

/// Whether a flight up from a deck at a height has its foot over a point.
fn foot_of_a_flight(height: f64, at: Vec2) -> bool {
    layout().ramps.iter().any(|ramp| {
        SimMath::abs(ramp.base() - height) < SLACK && ramp.area.grow(SLACK).has_point(at)
    })
}

/// Whether a wall standing on a deck at a height lines the edge at a point.
fn walled(height: f64, at: Vec2) -> bool {
    layout().blockers.iter().any(|blocker| {
        blocker.shape == BlockerShape::Box
            && blocker.top >= height + WALL
            && blocker.bottom <= height + SLACK
            && blocker.area.grow(LINES).has_point(at)
    })
}

/// Where along a ramp its hole's closed end lies: the edge of the deck in some decks whole over
/// its foot, if it has one, else its low end.
fn closed_end(ramp: &ShipRamp, decks: &[&ShipPlatform]) -> f64 {
    let along = if ramp.axis == RampAxis::X { 0 } else { 1 };
    let across = 1 - along;
    let rising = ramp.end_height > ramp.start_height;
    let sign = if rising { 1.0 } else { -1.0 };
    let low = if rising {
        ramp.area.position[along]
    } else {
        ramp.area.end()[along]
    };
    let high = if rising {
        ramp.area.end()[along]
    } else {
        ramp.area.position[along]
    };
    let mut closed = low;
    for platform in decks {
        let area = platform.area;
        if area.position[across] >= ramp.area.end()[across] - SLACK
            || area.end()[across] <= ramp.area.position[across] + SLACK
        {
            continue;
        }

        let near = if rising {
            area.end()[along]
        } else {
            area.position[along]
        };
        if sign * (near - low) > SLACK
            && sign * (high - near) > SLACK
            && sign * (near - closed) > 0.0
        {
            closed = near;
        }
    }

    closed
}

/// The first point of each edge of a ramp's hole where her deck stands outside it and not
/// inside it, and no railing runs nor wall stands: "x, z at height" each.
fn unrailed(ramp: &ShipRamp) -> Vec<String> {
    let mut found = Vec::new();
    let top = SimMath::max(ramp.start_height, ramp.end_height);
    if top - ramp.base() < FLIGHT_RISE {
        return found;
    }

    let decks = decks(top);
    let bounds = ramp.area;
    let closed = closed_end(ramp, &decks);
    let rising = ramp.end_height > ramp.start_height;
    let edges: [[Vec2; 3]; 3] = if ramp.axis == RampAxis::X {
        [
            [
                bounds.position,
                Vec2::new(bounds.end().x, bounds.position.y),
                Vec2::UP,
            ],
            [
                Vec2::new(bounds.position.x, bounds.end().y),
                bounds.end(),
                Vec2::DOWN,
            ],
            [
                Vec2::new(closed, bounds.position.y),
                Vec2::new(closed, bounds.end().y),
                if rising { Vec2::LEFT } else { Vec2::RIGHT },
            ],
        ]
    } else {
        [
            [
                bounds.position,
                Vec2::new(bounds.position.x, bounds.end().y),
                Vec2::LEFT,
            ],
            [
                Vec2::new(bounds.end().x, bounds.position.y),
                bounds.end(),
                Vec2::RIGHT,
            ],
            [
                Vec2::new(bounds.position.x, closed),
                Vec2::new(bounds.end().x, closed),
                if rising { Vec2::UP } else { Vec2::DOWN },
            ],
        ]
    };

    for [a, b, outward] in edges {
        let length = SimMath::round_to_single(a.distance_to(b));
        let along_x = SimMath::is_equal_approx(a.y, b.y);
        let steps = SimMath::floor_to_int((length - (2.0 * INSET)) / STEP).max(1);
        for step in 0..steps + 1 {
            let at = lerp(
                a,
                b,
                (INSET + ((length - (2.0 * INSET)) * step as f64 / steps as f64)) / length,
            );
            let aside = outward * SimMath::round_to_single(OFF);
            if !deck_at(&decks, (at + aside).held()) || deck_at(&decks, (at - aside).held()) {
                continue;
            }

            if foot_of_a_flight(top, at) || railed(top, at, along_x) || walled(top, at) {
                continue;
            }

            found.push(format!(
                "{}, {} at {top:.4}",
                hundredths(at.x),
                hundredths(at.y)
            ));
            break;
        }
    }

    found
}

/// Godot's Vector2.lerp: each step of it rounded to a 32-bit float, as it works there.
fn lerp(a: Vec2, b: Vec2, weight: f64) -> Vec2 {
    let held = SimMath::round_to_single(weight);
    let single = SimMath::round_to_single;
    Vec2::new(
        single(a.x + single(single(b.x - a.x) * held)),
        single(a.y + single(single(b.y - a.y) * held)),
    )
}

#[test]
fn every_hole_a_flight_leaves_is_railed_round() {
    let unrailed: Vec<String> = layout().ramps.iter().flat_map(unrailed).collect();
    assert!(
        unrailed.is_empty(),
        "every flight's hole railed round: {unrailed:#?}"
    );
}
