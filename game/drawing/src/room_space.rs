//! Her rooms as the Godot game's ShipSpace.outdoors has them (Unity's `RoomSpace`).

use crate::room_walls::{self, RoomWalls};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// The margin round a room's box a point is judged in it by (ShipSpace.INSIDE).
pub const INSIDE: f64 = 0.02;

/// The side of the squares her rooms are looked up in, in metres.
const SQUARE: f64 = 2.0;

/// One of her rooms as a point is tried against it.
#[derive(Clone, Debug)]
struct Room {
    /// Its index in her layout.
    of: usize,
    /// Its area grown by Inside.
    grown: Rect2,
    /// The lowest a point in it may stand: Inside under its floor.
    floor: f64,
    /// Inside over the highest its deckhead stands anywhere: a point higher is in it nowhere.
    over: f64,
    /// Inside over the lowest its deckhead stands anywhere: a point no higher, over its floor
    /// and in its area, is in it.
    under: f64,
    /// What can be its deckhead (RoomWalls.Roofing), less the decks higher than its deckhead
    /// stands anywhere; by index into her layout.
    decks: Vec<usize>,
    slabs: Vec<usize>,
}

/// Her rooms as the Godot game's ShipSpace.outdoors has them: a point is in a room where
/// it stands in the room's area, over its floor and under its deckhead (RoomWalls.Ceiling),
/// each grown by Inside. What no room holds the Godot game draws in the open air; Eaves
/// asks it where a wall looks across a cell's box to the open sea (#204). Read off her
/// data alone.
///
/// Asked at every step of every look a point of her drawing takes across a room, millions
/// of times for a Titanic, it works out a deckhead only where it must (#298): a room's
/// deckhead stands between two heights over all its area (Bounds), so a point over the
/// higher is in it nowhere and a point under the lower is in it wherever its area holds
/// it; and between them the deckhead is RoomWalls.Ceiling's from the few decks and slabs
/// that can be it (RoomWalls.CeilingAmong), gathered once.
pub struct RoomSpace {
    layout: Arc<ShipLayout>,
    rooms: Vec<Room>,
    /// Per square of her plan, the rooms whose grown area reaches into it, in her rooms' order.
    squares: HashMap<(i32, i32), Vec<usize>>,
}

impl RoomSpace {
    pub fn new(layout: Arc<ShipLayout>) -> RoomSpace {
        let mut walls = RoomWalls::new(Arc::clone(&layout));
        let mut rooms = Vec::with_capacity(layout.rooms.len());
        let mut squares: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (index, of) in layout.rooms.iter().enumerate() {
            let area = of.area.grow(INSIDE);
            let mut decks = Vec::new();
            let mut slabs = Vec::new();
            walls.roofing(of, area, &mut decks, &mut slabs);
            let (lowest, highest) = bounds(&layout, of, area, &decks, &slabs);
            // A deck higher than the deckhead stands anywhere is never the lowest over a
            // point: where it roofs one, a lower deck roofs it too.
            decks.retain(|&deck| layout.platforms[deck].height <= highest);
            for x in key(area.position.x)..=key(area.end().x) {
                for z in key(area.position.y)..=key(area.end().y) {
                    squares.entry((x, z)).or_default().push(rooms.len());
                }
            }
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

    /// Whether a ship point stands in one of her rooms, under its deckhead
    /// (ShipSpace.outdoors, negated).
    pub fn holds(&self, at: Vec3) -> bool {
        let Some(near) = self.squares.get(&(key(at.x), key(at.z))) else {
            return false;
        };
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

/// The lowest and the highest a room's deckhead stands (RoomWalls.Ceiling) over any point
/// of an area of it, or past them, from what can roof it there (RoomWalls.Roofing). The
/// area is cut into boxes by the decks' edges, so each deck roofs all of a box's inside
/// or none of it: where some deck roofs a box's inside, the deckhead over all of it, edges
/// and all, is at the most the lowest of those; where none does, the open room's height
/// over its inside and at the most the highest deck its edges touch. Under a deck, the
/// slabs only bring a deckhead lower; and every deckhead is the open room's height (where
/// some box no deck roofs), a deck's or a slab's.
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

/// Where the decks' edges cut a side of an area, its ends included, low to high, each once.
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

fn key(along: f64) -> i32 {
    (along / SQUARE).floor() as i32
}
