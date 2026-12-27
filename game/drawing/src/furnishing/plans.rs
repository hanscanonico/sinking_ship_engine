//! What each kind of room is furnished with, and the halls whose pieces stand at set places.

use super::{MESS_DEPTH, SHORT_FRONT, STEP, TABLE_HEIGHT};
use crate::furniture_boxes::{BERTH_LENGTH, BERTH_RISE, BERTH_WIDTH};
use crate::furniture_kind::FurnitureKind;
use crate::hall_suites::PALM_REACH;
use crate::room_furniture::SHORT_BERTH;
use crate::room_kind::RoomKind;
use crate::room_kinds;
use crate::room_kinds::Says;
use sim::rect2::Rect2;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;

#[derive(Clone, Copy, Debug)]
pub(super) struct Spec {
    pub(super) kind: FurnitureKind,
    pub(super) long: f64,
    pub(super) deep: f64,
    pub(super) high: f64,
    pub(super) most: usize,
    /// Kept between it and any piece already placed.
    pub(super) apart: f64,
    /// Kept clear before it, if not a body's lane.
    pub(super) front: Option<f64>,
    /// Standing across from a doorway, it may stand in the doorway's lane past `front` of it.
    pub(super) faces_door: bool,
    /// Stood before it where there is room, facing it.
    pub(super) seat: Option<Seat>,
    /// The shortest it is cut to where no whole one fits, and then the shallowest.
    pub(super) least: f64,
    pub(super) narrow: f64,
    /// Square metres of its room's floor to each, up to `most`; 0 for `most` in any room.
    pub(super) to_each: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Seat {
    pub(super) kind: FurnitureKind,
    pub(super) wide: f64,
    pub(super) deep: f64,
    pub(super) high: f64,
    /// Left between the piece and its seat.
    pub(super) off: f64,
    /// Bare floor kept beyond it: where a bar's customers stand.
    pub(super) clear: f64,
}

impl Spec {
    pub(super) const fn new(
        kind: FurnitureKind,
        long: f64,
        deep: f64,
        high: f64,
        most: usize,
    ) -> Spec {
        Spec {
            kind,
            long,
            deep,
            high,
            most,
            apart: STEP,
            front: None,
            faces_door: false,
            seat: None,
            least: long,
            narrow: deep,
            to_each: 0.0,
        }
    }

    pub(super) const fn seated(self, seat: Seat) -> Spec {
        Spec {
            seat: Some(seat),
            ..self
        }
    }

    pub(super) const fn apart(self, apart: f64) -> Spec {
        Spec { apart, ..self }
    }

    pub(super) const fn cut_to(self, least: f64) -> Spec {
        Spec { least, ..self }
    }

    pub(super) const fn narrowed_to(self, narrow: f64) -> Spec {
        Spec { narrow, ..self }
    }

    /// Room to stand at it only, whole, then ever shorter, then as narrow as it is made too.
    pub(super) fn cuts(self) -> impl Iterator<Item = Spec> {
        let steps = ((self.long - self.least) / STEP).round() as usize;
        let deeps = if self.narrow < self.deep { 2 } else { 1 };
        [self.deep, self.narrow]
            .into_iter()
            .take(deeps)
            .flat_map(move |deep| {
                (0..=steps).map(move |step| Spec {
                    long: self.long - step as f64 * STEP,
                    deep,
                    most: 1,
                    front: Some(SHORT_FRONT),
                    ..self
                })
            })
            .filter(|cut| cut.long > cut.deep + STEP * 0.5)
    }

    pub(super) const fn up_to(self, most: usize) -> Spec {
        Spec { most, ..self }
    }

    /// One to each so many square metres of floor, one at least and `most` at the most.
    pub(super) const fn to_each(self, to_each: f64, most: usize) -> Spec {
        Spec {
            to_each,
            most,
            ..self
        }
    }

    pub(super) fn share_of(&self, floor: f64) -> usize {
        if self.to_each > 0.0 {
            ((floor / self.to_each) as usize).clamp(1, self.most)
        } else {
            self.most
        }
    }
}

/// A table standing free on its room's floor, its seats round it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Group {
    pub(super) table: Spec,
    pub(super) seat: Seat,
    seats: usize,
    /// Its seats face each other across its room's length where there is room for them to.
    across: bool,
    /// Kept between all of it and her own low pieces, and between it and her walls.
    pub(super) off_pieces: f64,
    pub(super) off_walls: f64,
}

