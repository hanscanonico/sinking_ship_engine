//! Each room's lining, kept once worked out: a builder's closures hold it behind a mutex.

use crate::lift_look::{self, Shaft};
use crate::paint::{Lining, ShipPaint};
use crate::public_fittings::{self, Style};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// The Godot game's cabin finish's rail.
pub const DADO_HEIGHT: f64 = 0.95;

/// How far a point may stand under its room's floor, or over its deckhead, and be in it.
pub const REACH: f64 = 0.12;

/// Metres, where no deck covers a room.
pub(crate) const OPEN_HEAD: f64 = 4.0;

/// A deck lower over a room's floor is no deckhead of it.
pub(crate) const LEAST_HEAD: f64 = 1.0;

pub const CABIN: Lining = Lining::new(
    ShipPaint::CabinWall,
    ShipPaint::CabinFloor,
    ShipPaint::CabinWall,
    Some(ShipPaint::Panelling),
);

pub const MACHINERY: Lining = Lining::new(
    ShipPaint::EngineWall,
    ShipPaint::EngineFloor,
    ShipPaint::EngineWall,
    None,
);

pub const HOLD: Lining = Lining::new(
    ShipPaint::HoldLining,
    ShipPaint::HoldFloor,
    ShipPaint::HoldLining,
    None,
);

/// A room kept cold: boards painted white over its cork, its frames behind them (ADR 0266).
pub const COLD: Lining = Lining::new(
    ShipPaint::CabinWall,
    ShipPaint::HoldFloor,
    ShipPaint::CabinWall,
    None,
);

/// A tank's, a store's, a void's.
pub const BARE: Lining = Lining::new(
    ShipPaint::HoldWall,
    ShipPaint::HoldFloor,
    ShipPaint::HoldWall,
    None,
);

/// Her plating all round: a double bottom has no boards to walk on.
pub const TANK: Lining = Lining::new(
    ShipPaint::HoldWall,
    ShipPaint::HoldWall,
    ShipPaint::HoldWall,
    None,
);

/// A lift's shaft, seen through its gates.
pub const SHAFT: Lining = BARE;

const fn plain(wall: ShipPaint, floor: ShipPaint, overhead: ShipPaint) -> Lining {
    Lining::new(wall, floor, overhead, None)
}

/// A face is painted in the lining of the room it looks into.
pub struct RoomLining {
    layout: Arc<ShipLayout>,
    index: RoomIndex,
    kinds: Vec<RoomKind>,
    heads: Vec<f64>,
    /// Per room and kind of cell: her drawing asks it of every face it paints inside her.
    linings: Vec<Option<Lining>>,
    shafts: Vec<Shaft>,
}

/// `room_at`'s answer in a lift's shaft, whatever rooms it passes.
const IN_SHAFT: i32 = -2;

impl RoomLining {
    /// Doorways, given, tell a narrow room a passage or a cuddy.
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
            shafts: lift_look::shafts(&layout).into_iter().flatten().collect(),
            layout,
        }
    }

    pub fn kinds(&self) -> &[RoomKind] {
        &self.kinds
    }

    /// Of the rooms holding it under their deckhead, the one with the highest floor; else -1.
    pub fn room_at(&mut self, ship_point: Vec3) -> i32 {
        if self.shafts.iter().any(|shaft| shaft.holds(ship_point)) {
            return IN_SHAFT;
        }
        let room = self.index.room_around(ship_point, REACH);
        if room == -1 || ship_point.y > self.head(room as usize) + REACH {
            return -1;
        }
        room
    }

    pub fn at(&mut self, ship_point: Vec3, cell: CellKind) -> Lining {
        let room = self.room_at(ship_point);
        self.in_room(room, cell)
    }

    /// The cell's own for -1, no room (Unity's `In`).
    pub fn in_room(&mut self, room: i32, cell: CellKind) -> Lining {
        if room == IN_SHAFT {
            return SHAFT;
        }
        if room == -1 {
            return of_cell(cell);
        }
        let slot = room as usize * CellKind::COUNT as usize + cell as usize;
        if let Some(kept) = self.linings[slot] {
            return kept;
        }
        let made = self.lined(room as usize, cell);
        self.linings[slot] = Some(made);
        made
    }

    fn lined(&self, room: usize, cell: CellKind) -> Lining {
        let name = &self.layout.rooms[room].name;
        let lived = self.kinds[room] == RoomKind::Passage && serves_cabins(&self.layout, room);
        let cell = if lived { CellKind::Accommodation } else { cell };
        for_room(self.kinds[room], name, cell)
    }

    /// In the cell over the middle of its floor.
    pub(crate) fn of_room(&self, room: usize, cells: &CellMap) -> Lining {
        let of = &self.layout.rooms[room];
        let middle: Vec2 = of.area.get_center();
        let cell = cells.cell_at(Vec3::new(middle.x, of.floor_height + 1.0, middle.y));
        let kind = if cell == CellMap::NONE {
            CellKind::Accommodation
        } else {
            cells.structure().cells[cell as usize].kind
        };
        self.lined(room, kind)
    }

    /// NaN where there is no dado.
    pub(crate) fn dado_at(&mut self, ship_point: Vec3, cell: CellKind) -> f64 {
        let room = self.room_at(ship_point);
        self.dado_in(room, cell)
    }

    /// NaN where there is no dado, or for -1, no room.
    pub(crate) fn dado_in(&mut self, room: i32, cell: CellKind) -> f64 {
        if room < 0 || self.in_room(room, cell).dado.is_none() {
            return f64::NAN;
        }
        self.layout.rooms[room as usize].floor_height + DADO_HEIGHT
    }

    /// The highest over its corners and middle of the lowest deck at least LEAST_HEAD up.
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

