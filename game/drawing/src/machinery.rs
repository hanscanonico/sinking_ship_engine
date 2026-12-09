//! What her machinery spaces hold, by the Godot game's EngineRoom and LinerBoiler (Unity's
//! `Machinery`): in each engine room or stokehold (RoomKinds), each machinery box on its floor —
//! a box thicker than a wall and taller than furniture, its middle in the room — is an engine
//! where it is the room's largest or its like, or two metres long or more and broad enough for
//! its cylinders; else a condenser where it is long and narrow, a pump or a dynamo where not;
//! its boilers are set in its forward bulkhead (EngineRoom.boilers), as many as the bulkhead
//! holds side by side, each the largest front its deckhead has room for, none in a doorway or
//! before a machine. In a liner's boiler room each machinery box is a double-ended Scotch
//! boiler, fired from each end with an aisle more than AISLE_LEAST wide before it
//! (LinerBoiler._fronts); a boiler room with no machinery is an engine room's, and a ship with
//! boiler rooms of her own has no boilers set in an engine room's bulkhead. In a room her data
//! names a turbine room, its largest box is the turbine. Read from her data alone; drawn only.
//! Her sides are sorted indoors or out by the sorting given (ShipDrawing.Indoors, C1's).

use crate::room_furniture;
use crate::room_kind::RoomKind;
use crate::room_sides::{self, Side};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Engine,
    Condenser,
    Auxiliary,
    Boiler,
    Turbine,
}

/// A room whose name has this in it holds a turbine: its largest machinery box.
pub(crate) const TURBINE_NAME: &str = "turbine";

/// A box taller than this on a room's floor is machinery (ShipSpace.FURNITURE_HEIGHT).
pub const FURNITURE_HEIGHT: f64 = 1.2;

/// An engine: at least this long, and this broad, else smaller machinery.
pub(crate) const ENGINE_LENGTH: f64 = 2.0;
pub(crate) const ENGINE_BREADTH: f64 = 1.4;

/// A box of smaller machinery this many times as long as it is broad, or more, is a condenser.
pub(crate) const CONDENSER_SHAPE: f64 = 2.5;

/// A boiler's end is fired where the aisle before it is wider than this.
pub(crate) const AISLE_LEAST: f64 = 1.0;

/// The boiler fronts set in a bulkhead, their radii, largest first (EngineRoom.BOILER_FRONTS).
pub const FRONTS: [f64; 4] = [1.0, 0.85, 0.65, 0.5];

/// Boilers stand along a bulkhead this far apart at least past their breadth, and keep this
/// clear of its ends.
pub(crate) const BOILER_GAP: f64 = 0.6;
pub(crate) const BOILER_ENDS: f64 = 0.2;

/// How deep a deck and its beams are under its height, over a boiler set in a bulkhead.
pub const BEAMS: f64 = 0.2;

/// A machinery box (its index among her blockers), the room it stands in, and what it is; a
/// boiler's ends that are fired (ways of her plan).
#[derive(Clone, Debug)]
pub struct Found<'a> {
    pub blocker: &'a ShipBlocker,
    pub index: usize,
    pub room: &'a ShipRoom,
    pub piece: Piece,
    pub fired: Vec<Vec2>,
}

/// A boiler set in a bulkhead: the side it is set in (its index among the space's sides), how
/// far along it its middle stands, and its front's radius.
#[derive(Clone, Debug)]
pub struct SetIn {
    pub side: usize,
    pub along: f64,
    pub radius: f64,
}

/// A machinery space of hers and what is in it.
#[derive(Clone, Debug)]
pub struct Space<'a> {
    pub room: &'a ShipRoom,
    pub room_index: usize,
    pub kind: RoomKind,
    pub machines: Vec<Found<'a>>,
    pub boilers: Vec<SetIn>,
    pub sides: Vec<Side>,
}

