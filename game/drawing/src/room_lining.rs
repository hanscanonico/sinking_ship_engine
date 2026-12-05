//! Each room's lining (Unity's `RoomLining`).
//!
//! What it works out when first asked (each room's lining per kind of cell, its deckhead) it
//! keeps, so its questions are `&mut self`; a builder's closures hold it behind a mutex.

use crate::paint::{Lining, ShipPaint};
use crate::room_kind::RoomKind;
use crate::room_kinds;
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How high over its floor a dado rises: the Godot game's cabin finish's rail.
pub const DADO_HEIGHT: f64 = 0.95;

/// How far under a point a floor may lie, and over a deckhead it may be, for the point to be
/// in the room.
pub const REACH: f64 = 0.12;

/// The headroom of a room no deck covers, in metres.
pub const OPEN_HEAD: f64 = 4.0;

/// A deck lower than this over a room's floor is no deckhead of it.
pub const LEAST_HEAD: f64 = 1.0;

/// The ship's own cabin finish: cream matchboard over a dark panelled dado, on boards.
pub const CABIN: Lining = Lining::new(
    ShipPaint::CabinWall,
    ShipPaint::CabinFloor,
    ShipPaint::CabinWall,
    Some(ShipPaint::Panelling),
);

/// Her machinery's: grey-green plate over chequer plate.
pub const MACHINERY: Lining = Lining::new(
    ShipPaint::EngineWall,
    ShipPaint::EngineFloor,
    ShipPaint::EngineWall,
    None,
);

/// A hold's: rough timber round and over worn planks.
pub const HOLD: Lining = Lining::new(
    ShipPaint::HoldLining,
    ShipPaint::HoldFloor,
    ShipPaint::HoldLining,
    None,
);

/// A tank's, a store's, a void's: worn steel over worn planks.
pub const BARE: Lining = Lining::new(
    ShipPaint::HoldWall,
    ShipPaint::HoldFloor,
    ShipPaint::HoldWall,
    None,
);

const fn plain(wall: ShipPaint, floor: ShipPaint, overhead: ShipPaint) -> Lining {
    Lining::new(wall, floor, overhead, None)
}

/// Each room's lining (Lining), by its kind (RoomKinds) and its name, as the Godot game lines
/// it (RoomDressing._linings and the liner dressers' linings()): an engine room's grey-green
/// plate over chequer plate, a hold's rough timber, a wheelhouse panelled in teak, a dining
/// saloon's white enamel over a panelled dado, a public room's own panelling — mahogany in a
/// smoking room, walnut in a restaurant, oak on a landing —, a first-class corridor's white
/// over a dado on a carpet, white glazed tile in a bath and the rooms of her service, pine
/// in third class's berths; and every other room the ship's own, cream over a dark panelled
/// dado on boards. And the room a point of her stands in, so a face is painted in the
/// lining of the room it looks into (ShipDrawing.Line).
pub struct RoomLining {
    layout: Arc<ShipLayout>,
    index: RoomIndex,
    kinds: Vec<RoomKind>,
    heads: Vec<f64>,
    /// Per room and kind of cell, its lining (For), worked out when first asked for: her
    /// drawing asks it of every face it paints inside her.
    linings: Vec<Option<Lining>>,
}

impl RoomLining {
    /// Her rooms' linings, a narrow room a passage or a cuddy by its doorways, given.
    pub fn new(
        layout: Arc<ShipLayout>,
        doorways: Option<&mut dyn FnMut(usize) -> i32>,
    ) -> RoomLining {
        let rooms = layout.rooms.len();
        RoomLining {
            index: RoomIndex::new(Arc::clone(&layout)),
            kinds: room_kinds::of(&layout, doorways),
            heads: vec![f64::NAN; rooms],
            linings: vec![None; rooms * CellKind::COUNT as usize],
            layout,
        }
    }

    /// Every room's kind, in her rooms' order.
    pub fn kinds(&self) -> &[RoomKind] {
        &self.kinds
    }

    /// The room a point of her space stands in — over its floor, under its deckhead —, or -1:
    /// of the rooms whose area holds it, the one with the highest floor under it.
    pub fn room_at(&mut self, ship_point: Vec3) -> i32 {
        let room = self.index.room_around(ship_point, REACH);
        if room == -1 || ship_point.y > self.head(room as usize) + REACH {
            return -1;
        }
        room
    }

    /// The lining of the room a point stands in, in a cell of a kind; the cell's own where it
    /// is in none.
    pub fn at(&mut self, ship_point: Vec3, cell: CellKind) -> Lining {
        let room = self.room_at(ship_point);
        self.in_room(room, cell)
    }

    /// The lining of one of her rooms (RoomAt) in a cell of a kind; the cell's own for -1, no
    /// room (Unity's `In`).
    pub fn in_room(&mut self, room: i32, cell: CellKind) -> Lining {
        if room == -1 {
            return of_cell(cell);
        }
        let slot = room as usize * CellKind::COUNT as usize + cell as usize;
        if let Some(kept) = self.linings[slot] {
            return kept;
        }
        let room = room as usize;
        let made = for_room(self.kinds[room], &self.layout.rooms[room].name, cell);
        self.linings[slot] = Some(made);
        made
    }

    /// The lining of one of her rooms, in the cell over the middle of its floor.
    pub fn of_room(&self, room: usize, cells: &CellMap) -> Lining {
        let of = &self.layout.rooms[room];
        let middle: Vec2 = of.area.get_center();
        let cell = cells.cell_at(Vec3::new(middle.x, of.floor_height + 1.0, middle.y));
        let kind = if cell == CellMap::NONE {
            CellKind::Accommodation
        } else {
            cells.structure().cells[cell as usize].kind
        };
        for_room(self.kinds[room], &of.name, kind)
    }