/// Metres between two rooms' areas that still adjoin, and between their floors on one deck.
const ADJOINS: f64 = 0.3;

/// A passage onto passengers' named cabins is theirs, whatever compartment holds it.
fn serves_cabins(layout: &ShipLayout, room: usize) -> bool {
    let of = &layout.rooms[room];
    let reach = of.area.grow(ADJOINS);
    layout.rooms.iter().any(|other| {
        (other.floor_height - of.floor_height).abs() < ADJOINS
            && room_kinds::says(&other.name, Says::Stateroom)
            && reach.intersects(other.area, true)
    })
}

/// A room of no kind takes the cell's lining, so no cream walls stand among boilers.
pub fn for_room(kind: RoomKind, name: &str, cell: CellKind) -> Lining {
    use ShipPaint as P;
    match kind {
        RoomKind::Engine | RoomKind::Boiler | RoomKind::Shaft | RoomKind::Steering => MACHINERY,
        RoomKind::Vehicle => plain(P::EngineWall, P::EngineWall, P::EngineWall),
        RoomKind::Hold if room_kinds::says(name, Says::Cold) => COLD,
        RoomKind::Hold => HOLD,
        RoomKind::Tank => TANK,
        RoomKind::Locker => BARE,
        RoomKind::Helm => plain(P::Panelling, P::CabinFloor, P::CabinWall),
        RoomKind::Dining => Lining::new(
            P::CabinWall,
            if room_kinds::says(name, Says::FirstClass) {
                P::Carpet
            } else {
                P::CabinFloor
            },
            P::CabinWall,
            Some(P::Panelling),
        ),
        RoomKind::Public | RoomKind::Staircase => public(name),
        RoomKind::FirstCorridor => {
            Lining::new(P::CabinWall, P::Carpet, P::CabinWall, Some(P::Panelling))
        }
        RoomKind::Service if room_kinds::is_office(name) => CABIN,
        RoomKind::Service if room_kinds::says(name, Says::Workroom) => {
            plain(P::CabinWall, P::CabinFloor, P::Ceiling)
        }
        RoomKind::Service if room_kinds::says(name, Says::Workshop) => of_cell(cell),
        // Linoleum in chequers under pine painted white and an oak dado, as hers was.
        RoomKind::Service if room_kinds::says(name, Says::Gymnasium) => Lining::new(
            P::CabinWall,
            P::FloorTile,
            P::Ceiling,
            Some(P::OakPanelling),
        ),
        RoomKind::Service => plain(P::WallTile, P::QuarryTile, P::Ceiling),
        RoomKind::Bath => plain(P::WallTile, P::FloorTile, P::Ceiling),
        RoomKind::Squash => plain(P::CabinWall, P::CabinFloor, P::Ceiling),
        // Named for who sleeps in it: lined, whatever her data makes of the compartment round it.
        RoomKind::Cabin if room_kinds::says(name, Says::Stateroom) => CABIN,
        RoomKind::Berths => {
            if room_kinds::says(name, Says::Officers) {
                CABIN
            } else if room_kinds::says(name, Says::ThirdClass) {
                Lining::new(P::Pine, P::CabinFloor, P::CabinWall, Some(P::Panelling))
            } else {
                plain(P::CabinWall, P::CabinFloor, P::CabinWall)
            }
        }
        _ => of_cell(cell),
    }
}

pub(crate) fn of_cell(cell: CellKind) -> Lining {
    match cell {
        CellKind::Accommodation => CABIN,
        CellKind::Machinery => MACHINERY,
        _ => BARE,
    }
}

/// The panelling the Godot game draws over a public room's walls, here its lining.
fn public(name: &str) -> Lining {
    use ShipPaint as P;
    match public_fittings::style_named(name) {
        Style::Third => plain(P::CabinWall, P::CabinFloor, P::CabinWall),
        // Chequered tiles under its trellis, as her cafés had.
        Style::Cafe => plain(P::CabinWall, P::FloorTile, P::CabinWall),
        Style::Landing | Style::Entrance => plain(P::OakPanelling, P::CabinFloor, P::CabinWall),
        Style::Smoking => plain(P::Panelling, P::CabinFloor, P::CabinWall),
        Style::Lounge | Style::Reading => {
            Lining::new(P::CabinWall, P::Carpet, P::CabinWall, Some(P::OakPanelling))
        }
        Style::Restaurant => plain(P::Panelling, P::Carpet, P::CabinWall),
        Style::Reception => plain(P::CabinWall, P::Carpet, P::CabinWall),
        Style::Saloon => CABIN,
    }
}