/// Every machinery space of a layout, in her rooms' order, with what is in it.
pub fn of<'a>(layout: &'a ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Space<'a>> {
    let mut spaces = Vec::new();
    let kinds = crate::room_kinds::of(layout, None);
    let mut boilers_own = vec![false; layout.blockers.len()];
    let mut boiler_rooms = false;
    for (index, kind) in kinds.iter().enumerate() {
        boiler_rooms = boiler_rooms
            || (*kind == RoomKind::Boiler
                && !machines_in(layout, &layout.rooms[index], &mut boilers_own).is_empty());
    }
    let mut taken = vec![false; layout.blockers.len()];
    for (index, room) in layout.rooms.iter().enumerate() {
        let kind = kinds[index];
        if kind != RoomKind::Engine && kind != RoomKind::Boiler {
            continue;
        }
        let mut space = Space {
            room,
            room_index: index,
            kind,
            machines: Vec::new(),
            boilers: Vec::new(),
            sides: room_sides::of(layout, room, index, indoors),
        };
        let boxes = machines_in(layout, room, &mut taken);
        let boilers = kind == RoomKind::Boiler && !boxes.is_empty();
        let mut largest: Option<usize> = None;
        for &b in &boxes {
            if largest.is_none_or(|l| {
                layout.blockers[b].area.get_area() > layout.blockers[l].area.get_area()
            }) {
                largest = Some(b);
            }
        }
        let turbine = room.name.to_lowercase().contains(TURBINE_NAME);
        for &b in &boxes {
            let blocker = &layout.blockers[b];
            let largest = largest.expect("boxes are not empty");
            let piece = if boilers {
                Piece::Boiler
            } else if turbine && b == largest {
                Piece::Turbine
            } else if alike(blocker, &layout.blockers[largest]) {
                Piece::Engine
            } else {
                piece_of(blocker)
            };
            let mut found = Found {
                blocker,
                index: b,
                room,
                piece,
                fired: Vec::new(),
            };
            if boilers {
                fire(layout, &mut found, room, &boxes);
            }
            space.machines.push(found);
        }

        // A ship with boiler rooms of her own has no boilers set in an engine room's bulkhead.
        if !boilers && !boiler_rooms {
            set_in_bulkhead(layout, &mut space, &boxes);
        }
        spaces.push(space);
    }
    spaces
}

