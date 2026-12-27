//! Sleeping rooms' walls dressed, in tools/models/cabins.py's models. Drawn only.

use crate::door_leaf::Leaf;
use crate::fittings::{Fittings, Kit};
use crate::furnishing;
use crate::furniture_fittings::{BERTH, BERTH_BOX};
use crate::furniture_kind::FurnitureKind;
use crate::room_furniture::{BERTH_LENGTH, BERTH_RISE, BERTH_WIDTH, SHORT_BERTH};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_walls::{self, RoomWalls, Wall, HEADROOM, OPEN_ROOM, SLIVER};
use crate::ship_drawing::DECK_THICKNESS;
use crate::survey::Survey;
use crate::wall_dresser::{Pane, WallDresser, FITTING_OUT};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeSet;
use std::sync::Arc;

pub use crate::wall_dresser::Placed;

pub const WASHSTAND: &str = "washstand";
pub const LOCKER: &str = "locker";
pub const CURTAINS: &str = "curtains";
pub const COAT: &str = "greatcoat";
pub const RACK: &str = "luggage_rack";
pub const PICTURE: &str = "picture";
pub const FOLDED: &str = "folded_berth";
pub const CHAIN: &str = "berth_chain";
pub(crate) const POST: &str = "berth_post";

const PARTS: [&str; 10] = [
    WASHSTAND, LOCKER, CURTAINS, COAT, RACK, PICTURE, FOLDED, CHAIN, POST, BERTH,
];
pub(crate) const CASTING: &[&str] = &[LOCKER, WASHSTAND, FOLDED];

/// Reach either side of the pivot as made (cabins.py): a washstand's towel rail on its right.
pub const WASH_LEFT: f64 = 0.31;
pub const WASH_RIGHT: f64 = 0.5;
pub const LOCKER_HALF: f64 = 0.32;
pub const COAT_HALF: f64 = 0.27;
pub const RACK_HALF: f64 = 0.55;
pub const RACK_TOP: f64 = 2.27;
const RACK_OUT: f64 = 0.28;
pub const PICTURE_HALF: f64 = 0.15;
pub(crate) const PICTURE_HEIGHT: f64 = 1.45;

/// Reach before and after its pivot along the wall, and top over the floor.
#[derive(Clone, Copy)]
struct Flat {
    part: &'static str,
    before: f64,
    after: f64,
    top: f64,
}

const WASHSTAND_FLAT: Flat = Flat {
    part: WASHSTAND,
    before: WASH_LEFT,
    after: WASH_RIGHT,
    top: 1.8,
};
const LOCKER_FLAT: Flat = Flat {
    part: LOCKER,
    before: LOCKER_HALF,
    after: LOCKER_HALF,
    top: 1.9,
};
const COAT_FLAT: Flat = Flat {
    part: COAT,
    before: COAT_HALF,
    after: COAT_HALF,
    top: 1.8,
};
const PICTURE_FLAT: Flat = Flat {
    part: PICTURE,
    before: PICTURE_HALF,
    after: PICTURE_HALF,
    top: PICTURE_HEIGHT + 0.12,
};
const FOLDED_FLAT: Flat = Flat {
    part: FOLDED,
    before: BERTH_LENGTH * 0.5,
    after: BERTH_LENGTH * 0.5,
    top: 1.7,
};

/// The curtains as made, from their middle; FRAME_CLEAR: a window's frame past its glass.
pub(crate) const CURTAIN_INNER: f64 = 0.2;
pub(crate) const CURTAIN_ROD: f64 = 0.3;
pub const CURTAIN_HEM: f64 = 0.3;
pub const CURTAIN_HALF: f64 = 0.413;
pub(crate) const FRAME_CLEAR: f64 = 0.1;

/// Where the wall is short, curtains may cover a window's frame down to this off its glass.
const FRAME_COVERED: f64 = 0.02;

/// A door's trim on the wall beside its doorway.
const DOOR_TRIM: f64 = 0.08;

/// An upper berth's foot over its floor (CabinDressing); a berth's box is room_furniture's.
pub(crate) const UPPER_BOTTOM: f64 = 1.72;
pub const POST_SIDE: f64 = 0.05;