impl Group {
    pub(super) const fn new(table: Spec, seat: Seat, seats: usize) -> Group {
        Group {
            table,
            seat,
            seats,
            across: false,
            off_pieces: 0.0,
            off_walls: 0.0,
        }
    }

    pub(super) const fn across(self) -> Group {
        Group {
            across: true,
            ..self
        }
    }

    pub(super) const fn off(self, off_pieces: f64, off_walls: f64) -> Group {
        Group {
            off_pieces,
            off_walls,
            ..self
        }
    }

    /// The ways it may lie, the likeliest first; one with a seat at one end may lie either way round.
    pub(super) fn ways(&self, along_x: bool) -> Vec<Vec2> {
        let (x, z) = (Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0));
        let ways = if along_x != self.across {
            [x, z]
        } else {
            [z, x]
        };
        let round = if self.seats == 1 { 2 } else { 1 };
        let turned = [1.0, -1.0].into_iter().take(round);
        turned
            .flat_map(|end| ways.into_iter().map(move |way| way * end))
            .collect()
    }

    /// The table about `at`, its length `along` x or z, then its seats: at its ends, then its sides.
    pub(super) fn laid(&self, at: Vec2, along: Vec2) -> Vec<Rect2> {
        let across = Vec2::new(along.y, along.x);
        let about = |middle: Vec2, size: Vec2| Rect2::new(middle - size * 0.5, size);
        let table = along * self.table.long + across * self.table.deep;
        let Seat {
            wide, deep, off, ..
        } = self.seat;
        let mut laid = vec![about(at, Vec2::new(table.x.abs(), table.y.abs()))];
        let sides = [
            (along, self.table.long),
            (along * -1.0, self.table.long),
            (across, self.table.deep),
            (across * -1.0, self.table.deep),
        ];
        laid.extend(sides.iter().take(self.seats).map(|&(out, long)| {
            let beside = Vec2::new(out.y.abs(), out.x.abs());
            let ahead = Vec2::new(out.x.abs(), out.y.abs());
            let middle = at + out * (long * 0.5 + off + deep * 0.5);
            about(middle, ahead * deep + beside * wide)
        }));
        laid
    }
}

pub(super) const BERTH: Spec = Spec::new(
    FurnitureKind::Berth,
    BERTH_LENGTH,
    BERTH_WIDTH,
    BERTH_RISE,
    1,
)
.cut_to(SHORT_BERTH)
.narrowed_to(NARROW);
pub(super) const DESK: Spec =
    Spec::new(FurnitureKind::WritingDesk, 1.0, 0.55, 0.76, 1).seated(Seat {
        kind: FurnitureKind::Chair,
        wide: 0.45,
        deep: 0.45,
        high: 0.9,
        off: 0.0,
        clear: 0.0,
    });
/// A barber's basin and his chair before it, a body's legs between: the chair's box as it is made.
pub(super) const BARBERS_BASIN: Spec = Spec::new(FurnitureKind::WashBasin, 0.6, 0.5, 1.0, 2)
    .apart(0.7)
    .seated(Seat {
        kind: FurnitureKind::BarberChair,
        wide: 0.66,
        deep: 0.86,
        high: 1.16,
        off: 0.3,
        clear: 0.0,
    });
/// A hip bath's length is the shortest a bath is cut to.
pub(super) const BATHTUB: Spec = Spec::new(FurnitureKind::Bathtub, 1.7, 0.75, 0.6, 1)
    .cut_to(1.1)
    .narrowed_to(NARROW);
/// Two feet: her narrowest berths, and the narrowest bath a body sits in.
pub(super) const NARROW: f64 = 0.6;
pub(super) const BASIN: Spec = Spec::new(FurnitureKind::WashBasin, 0.6, 0.5, 1.0, 1)
    .apart(0.2)
    .cut_to(0.45)
    .narrowed_to(0.35);
