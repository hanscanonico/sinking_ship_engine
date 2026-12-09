//! TitanicStairHolesTests (from the Godot tests/unit/core/test_titanic_stair_holes.gd): every hole
//! a flight of hers leaves in the deck over its foot has an opening under it (#483), joining the
//! cell under the hole to the cell over it.

use std::sync::OnceLock;

use crate::common::deck;
use sim::sim_math::SimMath;
use sim::sinking::{FloodCell, ShipOpening};
use sim::{Rect2, ShipLayout, ShipPlatform, ShipRamp, Vec2, Vec3};

/// How finely a flight's footprint is sampled, in metres, and how far in from its edges.
const STEP: f64 = 0.25;
const INSET: f64 = 0.05;

/// How near a deck's height a platform stands to be that deck.
const DECK: f64 = 0.01;

/// The least a flight climbs, a deck: her forecastle's step up onto her head is no flight.
const FLIGHT_RISE: f64 = 1.5;

/// Under her F deck her spaces' flights (#148): her hatchways and holds' open tops stand for
/// their wells, the generator laying no opening of theirs.
const UNDER_F_DECK: f64 = -8.6;

/// Her stokeholds' flights up to F deck, each boiler room's fiddley standing for its shafts.
const FIDDLEY: &str = "fiddley_";

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| deck::layout("titanic"))
}

fn overlaps(area: Rect2, x0: f64, x1: f64, z0: f64, z1: f64) -> bool {
    x0 < area.end().x && x1 > area.position.x && z0 < area.end().y && z1 > area.position.y
}

fn cell_at<'a>(cells: &[&'a FloodCell], point: Vec3) -> &'a str {
    for cell in cells {
        if (0..3).all(|axis| cell.low[axis] < point[axis] && point[axis] < cell.high[axis]) {
            return &cell.name;
        }
    }

    ""
}

fn covered(openings: &[ShipOpening], below: &str, above: &str, at: Vec2) -> bool {
    for opening in openings {
        if !(opening.joins.iter().any(|cell| cell == below)
            && opening.joins.iter().any(|cell| cell == above))
        {
            continue;
        }

        if opening.name == format!("{FIDDLEY}{below}") {
            return true;
        }

        let half = ((Vec2::new(opening.size.x, opening.size.z) * 0.5).held()
            + Vec2::new(DECK, DECK).held())
        .held();
        let centre = Vec2::new(opening.centre.x, opening.centre.z);
        if SimMath::abs(at.x - centre.x) <= half.x && SimMath::abs(at.y - centre.y) <= half.y {
            return true;
        }
    }

    false
}

/// The (below, above) pairs over a ramp's footprint where her deck at its top is cut and no
/// opening joins the two cells there.
fn uncovered(ramp: &ShipRamp) -> Vec<String> {
    let layout = layout();
    let top = SimMath::max(ramp.start_height, ramp.end_height);
    let mut missing = Vec::new();
    if top - ramp.base() < FLIGHT_RISE || top < UNDER_F_DECK {
        return missing;
    }

    let area = ramp.area;
    let decks: Vec<&ShipPlatform> = layout
        .platforms
        .iter()
        .filter(|platform| {
            SimMath::abs(platform.height - top) < DECK && platform.area.intersects(area, true)
        })
        .collect();
    let structure = layout.structure.as_ref().unwrap();
    let cells: Vec<&FloodCell> = structure
        .cells
        .iter()
        .filter(|cell| {
            cell.low.y < top + DECK
                && cell.high.y > top - DECK
                && overlaps(area, cell.low.x, cell.high.x, cell.low.z, cell.high.z)
        })
        .collect();
    let mut x = area.position.x + INSET;
    while x <= area.end().x - INSET {
        let mut z = area.position.y + INSET;
        while z <= area.end().y - INSET {
            let cut = decks.iter().all(|deck| !deck.contains(x, z));
            let below = cell_at(&cells, Vec3::new(x, top - DECK, z).held());
            let mut above = cell_at(&cells, Vec3::new(x, top + DECK, z).held());
            if above.is_empty() {
                above = ShipOpening::SKY;
            }

            if cut && !below.is_empty() && below != above {
                let pair = format!("{below} into {above}");
                if !covered(&structure.openings, below, above, Vec2::new(x, z).held())
                    && !missing.contains(&pair)
                {
                    missing.push(pair);
                }
            }

            z += STEP;
        }

        x += STEP;
    }

    missing
}

#[test]
fn every_flight_s_hole_in_a_deck_opens_between_the_cells_it_parts() {
    let mut flights = 0;
    for ramp in &layout().ramps {
        let missing = uncovered(ramp);
        assert!(
            missing.is_empty(),
            "the flight at x {:.2}..{:.2} z {:.2}..{:.2} up to {:.3}: its hole opens no way: {missing:?}",
            ramp.area.position.x,
            ramp.area.end().x,
            ramp.area.position.y,
            ramp.area.end().y,
            SimMath::max(ramp.start_height, ramp.end_height)
        );
        flights += 1;
    }

    assert!(flights > 0, "her flights sampled");
}

#[test]
fn the_open_decks_skip_list_catches_only_the_flights_it_names() {
    // Her after grand staircase's flights up to A and B decks, their names starting as the open
    // decks' flights' once did.
    let structure = layout().structure.as_ref().unwrap();
    for opening_name in [
        "stair_a_after_grand_staircase_3",
        "stair_b_after_grand_staircase_5",
    ] {
        assert!(
            structure
                .openings
                .iter()
                .any(|opening| opening.name == opening_name),
            "{opening_name} laid"
        );
    }
}
