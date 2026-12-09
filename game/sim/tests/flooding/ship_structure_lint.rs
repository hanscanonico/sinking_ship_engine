//! ShipStructureLintTests (from the Godot tests/unit/core/test_ship_structure_lint.gd): §5b.2's
//! structure lint, run over every ship under data/ships/ that has a structure — the shape of
//! the physics' view of a ship, not any one ship's numbers.

use crate::common::flooding::{self, STRUCTURED};
use crate::common::sinking;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_wall::{ShipWall, WallAxis};
use sim::sinking::{FloodCell, Hydrostatics, ShipStructure};
use sim::{ShipLayout, SimMath, Vec3};

/// How far apart two faces or a point and a face may stand and still meet, in metres.
const TOUCH: f64 = 0.01;

/// How much the cells' volume may differ from the sections' (est.).
const ENCLOSED: f64 = 0.02;

/// How far past an opening a point is out of its cell.
const STEP_OUT: f64 = 0.05;
const ALONG_WALL: f64 = 0.5;

#[test]
fn every_enclosed_volume_is_in_a_cell() {
    let everything = Hydrostatics::level(f64::INFINITY);
    for path in STRUCTURED {
        let structure = flooding::structure(path);
        let enclosed = Hydrostatics::cut_hull(&structure.sections, &everything).volume;
        let in_cells: f64 = structure.cells.iter().map(FloodCell::volume).sum();
        let off = (in_cells - enclosed) / enclosed;
        println!(
            "{path}: sections {enclosed:.2} m³, cells {in_cells:.2} m³ ({:+.3}%)",
            off * 100.0
        );
        assert!(
            off.abs() <= ENCLOSED,
            "{path}: the cells hold what the hull encloses ({off})"
        );
    }
}

#[test]
fn the_steamer_has_a_structure() {
    assert!(
        STRUCTURED.contains(&"steamer"),
        "the steamer has a structure"
    );
    assert!(!flooding::ship("steamer")
        .field("structure")
        .expect("a structure field")
        .is_null());
}

#[test]
fn every_room_lies_in_exactly_one_cell() {
    for path in STRUCTURED {
        let layout = sinking::layout(path);
        let structure = layout.structure.as_ref().expect("her structure");
        let room_names: Vec<&str> = layout.rooms.iter().map(|room| room.name.as_str()).collect();
        for room in &layout.rooms {
            let middle = room.area.get_center();
            let floor_point = Vec3::new(middle.x, room.floor_height + TOUCH, middle.y).held();
            let holding = cells_at(structure, floor_point);
            assert_eq!(
                holding.len(),
                1,
                "{path}: room {} stands in one cell",
                room.name
            );
            let listing: Vec<&FloodCell> = structure
                .cells
                .iter()
                .filter(|each| each.rooms.contains(&room.name))
                .collect();
            assert_eq!(
                listing.len(),
                1,
                "{path}: one cell lists room {}",
                room.name
            );
            let cell = holding[0];
            assert!(
                std::ptr::eq(listing[0], cell),
                "{path}: room {} is listed by its cell",
                room.name
            );
            for corner in [room.area.position, room.area.end()] {
                assert!(
                    in_box(
                        cell,
                        Vec3::new(corner.x, room.floor_height, corner.y).held(),
                        TOUCH
                    ),
                    "{path}: room {} lies wholly in {}",
                    room.name,
                    cell.name
                );
            }
        }

        for cell in &structure.cells {
            for room_name in &cell.rooms {
                assert!(
                    room_names.contains(&room_name.as_str()),
                    "{path}: {} lists a room there is",
                    cell.name
                );
            }
        }
    }
}

#[test]
fn cells_do_not_overlap() {
    for path in STRUCTURED {
        let cells = flooding::structure(path).cells;
        for i in 0..cells.len() {
            for j in i + 1..cells.len() {
                let mut overlap = 1.0;
                for axis in 0..3 {
                    let from = SimMath::max(cells[i].low[axis], cells[j].low[axis]);
                    let to = SimMath::min(cells[i].high[axis], cells[j].high[axis]);
                    overlap *= SimMath::max(to - from, 0.0);
                }

                assert!(
                    overlap.abs() <= 1e-6,
                    "{path}: {} and {} overlap",
                    cells[i].name,
                    cells[j].name
                );
            }
        }
    }
}