pub(super) const CLOSET: Spec = Spec::new(FurnitureKind::WaterCloset, 0.5, 0.7, 1.0, 4).apart(0.4);
pub(super) const SHELVES: Spec =
    Spec::new(FurnitureKind::LinenShelves, 1.0, 0.5, 1.15, 4).cut_to(0.7);
pub(super) const OVEN: Spec = Spec::new(FurnitureKind::BakeOven, 1.6, 1.2, 1.2, 2).apart(0.3);
pub(super) const COUNTER: Spec = Spec::new(FurnitureKind::Counter, 1.5, 0.7, 1.0, 2).cut_to(0.9);
pub(super) const SETTEE: Spec = Spec::new(FurnitureKind::Settee, 2.0, 0.8, 0.45, 1).apart(0.3);
pub(super) const SHORT_SETTEE: f64 = 1.7;
pub(super) const ARMCHAIR: Spec = Spec::new(FurnitureKind::Armchair, 0.8, 0.8, 0.45, 2).apart(0.3);
pub(super) const WALL_BENCH: Spec = Spec::new(FurnitureKind::Bench, 2.0, 0.45, 0.45, 1);
pub(super) const ROWER: Spec =
    Spec::new(FurnitureKind::GymRower, 2.0, 0.7, 0.6, 1).apart(MACHINES_APART);
pub(super) const CYCLE: Spec =
    Spec::new(FurnitureKind::GymCycle, 1.5, 0.5, 1.2, 1).apart(MACHINES_APART);
pub(super) const HORSE: Spec =
    Spec::new(FurnitureKind::GymHorse, 1.2, 0.6, 1.15, 1).apart(MACHINES_APART);
pub(super) const MACHINES_APART: f64 = 1.5;
/// Each machine in turn, that many times over.
pub(super) const MACHINES: [Spec; 3] = [HORSE, CYCLE, ROWER];
pub(super) const MACHINES_OF_EACH: usize = 2;

/// Square metres of a hall's floor to each seat along its walls, and the most a piece of it gets.
pub(super) const HALL_TO_A_SEAT: f64 = 18.0;
pub(super) const HALL_SEATS: usize = 4;
/// Metres between a hall's seats, so they stand round it, not in a row.
pub(super) const HALL_APART: f64 = 2.5;
pub(super) const PANTRY_COUNTERS: usize = 3;
/// Square metres of a large pantry's floor to each counter, and the most it takes.
pub(super) const PANTRY_TO_A_COUNTER: f64 = 12.0;
pub(super) const LARGE_PANTRY_COUNTERS: usize = 12;
/// The same of each cell of a pantry that serves a bar, and its racks.
pub(super) const BAR_TO_A_COUNTER: f64 = 8.0;
pub(super) const PANTRY_RACKS: usize = 3;
/// A range's bay as it is drawn: a range is whole bays long.
pub(super) const RANGE_BAY: f64 = 1.2;
pub(super) const RANGE: Spec = Spec::new(FurnitureKind::Range, 2.4, 1.0, 0.9, 1).apart(0.3);
/// Square metres of a galley's floor to each range and each counter along its walls, and the most.
pub(super) const GALLEY_TO_A_RANGE: f64 = 30.0;
pub(super) const GALLEY_RANGES: usize = 4;
pub(super) const GALLEY_TO_A_COUNTER: f64 = 15.0;
pub(super) const GALLEY_COUNTERS: usize = 6;
/// The narrowest galley that takes a range standing free in its middle, and the longest such range.
pub(super) const ISLAND_ROOM: f64 = 6.0;
pub(super) const ISLAND_LONG: f64 = 6.0;
/// Kept between a free-standing range's ends and the galley's sides.
pub(super) const ISLAND_ENDS: f64 = 2.0;
/// Metres from one row of free-standing ranges to the next, and the most rows.
pub(super) const ISLAND_PITCH: f64 = 4.0;
pub(super) const ISLAND_ROWS: usize = 3;

/// Square metres of a cooling room's floor to each couch, and of a hot room's to each chair.
pub(super) const COOLING_TO_A_COUCH: f64 = 6.0;
pub(super) const COUCHES: usize = 6;
pub(super) const HOT_TO_A_CHAIR: f64 = 5.0;
pub(super) const HOT_CHAIRS: usize = 4;
/// Metres between a bather's couch or chair and the next.
pub(super) const BATHERS_APART: f64 = 0.6;