/// The boxes drawn as her machinery, by index: what ShipDrawing leaves to these models.
pub fn drawn(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<usize> {
    of(layout, indoors)
        .iter()
        .flat_map(|s| s.machines.iter().map(|f| f.index))
        .collect()
}

/// What smaller or larger machinery a box is, by its shape.
pub fn piece_of(machine: &ShipBlocker) -> Piece {
    let size = machine.area.size;
    let longer = size.x.max(size.y);
    let shorter = size.x.min(size.y);
    if longer >= ENGINE_LENGTH && shorter >= ENGINE_BREADTH {
        return Piece::Engine;
    }
    if longer >= shorter * CONDENSER_SHAPE {
        Piece::Condenser
    } else {
        Piece::Auxiliary
    }
}

/// Whether a box is the size of another, each way within a tenth: a twin engine of the room's
/// largest machine.
pub fn alike(machine: &ShipBlocker, other: &ShipBlocker) -> bool {
    let a = machine.area.size;
    let b = other.area.size;
    let longer = a.x.max(a.y);
    let shorter = a.x.min(a.y);
    let tall = other.top - other.bottom;
    (longer - b.x.max(b.y)).abs() <= 0.1 * longer
        && (shorter - b.x.min(b.y)).abs() <= 0.1 * shorter
        && ((machine.top - machine.bottom) - tall).abs() <= 0.1 * tall
}

/// How many cylinders' bays an engine is drawn in along its length: as near square each as
/// they come.
pub(crate) fn bays(machine: &ShipBlocker) -> i32 {
    let size = machine.area.size;
    ((size.x.max(size.y) / size.x.min(size.y)).round() as i32).max(1)
}

/// The largest boiler front no larger than a radius, or NaN where even the least is.
pub(crate) fn front_for(room_for: f64) -> f64 {
    FRONTS
        .iter()
        .copied()
        .find(|&front| front <= room_for + 0.0001)
        .unwrap_or(f64::NAN)
}

/// The height of the lowest deck over a point of her plan, over a floor, a gallery's among them
/// (ShipSpace.ceiling); NaN under the sky.
pub fn deckhead(layout: &ShipLayout, point: Vec2, floor: f64) -> f64 {
    let mut lowest = f64::NAN;
    for platform in &layout.platforms {
        // C#'s !(height >= lowest): true while lowest is NaN.
        if platform.height > floor + 0.5
            && platform.contains(point.x, point.y)
            && (lowest.is_nan() || platform.height < lowest)
        {
            lowest = platform.height;
        }
    }
    lowest
}

fn machines_in(layout: &ShipLayout, room: &ShipRoom, taken: &mut [bool]) -> Vec<usize> {
    let mut found = Vec::new();
    for (index, blocker) in layout.blockers.iter().enumerate() {
        if blocker.shape == BlockerShape::Box
            && !room_furniture::is_wall(blocker)
            && !taken[index]
            && blocker.top - blocker.bottom > FURNITURE_HEIGHT
            && (blocker.bottom - room.floor_height).abs() < room_furniture::ON_FLOOR
            && room.area.has_point(blocker.area.get_center())
        {
            taken[index] = true;
            found.push(index);
        }
    }
    found
}

/// A boiler's fired ends: along her, each with an aisle wider than AISLE_LEAST before it to the
/// room's side or the next machine.
fn fire(layout: &ShipLayout, boiler: &mut Found, room: &ShipRoom, machines: &[usize]) {
    let area = boiler.blocker.area;
    let along_x = area.size.x >= area.size.y;
    let axis = if along_x { 0 } else { 1 };
    let other = 1 - axis;
    for way in [1.0, -1.0] {
        let face = if way > 0.0 {
            area.end()[axis]
        } else {
            area.position[axis]
        };
        let mut aisle = if way > 0.0 {
            room.area.end()[axis] - face
        } else {
            face - room.area.position[axis]
        };
        for &m in machines {
            let machine = &layout.blockers[m];
            let beside = machine.area.end()[other] <= area.position[other]
                || machine.area.position[other] >= area.end()[other];
            if m == boiler.index || beside {
                continue;
            }
            let gap = if way > 0.0 {
                machine.area.position[axis] - face
            } else {
                face - machine.area.end()[axis]
            };
            if gap >= 0.0 {
                aisle = aisle.min(gap);
            }
        }
        if aisle > AISLE_LEAST {
            boiler.fired.push(if along_x {
                Vec2::new(way, 0.0)
            } else {
                Vec2::new(0.0, way)
            });
        }
    }
}

/// The boilers set in a room's forward bulkhead (EngineRoom.boilers): only where machinery
/// stands in it.
fn set_in_bulkhead(layout: &ShipLayout, space: &mut Space, machines: &[usize]) {
    if machines.is_empty() {
        return;
    }
    for (index, side) in space.sides.iter().enumerate() {
        if side.outward.x <= 0.0 || side.length() < 1.0 {
            continue;
        }
        let middle = side.at(side.middle(), 0.0, 0.0);
        let deck = deckhead(
            layout,
            Vec2::new(middle.x, middle.z),
            space.room.floor_height,
        );
        let height = if deck.is_nan() {
            3.0
        } else {
            deck - space.room.floor_height - BEAMS
        };
        let radius = front_for((side.length() - BOILER_ENDS).min(height - 0.3) * 0.5);
        if radius.is_nan() {
            continue;
        }
        let count = (((side.length() - BOILER_ENDS) / (FRONTS[0] * 2.0 + BOILER_GAP)).floor()
            as i32)
            .max(1);
        for at in 0..count {
            let along = side.from + side.length() * (at as f64 + 0.5) / count as f64;
            let low = side.at(along - radius, 0.0, 0.0);
            let high = side.at(
                along + radius,
                0.0,
                crate::machinery_fittings::set_in_depth(radius),
            );
            let front = Rect2::new(
                Vec2::new(low.x.min(high.x), low.z.min(high.z)),
                Vec2::new(0.0, 0.0),
            )
            .expand(Vec2::new(low.x.max(high.x), low.z.max(high.z)));
            let mut clear = side.backed(
                along - radius,
                along + radius,
                0.0,
                height.min(radius * 2.0),
            );
            for &m in machines {
                clear = clear && !front.grow(0.05).intersects(layout.blockers[m].area, false);
            }
            if clear {
                space.boilers.push(SetIn {
                    side: index,
                    along,
                    radius,
                });
            }
        }
    }
}
