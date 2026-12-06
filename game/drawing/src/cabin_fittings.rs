//! The walls of the rooms people sleep in dressed (the Godot game's CabinDressing and
//! LinerBerths), in the models of tools/models/cabins.py, from her data alone (Unity's
//! `CabinFittings`):
//!
//! a cabin below her main deck (RoomKind::Steerage) a berth slung over a head's height along
//! one of its side walls, a washstand by her side and a locker by the door on the other,
//! and by turns a luggage rack, a picture or a coat; a cabin too narrow for furniture
//! (Cuddy) its berth folded up flat on the long wall with the most room, a luggage rack
//! over it, a washstand and a coat across; a traced stateroom (Cabin, named a stateroom or
//! a third-class room) its upper berths on their posts, the berths its name counts that
//! no box stands for folded flat on its walls, a washstand and a locker where a wall has
//! room left; a block of berths (Berths) berths slung along every wall long enough, a
//! washstand and a locker under every third. Curtains are drawn back from each of their
//! windows.
//!
//! Under a head's height everything stands flat on a wall, on a stretch of it with nothing
//! standing before it — no box, no stair, no pane, no door's leaf lying open (Fittings::
//! leaves) —, so nothing stands in a body's way where her data says it can walk; a slung
//! berth hangs over a head's height, where the deckhead leaves room for its chains, and an
//! upper berth fills the box of hers it stands for. Drawn only (D6).
//!
//! Ported against Unity's: rooms and blockers are held by their index in her layout.

use crate::axes;
use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::furniture_fittings::{BERTH, BERTH_BOX};
use crate::room_kind::RoomKind;
use crate::room_walls::{self, RoomWalls, Wall, HEADROOM, OUTWARD, SLIVER};
use crate::ship_drawing::DECK_THICKNESS;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const WASHSTAND: &str = "washstand";
pub const LOCKER: &str = "locker";
pub const CURTAINS: &str = "curtains";
pub const COAT: &str = "coat";
pub const RACK: &str = "luggage_rack";
pub const PICTURE: &str = "picture";
pub const FOLDED: &str = "folded_berth";
pub const CHAIN: &str = "berth_chain";
pub const POST: &str = "berth_post";

const PARTS: [&str; 10] = [
    WASHSTAND, LOCKER, CURTAINS, COAT, RACK, PICTURE, FOLDED, CHAIN, POST, BERTH,
];

/// Each wall fitting's reach along its wall either side of its pivot, as made
/// (tools/models/cabins.py): a washstand's towel rail on its right.
pub const WASH_LEFT: f64 = 0.3;
pub const WASH_RIGHT: f64 = 0.5;
pub const LOCKER_HALF: f64 = 0.32;
pub const COAT_HALF: f64 = 0.25;
pub const RACK_HALF: f64 = 0.55;
pub const RACK_TOP: f64 = 2.27;
pub const PICTURE_HALF: f64 = 0.15;
pub const PICTURE_HEIGHT: f64 = 1.45;

/// The curtains as made: their inner edges this far either side of their middle, their rod this
/// far over it and their hems this far under; how far past a window's glass its frame reaches.
pub const CURTAIN_INNER: f64 = 0.2;
pub const CURTAIN_ROD: f64 = 0.3;
pub const CURTAIN_HEM: f64 = 0.3;
pub const FRAME_CLEAR: f64 = 0.1;

/// How far out of its wall anything under a head's height stands at most.
pub const FLAT: f64 = 0.12;

/// A berth: its length and breadth (RoomDressing.BERTH), its box's height, and an upper's foot
/// over its floor (CabinDressing).
pub const BERTH_LENGTH: f64 = 1.9;
pub const BERTH_WIDTH: f64 = 0.7;
pub const BERTH_RISE: f64 = 0.44;
pub const UPPER_BOTTOM: f64 = 1.72;
pub const POST_SIDE: f64 = 0.05;

/// Where a slung berth's chains meet it, from its middle: along it, out of its wall and over
/// its foot.
pub const EYE_ALONG: f64 = 0.9;
pub const EYE_OUT: f64 = 0.64;
pub const EYE_UP: f64 = 0.4;

/// A slung berth's board stands this far under its deckhead at least, for its chains
/// (LinerBerths.SLUNG).
pub const SLUNG: f64 = 0.5;

/// Berths along a wall (LinerBerths): this far apart, on a stretch this long at least, this
/// clear of a corner and of a doorway; a washstand and a locker under every FITTED-th.
pub const PITCH: f64 = BERTH_LENGTH + 0.3;
pub const SHORTEST: f64 = BERTH_LENGTH + 0.1;
pub const CORNER: f64 = BERTH_WIDTH + 0.05;
pub const DOORWAY_CLEAR: f64 = 0.15;
pub const FITTED: usize = 3;