/// Square metres of an office's floor from which it takes a second desk, and the desks' distance.
pub(super) const LARGE_OFFICE: f64 = 12.0;
pub(super) const OFFICE_APART: f64 = 1.0;

/// Two of her crew to each: a man to two square metres of his quarters' floor.
pub(super) const BUNK: Spec = Spec::new(FurnitureKind::Bunk, 1.9, 0.7, 1.6, 1)
    .to_each(4.0, 12)
    .cut_to(1.7);
/// Square metres of quarters from which bunks stand about their floor too, an aisle round each.
pub(super) const DORMITORY: f64 = 40.0;
pub(super) const DORMITORY_AISLE: f64 = 0.85;
/// A bunk on the line where two cells of a room meet would part that join in two doorways.
pub(super) const OFF_A_JOIN: f64 = 0.15;
/// A sick man's berth stands by itself.
pub(super) const COT: Spec = BERTH.to_each(4.0, 4).apart(0.6);
pub(super) const RACK: Spec = Spec::new(FurnitureKind::StoreRack, 1.0, 0.45, 1.9, 1).cut_to(0.8);
pub(super) const COAT_RACK: Spec =
    Spec::new(FurnitureKind::CoatRack, 1.2, 0.5, 1.85, 1).cut_to(0.9);
pub(super) const WARDROBE: Spec = Spec::new(FurnitureKind::Wardrobe, 1.0, 0.55, 2.0, 1).cut_to(0.8);
pub(super) const WORK_BENCH: Spec =
    Spec::new(FurnitureKind::WorkBench, 1.8, 0.7, 0.95, 2).cut_to(1.3);
pub(super) const SINK: Spec = Spec::new(FurnitureKind::Sink, 1.4, 0.6, 1.15, 1).cut_to(1.0);
pub(super) const PRESS: Spec = Spec::new(FurnitureKind::PrintingPress, 0.95, 1.0, 1.45, 1);
pub(super) const TYPE_CABINET: Spec =
    Spec::new(FurnitureKind::TypeCabinet, 0.9, 0.55, 1.15, 1).cut_to(0.7);
pub(super) const DRYING_HORSE: Spec =
    Spec::new(FurnitureKind::DryingHorse, 1.5, 0.5, 1.7, 1).cut_to(1.1);
pub(super) const HAMPER: Spec = Spec::new(FurnitureKind::Hamper, 0.8, 0.55, 0.65, 1).apart(0.15);
pub(super) const ASH_HOIST: Spec = Spec::new(FurnitureKind::AshHoist, 1.0, 0.9, 1.6, 1);
pub(super) const KNIFE_CLEANER: Spec =
    Spec::new(FurnitureKind::KnifeCleaner, 0.7, 0.55, 1.3, 2).apart(0.2);
pub(super) const SAFE: Spec = Spec::new(FurnitureKind::Safe, 0.75, 0.7, 1.25, 1);
pub(super) const BUTCHER_BLOCK: Spec = Spec::new(FurnitureKind::ButcherBlock, 0.9, 0.65, 0.95, 1);
pub(super) const PHOTO_BENCH: Spec =
    Spec::new(FurnitureKind::PhotoBench, 1.4, 0.6, 1.2, 1).cut_to(1.1);
pub(super) const DYNAMO: Spec = Spec::new(FurnitureKind::Dynamo, 2.4, 1.0, 1.5, 2).apart(0.3);
pub(super) const PUMP: Spec = Spec::new(FurnitureKind::Pump, 1.0, 1.0, 1.5, 2).apart(0.5);
pub(super) const TANK: Spec = Spec::new(FurnitureKind::Tank, 2.4, 1.6, 1.5, 2)
    .apart(0.4)
    .cut_to(1.4)
    .narrowed_to(1.0);

