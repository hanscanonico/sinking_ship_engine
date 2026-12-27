//! Under cover: in one of her cells but not an open well (a trawler's deck, open to the sky).

use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::vec3::Vec3;

pub fn covered(cells: Option<&CellMap>, point: Vec3) -> bool {
    let Some(cells) = cells else {
        return false;
    };
    let cell = cells.cell_at(point);
    cell != CellMap::NONE && cells.structure().cells[cell as usize].kind != CellKind::OpenWell
}

/// Metres: a promenade's answer costs 30 µs, so each is kept by the cube of this side it is in.
pub(crate) const KEPT: f64 = 0.125;