/// Where a slung berth's chains meet it, from its middle.
pub(crate) const EYE_ALONG: f64 = 0.9;
pub(crate) const EYE_OUT: f64 = 0.64;
pub(crate) const EYE_UP: f64 = 0.4;

/// Least room under the deckhead for a slung berth's chains (LinerBerths.SLUNG).
pub(crate) const SLUNG: f64 = 0.5;

/// Over a body's height (the rules' 1.7), the lowest a berth is slung under a low deckhead.
pub(crate) const LOWEST_SLUNG: f64 = 1.75;

/// Berths along a wall (LinerBerths); a washstand and a locker under every FITTED-th.
pub(crate) const PITCH: f64 = BERTH_LENGTH + 0.3;
pub(crate) const SHORTEST: f64 = BERTH_LENGTH + 0.1;
pub const CORNER: f64 = BERTH_WIDTH + 0.05;
pub(crate) const DOORWAY_CLEAR: f64 = 0.15;
pub(crate) const FITTED: usize = 3;

/// Off a corner's walls, and between two berths, where LinerBerths' CORNER will not fit.
pub(crate) const SNUG: f64 = 0.03;
const SNUG_STEP: f64 = 0.05;

/// A folded berth where the door swings at the longer walls: few lengths, each its own mesh.
const SHORT_FOLDS: [f64; 2] = [1.5, 1.1];

/// Clear of a pane's middle either side; wall a folded berth takes beyond its length.
pub(crate) const GLASS_CLEAR: f64 = 0.45;
pub(crate) const FOLD_CLEAR: f64 = 0.1;

/// CabinDressing.BERTH_COUNTS.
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

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.shared();
    let placed = {
        let sorting = fittings.sorting();
        placements(fittings.survey(), sorting, Some(fittings.leaves()))
    };
    for placed in placed {
        let room = &layout.rooms[placed.room];
        let inside = fittings.inside_room(room);
        fittings.add(placed.part, placed.place, inside);
    }
}

/// The boxes drawn as upper berths: those ShipDrawing leaves to these models.
pub fn drawn(survey: &Survey) -> Vec<usize> {
    let layout = survey.layout();
    let mut walls = survey.walls();
    let kinds = survey.kinds();
    let mut found = Vec::new();
    for index in 0..layout.rooms.len() {
        if kinds[index] == RoomKind::Cabin && is_stateroom(&layout.rooms[index]) {
            found.extend(berths(&mut walls, &layout.rooms[index], UPPER_BOTTOM));
        }
    }
    found
}

pub fn is_stateroom(room: &ShipRoom) -> bool {
    room_kinds::says(&room.name, Says::Stateroom)
}

/// "three-berth …" gives 3; 0 when the name says none.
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

pub(crate) fn is_berth(blocker: &ShipBlocker) -> bool {
    let size = blocker.area.size;
    blocker.shape == BlockerShape::Box
        && (size.x.max(size.y) - BERTH_LENGTH).abs() < SLIVER
        && (size.x.min(size.y) - BERTH_WIDTH).abs() < SLIVER
        && (blocker.top - blocker.bottom - BERTH_RISE).abs() < SLIVER
}

pub fn berths(walls: &mut RoomWalls, room: &ShipRoom, over: f64) -> Vec<usize> {
    let layout = Arc::clone(walls.layout());
    walls
        .boxes_at(room, over)
        .into_iter()
        .filter(|&index| is_berth(&layout.blockers[index]))
        .collect()
}

pub fn placements(
    survey: &Survey,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    leaves: Option<&[Leaf]>,
) -> Vec<Placed> {
    let mut cabins = Cabins {
        work: WallDresser::new(survey, indoors, leaves),
    };
    cabins.dress();
    cabins.work.placed
}

fn span(span: (f64, f64)) -> f64 {
    span.1 - span.0
}

fn longest(open: &[(f64, f64)]) -> (f64, f64) {
    open.first().copied().unwrap_or((0.0, 0.0))
}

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

/// A part's pivot within a stretch: at its start (-1), its end (1) or its middle (0).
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