/// Her working rooms by a word of their names, the first that fits: what stands along their walls.
pub(super) const WORKROOMS: [(&str, &[Spec]); 23] = [
    ("printer's room", &[PRESS, TYPE_CABINET, RACK]),
    ("darkroom", &[PHOTO_BENCH, SINK]),
    ("carpenter's shop", &[WORK_BENCH, RACK]),
    ("workshop", &[WORK_BENCH.up_to(6), RACK.up_to(4)]),
    ("butcher's shop", &[BUTCHER_BLOCK, COUNTER, SINK]),
    ("knives", &[KNIFE_CLEANER, COUNTER.up_to(1)]),
    ("potato washing", &[SINK.up_to(3), COUNTER.up_to(1)]),
    ("vegetable preparing", &[SINK.up_to(2), COUNTER]),
    ("scullery", &[SINK.up_to(2), COUNTER]),
    ("soiled linen", &[HAMPER.to_each(3.0, 8)]),
    ("linen drying", &[DRYING_HORSE.to_each(6.0, 8)]),
    ("drying room", &[DRYING_HORSE.to_each(3.0, 3)]),
    ("ash place", &[ASH_HOIST]),
    ("cloak room", &[COAT_RACK.to_each(4.0, 5), COUNTER.up_to(1)]),
    ("wardrobe room", &[WARDROBE]),
    ("instrument room", &[WARDROBE]),
    ("lamp room", &[RACK.up_to(3), WORK_BENCH.up_to(1)]),
    ("bread room", &[RACK.up_to(4)]),
    ("dynamos", &[DYNAMO]),
    ("pump room", &[PUMP]),
    ("evaporator", &[TANK.up_to(1), PUMP]),
    ("tank room", &[TANK]),
    (
        "post office",
        &[DESK.up_to(2).apart(OFFICE_APART), COUNTER.up_to(3)],
    ),
];

/// Square metres of a large lavatory's floor to each of its WCs and basins.
pub(super) const LAVATORY_TO_A_CLOSET: f64 = 3.0;
pub(super) const LAVATORY_TO_A_BASIN: f64 = 6.0;

/// Square metres of a store's floor to each of its racks, and the most it takes.
pub(super) const STORE_TO_A_RACK: f64 = 4.0;
pub(super) const STORE_RACKS: usize = 5;

/// The rack of bottles behind a bar, the longest that fits, and the counter a lane before it.
pub(super) const BAR_LONG: [f64; 4] = [3.0, 2.0, 1.5, 1.0];
pub(super) const BAR_COUNTER: Seat = Seat {
    kind: FurnitureKind::BarCounter,
    wide: 1.0,
    deep: 0.6,
    high: 1.1,
    off: 0.9,
    clear: 0.6,
};

pub(super) const CHAIR: Seat = Seat {
    kind: FurnitureKind::Chair,
    wide: 0.45,
    deep: 0.45,
    high: 0.9,
    off: 0.02,
    clear: 0.0,
};
pub(super) const EASY_CHAIR: Seat = Seat {
    kind: FurnitureKind::Armchair,
    wide: 0.8,
    deep: 0.8,
    high: 0.45,
    off: 0.08,
    clear: 0.0,
};
pub(super) const TEA_TABLE: Group = Group::new(
    Spec::new(FurnitureKind::Table, 0.7, 0.7, 0.7, 1).apart(1.0),
    EASY_CHAIR,
    2,
);
pub(super) const CARD_PARTY: Group = Group::new(
    Spec::new(FurnitureKind::CardTable, 0.9, 0.9, 0.75, 1).apart(0.8),
    EASY_CHAIR,
    2,
);
pub(super) const SUPPER_TABLE: Group = Group::new(
    Spec::new(FurnitureKind::Table, 0.9, 0.9, 0.75, 1).apart(0.8),
    CHAIR,
    4,
);
/// Third class's long table, a bench down each side its model carries.
pub(super) const LONG_TABLE: Group = Group::new(
    Spec::new(FurnitureKind::MessTable, 2.5, MESS_DEPTH, TABLE_HEIGHT, 1).apart(1.6),
    CHAIR,
    0,
);

pub(super) const FIREPLACE: Spec = Spec::new(FurnitureKind::Fireplace, 1.9, 0.42, 1.2, 1);
/// Its player's knees go under its keys.
pub(super) const STOOL: Seat = Seat { off: 0.05, ..CHAIR };
pub(super) const UPRIGHT_PIANO: Spec =
    Spec::new(FurnitureKind::UprightPiano, 1.5, 0.62, 1.3, 1).seated(STOOL);
