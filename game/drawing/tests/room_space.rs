//! RoomSpace answers whether a point stands in one of her rooms without working out a deckhead
//! it need not (#298) (Unity's `RoomSpaceTests`): its answer is held here to the rule it stands
//! for, asked the long way — every room of hers, its floor, its area and RoomWalls.Ceiling over
//! the point, each grown by Inside — at the points where the two could part: every room's edges
//! and middle, at its floor, at the heights of every deck and slab that can roof it and a hair
//! either side of each, and at random points over the whole ship.

mod common;

use drawing::room_space::{self, RoomSpace};
use drawing::room_walls::{self, RoomWalls};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A hair: far under any measure of hers, far over a double's last place at her size.
const HAIR: f64 = 1e-9;

/// How many points over her whole box are tried at random, besides those of her rooms.
const SCATTERED: usize = 20000;

/// How many threads at the most share a ship's rooms out between them.
const WORKERS: usize = 8;

fn workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, WORKERS)
}

fn ships() -> Vec<Arc<ShipLayout>> {
    common::FLEET
        .iter()
        .map(|name| common::ship(name))
        .filter(|layout| !layout.rooms.is_empty())
        .collect()
}

#[test]
fn it_answers_as_every_room_and_its_deckhead_say() {
    for layout in ships() {
        let name = layout.resource_name.clone();
        let workers = workers();
        // Her rooms shared out in turn between workers, each with its own RoomSpace and
        // RoomWalls, the random points the last share.
        let results: Vec<(usize, usize, Option<String>)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|worker| {
                    let layout = Arc::clone(&layout);
                    let name = name.clone();
                    scope.spawn(move || {
                        let space = RoomSpace::new(Arc::clone(&layout));
                        let mut walls = RoomWalls::new(Arc::clone(&layout));
                        let (mut tried, mut held, mut wrong) = (0, 0, None);
                        let mut try_at = |walls: &mut RoomWalls, at: Vec3, rooms: &[usize]| {
                            let expected = holds(&layout, rooms, walls, at);
                            if space.holds(at) != expected && wrong.is_none() {
                                wrong = Some(format!("{name} at {}, {}, {}", at.x, at.y, at.z));
                            }
                            tried += 1;
                            held += usize::from(expected);
                        };
                        let mut index = worker;
                        while index < layout.rooms.len() {
                            // Only a room whose grown area reaches the points tried round this
                            // one can hold any of them.
                            let reach = layout.rooms[index]
                                .area
                                .grow(room_space::INSIDE)
                                .grow(HAIR * 4.0);
                            let near: Vec<usize> = (0..layout.rooms.len())
                                .filter(|&o| {
                                    layout.rooms[o]
                                        .area
                                        .grow(room_space::INSIDE)
                                        .intersects(reach, true)
                                })
                                .collect();
                            for at in points(&layout, index, &mut walls) {
                                try_at(&mut walls, at, &near);
                            }
                            index += workers;
                        }
                        if worker == workers - 1 {
                            let all: Vec<usize> = (0..layout.rooms.len()).collect();
                            for at in scatter(&layout) {
                                try_at(&mut walls, at, &all);
                            }
                        }
                        (tried, held, wrong)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let (mut all, mut inside) = (0, 0);
        for (tried, held, wrong) in results {
            assert!(wrong.is_none(), "{}", wrong.unwrap());
            all += tried;
            inside += held;
        }
        // Not a vacuous agreement: the points fall both in her rooms and out of them.
        assert!(inside > all / 20, "{name}: too few points in her rooms");
        assert!(
            all - inside > all / 20,
            "{name}: too few points out of them"
        );
    }
}

/// The two heights a room's deckhead stands between (RoomSpace.Bounds) hold it over every
/// corner, side and middle of the boxes her decks' edges cut the room's grown area into,
/// where the decks over a point change.
#[test]
fn a_rooms_deckhead_stands_between_its_bounds() {
    for layout in ships() {
        let name = &layout.resource_name;
        let mut walls = RoomWalls::new(Arc::clone(&layout));
        let mut tried = 0;
        for room in &layout.rooms {
            let grown = room.area.grow(room_space::INSIDE);
            let (mut decks, mut slabs) = (Vec::new(), Vec::new());
            walls.roofing(room, grown, &mut decks, &mut slabs);
            let (lowest, highest) = room_space::bounds(&layout, room, grown, &decks, &slabs);
            let mut xs = vec![grown.position.x, grown.end().x];
            let mut zs = vec![grown.position.y, grown.end().y];
            for deck in &layout.platforms {
                xs.push(deck.area.position.x);
                xs.push(deck.area.end().x);
                zs.push(deck.area.position.y);
                zs.push(deck.area.end().y);
            }
            for x in within(xs, grown.position.x, grown.end().x) {
                for &z in &within(zs.clone(), grown.position.y, grown.end().y) {
                    let ceiling = walls.ceiling(room, x, z);
                    tried += 1;
                    assert!(
                        ceiling >= lowest && ceiling <= highest,
                        "{name}'s {}: its deckhead {ceiling} at {x}, {z} is not between {lowest} and {highest}",
                        room.name
                    );
                }
            }
        }
        assert!(
            tried > layout.rooms.len() * 9,
            "{name}: too few deckheads tried"
        );
    }
}

/// The cuts that fall in a side of an area, its ends among them, each once, low to high, and
/// the middles between them.
fn within(cuts: Vec<f64>, from: f64, to: f64) -> Vec<f64> {
    let mut kept: Vec<f64> = cuts.into_iter().filter(|&c| c >= from && c <= to).collect();
    kept.sort_by(f64::total_cmp);
    kept.dedup();
    let mut points: Vec<f64> = Vec::new();
    for cut in kept {
        if let Some(&last) = points.last() {
            points.push((last + cut) * 0.5);
        }
        points.push(cut);
    }
    points
}

/// The rule, the long way (ShipSpace.outdoors, negated): some room of hers holds the point
/// over its floor and under its deckhead.
fn holds(layout: &ShipLayout, rooms: &[usize], walls: &mut RoomWalls, at: Vec3) -> bool {
    let plan = Vec2::new(at.x, at.z);
    rooms.iter().any(|&index| {
        let room = &layout.rooms[index];
        at.y >= room.floor_height - room_space::INSIDE
            && room.area.grow(room_space::INSIDE).has_point(plan)
            && at.y <= walls.ceiling(room, at.x, at.z) + room_space::INSIDE
    })
}

/// The points tried round a room: its corners, edges and middle, at the heights where an
/// answer could turn.
fn points(layout: &ShipLayout, index: usize, walls: &mut RoomWalls) -> Vec<Vec3> {
    let room = &layout.rooms[index];
    let grown = room.area.grow(room_space::INSIDE);
    let (mut decks, mut slabs) = (Vec::new(), Vec::new());
    walls.roofing(room, grown, &mut decks, &mut slabs);
    let mut heights = Vec::new();
    around(&mut heights, room.floor_height - room_space::INSIDE);
    heights.push(room.floor_height + 1.0);
    around(
        &mut heights,
        room.floor_height + room_walls::OPEN_ROOM + room_space::INSIDE,
    );
    for &deck in &decks {
        around(
            &mut heights,
            layout.platforms[deck].height + room_space::INSIDE,
        );
    }
    for &slab in &slabs {
        around(
            &mut heights,
            layout.blockers[slab].bottom + room_space::INSIDE,
        );
    }
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let mut points = Vec::new();
    for x in across(grown.position.x, grown.end().x) {
        for z in across(grown.position.y, grown.end().y) {
            for &y in &heights {
                points.push(Vec3::new(x, y, z));
            }
        }
    }
    points
}

/// Points at random over her whole box, rooms or none (a fixed sequence of its own; Unity's
/// was `System.Random(298)`'s).
fn scatter(layout: &ShipLayout) -> Vec<Vec3> {
    let mut bx = Rect2::new(layout.rooms[0].area.position, Vec2::ZERO);
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for room in &layout.rooms {
        bx = bx.expand(room.area.position).expand(room.area.end());
        low = low.min(room.floor_height);
        high = high.max(room.floor_height + room_walls::OPEN_ROOM);
    }
    let mut state: u64 = 298;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..SCATTERED)
        .map(|_| {
            Vec3::new(
                bx.position.x - 1.0 + next() * (bx.size.x + 2.0),
                low - 1.0 + next() * (high - low + 4.0),
                bx.position.y - 1.0 + next() * (bx.size.y + 2.0),
            )
        })
        .collect()
}

/// A height and a hair either side of it.
fn around(heights: &mut Vec<f64>, height: f64) {
    heights.extend([height - HAIR, height, height + HAIR]);
}

/// Along a side of a room's grown area: its ends, a hair outside the low one and inside the
/// high one, and its middle.
fn across(from: f64, to: f64) -> [f64; 5] {
    [from - HAIR, from, (from + to) * 0.5, to - HAIR, to]
}