#[test]
fn every_opening_joins_two_cells_or_a_cell_and_the_outside() {
    for path in STRUCTURED {
        let structure = flooding::structure(path);
        for opening in &structure.openings {
            let what = format!("{path}: opening {}", opening.name);
            assert_eq!(opening.problems(), Vec::<String>::new(), "{what}");
            let mut cells: Vec<&FloodCell> = Vec::new();
            let mut outside: Vec<&str> = Vec::new();
            for place in &opening.joins {
                let index = structure.cell_named(place);
                if index != -1 {
                    cells.push(&structure.cells[index as usize]);
                } else if place == ShipOpening::SEA || place == ShipOpening::SKY {
                    outside.push(place);
                }
            }

            assert_eq!(
                cells.len() + outside.len(),
                2,
                "{what} joins places there are"
            );
            assert!(!cells.is_empty(), "{what} joins a cell");
            let across = opening.facing();
            if across == -1 {
                continue;
            }

            let across = across as usize;
            for each in &cells {
                assert!(rect_in(opening, each), "{what} lies in {}", each.name);
            }

            if cells.len() == 2 {
                let at = opening.centre[across];
                let shared = ((cells[0].high[across] - at).abs() < TOUCH
                    && (cells[1].low[across] - at).abs() < TOUCH)
                    || ((cells[0].low[across] - at).abs() < TOUCH
                        && (cells[1].high[across] - at).abs() < TOUCH);
                assert!(shared, "{what} lies on the face its cells share");
                continue;
            }

            // Past the rectangle: the sea outside the hull, away from her middle — a box may
            // stand out of the hull's curve —, or the sky outside every cell, away from its
            // cell's middle.
            let cell = cells[0];
            let mut middle = (cell.low[across] + cell.high[across]) * 0.5;
            if outside[0] == ShipOpening::SEA {
                middle = 0.0;
            }

            let step = if opening.centre[across] > middle {
                STEP_OUT
            } else {
                -STEP_OUT
            };
            let beyond = opening.centre
                + Vec3::new(
                    if across == 0 { step } else { 0.0 },
                    if across == 1 { step } else { 0.0 },
                    if across == 2 { step } else { 0.0 },
                );
            if outside[0] == ShipOpening::SEA {
                assert!(!in_hull(&structure, beyond), "{what} opens out of the hull");
            } else {
                assert_eq!(
                    cells_at(&structure, beyond).len(),
                    0,
                    "{what} opens to the sky"
                );
            }
        }
    }
}

#[test]
fn every_watertight_door_sits_in_a_wall() {
    for path in STRUCTURED {
        let structure = flooding::structure(path);
        for opening in &structure.openings {
            if opening.kind != OpeningKind::WatertightDoor {
                continue;
            }

            let mut holding: Option<&ShipWall> = None;
            for wall in &structure.walls {
                let across = if wall.axis == WallAxis::Across { 0 } else { 2 };
                let along = 2 - across;
                let half = opening.size * 0.5;
                if opening.facing() == across as i32
                    && (opening.centre[across] - wall.at).abs() < TOUCH
                    && opening.centre[along] - half[along] >= wall.span.x - TOUCH
                    && opening.centre[along] + half[along] <= wall.span.y + TOUCH
                    && opening.centre.y - half.y >= wall.bottom - TOUCH
                    && opening.centre.y + half.y <= wall.top + TOUCH
                {
                    holding = Some(wall);
                }
            }

            let holding = holding
                .unwrap_or_else(|| panic!("{path}: {} sits in a watertight wall", opening.name));
            for place in &opening.joins {
                assert!(
                    holding.cells.contains(place),
                    "{path}: {} joins cells its wall parts",
                    opening.name
                );
            }
        }
    }
}