pub(super) const GRAND_PIANO: Group = Group::new(
    Spec::new(FurnitureKind::GrandPiano, 2.1, 1.5, 1.0, 1).apart(0.5),
    STOOL,
    1,
)
.off(0.5, 0.0);
/// Its leaves hang over a chair beside it, but not through a wall.
pub(super) const PALM: Group = Group::new(
    Spec::new(FurnitureKind::Palm, 0.45, 0.45, 1.0, 1).apart(0.1),
    CHAIR,
    0,
)
.off(0.1, PALM_REACH - 0.225);
/// A hall's tables among those she has.
pub(super) const TEA_PARTY: Group = TEA_TABLE.off(0.4, 0.1);
pub(super) const CARDS_FOR_TWO: Group = CARD_PARTY.off(0.4, 0.1);
pub(super) const CARDS_FOR_FOUR: Group = Group {
    seats: 4,
    ..CARDS_FOR_TWO
};

/// A piece a hall has besides her own.
#[derive(Clone, Copy, Debug)]
pub(super) enum Stand {
    /// On the nearest wall, off its windows.
    Wall(Spec),
    Free(Group),
}
use Stand::{Free, Wall as OnWall};

/// Shares of a hall's length, from aft, and of its breadth, from port, a piece stands nearest to.
pub(super) type About = (f64, f64);

/// What her halls had, by their names, as they were photographed.
pub(super) const HALLS: [(&str, &[(Stand, About)]); 13] = [
    (
        "first-class lounge",
        &[
            (OnWall(FIREPLACE), (1.0, 0.517)),
            (Free(PALM), (0.31, 0.42)),
            (Free(PALM), (0.31, 0.615)),
            (Free(TEA_PARTY), (0.43, 0.43)),
            (Free(TEA_PARTY), (0.71, 0.41)),
        ],
    ),
    (
        "reading and writing room",
        &[
            (OnWall(FIREPLACE), (0.75, 0.47)),
            (OnWall(DESK), (0.19, 0.02)),
            (OnWall(DESK), (0.51, 0.02)),
            (Free(TEA_PARTY), (0.72, 0.27)),
            (Free(TEA_PARTY), (0.42, 0.32)),
            (Free(TEA_PARTY), (0.28, 0.78)),
            (Free(PALM), (0.07, 0.08)),
            (Free(PALM), (0.57, 0.92)),
        ],
    ),
    (
        "first-class smoking room",
        &[
            (OnWall(FIREPLACE), (0.074, 0.5185)),
            (Free(CARDS_FOR_TWO), (0.22, 0.42)),
            (Free(CARDS_FOR_TWO), (0.22, 0.615)),
            (Free(CARDS_FOR_TWO), (0.78, 0.07)),
            (Free(CARDS_FOR_TWO.across()), (0.54, 0.86)),
            (Free(CARDS_FOR_FOUR), (0.85, 0.91)),
        ],
    ),
    (
        "verandah café and palm court",
        &[
            (Free(PALM), (0.09, 0.13)),
            (Free(PALM), (0.91, 0.13)),
            (Free(PALM), (0.09, 0.87)),
            (Free(PALM), (0.91, 0.87)),
            (Free(TEA_PARTY), (0.25, 0.2)),
            (Free(TEA_PARTY), (0.5, 0.2)),
            (Free(TEA_PARTY), (0.75, 0.2)),
            (Free(TEA_PARTY), (0.7, 0.75)),
        ],
    ),
    (
        "café parisien",
        &[
            (Free(TEA_PARTY.across()), (0.1265, 0.68)),
            (Free(TEA_PARTY.across()), (0.534, 0.68)),
            (Free(TEA_PARTY.across()), (0.84, 0.68)),
            (Free(PALM), (0.036, 0.19)),
            (Free(PALM), (0.966, 0.19)),
        ],
    ),
    (
        "reception room, b deck",
        &[
            (Free(PALM), (0.09, 0.39)),
            (Free(PALM), (0.09, 0.61)),
            (Free(PALM), (0.91, 0.05)),
            (Free(TEA_PARTY), (0.25, 0.1)),
            (Free(TEA_PARTY), (0.69, 0.09)),
            (Free(TEA_PARTY), (0.25, 0.9)),
        ],
    ),
    (
        "reception room",
        &[
            (Free(GRAND_PIANO), (0.62, 0.271)),
            (Free(PALM), (0.55, 0.42)),
            (Free(PALM), (0.55, 0.58)),
            (Free(PALM), (0.05, 0.27)),
            (Free(PALM), (0.05, 0.71)),
            (Free(PALM), (0.94, 0.26)),
            (Free(PALM), (0.95, 0.75)),
        ],
    ),
    (
        "parlour suite sitting room",
        &[(OnWall(FIREPLACE), (0.5, 0.5))],
    ),
    (
        "grand staircase, boat deck",
        &[(OnWall(UPRIGHT_PIANO), (0.98, 0.15))],
    ),
    (
        "first-class dining saloon",
        &[(OnWall(UPRIGHT_PIANO), (0.0, 0.265))],
    ),
    (
        "second-class entrance, c deck",
        &[(OnWall(UPRIGHT_PIANO), (0.69, 0.17))],
    ),
    (
        "second-class dining saloon",
        &[(OnWall(UPRIGHT_PIANO), (0.57, 0.505))],
    ),
    (
        "third-class general room",
        &[(OnWall(UPRIGHT_PIANO), (0.0, 0.8))],
    ),
];

