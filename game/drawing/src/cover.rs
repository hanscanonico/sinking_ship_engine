//! Under cover: in one of her cells but not an open well (a trawler's deck, open to the sky).

use crate::axes;
use crate::mesh_builder::IndoorsFn;
use crate::ship_drawing;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub fn covered(cells: Option<&CellMap>, point: Vec3) -> bool {
    let Some(cells) = cells else {
        return false;
    };
    let cell = cells.cell_at(point);
    cell != CellMap::NONE && cells.structure().cells[cell as usize].kind != CellKind::OpenWell
}

/// Metres: a promenade's answer costs 30 µs, so each is kept by the cube of this side it is in.
const KEPT: f64 = 0.125;

/// Where her faces are sorted indoors (`ship_drawing::indoors`), for what stands among them.
pub struct Indoors {
    sorted: IndoorsFn,
    kept: Mutex<HashMap<[i32; 3], bool>>,
}

impl Indoors {
    /// None for a ship of no cells. Asked once in each cell here, off the frame: the first is dear.
    pub fn of(layout: &Arc<ShipLayout>) -> Option<Indoors> {
        let indoors = Indoors {
            sorted: ship_drawing::indoors(layout)?,
            kept: Mutex::new(HashMap::new()),
        };
        for cell in layout.structure.iter().flat_map(|s| &s.cells) {
            let (low, high) = (cell.low, cell.high);
            let mid = (low + high) * 0.5;
            let y = (low.y + 1.0).min(mid.y);
            for (x, z) in [
                (low.x + 0.75, mid.z),
                (high.x - 0.75, mid.z),
                (mid.x, low.z + 0.75),
                (mid.x, high.z - 0.75),
            ] {
                (indoors.sorted)(axes::point_of(x, y, z));
            }
        }
        Some(indoors)
    }

    pub fn sorting(&self) -> &dyn Fn(glam::Vec3) -> bool {
        self.sorted.as_ref()
    }

    /// Covered, and not under her eaves: a roofed promenade is lit by the sky as its deck is.
    pub fn holds(&self, cells: Option<&CellMap>, point: Vec3) -> bool {
        if !covered(cells, point) {
            return false;
        }
        let cube = [point.x, point.y, point.z].map(|v| (v / KEPT).floor() as i32);
        let mut kept = self.kept.lock().expect("kept");
        *kept.entry(cube).or_insert_with(|| {
            let [x, y, z] = cube.map(|c| (c as f64 + 0.5) * KEPT);
            (self.sorted)(axes::point_of(x, y, z))
        })
    }
}

/// `Indoors::holds`, or covered alone where her sorting is not made yet.
pub fn inside(indoors: Option<&Indoors>, cells: Option<&CellMap>, point: Vec3) -> bool {
    match indoors {
        Some(indoors) => indoors.holds(cells, point),
        None => covered(cells, point),
    }
}
