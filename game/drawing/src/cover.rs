//! Under cover: in one of her cells but not an open well (a trawler's deck, open to the sky).

use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::vec3::Vec3;

pub fn covered(cells: Option<&CellMap>, point: Vec3) -> bool {
    covering(cells, point).is_some()
}

/// The cell a point is covered in: its place among hers, its least corner and its most.
pub(crate) fn covering(cells: Option<&CellMap>, point: Vec3) -> Option<(i32, Vec3, Vec3)> {
    let cells = cells?;
    let index = cells.cell_at(point);
    let structure = cells.structure();
    let cell = structure.cells.get(usize::try_from(index).ok()?)?;
    (cell.kind != CellKind::OpenWell).then_some((index, cell.low, cell.high))
}

/// Metres: a promenade's answer costs 30 µs, so each is kept by the cube of this side it is in.
pub(crate) const KEPT: f64 = 0.125;