pub(super) fn stands_of(room: &ShipRoom) -> &'static [(Stand, About)] {
    let name = room.name.to_lowercase();
    HALLS
        .iter()
        .find(|(hall, _)| *hall == name)
        .map_or(&[], |(_, stands)| stands)
}
/// Metres of a private promenade to each tea table, and square metres of open space to a table.
pub(super) const DECK_TO_A_TABLE: f64 = 4.5;
pub(super) const SPACE_TO_A_TABLE: f64 = 30.0;
/// Metres between the places tried for a table standing free, and how far off it is moved.
pub(super) const GROUP_STEP: f64 = 0.25;
pub(super) const GROUP_REACH: f64 = 2.5;
/// How far off its place in a hall a piece against a wall is moved.
pub(super) const HALL_REACH: f64 = 3.0;

/// What a plain room is furnished with, by its name and kind.
#[derive(Clone, Copy, Debug)]
pub(super) enum Plan {
    /// Each piece in turn along its walls.
    Along(&'static [Spec]),
    /// Racks along its walls by its size, its other goods stowed between (`hold_dressing`).
    Store,
    /// A rack of bottles and a counter before it, and counters where it is a pantry too.
    Bar {
        pantry: bool,
    },
    /// Bunks along every wall of it.
    Quarters,
    Hospital,
    /// Tea tables down a private promenade, two wicker chairs at each.
    Promenade,
    Mess,
    Sleeping {
        berths: usize,
        desk: bool,
    },
    Bathroom,
    Lavatory,
    WashPlace,
    Linen,
    Bakery,
    /// An entrance or an open space: seats along its walls, benches in third class.
    Hall {
        plain: bool,
        /// Long tables stand in rows about it.
        tables: bool,
    },
    /// A settee, a desk, and this in the middle.
    Sitting(Group),
    Pantry,
    /// Ranges and counters along its walls by its size, and ranges standing free in a wide one.
    Galley,
    /// Its machines along its two longest walls, turn about, clear of its wall bars.
    Gymnasium,
    /// Two basins, a chair before each, and a settee to wait on.
    Barber,
    /// A couch, the surgeon's desk, a basin and a press.
    Surgery,
    /// A desk and its chair, two in a large one, and a safe where her passengers' money is kept.
    Office {
        money: bool,
    },
    Turkish(Turkish),
}

/// A room of the Turkish bath, by what a bather does in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turkish {
    /// Couches along its walls by its size, and two armchairs.
    Cooling,
    /// Armchairs by its size: the hot and the temperate rooms.
    Hot,
    Steam,
    /// A couch to lie on and a basin.
    Shampooing,
}

