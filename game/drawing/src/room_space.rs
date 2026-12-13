//! Her rooms as the Godot game's ShipSpace.outdoors has them (Unity's `RoomSpace`).

use crate::plan_grid::PlanGrid;
use crate::room_walls::{self, RoomWalls};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// ShipSpace.INSIDE.
pub const INSIDE: f64 = 0.02;

/// Metres.
const SQUARE: f64 = 2.0;

#[derive(Clone, Debug)]
struct Room {
    of: usize,
    grown: Rect2,
    floor: f64,
    /// Over its highest deckhead: a point higher is in it nowhere.
    over: f64,
    /// Over its lowest deckhead: a point no higher, over its floor and in its area, is in it.
    under: f64,
    /// RoomWalls.Roofing, less the decks over its highest deckhead.
    decks: Vec<usize>,
    slabs: Vec<usize>,
}

/// Asked millions of times for a Titanic: a deckhead is worked out only between `bounds`.
pub struct RoomSpace {
    layout: Arc<ShipLayout>,
    rooms: Vec<Room>,
    squares: PlanGrid<usize>,
}

impl RoomSpace {
    pub fn new(layout: Arc<ShipLayout>) -> RoomSpace {
        let mut walls = RoomWalls::new(Arc::clone(&layout));
        let mut rooms = Vec::with_capacity(layout.rooms.len());
        let mut squares = PlanGrid::new(SQUARE);
        for (index, of) in layout.rooms.iter().enumerate() {
            let area = of.area.grow(INSIDE);
            let mut decks = Vec::new();
            let mut slabs = Vec::new();
            walls.roofing(of, area, &mut decks, &mut slabs);
            let (lowest, highest) = bounds(&layout, of, area, &decks, &slabs);
            // A deck over the highest deckhead never roofs a point lowest: a lower one does.
            decks.retain(|&deck| layout.platforms[deck].height <= highest);
            squares.file(area, rooms.len());
            rooms.push(Room {
                of: index,
                grown: area,
                floor: of.floor_height - INSIDE,
                over: highest + INSIDE,
                under: lowest + INSIDE,
                decks,
                slabs,
            });
        }
        RoomSpace {
            layout,
            rooms,
            squares,
        }
    }

    /// ShipSpace.outdoors, negated.
    pub fn holds(&self, at: Vec3) -> bool {
        let near = self.squares.at(at.x, at.z);
        let plan = Vec2::new(at.x, at.z);
        for &index in near {
            let room = &self.rooms[index];
            if at.y < room.floor || at.y > room.over || !room.grown.has_point(plan) {
                continue;
            }
            if at.y <= room.under {
                return true;
            }
            let of = &self.layout.rooms[room.of];
            if at.y
                <= room_walls::ceiling_among(&self.layout, of, at.x, at.z, &room.decks, &room.slabs)
                    + INSIDE
            {
                return true;
            }
        }
        false
    }
}

/// Cut into boxes at the decks' edges, so each deck roofs all of a box or none of it.
pub fn bounds(
    layout: &ShipLayout,
    room: &ShipRoom,
    area: Rect2,
    decks: &[usize],
    slabs: &[usize],
) -> (f64, f64) {
    let open = room.floor_height + room_walls::OPEN_ROOM;
    let xs = cuts(layout, area.position.x, area.end().x, decks, true);
    let zs = cuts(layout, area.position.y, area.end().y, decks, false);
    let mut highest = f64::NEG_INFINITY;
    let mut bare = false;
    for column in xs.windows(2) {
        let (x0, x1) = (column[0], column[1]);
        for row in zs.windows(2) {
            let (z0, z1) = (row[0], row[1]);
            let mut roofing = f64::INFINITY;
            let mut touching = f64::NEG_INFINITY;
            for &deck in decks {
                let deck = &layout.platforms[deck];
                let low = deck.area.position;
                let high = deck.area.end();
                if low.x > x1 || high.x < x0 || low.y > z1 || high.y < z0 {
                    continue;
                }
                touching = touching.max(deck.height);
                if low.x <= x0 && high.x >= x1 && low.y <= z0 && high.y >= z1 {
                    roofing = roofing.min(deck.height);
                }
            }
            if roofing < f64::INFINITY {
                highest = highest.max(roofing);
            } else {
                bare = true;
                highest = highest.max(open.max(touching));
            }
        }
    }
    let mut lowest = if bare { open } else { f64::INFINITY };
    for &deck in decks {
        lowest = lowest.min(layout.platforms[deck].height);
    }
    for &slab in slabs {
        lowest = lowest.min(layout.blockers[slab].bottom);
    }
    (lowest, highest)
}

fn cuts(layout: &ShipLayout, from: f64, to: f64, decks: &[usize], along_x: bool) -> Vec<f64> {
    let mut cuts = vec![from, to];
    for &deck in decks {
        let area = layout.platforms[deck].area;
        let low = if along_x {
            area.position.x
        } else {
            area.position.y
        };
        let high = if along_x { area.end().x } else { area.end().y };
        if low > from && low < to {
            cuts.push(low);
        }
        if high > from && high < to {
            cuts.push(high);
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    cuts
}
