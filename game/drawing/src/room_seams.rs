//! Where one room's lining ends and another's begins: faces are cut there, not past the wall.

use crate::paint::{Lay, Lining};
use crate::room_lining::RoomLining;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;

/// Metres between looks along a room's side.
const EVERY: f64 = 0.5;
/// How far past its side the next room is looked for: over her thickest partition.
const PAST: f64 = 0.3;
/// Over its floor, where the next room is looked for.
const HEIGHT: f64 = 1.0;
/// Off its floor and its deckhead, so its own two faces are cut and the decks' other sides not.
const OFF_FLOOR: f64 = 0.1;
const OFF_HEAD: f64 = 0.2;

/// Per room its sides past which a face is painted or laid otherwise.
pub(crate) fn of(layout: &ShipLayout, linings: &mut RoomLining, cells: &CellMap) -> Vec<Seam> {
    let lined: Vec<Lining> = (0..layout.rooms.len())
        .map(|room| linings.of_room(room, cells))
        .collect();
    let mut seams = Vec::new();
    for (index, room) in layout.rooms.iter().enumerate() {
        let (low, high) = (room.area.position, room.area.end());
        for (axis, at, outward) in [
            (0, low.x, -1.0),
            (0, high.x, 1.0),
            (2, low.y, -1.0),
            (2, high.y, 1.0),
        ] {
            let (from, to) = match axis {
                0 => (low.y, high.y),
                _ => (low.x, high.x),
            };
            let looks = (((to - from) / EVERY).ceil() as i64).max(1);
            let parts = (0..looks).any(|look| {
                let along = from + (to - from) * (look as f64 + 0.5) / looks as f64;
                let past = at + outward * PAST;
                let (x, z) = if axis == 0 {
                    (past, along)
                } else {
                    (along, past)
                };
                let next = linings.room_at(Vec3::new(x, room.floor_height + HEIGHT, z));
                next < 0
                    || next as usize != index
                        && (lined[next as usize] != lined[index] || starts_afresh(&lined[index]))
            });
            if !parts {
                continue;
            }
            seams.push(Seam {
                axis,
                at: at as f32,
                from: from as f32,
                to: to as f32,
                low: (room.floor_height + OFF_FLOOR) as f32,
                high: (linings.head(index) - OFF_HEAD) as f32,
            });
        }
    }
    seams
}

/// Laid by its room, so alike in the next room it still starts afresh there.
fn starts_afresh(lining: &Lining) -> bool {
    [Some(lining.wall), Some(lining.floor), Some(lining.overhead)]
        .into_iter()
        .chain([lining.dado])
        .flatten()
        .any(|paint| paint.lay() != Lay::Hers)
}

/// A plane where what a face looks into changes: indoors to the open air, a room to the next.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seam {
    /// The axis the plane stands across (0 x, 2 z).
    pub(crate) axis: usize,
    pub(crate) at: f32,

    /// Span along the other level axis.
    pub(crate) from: f32,
    pub(crate) to: f32,
    pub(crate) low: f32,
    pub(crate) high: f32,
}