impl Turkish {
    fn named(name: &str) -> Option<Turkish> {
        [
            ("cooling room", Turkish::Cooling),
            ("hot room", Turkish::Hot),
            ("temperate room", Turkish::Hot),
            ("steam room", Turkish::Steam),
            ("shampooing room", Turkish::Shampooing),
        ]
        .into_iter()
        .find_map(|(word, part)| name.contains(word).then_some(part))
    }
}

pub(super) fn plan_of(room: &ShipRoom, kind: RoomKind) -> Option<Plan> {
    let name = room.name.to_lowercase();
    let says = |what: Says| room_kinds::says(&room.name, what);
    if (kind == RoomKind::Saloon && says(Says::Mess))
        || name.contains("general room")
        || (says(Says::ThirdClass) && name.contains("smoking room"))
        || name.contains("valets' saloon")
    {
        return Some(Plan::Mess);
    }
    if kind == RoomKind::Public && (name.contains("entrance") || name.contains("open space")) {
        return Some(Plan::Hall {
            plain: says(Says::ThirdClass),
            tables: name.contains("open space"),
        });
    }
    if says(Says::Promenade) {
        return Some(Plan::Promenade);
    }
    if name.contains("sitting room") || (says(Says::Officers) && says(Says::Smoking)) {
        return Some(Plan::Sitting(CARD_PARTY));
    }
    if name.contains("operators' saloon") {
        return Some(Plan::Sitting(SUPPER_TABLE));
    }
    if room_kinds::is_bar(&name) {
        return Some(Plan::Bar {
            pantry: name.contains("pantry"),
        });
    }
    if says(Says::Washing) {
        return Some(if name.contains("wash place") {
            Plan::WashPlace
        } else {
            Plan::Lavatory
        });
    }
    if let Some((_, specs)) = WORKROOMS.iter().find(|(word, _)| name.contains(word)) {
        return Some(Plan::Along(specs));
    }
    if name.contains("gymnasium") {
        return Some(Plan::Gymnasium);
    }
    if name.contains("barber") {
        return Some(Plan::Barber);
    }
    if name.contains("surgery") {
        return Some(Plan::Surgery);
    }
    if crate::service_fittings::is_office(room) {
        return Some(Plan::Office {
            money: name.contains("purser") || name.contains("registered"),
        });
    }
    if let Some(part) = Turkish::named(&name).filter(|_| says(Says::TurkishBath)) {
        return Some(Plan::Turkish(part));
    }
    match kind {
        RoomKind::Cabin => {
            let stateroom = room_kinds::is_stateroom(room);
            Some(Plan::Sleeping {
                berths: room_kinds::berths_named(room).max(1) as usize,
                desk: !stateroom,
            })
        }
        RoomKind::Bath
            if (name.contains("bathroom") || name.contains("bath room"))
                && !says(Says::TurkishBath)
                && !says(Says::SwimmingBath) =>
        {
            Some(Plan::Bathroom)
        }
        RoomKind::Berths if says(Says::Hospital) => Some(Plan::Hospital),
        RoomKind::Berths => Some(Plan::Quarters),
        RoomKind::Hold if racked(room) => Some(Plan::Store),
        RoomKind::Service if name.contains("linen room") => Some(Plan::Linen),
        RoomKind::Service if name.contains("galley store") => Some(Plan::Store),
        RoomKind::Service if name.contains("pantry") || name.contains("servery") => {
            Some(Plan::Pantry)
        }
        RoomKind::Service if name.contains("bake") => Some(Plan::Bakery),
        RoomKind::Service if says(Says::Galley) => Some(Plan::Galley),
        _ => None,
    }
}

/// A store of goods kept on racks: not cold, not hung with meat, no coal, sacks or baggage.
pub(super) fn racked(room: &ShipRoom) -> bool {
    let other = [
        Says::Cold,
        Says::Meat,
        Says::Fish,
        Says::Coal,
        Says::Mail,
        Says::DeckChairs,
    ];
    let name = room.name.to_lowercase();
    name.contains("store")
        && !["flour", "empties", "ice making"]
            .iter()
            .any(|word| name.contains(word))
        && !other
            .into_iter()
            .any(|what| room_kinds::says(&room.name, what))
}