/// How far either side of a pane's middle a fitting keeps clear of it, how far out from a wall
/// what stands there leaves no room for one, how much wall a folded berth takes beyond its
/// length.
pub const GLASS_CLEAR: f64 = 0.45;
pub const FITTING_OUT: f64 = 0.15;
pub const FOLD_CLEAR: f64 = 0.1;

/// The names of the traced staterooms, and the counts a name's first word gives
/// (CabinDressing.STATEROOMS, BERTH_COUNTS).
const STATEROOMS: [&str; 2] = ["stateroom", "third-class room"];

const COUNTS: [(&str, i32); 9] = [
    ("single", 1),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("eight", 8),
    ("ten", 10),
];

/// One part set down: which, where, the room it dresses (by index); whether it hangs wholly
/// over a head's height; the box it fills (by index), if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub room: usize,
    pub overhead: bool,
    pub blocker: Option<usize>,
}

/// A pane in a room's side: where on the room's wall face its middle is, the way into the
/// room, its side, how far along it, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub room: usize,
    pub side: usize,
    pub along: f64,
    pub centre: Vec3,
    pub porthole: bool,
    pub wide: f64,
    pub high: f64,
}

impl Pane {
    pub fn normal(&self) -> Vec2 {
        -OUTWARD[self.side]
    }
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.shared();
    let placed = {
        let indoors = fittings.indoors();
        let sorting = indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool);
        placements(
            layout,
            sorting,
            Some(fittings.leaves()),
            Some(fittings.leaves_at()),
        )
    };
    for placed in placed {
        let room = &layout.rooms[placed.room];
        let middle = room.area.get_center();
        let inside = fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y));
        fittings.add(placed.part, placed.place, inside);
    }
}

/// The boxes drawn as upper berths, by index: those ShipDrawing leaves to these models.
pub fn drawn(layout: &Arc<ShipLayout>) -> Vec<usize> {
    let mut walls = RoomWalls::new(Arc::clone(layout));
    let kinds = walls.kinds().to_vec();
    let mut found = Vec::new();
    for index in 0..layout.rooms.len() {
        if kinds[index] == RoomKind::Cabin && is_stateroom(&layout.rooms[index]) {
            found.extend(berths(&mut walls, &layout.rooms[index], UPPER_BOTTOM));
        }
    }
    found
}

/// Whether a room is a traced stateroom, by its name.
pub fn is_stateroom(room: &ShipRoom) -> bool {
    let named = room.name.to_lowercase();
    STATEROOMS.iter().any(|word| named.contains(word))
}

/// How many berths a room's name says it sleeps ("three-berth …"), or 0.
pub fn berths_named(room: &ShipRoom) -> i32 {
    let named = room.name.to_lowercase();
    let Some(dash) = named.find("-berth") else {
        return 0;
    };
    if dash == 0 {
        return 0;
    }
    let first = &named[..dash];
    COUNTS
        .iter()
        .find(|(word, _)| *word == first)
        .map_or(0, |&(_, count)| count)
}

/// Whether a blocker is a berth's box: a berth's footprint, BERTH_RISE tall.
pub fn is_berth(blocker: &ShipBlocker) -> bool {
    let size = blocker.area.size;
    blocker.shape == BlockerShape::Box
        && (size.x.max(size.y) - BERTH_LENGTH).abs() < SLIVER
        && (size.x.min(size.y) - BERTH_WIDTH).abs() < SLIVER
        && (blocker.top - blocker.bottom - BERTH_RISE).abs() < SLIVER
}

/// A room's berth boxes standing so far over its floor, by index.
pub fn berths(walls: &mut RoomWalls, room: &ShipRoom, over: f64) -> Vec<usize> {
    let layout = Arc::clone(walls.layout());
    walls
        .boxes_at(room, over)
        .into_iter()
        .filter(|&index| is_berth(&layout.blockers[index]))
        .collect()
}

/// Every part the rooms people sleep in are dressed in, each with its place; a door's leaves
/// lie open over the rectangles given, at their sills.
pub fn placements(
    layout: &Arc<ShipLayout>,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) -> Vec<Placed> {
    let mut dresser = Dresser {
        placed: Vec::new(),
        layout: Arc::clone(layout),
        indoors,
        leaves,
        leaves_at,
        walls: RoomWalls::new(Arc::clone(layout)),
        glass: BTreeMap::new(),
    };
    dresser.dress();
    dresser.placed
}

