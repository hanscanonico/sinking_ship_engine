//! TitanicStowedBoatsTests (from the Godot tests/unit/core/test_titanic_stowed_boats.gd): the
//! flights up onto her boat deck come up clear of the boats stowed on it (#502), each boat a box
//! at one of her boat stations, out to the deck's edge.

use std::sync::OnceLock;

use crate::common::sinking;
use crate::text;
use sim::ship_blocker::BlockerShape;
use sim::ship_ramp::RampAxis;
use sim::sim_math::SimMath;
use sim::sinking::ship_fitting::FittingKind;
use sim::{Rect2, ShipBlocker, ShipLayout, ShipRamp};

/// Her boat deck's height, where her boats are stowed.
const BOAT_DECK: f64 = 8.375;
const SLACK: f64 = 0.01;

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        sinking::fleet()
            .layout("titanic")
            .unwrap_or_else(|error| panic!("{error}"))
            .expect("the titanic")
    })
}

/// C#'s Math.Sign of a double.
fn sign(value: f64) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

/// Whether a blocker stands at one of her boat stations on the side its middle lies.
fn at_a_station(blocker: &ShipBlocker) -> bool {
    let side = sign(blocker.area.get_center().y);
    layout()
        .structure
        .as_ref()
        .unwrap()
        .fittings
        .iter()
        .any(|fitting| {
            fitting.kind == FittingKind::Lifeboat
                && fitting.side == side
                && blocker.area.position.x <= fitting.x
                && fitting.x <= blocker.area.end().x
        })
}

/// Whether a blocker reaches out to the edge of the boat deck under its middle.
fn out_to_the_edge(blocker: &ShipBlocker) -> bool {
    let middle = blocker.area.get_center();
    let outer = if middle.y > 0.0 {
        blocker.area.end().y
    } else {
        blocker.area.position.y
    };
    layout().platforms.iter().any(|platform| {
        if SimMath::abs(platform.height - BOAT_DECK) > SLACK || !platform.area.has_point(middle) {
            return false;
        }

        let edge = if middle.y > 0.0 {
            platform.area.end().y
        } else {
            platform.area.position.y
        };
        SimMath::abs(edge - outer) < SLACK
    })
}

/// Her boats stowed on her boat deck.
fn boats() -> Vec<&'static ShipBlocker> {
    layout()
        .blockers
        .iter()
        .filter(|blocker| {
            blocker.shape == BlockerShape::Box
                && SimMath::abs(blocker.bottom - BOAT_DECK) <= SLACK
                && at_a_station(blocker)
                && out_to_the_edge(blocker)
        })
        .collect()
}

/// The head of a ramp, a flight up onto a deck at its high end: from where a body standing on
/// it first reaches over that deck to a body's breadth past its high end, across its breadth.
fn head(ramp: &ShipRamp) -> Rect2 {
    let rules = sinking::rules();
    let low = ramp.base();
    let rise = SimMath::max(ramp.start_height, ramp.end_height) - low;
    let through = SimMath::clamp((rise - rules.body_height) / rise, 0.0, 1.0);
    let past = rules.body_radius * 2.0;
    let rising = ramp.end_height > ramp.start_height;
    let along = if ramp.axis == RampAxis::X { 0 } else { 1 };
    let start = ramp.area.position[along];
    let length = ramp.area.size[along];
    let from = if rising {
        start + (length * through)
    } else {
        start - past
    };
    let to = if rising {
        start + length + past
    } else {
        start + (length * (1.0 - through))
    };
    let area = ramp.area;
    Rect2::new(
        area.position.with(along, from),
        area.size.with(along, to - from),
    )
}

#[test]
fn her_boats_on_chocks_are_found() {
    assert_eq!(
        boats().len(),
        16,
        "fourteen lifeboats and two cutters on chocks"
    );
}

#[test]
fn every_flight_up_onto_her_boat_deck_comes_up_clear_of_her_boats() {
    let boats = boats();
    let mut flights = 0;
    let mut under = Vec::new();
    for ramp in &layout().ramps {
        let top = SimMath::max(ramp.start_height, ramp.end_height);
        if SimMath::abs(top - BOAT_DECK) > SLACK || top - ramp.base() < SLACK {
            continue;
        }

        flights += 1;
        let head = head(ramp);
        for boat in &boats {
            if head.intersects(boat.area, false) {
                under.push(format!(
                    "the boat at {} over the head at {}",
                    text::rect(boat.area),
                    text::rect(head)
                ));
            }
        }
    }

    assert!(flights > 0, "flights up onto her boat deck");
    assert!(
        under.is_empty(),
        "every flight's head clear of her boats: {under:#?}"
    );
}
