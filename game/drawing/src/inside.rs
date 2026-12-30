//! What stands among her faces, indoors or under the sky as they are sorted.

use crate::cover::{covered, covering, KEPT};
use crate::mesh_builder::IndoorsFn;
use crate::{axes, sorting};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Where her faces are sorted indoors (`sorting::indoors`), for what stands among them.
pub struct Indoors {
    sorted: IndoorsFn,
    kept: Mutex<HashMap<[i32; 3], bool>>,
    /// By cell, and by cubes of `GRAINS_KEPT`.
    kept_for_grains: Mutex<HashMap<(i32, [i32; 3]), bool>>,
}

/// Metres: the cubes a grain's answer is kept by, and how clear of a room's sides it is asked.
const GRAINS_KEPT: f64 = 0.5;
const GRAINS_CLEAR: f64 = 0.15;

impl Indoors {
    /// None for a ship of no cells. Asked once in each cell here, off the frame: the first is dear.
    pub fn of(layout: &Arc<ShipLayout>) -> Option<Indoors> {
        let indoors = Indoors {
            sorted: sorting::indoors(layout)?,
            kept: Mutex::new(HashMap::new()),
            kept_for_grains: Mutex::new(HashMap::new()),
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

    /// As `holds`, more roughly near her eaves: for grains by the thousand, each soon elsewhere.
    pub fn holds_grain(&self, cells: Option<&CellMap>, point: Vec3) -> bool {
        let Some((index, low, high)) = covering(cells, point) else {
            return false;
        };
        let cube = [point.x, point.y, point.z].map(|v| (v / GRAINS_KEPT).floor() as i32);
        let mut kept = self.kept_for_grains.lock().expect("kept");
        *kept.entry((index, cube)).or_insert_with(|| {
            // Its middle, but in the room: past a wall it would be out of doors.
            let [x, y, z] = cube.map(|c| (c as f64 + 0.5) * GRAINS_KEPT);
            let within = |v: f64, low: f64, high: f64| {
                let clear = GRAINS_CLEAR.min((high - low) * 0.5);
                v.clamp(low + clear, high - clear)
            };
            (self.sorted)(axes::point_of(
                within(x, low.x, high.x),
                within(y, low.y, high.y),
                within(z, low.z, high.z),
            ))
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