/// The panes of a layout's portholes and windows, each in the room it looks into.
pub fn glass(layout: &ShipLayout, walls: &mut RoomWalls) -> Vec<Pane> {
    let mut panes = Vec::new();
    let Some(structure) = &layout.structure else {
        return panes;
    };
    for opening in &structure.openings {
        let porthole = opening.kind == OpeningKind::Porthole;
        let axis = opening.facing();
        if (!porthole && opening.kind != OpeningKind::Window) || (axis != 0 && axis != 2) {
            continue;
        }
        let along_x = axis == 2;
        let ports = if porthole {
            crate::house_trim::ports(opening)
        } else {
            vec![opening.clone()]
        };
        for port in &ports {
            let c = port.centre;
            let along = if along_x { c.x } else { c.z };
            let plane = if along_x { c.z } else { c.x };
            let wide = if along_x { port.size.x } else { port.size.z };
            for (index, room) in layout.rooms.iter().enumerate() {
                if c.y < room.floor_height + 0.3
                    || c.y > room.floor_height + 2.4
                    || !room.area.grow(0.7).has_point(Vec2::new(c.x, c.z))
                {
                    continue;
                }
                let low = if along_x {
                    room.area.position.x
                } else {
                    room.area.position.y
                };
                let high = if along_x {
                    room.area.end().x
                } else {
                    room.area.end().y
                };
                if along < low + 0.2 || along > high - 0.2 {
                    continue;
                }
                let sides: [usize; 2] = if along_x { [0, 2] } else { [1, 3] };
                for side in sides {
                    let line = room_walls::line_of(room, side);
                    let inward = -OUTWARD[side];
                    let depth = (plane - line) * if along_x { inward.y } else { inward.x };
                    if !(-0.6..=0.3).contains(&depth) {
                        continue;
                    }
                    let mut face = depth.max(0.0);
                    for run in walls.of(index) {
                        if run.side == side && along >= run.from && along <= run.to {
                            face = run.half;
                        }
                    }
                    let on = room_walls::on_side(room, side, along, face);
                    panes.push(Pane {
                        room: index,
                        side,
                        along,
                        centre: Vec3::new(on.x, c.y, on.y),
                        porthole,
                        wide,
                        high: port.size.y,
                    });
                }
            }
        }
    }
    panes
}

fn span(span: (f64, f64)) -> f64 {
    span.1 - span.0
}

fn longest(open: &[(f64, f64)]) -> (f64, f64) {
    open.first().copied().unwrap_or((0.0, 0.0))
}

/// The wall and the stretch of it with the most room left, or None.
fn best(left: &[(Wall, Vec<(f64, f64)>)]) -> Option<(usize, usize)> {
    let mut found = None;
    let mut most = 0.0;
    for (which, (_, open)) in left.iter().enumerate() {
        for (at, &stretch) in open.iter().enumerate() {
            if span(stretch) > most {
                most = span(stretch);
                found = Some((which, at));
            }
        }
    }
    found
}

/// Where along a wall the pivot of a part reaching so far before and after it stands, within a
/// stretch: at its start (-1), its end (1) or its middle (0).
fn fit(wall: &Wall, from: f64, to: f64, before: f64, after: f64, at: i32) -> f64 {
    let right = wall.right();
    let sign = if wall.along_x() { right.x } else { right.y };
    let low = if sign > 0.0 { before } else { after };
    let high = if sign > 0.0 { after } else { before };
    if at < 0 {
        return from + low;
    }
    if at > 0 {
        to - high
    } else {
        (from + to) * 0.5 + (low - high) * 0.5
    }
}

/// The work of dressing one layout's rooms: what it reads once, and what it has set down.
struct Dresser<'s> {
    placed: Vec<Placed>,
    layout: Arc<ShipLayout>,
    indoors: Option<&'s dyn Fn(GVec3) -> bool>,
    leaves: Option<&'s [Rect2]>,
    leaves_at: Option<&'s [f64]>,
    walls: RoomWalls,
    glass: BTreeMap<usize, Vec<Pane>>,
}