    /// The height of the dado rail of the room a point stands in, in her space; NaN where it
    /// has no dado.
    pub fn dado_at(&mut self, ship_point: Vec3, cell: CellKind) -> f64 {
        let room = self.room_at(ship_point);
        self.dado_in(room, cell)
    }

    /// The height of the dado rail of one of her rooms (RoomAt) in a cell of a kind, in her
    /// space; NaN where it has none, or for -1, no room.
    pub fn dado_in(&mut self, room: i32, cell: CellKind) -> f64 {
        if room == -1 || self.in_room(room, cell).dado.is_none() {
            return f64::NAN;
        }
        self.layout.rooms[room as usize].floor_height + DADO_HEIGHT
    }

    /// A room's deckhead: the highest, over its corners and its middle, of the lowest deck
    /// over each at least LeastHead over its floor — or OpenHead over its floor where none is.
    fn head(&mut self, index: usize) -> f64 {
        if !self.heads[index].is_nan() {
            return self.heads[index];
        }
        let room = &self.layout.rooms[index];
        let area = room.area.grow(-0.02);
        let points = [
            area.position,
            area.end(),
            Vec2::new(area.position.x, area.end().y),
            Vec2::new(area.end().x, area.position.y),
            area.get_center(),
        ];
        let mut head = room.floor_height;
        for point in points {
            let mut over = room.floor_height + OPEN_HEAD;
            for platform in &self.layout.platforms {
                if platform.height >= room.floor_height + LEAST_HEAD
                    && platform.height < over
                    && platform.contains(point.x, point.y)
                {
                    over = platform.height;
                }
            }
            head = head.max(over);
        }
        self.heads[index] = head;
        head
    }
}

/// What a room of a kind and a name lines itself with, in a cell of a kind (Unity's `For`). A
/// room of no kind of its own — a passage, a cuddy, a cabin, a saloon, a room in steerage —
/// keeps the ship's own: cream over a dado where people live, and in her machinery's spaces
/// and her holds' the cell's (OfCell), where the Godot game's cream walls would stand among
/// boilers.
pub fn for_room(kind: RoomKind, name: &str, cell: CellKind) -> Lining {
    let named = name.to_lowercase();
    use ShipPaint as P;
    match kind {
        RoomKind::Engine | RoomKind::Boiler | RoomKind::Shaft | RoomKind::Steering => MACHINERY,
        RoomKind::Vehicle => plain(P::EngineWall, P::EngineWall, P::EngineWall),
        RoomKind::Hold => HOLD,
        RoomKind::Tank | RoomKind::Locker => BARE,
        RoomKind::Helm => plain(P::Panelling, P::CabinFloor, P::CabinWall),
        RoomKind::Dining => Lining::new(
            P::CabinWall,
            if named.contains("first") {
                P::Carpet
            } else {
                P::CabinFloor
            },
            P::CabinWall,
            Some(P::Panelling),
        ),
        RoomKind::Public | RoomKind::Staircase => public(&named),
        RoomKind::FirstCorridor => {
            Lining::new(P::CabinWall, P::Carpet, P::CabinWall, Some(P::Panelling))
        }
        // A gymnasium's floor is a chequer of linoleum tiles, not a galley's red quarry
        // tile: under its two lamps the red stood black down its length (#279).
        RoomKind::Service => plain(
            P::WallTile,
            if named.contains("gymnasium") {
                P::FloorTile
            } else {
                P::QuarryTile
            },
            P::Ceiling,
        ),
        RoomKind::Bath => plain(P::WallTile, P::FloorTile, P::Ceiling),
        RoomKind::Squash => plain(P::CabinWall, P::CabinFloor, P::Ceiling),
        RoomKind::Berths => {
            if named.contains("officers") {
                CABIN
            } else if named.contains("third") {
                Lining::new(P::Pine, P::CabinFloor, P::CabinWall, Some(P::Panelling))
            } else {
                plain(P::CabinWall, P::CabinFloor, P::CabinWall)
            }
        }
        _ => of_cell(cell),
    }
}

/// A cell's own lining, for a face in no room: by what her structure says the cell is.
pub fn of_cell(cell: CellKind) -> Lining {
    match cell {
        CellKind::Accommodation => CABIN,
        CellKind::Machinery => MACHINERY,
        _ => BARE,
    }
}

/// A public room's, by the first of LinerPublic.STYLES its name holds: the panelling the
/// Godot game draws over its walls, here its lining. Third class's rooms enamel; a landing
/// and an entrance oak; the smoking room mahogany and the restaurant walnut; the lounge,
/// the reading room, the reception room and the café pale; a carpet in the first class's.
fn public(named: &str) -> Lining {
    use ShipPaint as P;
    if named.contains("third-class entrance")
        || named.contains("third-class smoking")
        || named.contains("general room")
        || named.contains("open space")
    {
        return plain(P::CabinWall, P::CabinFloor, P::CabinWall);
    }
    if named.contains("staircase") || named.contains("entrance") {
        return plain(P::OakPanelling, P::CabinFloor, P::CabinWall);
    }
    if named.contains("smoking") {
        return plain(P::Panelling, P::CabinFloor, P::CabinWall);
    }
    if named.contains("lounge") || named.contains("reading") || named.contains("library") {
        return Lining::new(P::CabinWall, P::Carpet, P::CabinWall, Some(P::OakPanelling));
    }
    if named.contains("café") {
        return plain(P::CabinWall, P::CabinFloor, P::CabinWall);
    }
    if named.contains("restaurant") {
        return plain(P::Panelling, P::Carpet, P::CabinWall);
    }
    if named.contains("reception") {
        return plain(P::CabinWall, P::Carpet, P::CabinWall);
    }
    CABIN
}
