//! CellMapTests and CellsUnderTests: the map's slots, bands and shell shortcut find the cell
//! the long way does, and CellsUnder walks down as CellAt does. HerCellsHoldAnEyeNoRoomFloorDoes
//! waits for P3's RoomIndex.

use std::sync::Arc;

use crate::common::flooding;
use sim::aabb::Aabb;
use sim::basis::Basis;
use sim::sinking::{CellMap, ShipStructure};
use sim::vec3::Vec3;
use sim::{SimMath, SimRng};

#[test]
fn slots_and_the_shell_shortcut_find_the_cell_the_long_way_does() {
    let structure = Arc::new(flooding::structure("steamer"));
    let cells = CellMap::new(structure.clone());
    let mut differing = 0;
    let mut inside = 0;
    let mut tried = 0;
    for along in 0..85 {
        let x = -21.0 + (f64::from(along) * 0.5);
        for up in 0..70 {
            let y = -6.0 + (f64::from(up) * 0.2);
            for across in 0..61 {
                let point = Vec3::new(x, y, -6.0 + (f64::from(across) * 0.2));
                let found = cells.cell_at(point);
                tried += 1;
                if found != CellMap::NONE {
                    inside += 1;
                }

                if found != the_long_way(&structure, point) {
                    differing += 1;
                }
            }
        }
    }

    assert!(
        inside > tried / 10,
        "a fair share of the points are in her cells"
    );
    assert_eq!(
        differing, 0,
        "the same cell as the long way, at all {tried} points"
    );
}

#[test]
fn the_bands_up_her_find_the_cell_the_long_way_does() {
    for name in flooding::STRUCTURED {
        let structure = Arc::new(flooding::structure(name));
        let cells = CellMap::new(structure.clone());
        let mut bounds = cells.box_of(0);
        for cell in 1..cells.count() {
            bounds = bounds.merge(cells.box_of(cell));
        }

        let mut points = Vec::new();
        let mut rng = SimRng::new(17);
        for _ in 0..40000 {
            let x = rng.randf() * bounds.size.x;
            let y = (rng.randf() * (bounds.size.y + 2.0)) - 1.0;
            let z = rng.randf() * bounds.size.z;
            points.push(bounds.position + Vec3::new(x, y, z));
        }

        for cell in &structure.cells {
            for y in [cell.low.y, cell.high.y] {
                for off in [-1e-9, 0.0, 1e-9] {
                    points.push(Vec3::new(
                        (cell.low.x + cell.high.x) * 0.5,
                        y + off,
                        (cell.low.z + cell.high.z) * 0.5,
                    ));
                }
            }
        }

        let standing = CellMap::new_standing(structure.clone(), true);
        let mut differing = 0;
        let mut standing_differs = 0;
        let mut inside = 0;
        for &point in &points {
            let found = cells.cell_at(point);
            inside += i32::from(found != CellMap::NONE);
            differing += i32::from(found != the_long_way(&structure, point));
            standing_differs += i32::from(standing.cell_at(point) != found);
        }

        let count = points.len();
        assert!(
            inside as usize > count / 10,
            "{name}: a fair share of the points are in her cells"
        );
        assert_eq!(
            differing, 0,
            "{name}: the same cell as the long way, at all {count} points"
        );
        assert_eq!(
            standing_differs, 0,
            "{name}: the same cell with her sections standing, at all {count} points"
        );
    }
}

fn the_long_way(structure: &ShipStructure, ship_point: Vec3) -> i32 {
    for (index, cell) in structure.cells.iter().enumerate() {
        let low = cell.low;
        let high = cell.high;
        if ship_point.x < low.x || ship_point.x >= high.x {
            continue;
        }

        if ship_point.y < low.y || ship_point.y >= high.y {
            continue;
        }

        if ship_point.z < low.z || ship_point.z >= high.z {
            continue;
        }

        if cell.shape < 1.0 {
            let Some(section) = structure.section_at(ship_point.x) else {
                continue;
            };
            let side = if ship_point.z >= 0.0 { 1 } else { -1 };
            let shell = section.shell_at(ship_point.y, side);
            if shell.is_nan() || ship_point.z * f64::from(side) > shell * f64::from(side) {
                continue;
            }
        }

        return index as i32;
    }

    CellMap::NONE
}

const SHIPS: [&str; 6] = [
    "titanic",
    "small_titanic",
    "steamer",
    "trawler",
    "tug",
    "barque",
];
const SCATTERED: i32 = 600;

#[test]
fn every_ship_answers_as_cell_at_does() {
    for ship in SHIPS {
        let structure = Arc::new(flooding::structure(ship));
        let cells = CellMap::new(structure.clone());
        assert_eq!(
            first_wrong(&cells, &points(&structure, Basis::IDENTITY)),
            "",
            "{ship}"
        );
    }
}

#[test]
fn a_turned_frame_answers_as_cell_at_does() {
    let to_ship = Basis::from_axis_angle(Vec3::FORWARD, SimMath::PI * 0.5);
    for ship in [SHIPS[1], SHIPS[2]] {
        let structure = Arc::new(flooding::structure(ship));
        let cells = CellMap::new_to_ship(structure.clone(), to_ship);
        assert_eq!(
            first_wrong(&cells, &points(&structure, to_ship)),
            "",
            "{ship}"
        );
        assert_eq!(
            CellMap::new(structure.clone()).framed(to_ship).count(),
            cells.count()
        );
    }
}

fn points(structure: &ShipStructure, to_ship: Basis) -> Vec<Vec3> {
    let mut points = Vec::new();
    let mut whole = Aabb::default();
    for cell in &structure.cells {
        let low = cell.low;
        let high = cell.high;
        whole = if points.is_empty() {
            Aabb::new(low, high - low)
        } else {
            whole.merge(Aabb::new(low, high - low))
        };
        let corners = [
            low,
            Vec3::new(high.x, low.y, low.z),
            Vec3::new(low.x, low.y, high.z),
            Vec3::new(high.x, low.y, high.z),
        ];
        for corner in corners {
            points.push(corner);
            points.push(corner + Vec3::new(0.0, 0.004, 0.0));
            points.push(corner - Vec3::new(0.001, 0.0, 0.001));
        }

        points.push((low + high) * 0.5);
    }

    let mut rng = SimRng::new(635);
    for _ in 0..SCATTERED {
        let x = rng.randf();
        let y = rng.randf();
        let z = rng.randf();
        points.push(whole.position + (whole.size * Vec3::new(x, y, z)));
    }

    let to_frame = to_ship.transposed();
    points.into_iter().map(|point| to_frame * point).collect()
}

fn first_wrong(cells: &CellMap, points: &[Vec3]) -> String {
    for &point in points {
        let mut walked = Vec::new();
        let mut under = point;
        let mut cell = cells.cell_at(under);
        while cell != CellMap::NONE {
            walked.push(cell);
            under = under.with_y(cells.floor_of(cell));
            under = under.with_y(under.y - CellMap::DRY);
            cell = cells.cell_at(under);
        }

        let found = cells.cells_under(point);
        if found != walked {
            return format!("{point}: {found:?}, not {walked:?}");
        }
    }

    String::new()
}