impl Dresser<'_> {
    fn dress(&mut self) {
        let kinds = self.walls.kinds().to_vec();
        let any = kinds.iter().any(|kind| {
            matches!(
                kind,
                RoomKind::Steerage | RoomKind::Cuddy | RoomKind::Cabin | RoomKind::Berths
            )
        });
        if !any {
            return;
        }
        let layout = Arc::clone(&self.layout);
        for pane in glass(&layout, &mut self.walls) {
            self.glass.entry(pane.room).or_default().push(pane);
        }
        let mut cabins = 0;
        let mut cuddies = 0;
        let mut staterooms = 0;
        for (index, kind) in kinds.iter().enumerate() {
            let glass = self.glass.get(&index).cloned().unwrap_or_default();
            match kind {
                RoomKind::Steerage => {
                    self.cabin(index, cabins, &glass);
                    cabins += 1;
                }
                RoomKind::Cuddy => {
                    self.cuddy(index, cuddies, &glass);
                    cuddies += 1;
                }
                RoomKind::Cabin => {
                    if is_stateroom(&layout.rooms[index]) {
                        self.stateroom(index, staterooms, &glass);
                        staterooms += 1;
                    }
                }
                RoomKind::Berths => self.block(index, &glass),
                _ => {}
            }
        }
    }

    /// A cabin below her main deck, the number-th (RoomDressing._cabin).
    fn cabin(&mut self, room: usize, number: usize, glass: &[Pane]) {
        let around = self.walls.of(room);
        let mut hull = -1;
        for wall in &around {
            if self.outdoors_beyond(wall) {
                hull = wall.side as i32;
            }
        }
        let mut door = -1;
        for side in 0..4usize {
            if side as i32 == hull {
                continue;
            }
            for gap in self.walls.gaps(room, side) {
                if self.walls.beyond(room, side, gap) != -1 {
                    door = side as i32;
                }
            }
        }
        let sides: Vec<Wall> = around
            .iter()
            .filter(|wall| {
                wall.side as i32 != hull
                    && wall.side as i32 != door
                    && wall.length() >= BERTH_LENGTH + 0.1
            })
            .copied()
            .collect();
        self.curtained(glass);
        if hull == -1 || door == -1 || sides.len() < 2 {
            return;
        }
        let hull = hull as usize;
        let berth = sides[number % 2];
        let stand = sides[(number + 1) % 2];
        let head = berth.end_by(hull);
        let way = if (head - berth.from).abs() < 1e-9 {
            1.0
        } else {
            -1.0
        };
        self.slung_berth(&berth, head + way * 0.02, way);
        let wash = stand.end_by(hull);
        let from_end = (wash - stand.from).abs() < 1e-9;
        let at = fit(
            &stand,
            stand.from + 0.05,
            stand.to - 0.05,
            WASH_LEFT,
            WASH_RIGHT,
            if from_end { -1 } else { 1 },
        );
        self.wall_part(WASHSTAND, &stand, at, 0.0, WASH_LEFT, WASH_RIGHT, 1.8);
        let at = fit(
            &stand,
            stand.from + 0.08,
            stand.to - 0.08,
            LOCKER_HALF,
            LOCKER_HALF,
            if from_end { 1 } else { -1 },
        );
        self.wall_part(LOCKER, &stand, at, 0.0, LOCKER_HALF, LOCKER_HALF, 1.9);
        match number % 3 {
            0 => {
                for wall in &around {
                    if wall.side as i32 == door
                        && wall.length() >= RACK_HALF * 2.0 + 0.1
                        && self.hang_rack(wall, wall.middle())
                    {
                        break;
                    }
                }
            }
            1 => {
                let free = if berth.end_by(hull) == berth.from {
                    berth.to - 0.5
                } else {
                    berth.from + 0.5
                };
                self.wall_part(
                    PICTURE,
                    &berth,
                    free,
                    PICTURE_HEIGHT,
                    PICTURE_HALF,
                    PICTURE_HALF,
                    PICTURE_HEIGHT + 0.12,
                );
            }
            _ => {
                let away = if berth.end_by(hull) > berth.middle() {
                    -0.7
                } else {
                    0.7
                };
                self.wall_part(
                    COAT,
                    &berth,
                    berth.middle() + away,
                    0.0,
                    COAT_HALF,
                    COAT_HALF,
                    1.8,
                );
            }
        }
    }

    /// A cabin too narrow for furniture, the number-th (CabinDressing.cuddy).
    fn cuddy(&mut self, room: usize, number: usize, glass: &[Pane]) {
        let area = self.layout.rooms[room].area;
        let along_x = area.size.x >= area.size.y;
        let mut longs = Vec::new();
        let mut clear = Vec::new();
        for wall in self.walls.of(room) {
            if wall.along_x() == along_x {
                longs.push(wall);
                clear.push(longest(&self.open(&wall, glass, None)));
            }
        }
        self.curtained(glass);
        if longs.len() < 2 {
            return;
        }
        let first = if span(clear[0]) >= span(clear[1]) {
            0
        } else {
            1
        };
        let berth = longs[first];
        let stretch = clear[first];
        if span(stretch) >= BERTH_LENGTH + 0.1 {
            let middle = (stretch.0 + stretch.1) * 0.5;
            self.folded_berth(&berth, middle);
            self.hang_rack(&berth, middle);
        }
        let stand = longs[1 - first];
        let other = clear[1 - first];
        let room_for = span(other);
        if room_for >= WASH_LEFT + WASH_RIGHT + 0.1 {
            let wash = fit(
                &stand,
                other.0 + 0.05,
                other.1 - 0.05,
                WASH_LEFT,
                WASH_RIGHT,
                if number.is_multiple_of(2) { 1 } else { -1 },
            );
            self.wall_part(WASHSTAND, &stand, wash, 0.0, WASH_LEFT, WASH_RIGHT, 1.8);
        }
        if room_for >= 1.5 {
            let at = if number.is_multiple_of(2) {
                other.0 + COAT_HALF + 0.05
            } else {
                other.1 - COAT_HALF - 0.05
            };
            self.wall_part(COAT, &stand, at, 0.0, COAT_HALF, COAT_HALF, 1.8);
        } else if (COAT_HALF * 2.0 + 0.05..WASH_LEFT + WASH_RIGHT + 0.1).contains(&room_for) {
            self.wall_part(
                COAT,
                &stand,
                (other.0 + other.1) * 0.5,
                0.0,
                COAT_HALF,
                COAT_HALF,
                1.8,
            );
        }
    }

    /// A traced stateroom (CabinDressing.stateroom): its uppers on their posts, its other
    /// berths folded, a washstand and a locker where a wall has room.
    fn stateroom(&mut self, room: usize, number: usize, glass: &[Pane]) {
        let layout = Arc::clone(&self.layout);
        let the_room = &layout.rooms[room];
        let lowers = berths(&mut self.walls, the_room, 0.0);
        let uppers = berths(&mut self.walls, the_room, UPPER_BOTTOM);
        for &upper in &uppers {
            self.upper_berth(room, upper, &lowers);
        }
        self.curtained(glass);
        let mut standing = self.walls.boxes_at(the_room, 0.0);
        standing.extend_from_slice(&uppers);
        let mut left: Vec<(Wall, Vec<(f64, f64)>)> = Vec::new();
        for wall in self.walls.of(room) {
            let open = self.open(&wall, glass, Some(&standing));
            left.push((wall, open));
        }
        let folds = (berths_named(the_room) - lowers.len() as i32 - uppers.len() as i32).max(0);
        for _ in 0..folds {
            let Some((which, at)) = best(&left) else {
                break;
            };
            if span(left[which].1[at]) < BERTH_LENGTH + FOLD_CLEAR {
                break;
            }
            let (from, to) = left[which].1[at];
            let start = from + FOLD_CLEAR * 0.5;
            let wall = left[which].0;
            self.folded_berth(&wall, start + BERTH_LENGTH * 0.5);
            left[which].1[at] = (start + BERTH_LENGTH, to);
        }

        // A washstand on the longest stretch left, a locker on the next (the Godot game stands
        // no locker here).
        for (part, before, after, top) in [
            (WASHSTAND, WASH_LEFT, WASH_RIGHT, 1.8),
            (LOCKER, LOCKER_HALF, LOCKER_HALF, 1.9),
        ] {
            let Some((which, at)) = best(&left) else {
                continue;
            };
            if span(left[which].1[at]) < before + after + 0.1 {
                continue;
            }
            let (from, to) = left[which].1[at];
            let wall = left[which].0;
            let middle = fit(&wall, from, to, before, after, 0);
            if self.wall_part(part, &wall, middle, 0.0, before, after, top) {
                left[which].1[at] = if number.is_multiple_of(2) {
                    (from, middle - before.max(after) - 0.05)
                } else {
                    (middle + before.max(after) + 0.05, to)
                };
            }
        }
    }

    /// A block of berths (LinerBerths.build): berths slung along its walls, a washstand and a
    /// locker under every third, curtains at its portholes.
    fn block(&mut self, room: usize, glass: &[Pane]) {
        for (number, (wall, from)) in self.spots(room).into_iter().enumerate() {
            self.slung_berth(&wall, from, 1.0);
            let middle = from + BERTH_LENGTH * 0.5;
            if number % FITTED == 0 && !by_glass(&wall, from, glass) {
                self.wall_part(
                    WASHSTAND,
                    &wall,
                    middle - 0.45,
                    0.0,
                    WASH_LEFT,
                    WASH_RIGHT,
                    1.8,
                );
                self.wall_part(
                    LOCKER,
                    &wall,
                    middle + 0.55,
                    0.0,
                    LOCKER_HALF,
                    LOCKER_HALF,
                    1.9,
                );
            }
        }
        self.curtained(glass);
    }

    /// Where a block of berths hangs its berths (LinerBerths.spots): PITCH apart along each
    /// stretch of its walls long enough, none over a stair, over furniture or too near its
    /// deckhead.
    fn spots(&mut self, room: usize) -> Vec<(Wall, f64)> {
        let mut found = Vec::new();
        let area = self.layout.rooms[room].area;
        let floor = self.layout.rooms[room].floor_height;
        for wall in self.walls.of(room) {
            let low = if wall.along_x() {
                area.position.x
            } else {
                area.position.y
            };
            let high = if wall.along_x() {
                area.end().x
            } else {
                area.end().y
            };
            let from = wall.from
                + if wall.from - low < 0.2 {
                    CORNER
                } else {
                    DOORWAY_CLEAR
                };
            let to = wall.to
                - if high - wall.to < 0.2 {
                    CORNER
                } else {
                    DOORWAY_CLEAR
                };
            if to - from < SHORTEST {
                continue;
            }
            let count = ((to - from - SHORTEST) / PITCH).floor() as i32 + 1;
            let start = from + (to - from - (count - 1) as f64 * PITCH - BERTH_LENGTH) * 0.5;
            for index in 0..count {
                let a = start + index as f64 * PITCH;
                let lies = wall.rect(a, a + BERTH_LENGTH, 0.0, BERTH_WIDTH);
                if self.walls.over_a_ramp(lies, floor - 0.5, floor + 2.4)
                    || self.over_furniture(lies, floor)
                    || !self.hangs(&wall, a + BERTH_LENGTH * 0.5)
                {
                    continue;
                }
                found.push((wall, a));
            }
        }
        found
    }

    /// Whether a berth slung on a wall with its middle so far along it has its deckhead high
    /// enough over it.
    fn hangs(&mut self, wall: &Wall, middle: f64) -> bool {
        let hook = wall.at(middle, 0.0, BERTH_WIDTH * 0.5);
        let layout = Arc::clone(&self.layout);
        let ceiling =
            self.walls.ceiling(&layout.rooms[wall.room], hook.x, hook.z) - DECK_THICKNESS as f64;
        ceiling >= wall.floor + HEADROOM + SLUNG
    }

    /// Whether something lower than a head stands on a floor under an area: a berth slung there
    /// would stand over it.
    fn over_furniture(&mut self, area: Rect2, floor: f64) -> bool {
        let layout = Arc::clone(&self.layout);
        self.walls.near(area).into_iter().any(|index| {
            let blocker = &layout.blockers[index];
            blocker.shape == BlockerShape::Box
                && (blocker.bottom - floor).abs() < SLIVER
                && !room_walls::is_wall(blocker)
                && blocker.top < floor + 1.5
                && blocker.area.intersects(area, false)
        })
    }

    /// A berth slung over a head's height along a wall, its head so far along it and its foot
    /// BERTH_LENGTH the way given, a chain from each end up to its deckhead.
    fn slung_berth(&mut self, wall: &Wall, head: f64, way: f64) {
        let middle = head + way * BERTH_LENGTH * 0.5;
        if !self.hangs(wall, middle) {
            return;
        }
        let at = wall.at(middle, HEADROOM, BERTH_WIDTH * 0.5);
        self.put(
            BERTH,
            wall.room,
            at,
            wall.right() * -way,
            wall.normal(),
            GVec3::ONE,
            true,
            None,
        );
        let layout = Arc::clone(&self.layout);
        for end in [-1.0, 1.0] {
            let eye = wall.at(middle + end * EYE_ALONG, HEADROOM + EYE_UP, EYE_OUT);
            let ceiling =
                self.walls.ceiling(&layout.rooms[wall.room], eye.x, eye.z) - DECK_THICKNESS as f64;
            if ceiling > eye.y + 0.05 {
                self.put(
                    CHAIN,
                    wall.room,
                    eye,
                    wall.right(),
                    wall.normal(),
                    GVec3::new(1.0, 1.0, (ceiling - eye.y) as f32),
                    true,
                    None,
                );
            }
        }
    }

    /// An upper berth in its box, its back to its wall, on a post at each outer corner down to
    /// the berth under it or the floor.
    fn upper_berth(&mut self, room: usize, upper: usize, lowers: &[usize]) {
        let layout = Arc::clone(&self.layout);
        let the_room = &layout.rooms[room];
        let the_box = &layout.blockers[upper];
        let centre = the_box.area.get_center();
        let off = the_room.area.get_center() - centre;
        let along_x = the_box.area.size.x >= the_box.area.size.y;
        let normal = if along_x {
            Vec2::new(0.0, if off.y >= 0.0 { 1.0 } else { -1.0 })
        } else {
            Vec2::new(if off.x >= 0.0 { 1.0 } else { -1.0 }, 0.0)
        };
        let along = Vec2::new(normal.y, -normal.x);
        let size = the_box.area.size;
        let scale = GVec3::new(
            (size.x.max(size.y) / BERTH_BOX.x as f64) as f32,
            (size.x.min(size.y) / BERTH_BOX.y as f64) as f32,
            ((the_box.top - the_box.bottom) / BERTH_BOX.z as f64) as f32,
        );
        self.put(
            BERTH,
            room,
            Vec3::new(centre.x, the_box.bottom, centre.y),
            along,
            normal,
            scale,
            false,
            Some(upper),
        );
        let mut foot = the_room.floor_height;
        for &lower in lowers {
            let lower = &layout.blockers[lower];
            if lower.area.intersects(the_box.area, false) {
                foot = foot.max(lower.top);
            }
        }
        let outer = centre + normal * (BERTH_WIDTH * 0.5 - POST_SIDE * 0.5);
        for end in [-1.0, 1.0] {
            let at = outer + along * (end * (BERTH_LENGTH * 0.5 - POST_SIDE * 0.5));
            self.put(
                POST,
                room,
                Vec3::new(at.x, foot, at.y),
                along,
                normal,
                GVec3::new(1.0, 1.0, (the_box.bottom - foot) as f32),
                false,
                Some(upper),
            );
        }
    }

    /// A berth folded flat on a wall with its middle so far along it.
    fn folded_berth(&mut self, wall: &Wall, middle: f64) {
        self.wall_part(
            FOLDED,
            wall,
            middle,
            0.0,
            BERTH_LENGTH * 0.5,
            BERTH_LENGTH * 0.5,
            1.7,
        );
    }

    /// A luggage rack on a wall about a distance along it, over a head's height, where its
    /// deckhead leaves it room.
    fn hang_rack(&mut self, wall: &Wall, along: f64) -> bool {
        let at = wall.at(along, 0.0, 0.15);
        let layout = Arc::clone(&self.layout);
        if self.walls.ceiling(&layout.rooms[wall.room], at.x, at.z) - (DECK_THICKNESS as f64)
            < wall.floor + RACK_TOP
        {
            return false;
        }
        if along - RACK_HALF < wall.from || along + RACK_HALF > wall.to {
            return false;
        }
        self.put(
            RACK,
            wall.room,
            wall.at(along, 0.0, 0.0),
            wall.right(),
            wall.normal(),
            GVec3::ONE,
            true,
            None,
        );
        true
    }

    /// Curtains drawn back from each window, clear of its frame, their rod over it. A porthole
    /// has none: its deadlight swings up over it, where their rod would run (the Godot game's
    /// portholes have no deadlight, and hang curtains at every one).
    fn curtained(&mut self, glass: &[Pane]) {
        for pane in glass {
            if pane.porthole {
                continue;
            }
            let normal = pane.normal();
            let right = Vec2::new(normal.y, -normal.x);
            let scale = GVec3::new(
                ((pane.wide * 0.5 + FRAME_CLEAR) / CURTAIN_INNER) as f32,
                1.0,
                ((pane.high * 0.5 + FRAME_CLEAR + 0.02) / CURTAIN_ROD) as f32,
            );
            let under = CURTAIN_HEM * scale.z as f64;
            let floor = self.layout.rooms[pane.room].floor_height;
            if pane.centre.y - under < floor + 0.05 || self.behind(floor, pane.centre, pane.wide) {
                continue;
            }
            self.put(
                CURTAINS,
                pane.room,
                pane.centre,
                right,
                normal,
                scale,
                false,
                None,
            );
        }
    }

    /// A part flat on a wall with its pivot so far along it and so high, reaching so far before
    /// and after along it and up to top: set down only where nothing stands before it.
    #[allow(clippy::too_many_arguments)]
    fn wall_part(
        &mut self,
        part: &'static str,
        wall: &Wall,
        along: f64,
        height: f64,
        before: f64,
        after: f64,
        top: f64,
    ) -> bool {
        // Its reach along the wall, by which way its across runs along the side's coordinate.
        let right = wall.right();
        let sign = if wall.along_x() { right.x } else { right.y };
        let a = along - if sign > 0.0 { before } else { after };
        let b = along + if sign > 0.0 { after } else { before };
        if a < wall.from - 0.001 || b > wall.to + 0.001 || !self.free(wall, a, b, height, top) {
            return false;
        }
        self.put(
            part,
            wall.room,
            wall.at(along, height, 0.0),
            wall.right(),
            wall.normal(),
            GVec3::ONE,
            height >= HEADROOM,
            None,
        );
        true
    }

    /// Whether nothing stands before a stretch of a wall from one height over its floor to
    /// another: no blocker, no stair, no door's leaf.
    fn free(&mut self, wall: &Wall, a: f64, b: f64, low: f64, high: f64) -> bool {
        let strip = wall.rect(a, b, 0.0, FITTING_OUT);
        if !self
            .walls
            .clear(strip, wall.floor + low, wall.floor + high.max(low + 0.1))
        {
            return false;
        }
        !self.leaf_over(strip, wall.floor)
    }

    fn leaf_over(&self, strip: Rect2, floor: f64) -> bool {
        let (Some(leaves), Some(leaves_at)) = (self.leaves, self.leaves_at) else {
            return false;
        };
        leaves
            .iter()
            .zip(leaves_at)
            .any(|(leaf, &at)| (at - floor).abs() < 0.3 && leaf.grow(0.05).intersects(strip, false))
    }

    /// Whether a door's leaf lies open over a pane's place.
    fn behind(&self, floor: f64, centre: Vec3, wide: f64) -> bool {
        let spot = Rect2::new(Vec2::new(centre.x, centre.z), Vec2::ZERO)
            .grow(wide * 0.5 + FRAME_CLEAR + 0.2);
        self.leaf_over(spot, floor)
    }

    /// The stretches along a wall nothing stands before up to a head's height, a fitting's depth
    /// out — nor any of the boxes given there, nor a pane within GLASS_CLEAR, nor a door's leaf
    /// (CabinDressing._open_stretch and _clear_stretch) —, longest first.
    fn open(&mut self, wall: &Wall, glass: &[Pane], standing: Option<&[usize]>) -> Vec<(f64, f64)> {
        let mut cuts: Vec<(f64, f64)> = Vec::new();
        let strip = wall.rect(wall.from, wall.to, 0.0, FITTING_OUT);
        let floor = wall.floor;
        let layout = Arc::clone(&self.layout);
        for index in self.walls.near(strip) {
            let blocker = &layout.blockers[index];
            let given = standing.is_some_and(|standing| standing.contains(&index));
            if !given && (blocker.top <= floor + SLIVER || blocker.bottom >= floor + HEADROOM) {
                continue;
            }
            let area = if blocker.shape == BlockerShape::Box {
                blocker.area
            } else {
                Rect2::new(
                    blocker.centre - Vec2::new(blocker.radius, blocker.radius),
                    Vec2::new(blocker.radius * 2.0, blocker.radius * 2.0),
                )
            };
            if !strip.grow(-SLIVER).intersects(area, false) {
                continue;
            }
            cuts.push(if wall.along_x() {
                (area.position.x, area.end().x)
            } else {
                (area.position.y, area.end().y)
            });
        }
        for ramp in &layout.ramps {
            if ramp.area.intersects(strip, false)
                && ramp.base() < floor + HEADROOM
                && ramp.start_height.max(ramp.end_height) > floor
            {
                cuts.push(if wall.along_x() {
                    (ramp.area.position.x, ramp.area.end().x)
                } else {
                    (ramp.area.position.y, ramp.area.end().y)
                });
            }
        }
        for pane in glass {
            if pane.side == wall.side {
                let clear = GLASS_CLEAR.max(pane.wide * 0.5 + 0.25);
                cuts.push((pane.along - clear, pane.along + clear));
            }
        }
        if let (Some(leaves), Some(leaves_at)) = (self.leaves, self.leaves_at) {
            for (leaf, &at) in leaves.iter().zip(leaves_at) {
                let leaf = leaf.grow(0.05);
                if (at - floor).abs() < 0.3 && leaf.intersects(strip, false) {
                    cuts.push(if wall.along_x() {
                        (leaf.position.x, leaf.end().x)
                    } else {
                        (leaf.position.y, leaf.end().y)
                    });
                }
            }
        }
        // C#'s List.Sort is unstable; cuts of the same start give the same stretches either way.
        cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut open = Vec::new();
        let mut reached = wall.from;
        cuts.push((wall.to, wall.to));
        for (from, to) in cuts {
            let end = from.min(wall.to);
            if end - reached > 0.05 {
                open.push((reached, end));
            }
            reached = reached.max(to);
        }
        open.sort_by(|x, y| span(*y).total_cmp(&span(*x)));
        open
    }

    /// Whether what stands beyond a wall, at a body's middle, is outdoors: her side.
    fn outdoors_beyond(&self, wall: &Wall) -> bool {
        let Some(indoors) = self.indoors else {
            return false;
        };
        let beyond = wall.on_plan(wall.middle(), -wall.half - 0.3);
        !indoors(axes::point_of(beyond.x, wall.floor + 1.0, beyond.y))
    }

    /// A part set down at a point of her ship space, its across and its front ways of her plan,
    /// scaled along its own axes.
    #[allow(clippy::too_many_arguments)]
    fn put(
        &mut self,
        part: &'static str,
        room: usize,
        at: Vec3,
        across: Vec2,
        front: Vec2,
        scale: GVec3,
        overhead: bool,
        blocker: Option<usize>,
    ) {
        let place = stand_scaled(axes::point(at), way(across), way(front), GVec3::Y, scale);
        self.placed.push(Placed {
            part,
            place,
            room,
            overhead,
            blocker,
        });
    }
}

/// Whether a pane is in a wall under a berth hung from a distance along it, where its
/// washstand and locker would stand.
fn by_glass(wall: &Wall, from: f64, glass: &[Pane]) -> bool {
    glass.iter().any(|pane| {
        pane.side == wall.side
            && pane.along + pane.wide * 0.5 > from - 0.1
            && pane.along - pane.wide * 0.5 < from + 2.0
    })
}