/// A berth's place along a wall, and where it hangs there: moved off a door's way, or not at all.
#[derive(Clone, Copy)]
struct Spot {
    wall: Wall,
    from: f64,
    long: f64,
    hung: Option<f64>,
}

struct Cabins<'s> {
    work: WallDresser<'s>,
}

impl<'s> std::ops::Deref for Cabins<'s> {
    type Target = WallDresser<'s>;
    fn deref(&self) -> &WallDresser<'s> {
        &self.work
    }
}

impl std::ops::DerefMut for Cabins<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.work
    }
}

impl Cabins<'_> {
    fn dress(&mut self) {
        let kinds = self.survey.kinds();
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
        self.find_glass();
        let bunked = self.bunked();
        let mut cabins = 0;
        let mut cuddies = 0;
        let mut staterooms = 0;
        for (index, kind) in kinds.iter().enumerate() {
            let glass = self.glass_of(index);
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
                RoomKind::Berths if bunked.contains(&index) => self.bunk_room(index, &glass),
                RoomKind::Berths => self.block(index, &glass),
                _ => {}
            }
        }
        self.sling_where_none();
    }

    /// The dormitories whose bunks or cots stand on the deck: none is slung over heads there.
    fn bunked(&mut self) -> BTreeSet<usize> {
        let layout = Arc::clone(&self.layout);
        let slept_in = |index: usize| {
            let name = &layout.blockers[index].name;
            matches!(
                FurnitureKind::named(name),
                Some(FurnitureKind::Bunk | FurnitureKind::Berth)
            )
        };
        if !(0..layout.blockers.len()).any(slept_in) {
            return BTreeSet::new();
        }
        let mut bunked = BTreeSet::new();
        for cells in furnishing::whole_rooms(&layout, &mut self.walls) {
            let stands = cells.iter().any(|&cell| {
                let boxes = self.walls.boxes_at(&layout.rooms[cell], 0.0);
                boxes.into_iter().any(slept_in)
            });
            if stands {
                bunked.extend(cells);
            }
        }
        bunked
    }

    /// A cabin with no floor for a berth (furnishing) given berths slung over heads instead.
    fn sling_where_none(&mut self) {
        let layout = Arc::clone(&self.layout);
        let kinds = self.survey.kinds();
        for cells in furnishing::whole_rooms(&layout, &mut self.walls) {
            if kinds[cells[0]] != RoomKind::Cabin || self.berthed(&cells) {
                continue;
            }
            let wanted = berths_named(&layout.rooms[cells[0]]).max(1) as usize;
            let mut left = wanted;
            for &cell in &cells {
                let spots = self.spots(cell);
                let hung = spots.into_iter().filter(|spot| spot.hung.is_some());
                for spot in hung.take(left) {
                    self.slung_berth(&spot.wall, spot.hung.unwrap_or(spot.from), 1.0, spot.long);
                    left -= 1;
                }
            }
            if left == wanted {
                self.fold_one(&cells);
            }
        }
    }

    /// A berth folded on a whole room's longest wall clear of panes and doors, what stood there moved.
    fn fold_one(&mut self, cells: &[usize]) {
        let mut left = Vec::new();
        for &cell in cells {
            let glass = self.glass_of(cell);
            left.extend(self.open_walls(cell, &glass, &[]));
        }
        let Some((which, at)) = best(&left) else {
            return;
        };
        let wall = left[which].0;
        let (from, to) = left[which].1.remove(at);
        let room = to - from - 2.0 * SNUG;
        let Some(long) = SHORT_FOLDS.into_iter().find(|&long| long <= room) else {
            return;
        };
        self.placed.retain(|placed| {
            !cells.contains(&placed.room) || ![WASHSTAND, LOCKER].contains(&placed.part)
        });
        self.put(
            FOLDED,
            wall.room,
            wall.at((from + to) * 0.5, 0.0, 0.0),
            wall.right(),
            wall.normal(),
            GVec3::new((long / BERTH_LENGTH) as f32, 1.0, 1.0),
            false,
            None,
        );
        for (_, open) in &mut left {
            for stretch in open {
                *stretch = (stretch.0 + FITTING_OUT, stretch.1 - FITTING_OUT);
            }
        }
        self.wash_and_lock(&mut left, cells[0]);
    }

    /// A berth on the floor, over it or folded against a wall, in any of a whole room's pieces.
    fn berthed(&mut self, cells: &[usize]) -> bool {
        let layout = Arc::clone(&self.layout);
        cells.iter().any(|&cell| {
            let room = &layout.rooms[cell];
            let mut boxes = self.walls.boxes_at(room, 0.0);
            boxes.extend(self.walls.boxes_at(room, UPPER_BOTTOM));
            let boxed = boxes.into_iter().any(|index| {
                let blocker = &layout.blockers[index];
                blocker.name == BERTH || is_berth(blocker)
            });
            let drawn = self.placed.iter().any(|placed| {
                placed.room == cell && (placed.part == BERTH || placed.part == FOLDED)
            });
            boxed || drawn
        })
    }

    /// A cabin below her main deck (RoomDressing._cabin).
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
        self.slung_berth(&berth, head + way * 0.02, way, BERTH_LENGTH);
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
        self.flat(WASHSTAND_FLAT, &stand, at, 0.0);
        let at = fit(
            &stand,
            stand.from + 0.08,
            stand.to - 0.08,
            LOCKER_HALF,
            LOCKER_HALF,
            if from_end { 1 } else { -1 },
        );
        self.flat(LOCKER_FLAT, &stand, at, 0.0);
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
                self.flat(PICTURE_FLAT, &berth, free, PICTURE_HEIGHT);
            }
            _ => {
                let away = if berth.end_by(hull) > berth.middle() {
                    -0.7
                } else {
                    0.7
                };
                self.flat(COAT_FLAT, &berth, berth.middle() + away, 0.0);
            }
        }
    }

    /// A cabin too narrow for furniture (CabinDressing.cuddy).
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
            self.flat(WASHSTAND_FLAT, &stand, wash, 0.0);
        }
        if room_for >= 1.5 {
            let at = if number.is_multiple_of(2) {
                other.0 + COAT_HALF + 0.05
            } else {
                other.1 - COAT_HALF - 0.05
            };
            self.flat(COAT_FLAT, &stand, at, 0.0);
        } else if (COAT_HALF * 2.0 + 0.05..WASH_LEFT + WASH_RIGHT + 0.1).contains(&room_for) {
            self.flat(COAT_FLAT, &stand, (other.0 + other.1) * 0.5, 0.0);
        }
    }

    /// CabinDressing.stateroom.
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
        let mut left = self.open_walls(room, glass, &standing);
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

        self.wash_and_lock(&mut left, number);
    }

    /// The Godot game stands no locker here.
    fn wash_and_lock(&mut self, left: &mut [(Wall, Vec<(f64, f64)>)], number: usize) {
        for flat in [WASHSTAND_FLAT, LOCKER_FLAT] {
            let Flat { before, after, .. } = flat;
            let Some((which, at)) = best(left) else {
                continue;
            };
            if span(left[which].1[at]) < before + after + 0.1 {
                continue;
            }
            let (from, to) = left[which].1[at];
            let wall = left[which].0;
            let middle = fit(&wall, from, to, before, after, 0);
            if self.flat(flat, &wall, middle, 0.0) {
                left[which].1[at] = if number.is_multiple_of(2) {
                    (from, middle - before.max(after) - 0.05)
                } else {
                    (middle + before.max(after) + 0.05, to)
                };
            }
        }
    }

    /// Each of a room's walls and its stretches free of `standing`, windows and leaves.
    fn open_walls(
        &mut self,
        room: usize,
        glass: &[Pane],
        standing: &[usize],
    ) -> Vec<(Wall, Vec<(f64, f64)>)> {
        let walls = self.walls.of(room);
        walls
            .into_iter()
            .map(|wall| (wall, self.open(&wall, glass, Some(standing))))
            .collect()
    }

    /// Between bunks standing on the deck, a washstand and a locker to each.
    fn bunk_room(&mut self, room: usize, glass: &[Pane]) {
        self.curtained(glass);
        let layout = Arc::clone(&self.layout);
        let standing = self.walls.boxes_at(&layout.rooms[room], 0.0);
        let count = |kind: FurnitureKind| {
            let named = |index: &&usize| layout.blockers[**index].name == kind.name();
            standing.iter().filter(named).count()
        };
        let bunks = count(FurnitureKind::Bunk) + count(FurnitureKind::Berth);
        let washed = usize::from(bunks > 0 && count(FurnitureKind::WashBasin) == 0);
        let mut left = self.open_walls(room, glass, &standing);
        for (flat, most) in [(WASHSTAND_FLAT, washed), (LOCKER_FLAT, bunks)] {
            for _ in 0..most {
                let Some((which, at)) = best(&left) else {
                    return;
                };
                let (wall, (from, to)) = (left[which].0, left[which].1[at]);
                if to - from < flat.before + flat.after + 0.1 {
                    break;
                }
                let middle = fit(&wall, from + 0.05, to, flat.before, flat.after, -1);
                self.flat(flat, &wall, middle, 0.0);
                left[which].1[at] = (from + 0.05 + flat.before + flat.after, to);
            }
        }
    }

    /// LinerBerths.build.
    fn block(&mut self, room: usize, glass: &[Pane]) {
        for (number, spot) in self.spots(room).into_iter().enumerate() {
            let Spot {
                wall,
                from,
                long,
                hung,
            } = spot;
            if let Some(from) = hung {
                self.slung_berth(&wall, from, 1.0, long);
            }
            let middle = from + long * 0.5;
            if number % FITTED == 0 && !by_glass(&wall, from, glass) {
                self.flat(WASHSTAND_FLAT, &wall, middle - 0.45, 0.0);
                self.flat(LOCKER_FLAT, &wall, middle + 0.55, 0.0);
            }
        }
        self.curtained(glass);
    }

    /// LinerBerths.spots: none over a stair, over furniture or too near the deckhead.
    fn spots(&mut self, room: usize) -> Vec<Spot> {
        let mut found: Vec<Spot> = Vec::new();
        let area = self.layout.rooms[room].area;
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
            let first = found.len();
            for index in 0..count {
                let from = start + index as f64 * PITCH;
                if self.slings(&wall, from, BERTH_LENGTH) {
                    found.push(Spot {
                        wall,
                        from,
                        long: BERTH_LENGTH,
                        hung: Some(from),
                    });
                }
            }
            self.out_of_the_way(&mut found[first..], (from, to));
        }
        if found.iter().all(|spot| spot.hung.is_none()) {
            let snug = self.snugly(room);
            if found.is_empty() || !snug.is_empty() {
                return snug;
            }
        }
        found
    }

    /// Whether a berth has a place over heads there, whatever doors do.
    fn slings(&mut self, wall: &Wall, from: f64, long: f64) -> bool {
        let lies = wall.rect(from, from + long, 0.0, BERTH_WIDTH);
        !self
            .walls
            .over_a_ramp(lies, wall.floor - 0.5, wall.floor + 2.4)
            && !self.over_furniture(lies, wall.floor)
            && self.slung_at(wall, from + long * 0.5).is_some()
    }

    /// One wall's berths moved along it, within `ends`, off where a door lies or swings.
    fn out_of_the_way(&mut self, spots: &mut [Spot], ends: (f64, f64)) {
        for at in 0..spots.len() {
            let Spot {
                wall, from, long, ..
            } = spots[at];
            let lies = wall.rect(from, from + long, 0.0, BERTH_WIDTH);
            if !self.swept(lies, wall.floor) {
                continue;
            }
            let free = self.unswept(&wall, ends.0, ends.1, BERTH_WIDTH);
            let mut places: Vec<f64> = free
                .into_iter()
                .filter(|(a, b)| b - a >= long)
                .map(|(a, b)| from.clamp(a, b - long))
                .filter(|a| {
                    let others = spots.iter().enumerate().filter(|&(other, _)| other != at);
                    others
                        .filter_map(|(_, other)| other.hung)
                        .all(|other| (other - a).abs() >= long + SNUG)
                })
                .collect();
            places.sort_by(|a, b| (a - from).abs().total_cmp(&(b - from).abs()));
            spots[at].hung = places.into_iter().find(|&a| self.slings(&wall, a, long));
        }
    }

    /// As long as fits a room too small for whole berths.
    fn snugly(&mut self, room: usize) -> Vec<Spot> {
        let cuts = ((BERTH_LENGTH - SHORT_BERTH) / SNUG_STEP).round() as usize;
        (0..=cuts)
            .map(|cut| self.snug_spots(room, BERTH_LENGTH - cut as f64 * SNUG_STEP))
            .find(|found| !found.is_empty())
            .unwrap_or_default()
    }

    /// A room too small to keep LinerBerths' corners clear: berths from its corners, none crossing.
    fn snug_spots(&mut self, room: usize, long: f64) -> Vec<Spot> {
        let area = self.layout.rooms[room].area;
        let mut walls = self.walls.of(room);
        walls.sort_by(|a, b| {
            b.length()
                .total_cmp(&a.length())
                .then(a.side.cmp(&b.side))
                .then(a.from.total_cmp(&b.from))
        });
        let mut found = Vec::new();
        let mut lain: Vec<Rect2> = Vec::new();
        for wall in walls {
            let (low, high) = if wall.along_x() {
                (area.position.x, area.end().x)
            } else {
                (area.position.y, area.end().y)
            };
            let clear_of = |end: f64, corner: f64| {
                if (end - corner).abs() < 0.2 {
                    SNUG
                } else {
                    DOORWAY_CLEAR
                }
            };
            let from = wall.from + clear_of(wall.from, low);
            let to = wall.to - clear_of(wall.to, high);
            for a in [from, to - long] {
                let lies = wall.rect(a, a + long, 0.0, BERTH_WIDTH);
                if a < from - SLIVER
                    || a + long > to + SLIVER
                    || lain.iter().any(|other| other.intersects(lies, false))
                    || self.swept(lies, wall.floor)
                    || !self.slings(&wall, a, long)
                {
                    continue;
                }
                lain.push(lies.grow(SNUG));
                found.push(Spot {
                    wall,
                    from: a,
                    long,
                    hung: Some(a),
                });
                break;
            }
        }
        found
    }

    /// Over its floor a berth hangs there: a head's height, lower under a low deckhead.
    fn slung_at(&mut self, wall: &Wall, middle: f64) -> Option<f64> {
        let hook = wall.on_plan(middle, wall.half + BERTH_WIDTH * 0.5);
        let layout = Arc::clone(&self.layout);
        let head = self.berth_head(&layout.rooms[wall.room], hook) - wall.floor;
        let rise = HEADROOM.min(head - SLUNG);
        (rise >= LOWEST_SLUNG).then_some(rise)
    }

    /// A deckhouse whose roof is no deck in her data keeps an uncovered room's headroom.
    fn berth_head(&mut self, room: &ShipRoom, at: Vec2) -> f64 {
        let head = self.deckhead(room, at);
        if head.is_nan() {
            room.floor_height + OPEN_ROOM - DECK_THICKNESS as f64
        } else {
            head
        }
    }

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

    /// Over a head's height, a chain from each end up to its deckhead; `long` as cut.
    fn slung_berth(&mut self, wall: &Wall, head: f64, way: f64, long: f64) {
        let cut = long / BERTH_LENGTH;
        let middle = head + way * long * 0.5;
        let Some(rise) = self.slung_at(wall, middle) else {
            return;
        };
        let at = wall.at(middle, rise, BERTH_WIDTH * 0.5);
        self.put(
            BERTH,
            wall.room,
            at,
            wall.right() * -way,
            wall.normal(),
            GVec3::new(cut as f32, 1.0, 1.0),
            true,
            None,
        );
        let layout = Arc::clone(&self.layout);
        for end in [-1.0, 1.0] {
            let eye = wall.at(middle + end * EYE_ALONG * cut, rise + EYE_UP, EYE_OUT);
            let ceiling = self.berth_head(&layout.rooms[wall.room], Vec2::new(eye.x, eye.z));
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

    /// A post at each outer corner down to the berth under it or the floor.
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

    fn folded_berth(&mut self, wall: &Wall, middle: f64) {
        self.flat(FOLDED_FLAT, wall, middle, 0.0);
    }

    /// Over a head's height, where the deckhead leaves it room.
    fn hang_rack(&mut self, wall: &Wall, along: f64) -> bool {
        let at = wall.on_plan(along, wall.half + 0.15);
        let layout = Arc::clone(&self.layout);
        if self.berth_head(&layout.rooms[wall.room], at) < wall.floor + RACK_TOP {
            return false;
        }
        let (from, to) = (along - RACK_HALF, along + RACK_HALF);
        if from < wall.from
            || to > wall.to
            || self.swept(wall.rect(from, to, 0.0, RACK_OUT), wall.floor)
        {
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

    /// None at a porthole: its deadlight swings up where the rod would run (unlike Godot's).
    fn curtained(&mut self, glass: &[Pane]) {
        for pane in glass {
            if pane.porthole {
                continue;
            }
            let Some(clear) = self.curtain_clear(pane) else {
                continue;
            };
            let normal = pane.normal();
            let right = Vec2::new(normal.y, -normal.x);
            let scale = GVec3::new(
                ((pane.wide * 0.5 + clear) / CURTAIN_INNER) as f32,
                1.0,
                ((pane.high * 0.5 + FRAME_CLEAR + 0.02) / CURTAIN_ROD) as f32,
            );
            let under = CURTAIN_HEM * scale.z as f64;
            let floor = self.layout.rooms[pane.room].floor_height;
            if pane.centre.y - under < floor + 0.05 {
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

    /// How far past its glass a window's curtains hang drawn, their rod on its own stretch of wall.
    fn curtain_clear(&mut self, pane: &Pane) -> Option<f64> {
        let runs = self.walls.of(pane.room);
        let on = |wall: &&Wall| wall.side == pane.side && wall.from < pane.along;
        let wall = runs.iter().filter(on).find(|wall| pane.along < wall.to)?;
        let ends = (wall.from + DOOR_TRIM, wall.to - DOOR_TRIM);
        let free = self.unswept(wall, ends.0, ends.1, FITTING_OUT);
        let (from, to) = free
            .into_iter()
            .find(|&(from, to)| from < pane.along && pane.along < to)?;
        let room = (pane.along - from).min(to - pane.along);
        let clear = room * CURTAIN_INNER / CURTAIN_HALF - pane.wide * 0.5;
        // Two widths alone: each is a mesh of its own, and a draw call.
        [FRAME_CLEAR, FRAME_COVERED]
            .into_iter()
            .find(|&fits| clear >= fits)
    }

    /// Set down only where nothing stands before it.
    fn flat(&mut self, flat: Flat, wall: &Wall, along: f64, height: f64) -> bool {
        let Flat {
            part,
            before,
            after,
            top,
        } = flat;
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

    /// No blocker, stair or door's leaf before the stretch between the heights.
    fn free(&mut self, wall: &Wall, a: f64, b: f64, low: f64, high: f64) -> bool {
        let strip = wall.rect(a, b, 0.0, FITTING_OUT);
        if !self
            .walls
            .clear(strip, wall.floor + low, wall.floor + high.max(low + 0.1))
        {
            return false;
        }
        !self.swept(strip, wall.floor)
    }

    /// Clear stretches up to a head, longest first (CabinDressing._open_stretch, _clear_stretch).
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
            let area = room_walls::plan_of(blocker);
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
        let leaves = self.leaves.unwrap_or_default().iter();
        cuts.extend(leaves.filter_map(|leaf| leaf.along(strip, floor, wall.along_x())));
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
}

/// Whether a pane is under the berth, where its washstand and locker would stand.
fn by_glass(wall: &Wall, from: f64, glass: &[Pane]) -> bool {
    glass.iter().any(|pane| {
        pane.side == wall.side
            && pane.along + pane.wide * 0.5 > from - 0.1
            && pane.along - pane.wide * 0.5 < from + 2.0
    })
}
