//! Her main steam pipes (SteamLines), held to her data (the steam pipes' half of Unity's
//! SteamLinesTests; the gratings' and the turbine's are in engine_gratings.rs and fittings.rs):
//! the Titanic's mains run from every boiler to her two reciprocating engines, every pipe stands
//! a head's height over every deck and stair under it or no deeper on its bulkhead than a wall
//! fitting, under the deck over it. Unity measured the parts' drawn corners from the kit's
//! models; here each part is taken as its line's axis drawn out to its length, as thick as the
//! pipe (MADE_RADIUS) under it and as its flanges (FLARE) over it.

mod common;

use drawing::fittings::{EveryPart, Fittings};
use drawing::machinery;
use drawing::room_sides::HEADROOM;
use drawing::ship_drawing;
use drawing::steam_lines::{self as steam, Placed};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;

const WALL_FITTING: f64 = 0.21;
const TOLERANCE: f64 = 0.02;

/// A part's plan, its bottom under its axis and its top over it, as its line has it.
fn drawn(placed: &Placed) -> (Rect2, f64, f64) {
    let place = placed.place;
    let along = place.transform_vector3(GVec3::X) * 0.5;
    let thick = place.transform_vector3(GVec3::Y).length() as f64 * steam::MADE_RADIUS;
    let middle = place.transform_point3(GVec3::ZERO);
    let (one, other) = (middle - along, middle + along);
    let plan = Rect2::new(
        Vec2::new(one.x.min(other.x) as f64, one.z.min(other.z) as f64),
        Vec2::ZERO,
    )
    .expand(Vec2::new(
        one.x.max(other.x) as f64,
        one.z.max(other.z) as f64,
    ))
    .grow(thick);
    let low = one.y.min(other.y) as f64 - thick;
    let high = one.y.max(other.y) as f64 + (thick * steam::FLARE);
    (plan, low, high)
}

#[test]
fn the_titanics_mains_run_from_every_boiler_to_her_engines() {
    let layout = common::load_ship("titanic");
    let routes = steam::routes(&layout);
    let mains: Vec<_> = routes.iter().filter(|route| route.main).collect();
    assert_eq!(
        mains.len(),
        2,
        "a main to each of her reciprocating engines"
    );
    assert_eq!(
        routes.len() - mains.len(),
        29,
        "a branch from each of her boilers"
    );
    let engines = layout
        .rooms
        .iter()
        .find(|room| room.name == "reciprocating engine room")
        .expect("her engine room");
    for main in mains {
        let end = main.points[main.points.len() - 1];
        assert!(
            engines.area.has_point(Vec2::new(end.x, end.z)),
            "a main ends in the engine room"
        );
        assert!(
            main.points[0].x > 50.0,
            "a main reaches her forward boiler rooms"
        );
        assert!(
            main.bulkheads.len() >= 5,
            "a main is flanged at every bulkhead it passes"
        );
    }
}

fn over_a_head(layout: &ShipLayout, plan: Rect2, bottom: f64) -> bool {
    !layout.platforms.iter().any(|platform| {
        platform.area.intersects(plan, false)
            && platform.height < bottom - TOLERANCE
            && bottom - platform.height < HEADROOM - TOLERANCE
    })
}

#[test]
fn every_pipe_is_over_a_head_or_on_a_bulkhead() {
    for ship in [
        "steamer",
        "ferry",
        "trawler",
        "tug",
        "freighter",
        "barque",
        "titanic",
    ] {
        let layout = common::load_ship(ship);
        for placed in steam::placements(&layout) {
            if placed.part == steam::ROD {
                continue;
            }

            let (plan, bottom, _) = drawn(&placed);
            if over_a_head(&layout, plan, bottom) {
                continue;
            }

            // Lower, it stands on a side of its room no deeper than a wall fitting.
            let area = placed.room.area.grow(-WALL_FITTING);
            let inner = plan.position.x > area.position.x
                && plan.end().x < area.end().x
                && plan.position.y > area.position.y
                && plan.end().y < area.end().y;
            assert!(
                !inner,
                "{ship}: {} stands out in {} under a head's height {plan:?}",
                placed.part, placed.room.name
            );
        }
    }
}

#[test]
fn every_pipe_hangs_under_the_deck_over_it() {
    for ship in ["steamer", "ferry", "tug", "titanic"] {
        let layout = common::load_ship(ship);
        let placed = steam::placements(&layout);
        // A line up a boiler's bulkhead is drawn only where the deck over the bulkhead stands
        // higher than the one over the engine's inlet (FromBulkhead): on none of the small
        // ships, in Unity's as here; the Titanic's mains are.
        if ship == "titanic" {
            assert!(!placed.is_empty(), "{ship} is piped");
        }
        for placed in placed {
            if placed.part == steam::ROD {
                continue;
            }

            let (plan, bottom, top) = drawn(&placed);
            let middle = plan.get_center();
            let deck = machinery::deckhead(&layout, middle, bottom - 0.49);
            if !deck.is_nan() {
                assert!(
                    top <= deck - machinery::BEAMS + TOLERANCE,
                    "{ship}: {} in the deck over it",
                    placed.part
                );
            }
        }
    }
}

/// Her steam pipes set down as a family of hers, every one of them in a room of hers.
#[test]
fn her_steam_pipes_are_set_down_indoors() {
    let layout = common::ship("titanic");
    let kit = EveryPart;
    let mut fittings = Fittings::new(&kit, &layout, ship_drawing::indoors(&layout));
    fittings.family = "SteamLines";
    steam::dress(&mut fittings);
    assert_eq!(fittings.placements.len(), steam::placements(&layout).len());
    assert!(fittings.placements.iter().all(|placement| placement.inside));
    for placement in &fittings.placements {
        assert!(placement.place.is_finite());
        assert!(
            placement.place.determinant() > 0.0,
            "{} mirrored",
            placement.part
        );
    }
}