#[test]
fn every_wall_top_is_at_or_under_the_deck_above() {
    for path in STRUCTURED {
        let layout = sinking::layout(path);
        let structure = layout.structure.as_ref().expect("her structure");
        for wall in &structure.walls {
            // The deck above: the lowest one over the wall higher than every floor of the cells
            // it parts — a cell's own, or the highest of its rooms' under the wall's top where a
            // floor stands inside it (the trawler's compartments, keel to deck).
            let mut floors = f64::NEG_INFINITY;
            for cell_name in &wall.cells {
                let cell = structure.cell_named(cell_name);
                floors = SimMath::max(floors, floor_of(&layout, cell, wall.top));
            }

            let steps = 1.max(((wall.span.y - wall.span.x) / ALONG_WALL).ceil() as i32);
            for step in 0..steps + 1 {
                let along = SimMath::lerp(
                    wall.span.x + TOUCH,
                    wall.span.y - TOUCH,
                    step as f64 / steps as f64,
                );
                let (x, z) = if wall.axis == WallAxis::Across {
                    (wall.at, along)
                } else {
                    (along, wall.at)
                };
                let mut deck = f64::INFINITY;
                for platform in &layout.platforms {
                    if platform.height > floors + TOUCH && platform.contains(x, z) {
                        deck = SimMath::min(deck, platform.height);
                    }
                }

                let over = format!("({x:.2}, {z:.2})");
                assert!(
                    wall.top <= deck + (TOUCH * 0.1),
                    "{path}: {}'s top at {:.2} under the deck over {over}",
                    wall.name,
                    wall.top
                );
                assert_ne!(
                    deck,
                    f64::INFINITY,
                    "{path}: a deck over {} at {over}",
                    wall.name
                );
            }
        }
    }
}

#[test]
fn every_cell_leaks_its_air() {
    // A pocket loses its air through its cell's rivets and seams, by construction (est. 10⁻³
    // m² per 1 000 m³, §5b.1): every cell has a leak, none rounded away to nothing, or a pocket
    // there would hold its air for ever (SH29).
    for path in STRUCTURED {
        let structure = flooding::structure(path);
        for cell in &structure.cells {
            let per_volume = cell.leak_area / cell.volume();
            assert!(
                (per_volume - 1e-6).abs() <= 1e-8,
                "{path}: {}'s leak by its volume ({per_volume})",
                cell.name
            );
        }
    }
}

/// Whether a ship point stands inside a cell's box, within a margin of it.
fn in_box(cell: &FloodCell, point: Vec3, margin: f64) -> bool {
    (0..3).all(|axis| {
        point[axis] >= cell.low[axis] - margin && point[axis] <= cell.high[axis] + margin
    })
}

/// The cells of a structure whose boxes hold a point.
fn cells_at(structure: &ShipStructure, point: Vec3) -> Vec<&FloodCell> {
    structure
        .cells
        .iter()
        .filter(|cell| in_box(cell, point, -TOUCH * 0.1))
        .collect()
}

/// Whether an opening's rectangle lies within a cell's box.
fn rect_in(opening: &ShipOpening, cell: &FloodCell) -> bool {
    let half = opening.size * 0.5;
    in_box(cell, opening.centre - half, TOUCH) && in_box(cell, opening.centre + half, TOUCH)
}

/// Whether a ship point stands inside the hull: inside the outline of the section whose
/// stretch holds its x.
fn in_hull(structure: &ShipStructure, point: Vec3) -> bool {
    for section in &structure.sections {
        if (point.x - section.x).abs() > section.length * 0.5 {
            continue;
        }

        let mut inside = false;
        let outline = &section.outline;
        for index in 0..outline.len() {
            let a = outline[index];
            let b = outline[(index + 1) % outline.len()];
            if (a.y > point.y) != (b.y > point.y) {
                let z = a.x + ((point.y - a.y) / (b.y - a.y) * (b.x - a.x));
                if point.z < z {
                    inside = !inside;
                }
            }
        }

        return inside;
    }

    false
}

/// The floor of a layout's cell under a height: the highest of its rooms' there, or its
/// box's bottom.
fn floor_of(layout: &ShipLayout, index: i32, under: f64) -> f64 {
    let structure = layout.structure.as_ref().expect("her structure");
    let cell = &structure.cells[index as usize];
    let mut highest = cell.low.y;
    for room in &layout.rooms {
        if cell.rooms.contains(&room.name) && room.floor_height < under {
            highest = SimMath::max(highest, room.floor_height);
        }
    }

    highest
}
