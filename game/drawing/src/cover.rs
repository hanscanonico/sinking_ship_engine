//! Whether a point of hers is under cover (Unity's `Cover`): in one of her cells and not an
//! open well (a trawler's working deck, a tug's towing deck). It decides how the point is lit
//! (indoors, by her lamps alone, or by the sky), whether rain and spray reach it, and the
//! indoors' exposure. An open well is a cell for her water, but its sky is open.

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
