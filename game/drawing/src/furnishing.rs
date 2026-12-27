//! Her plain rooms furnished in her data: boxes named for their furniture (ADR 0134).

use crate::cabin_fittings;
use crate::door_fittings;
use crate::fittings::{EveryPart, Fittings};
use crate::furniture_kind::{FurnitureKind, OVERMANTEL};
use crate::hall_suites::PALM_REACH;
use crate::lift_look;
use crate::room_furniture::{
    self, BERTH_LENGTH, BERTH_RISE, BERTH_WIDTH, FURNITURE_HEIGHT, ON_FLOOR, SHORT_BERTH,
};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_walls::{self, RoomWalls, Wall};
use crate::service_fittings;
use crate::ship_drawing;
use crate::stair_steps::{self, UNDER_A_FLOOR};
use crate::survey::Survey;
use crate::wall_dresser::Pane;
use glam::Vec3 as GVec3;
use sim::ai::bot_floor_way::BotFloorWay;
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

/// Past a doorway's jambs either side, kept clear a lane deep into the room.
const DOOR_SIDE: f64 = 0.1;

const STEP: f64 = 0.05;

/// More than her data's rounding moves a piece (`number`), kept off what must stay free.
const AS_WRITTEN: f64 = 0.001;

const CELL: f64 = 0.1;

/// So few cells of floor walled off are a sliver behind a piece, and nowhere a body walks.
const SLIVER_CELLS: usize = 10;

/// Up to here over its floor nothing may stand where a piece goes.
const HEADROOM: f64 = 2.0;

/// Past a doorway's jambs grown by `Body::walker`.
const OPENING_IN: f64 = 0.5;

/// Before a berth cut short: room to stand at it, if not to pass (room_check's front).
const SHORT_FRONT: f64 = 0.5;

/// A body's middle this near a piece's front can use it.
const IN_REACH: f64 = 0.5;

/// A mess table with the bench its model carries down each side, as her third-class tables.
const MESS_DEPTH: f64 = 0.9;
const TABLE_HEIGHT: f64 = 0.75;
const KNEES: f64 = 0.1;
const MESS_LENGTHS: [f64; 7] = [4.0, 3.5, 3.0, 2.5, 2.0, 1.5, 1.2];

/// A WC's cubicle: a partition either side, standing out from its wall past the WC's front.
pub const PARTITION: &str = "wc_partition";
/// As thick as most of her own walls.
const PARTITION_THICK: f64 = 0.06;
/// Out from its wall, the deepest that fits; the WC is 0.7 deep.
const PARTITION_DEEP: [f64; 3] = [1.2, 1.0, 0.9];
const PARTITION_HIGH: f64 = 1.8;
/// Between a WC's side and its partition.
const CUBICLE_SIDE: f64 = 0.15;
/// A WC with no cubicle stands well over room_check's CUBICLE off another.
const LONE_CLOSET: f64 = 0.7;

/// A walking body's sizes, from her rules, so her furniture keeps to the walk graph's.
#[derive(Clone, Copy, Debug)]
struct Body {
    radius: f64,
    /// Kept clear out of a piece's front and inside a doorway: a body's width.
    lane: f64,
    /// How far a bot's walk graph keeps a body's middle off anything.
    walker: f64,
    /// In a walking body's way: over this and under `head` off its floor.
    shin: f64,
    head: f64,
}

impl Body {
    fn of(rules: &BrawlRules) -> Body {
        Body {
            radius: rules.body_radius,
            lane: rules.body_radius * 2.0,
            walker: rules.body_radius * BotFloorWay::SNUG,
            shin: rules.step_height,
            head: rules.body_height,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Spec {
    kind: FurnitureKind,
    long: f64,
    deep: f64,
    high: f64,
    most: usize,
    /// Kept between it and any piece already placed.
    apart: f64,
    /// Kept clear before it, if not a body's lane.
    front: Option<f64>,
    /// Standing across from a doorway, it may stand in the doorway's lane past `front` of it.
    faces_door: bool,
    /// Stood before it where there is room, facing it.
    seat: Option<Seat>,
    /// The shortest it is cut to where no whole one fits, and then the shallowest.
    least: f64,
    narrow: f64,
    /// Square metres of its room's floor to each, up to `most`; 0 for `most` in any room.
    to_each: f64,
}

#[derive(Clone, Copy, Debug)]
struct Seat {
    kind: FurnitureKind,
    wide: f64,
    deep: f64,
    high: f64,
    /// Left between the piece and its seat.
    off: f64,
    /// Bare floor kept beyond it: where a bar's customers stand.
    clear: f64,
}

impl Spec {
    const fn new(kind: FurnitureKind, long: f64, deep: f64, high: f64, most: usize) -> Spec {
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

    const fn seated(self, seat: Seat) -> Spec {
        Spec {
            seat: Some(seat),
            ..self
        }
    }

    const fn apart(self, apart: f64) -> Spec {
        Spec { apart, ..self }
    }

    const fn cut_to(self, least: f64) -> Spec {
        Spec { least, ..self }
    }

    const fn narrowed_to(self, narrow: f64) -> Spec {
        Spec { narrow, ..self }
    }

    /// Room to stand at it only, whole, then ever shorter, then as narrow as it is made too.
    fn cuts(self) -> impl Iterator<Item = Spec> {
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

    const fn up_to(self, most: usize) -> Spec {
        Spec { most, ..self }
    }

    /// One to each so many square metres of floor, one at least and `most` at the most.
    const fn to_each(self, to_each: f64, most: usize) -> Spec {
        Spec {
            to_each,
            most,
            ..self
        }
    }

    fn share_of(&self, floor: f64) -> usize {
        if self.to_each > 0.0 {
            ((floor / self.to_each) as usize).clamp(1, self.most)
        } else {
            self.most
        }
    }
}

/// A table standing free on its room's floor, its seats round it.
#[derive(Clone, Copy, Debug)]
struct Group {
    table: Spec,
    seat: Seat,
    seats: usize,
    /// Its seats face each other across its room's length where there is room for them to.
    across: bool,
    /// Kept between all of it and her own low pieces, and between it and her walls.
    off_pieces: f64,
    off_walls: f64,
}

impl Group {
    const fn new(table: Spec, seat: Seat, seats: usize) -> Group {
        Group {
            table,
            seat,
            seats,
            across: false,
            off_pieces: 0.0,
            off_walls: 0.0,
        }
    }

    const fn across(self) -> Group {
        Group {
            across: true,
            ..self
        }
    }

    const fn off(self, off_pieces: f64, off_walls: f64) -> Group {
        Group {
            off_pieces,
            off_walls,
            ..self
        }
    }

    /// The ways it may lie, the likeliest first; one with a seat at one end may lie either way round.
    fn ways(&self, along_x: bool) -> Vec<Vec2> {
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
    fn laid(&self, at: Vec2, along: Vec2) -> Vec<Rect2> {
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

const BERTH: Spec = Spec::new(
    FurnitureKind::Berth,
    BERTH_LENGTH,
    BERTH_WIDTH,
    BERTH_RISE,
    1,
)
.cut_to(SHORT_BERTH)
.narrowed_to(NARROW);
const DESK: Spec = Spec::new(FurnitureKind::WritingDesk, 1.0, 0.55, 0.76, 1).seated(Seat {
    kind: FurnitureKind::Chair,
    wide: 0.45,
    deep: 0.45,
    high: 0.9,
    off: 0.0,
    clear: 0.0,
});
/// A barber's basin and his chair before it, a body's legs between: the chair's box as it is made.
const BARBERS_BASIN: Spec = Spec::new(FurnitureKind::WashBasin, 0.6, 0.5, 1.0, 2)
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
const BATHTUB: Spec = Spec::new(FurnitureKind::Bathtub, 1.7, 0.75, 0.6, 1)
    .cut_to(1.1)
    .narrowed_to(NARROW);
/// Two feet: her narrowest berths, and the narrowest bath a body sits in.
const NARROW: f64 = 0.6;
const BASIN: Spec = Spec::new(FurnitureKind::WashBasin, 0.6, 0.5, 1.0, 1)
    .apart(0.2)
    .cut_to(0.45)
    .narrowed_to(0.35);
const CLOSET: Spec = Spec::new(FurnitureKind::WaterCloset, 0.5, 0.7, 1.0, 4).apart(0.4);
const SHELVES: Spec = Spec::new(FurnitureKind::LinenShelves, 1.0, 0.5, 1.15, 4).cut_to(0.7);
const OVEN: Spec = Spec::new(FurnitureKind::BakeOven, 1.6, 1.2, 1.2, 2).apart(0.3);
const COUNTER: Spec = Spec::new(FurnitureKind::Counter, 1.5, 0.7, 1.0, 2).cut_to(0.9);
const SETTEE: Spec = Spec::new(FurnitureKind::Settee, 2.0, 0.8, 0.45, 1).apart(0.3);
const SHORT_SETTEE: f64 = 1.7;
const ARMCHAIR: Spec = Spec::new(FurnitureKind::Armchair, 0.8, 0.8, 0.45, 2).apart(0.3);
const WALL_BENCH: Spec = Spec::new(FurnitureKind::Bench, 2.0, 0.45, 0.45, 1);
const ROWER: Spec = Spec::new(FurnitureKind::GymRower, 2.0, 0.7, 0.6, 1).apart(MACHINES_APART);
const CYCLE: Spec = Spec::new(FurnitureKind::GymCycle, 1.5, 0.5, 1.2, 1).apart(MACHINES_APART);
const HORSE: Spec = Spec::new(FurnitureKind::GymHorse, 1.2, 0.6, 1.15, 1).apart(MACHINES_APART);
const MACHINES_APART: f64 = 1.5;
/// Each machine in turn, that many times over.
const MACHINES: [Spec; 3] = [HORSE, CYCLE, ROWER];
const MACHINES_OF_EACH: usize = 2;

/// Square metres of a hall's floor to each seat along its walls, and the most a piece of it gets.
const HALL_TO_A_SEAT: f64 = 18.0;
const HALL_SEATS: usize = 4;
/// Metres between a hall's seats, so they stand round it, not in a row.
const HALL_APART: f64 = 2.5;
const PANTRY_COUNTERS: usize = 3;
/// Square metres of a large pantry's floor to each counter, and the most it takes.
const PANTRY_TO_A_COUNTER: f64 = 12.0;
const LARGE_PANTRY_COUNTERS: usize = 12;
/// The same of each cell of a pantry that serves a bar, and its racks.
const BAR_TO_A_COUNTER: f64 = 8.0;
const PANTRY_RACKS: usize = 3;
/// A range's bay as it is drawn: a range is whole bays long.
const RANGE_BAY: f64 = 1.2;
const RANGE: Spec = Spec::new(FurnitureKind::Range, 2.4, 1.0, 0.9, 1).apart(0.3);
/// Square metres of a galley's floor to each range and each counter along its walls, and the most.
const GALLEY_TO_A_RANGE: f64 = 30.0;
const GALLEY_RANGES: usize = 4;
const GALLEY_TO_A_COUNTER: f64 = 15.0;
const GALLEY_COUNTERS: usize = 6;
/// The narrowest galley that takes a range standing free in its middle, and the longest such range.
const ISLAND_ROOM: f64 = 6.0;
const ISLAND_LONG: f64 = 6.0;
/// Kept between a free-standing range's ends and the galley's sides.
const ISLAND_ENDS: f64 = 2.0;
/// Metres from one row of free-standing ranges to the next, and the most rows.
const ISLAND_PITCH: f64 = 4.0;
const ISLAND_ROWS: usize = 3;

/// Square metres of a cooling room's floor to each couch, and of a hot room's to each chair.
const COOLING_TO_A_COUCH: f64 = 6.0;
const COUCHES: usize = 6;
const HOT_TO_A_CHAIR: f64 = 5.0;
const HOT_CHAIRS: usize = 4;
/// Metres between a bather's couch or chair and the next.
const BATHERS_APART: f64 = 0.6;

/// Square metres of an office's floor from which it takes a second desk, and the desks' distance.
const LARGE_OFFICE: f64 = 12.0;
const OFFICE_APART: f64 = 1.0;

/// Two of her crew to each: a man to two square metres of his quarters' floor.
const BUNK: Spec = Spec::new(FurnitureKind::Bunk, 1.9, 0.7, 1.6, 1)
    .to_each(4.0, 12)
    .cut_to(1.7);
/// Square metres of quarters from which bunks stand about their floor too, an aisle round each.
const DORMITORY: f64 = 40.0;
const DORMITORY_AISLE: f64 = 0.85;
/// A bunk on the line where two cells of a room meet would part that join in two doorways.
const OFF_A_JOIN: f64 = 0.15;
/// A sick man's berth stands by itself.
const COT: Spec = BERTH.to_each(4.0, 4).apart(0.6);
const RACK: Spec = Spec::new(FurnitureKind::StoreRack, 1.0, 0.45, 1.9, 1).cut_to(0.8);
const COAT_RACK: Spec = Spec::new(FurnitureKind::CoatRack, 1.2, 0.5, 1.85, 1).cut_to(0.9);
const WARDROBE: Spec = Spec::new(FurnitureKind::Wardrobe, 1.0, 0.55, 2.0, 1).cut_to(0.8);
const WORK_BENCH: Spec = Spec::new(FurnitureKind::WorkBench, 1.8, 0.7, 0.95, 2).cut_to(1.3);
const SINK: Spec = Spec::new(FurnitureKind::Sink, 1.4, 0.6, 1.15, 1).cut_to(1.0);
const PRESS: Spec = Spec::new(FurnitureKind::PrintingPress, 0.95, 1.0, 1.45, 1);
const TYPE_CABINET: Spec = Spec::new(FurnitureKind::TypeCabinet, 0.9, 0.55, 1.15, 1).cut_to(0.7);
const DRYING_HORSE: Spec = Spec::new(FurnitureKind::DryingHorse, 1.5, 0.5, 1.7, 1).cut_to(1.1);
const HAMPER: Spec = Spec::new(FurnitureKind::Hamper, 0.8, 0.55, 0.65, 1).apart(0.15);
const ASH_HOIST: Spec = Spec::new(FurnitureKind::AshHoist, 1.0, 0.9, 1.6, 1);
const KNIFE_CLEANER: Spec = Spec::new(FurnitureKind::KnifeCleaner, 0.7, 0.55, 1.3, 2).apart(0.2);
const SAFE: Spec = Spec::new(FurnitureKind::Safe, 0.75, 0.7, 1.25, 1);
const BUTCHER_BLOCK: Spec = Spec::new(FurnitureKind::ButcherBlock, 0.9, 0.65, 0.95, 1);
const PHOTO_BENCH: Spec = Spec::new(FurnitureKind::PhotoBench, 1.4, 0.6, 1.2, 1).cut_to(1.1);
const DYNAMO: Spec = Spec::new(FurnitureKind::Dynamo, 2.4, 1.0, 1.5, 2).apart(0.3);
const PUMP: Spec = Spec::new(FurnitureKind::Pump, 1.0, 1.0, 1.5, 2).apart(0.5);
const TANK: Spec = Spec::new(FurnitureKind::Tank, 2.4, 1.6, 1.5, 2)
    .apart(0.4)
    .cut_to(1.4)
    .narrowed_to(1.0);

/// Her working rooms by a word of their names, the first that fits: what stands along their walls.
const WORKROOMS: [(&str, &[Spec]); 23] = [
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
const LAVATORY_TO_A_CLOSET: f64 = 3.0;
const LAVATORY_TO_A_BASIN: f64 = 6.0;

/// Square metres of a store's floor to each of its racks, and the most it takes.
const STORE_TO_A_RACK: f64 = 4.0;
const STORE_RACKS: usize = 5;

/// The rack of bottles behind a bar, the longest that fits, and the counter a lane before it.
const BAR_LONG: [f64; 4] = [3.0, 2.0, 1.5, 1.0];
const BAR_COUNTER: Seat = Seat {
    kind: FurnitureKind::BarCounter,
    wide: 1.0,
    deep: 0.6,
    high: 1.1,
    off: 0.9,
    clear: 0.6,
};

const CHAIR: Seat = Seat {
    kind: FurnitureKind::Chair,
    wide: 0.45,
    deep: 0.45,
    high: 0.9,
    off: 0.02,
    clear: 0.0,
};
const EASY_CHAIR: Seat = Seat {
    kind: FurnitureKind::Armchair,
    wide: 0.8,
    deep: 0.8,
    high: 0.45,
    off: 0.08,
    clear: 0.0,
};
const TEA_TABLE: Group = Group::new(
    Spec::new(FurnitureKind::Table, 0.7, 0.7, 0.7, 1).apart(1.0),
    EASY_CHAIR,
    2,
);
const CARD_PARTY: Group = Group::new(
    Spec::new(FurnitureKind::CardTable, 0.9, 0.9, 0.75, 1).apart(0.8),
    EASY_CHAIR,
    2,
);
const SUPPER_TABLE: Group = Group::new(
    Spec::new(FurnitureKind::Table, 0.9, 0.9, 0.75, 1).apart(0.8),
    CHAIR,
    4,
);
/// Third class's long table, a bench down each side its model carries.
const LONG_TABLE: Group = Group::new(
    Spec::new(FurnitureKind::MessTable, 2.5, MESS_DEPTH, TABLE_HEIGHT, 1).apart(1.6),
    CHAIR,
    0,
);

const FIREPLACE: Spec = Spec::new(FurnitureKind::Fireplace, 1.9, 0.42, 1.2, 1);
/// Its player's knees go under its keys.
const STOOL: Seat = Seat { off: 0.05, ..CHAIR };
const UPRIGHT_PIANO: Spec = Spec::new(FurnitureKind::UprightPiano, 1.5, 0.62, 1.3, 1).seated(STOOL);
const GRAND_PIANO: Group = Group::new(
    Spec::new(FurnitureKind::GrandPiano, 2.1, 1.5, 1.0, 1).apart(0.5),
    STOOL,
    1,
)
.off(0.5, 0.0);
/// Its leaves hang over a chair beside it, but not through a wall.
const PALM: Group = Group::new(
    Spec::new(FurnitureKind::Palm, 0.45, 0.45, 1.0, 1).apart(0.1),
    CHAIR,
    0,
)
.off(0.1, PALM_REACH - 0.225);
/// A hall's tables among those she has.
const TEA_PARTY: Group = TEA_TABLE.off(0.4, 0.1);
const CARDS_FOR_TWO: Group = CARD_PARTY.off(0.4, 0.1);
const CARDS_FOR_FOUR: Group = Group {
    seats: 4,
    ..CARDS_FOR_TWO
};

/// A piece a hall has besides her own.
#[derive(Clone, Copy, Debug)]
enum Stand {
    /// On the nearest wall, off its windows.
    Wall(Spec),
    Free(Group),
}
use Stand::{Free, Wall as OnWall};

/// Shares of a hall's length, from aft, and of its breadth, from port, a piece stands nearest to.
type About = (f64, f64);

/// What her halls had, by their names, as they were photographed.
const HALLS: [(&str, &[(Stand, About)]); 13] = [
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

fn stands_of(room: &ShipRoom) -> &'static [(Stand, About)] {
    let name = room.name.to_lowercase();
    HALLS
        .iter()
        .find(|(hall, _)| *hall == name)
        .map_or(&[], |(_, stands)| stands)
}
/// Metres of a private promenade to each tea table, and square metres of open space to a table.
const DECK_TO_A_TABLE: f64 = 4.5;
const SPACE_TO_A_TABLE: f64 = 30.0;
/// Metres between the places tried for a table standing free, and how far off it is moved.
const GROUP_STEP: f64 = 0.25;
const GROUP_REACH: f64 = 2.5;
/// How far off its place in a hall a piece against a wall is moved.
const HALL_REACH: f64 = 3.0;

/// What a plain room is furnished with, by its name and kind.
#[derive(Clone, Copy, Debug)]
enum Plan {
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
enum Turkish {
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

fn plan_of(room: &ShipRoom, kind: RoomKind) -> Option<Plan> {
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
            let stateroom = cabin_fittings::is_stateroom(room);
            Some(Plan::Sleeping {
                berths: cabin_fittings::berths_named(room).max(1) as usize,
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
fn racked(room: &ShipRoom) -> bool {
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

/// Every box her data names for a piece of furniture: all of them this module's own.
pub fn is_furnished(blocker: &ShipBlocker) -> bool {
    FurnitureKind::named(&blocker.name).is_some() || blocker.name == PARTITION
}

/// One of those that leaves what hangs on the wall behind it seen: any but a fireplace.
pub(crate) fn stands_before(blocker: &ShipBlocker) -> bool {
    is_furnished(blocker) && blocker.name != FurnitureKind::Fireplace.name()
}

/// Her data's text furnished afresh, and the boxes it now holds.
pub fn refurnished(
    text: &str,
    layout: &ShipLayout,
    rules: &BrawlRules,
) -> (String, Vec<ShipBlocker>) {
    let bare = unfurnished(layout);
    let kept = bare.blockers.len();
    let (made, moved) = furnish(&Arc::new(bare), Body::of(rules));
    let text = furnished_text(text, kept, &made);
    (spotted_text(&text, &moved), made)
}

/// Her layout as it was before it was furnished; its own boxes are the last of her blockers.
fn unfurnished(layout: &ShipLayout) -> ShipLayout {
    let kept = layout
        .blockers
        .iter()
        .rposition(|blocker| !is_furnished(blocker))
        .map_or(0, |last| last + 1);
    assert!(
        !layout.blockers[..kept].iter().any(is_furnished),
        "a furnished box stands among her own; the furnished come last"
    );
    let mut bare = layout.clone();
    bare.blockers.truncate(kept);
    bare
}

/// Her plain rooms' pieces that fit, and each bonus spot one moved aside with where it lies now.
fn furnish(layout: &Arc<ShipLayout>, body: Body) -> (Vec<ShipBlocker>, Vec<(usize, Vec2)>) {
    let survey = Survey::new(layout);
    let kinds = survey.kinds().to_vec();
    let mut walls = survey.walls();
    let mut leaves = door_leaves(layout);
    leaves.extend(wall_bars(&survey, layout, body));
    leaves.extend(lift_landings(layout, body));
    let indoors = ship_drawing::indoors(layout);
    let indoors = indoors.as_ref().map(|i| &**i as &dyn Fn(GVec3) -> bool);
    let panes = survey.panes(indoors);
    let mut made = Vec::new();
    let mut moved = Vec::new();
    for cells in whole_rooms(layout, &mut walls) {
        let plan = plan_of(&layout.rooms[cells[0]], kinds[cells[0]]);
        let stands = stands_of(&layout.rooms[cells[0]]);
        if plan.is_none() && stands.is_empty() {
            continue;
        }
        let not_plain = |walls: &mut RoomWalls, cell: usize| {
            let room = &layout.rooms[cell];
            let boxes = walls.boxes_at(room, 0.0).into_iter();
            let mut highs = boxes.map(|index| &layout.blockers[index]);
            // Higher, it is a trunk or a lift's thick wall and no piece of hers; nor is a hatch.
            room.crawl_space
                || highs.any(|piece| {
                    piece.top - piece.bottom < HEADROOM
                        && !room_furniture::is_hatch_cover(layout, piece)
                })
        };
        // Her own pieces in one cell leave its others to be furnished (ADR 0248).
        let plain: Vec<usize> = cells
            .iter()
            .copied()
            .filter(|&cell| plan.is_some() && !not_plain(&mut walls, cell))
            .collect();
        let cells = if stands.is_empty() { &plain } else { &cells };
        let mut fitters: Vec<Fitter> = cells
            .iter()
            .map(|&cell| Fitter::new(layout, &mut walls, cell, body, &leaves))
            .collect();
        if plan.is_none() {
            as_one_floor(&mut fitters, &mut walls);
        }
        for &(stand, about) in stands {
            stand_in(&mut fitters, &mut walls, panes, stand, about);
        }
        let (mut fitters, others): (Vec<Fitter>, Vec<Fitter>) = fitters
            .into_iter()
            .partition(|fitter| plain.contains(&fitter.index));
        if let Some(plan) = plan.filter(|_| !fitters.is_empty()) {
            follow(plan, &mut fitters, &mut walls);
        }
        for fitter in others.into_iter().chain(fitters) {
            let settled = fitter
                .settled(&[])
                .expect("each piece left its bonus a place");
            let was = fitter.bonuses.iter();
            moved.extend(
                settled
                    .into_iter()
                    .zip(was)
                    .filter_map(|(now, was)| (now != *was).then_some(now)),
            );
            made.extend(fitter.placed.into_iter().map(|placed| placed.blocker));
        }
    }
    (made, moved)
}

/// A hall's cells reckoned together: the way round a piece in one may lead through the next.
fn as_one_floor(fitters: &mut [Fitter], walls: &mut RoomWalls) {
    let cells = fitters.iter().map(|fitter| fitter.room.area);
    let Some(hall) = cells.reduce(|all, cell| all.merge(cell)) else {
        return;
    };
    let stairs = fitters.iter().flat_map(|fitter| fitter.stairs.clone());
    let stairs: Vec<Rect2> = stairs.collect();
    let seeds: Vec<Vec<Vec2>> = fitters.iter().map(|fitter| fitter.seeds.clone()).collect();
    for (cell, fitter) in fitters.iter_mut().enumerate() {
        // Its own come first: a way's seed is found by the way's place among them.
        let mut all = seeds[cell].clone();
        let others = seeds.iter().enumerate().filter(|&(at, _)| at != cell);
        all.extend(others.flat_map(|(_, seeds)| seeds));
        let floor = fitter.room.floor_height;
        fitter.grid = Grid::new(
            fitter.layout,
            walls,
            (hall, floor),
            fitter.body,
            &stairs,
            &all,
        );
    }
}

/// A hall's piece, in the cell of it nearest to where it stands that has room for it.
fn stand_in(
    fitters: &mut [Fitter],
    walls: &mut RoomWalls,
    panes: &[Pane],
    stand: Stand,
    about: About,
) -> bool {
    let cells: Vec<Rect2> = fitters.iter().map(|fitter| fitter.room.area).collect();
    let hall = cells.iter().fold(cells[0], |all, &cell| all.merge(cell));
    let at = hall.position + Vec2::new(hall.size.x * about.0, hall.size.y * about.1);
    let off = |cell: usize| (at.clamp(cells[cell].position, cells[cell].end()) - at).length();
    let mut nearest: Vec<usize> = (0..cells.len()).collect();
    nearest.sort_by(|&a, &b| off(a).total_cmp(&off(b)));
    nearest.into_iter().any(|cell| {
        fitters[cell].beside = standing_but(fitters, cell);
        match stand {
            Stand::Wall(spec) => fitters[cell].stand_by(walls, panes, &spec, at),
            Stand::Free(group) => fitters[cell].group(walls, &group, at),
        }
    })
}

/// A plain room furnished to its plan.
fn follow(plan: Plan, fitters: &mut [Fitter], walls: &mut RoomWalls) {
    let areas = fitters.iter().map(|fitter| fitter.room.area.get_area());
    let floor: f64 = areas.sum();
    let mut in_the_middle = None;
    let specs: Vec<Spec> = match plan {
        Plan::Along(specs) => specs.to_vec(),
        Plan::Store => vec![RACK.to_each(STORE_TO_A_RACK, STORE_RACKS)],
        Plan::Bar { pantry } => {
            let served = fitters.iter_mut().any(|fitter| fitter.bar(walls));
            let mut specs = Vec::new();
            if !served {
                specs.extend([COUNTER.up_to(1), RACK]);
            }
            if pantry {
                let counters = COUNTER.to_each(BAR_TO_A_COUNTER, LARGE_PANTRY_COUNTERS);
                for fitter in fitters.iter_mut() {
                    let most = counters.share_of(fitter.room.area.get_area());
                    fitter.place_up_to(walls, COUNTER.up_to(most));
                }
                specs.extend([SINK, RACK.up_to(PANTRY_RACKS)]);
            }
            specs
        }
        Plan::Quarters => {
            let mut left = Vec::new();
            for fitter in fitters.iter_mut() {
                let most = BUNK.share_of(fitter.room.area.get_area());
                left.push(most - fitter.place_up_to(walls, BUNK.up_to(most)));
            }
            for (index, left) in left.into_iter().enumerate() {
                if floor >= DORMITORY {
                    let others = standing_but(fitters, index);
                    fitters[index].rows(walls, left, &others);
                }
            }
            if fitters.iter().all(|fitter| fitter.placed.is_empty()) {
                cut_short(fitters, walls, BUNK);
            }
            Vec::new()
        }
        Plan::Hospital => vec![COT, BASIN, SHELVES.up_to(1)],
        Plan::Promenade => {
            for fitter in fitters.iter_mut() {
                let long = fitter.room.area.size.x.max(fitter.room.area.size.y);
                fitter.groups(walls, TEA_TABLE, (long / DECK_TO_A_TABLE) as usize);
            }
            Vec::new()
        }
        Plan::Mess => {
            for fitter in fitters.iter_mut() {
                fitter.messes(walls);
            }
            Vec::new()
        }
        Plan::Sleeping { berths, desk } => {
            let mut specs = vec![Spec {
                most: berths,
                ..BERTH
            }];
            specs.extend(desk.then_some(DESK));
            specs
        }
        Plan::Bathroom => {
            let bathed = fitters.iter_mut().any(|fitter| fitter.bathroom(walls));
            if !bathed {
                let _ = fitters
                    .iter_mut()
                    .any(|fitter| fitter.place_up_to(walls, BASIN) == 1);
            }
            Vec::new()
        }
        Plan::Lavatory => {
            let closets = (floor / LAVATORY_TO_A_CLOSET) as usize;
            let basins = (floor / LAVATORY_TO_A_BASIN) as usize;
            vec![
                CLOSET.up_to(closets.clamp(CLOSET.most, 10)),
                BASIN.up_to(basins.clamp(2, 5)),
            ]
        }
        Plan::WashPlace => vec![BASIN.up_to(6)],
        Plan::Linen => vec![SHELVES],
        Plan::Hall { plain, tables } => {
            let seat = if plain { WALL_BENCH } else { SETTEE };
            for fitter in fitters.iter_mut() {
                let most = fitter.hall_seats();
                fitter.place_up_to(walls, seat.up_to(most).apart(HALL_APART));
                if tables {
                    let count = fitter.room.area.get_area() / SPACE_TO_A_TABLE;
                    fitter.groups(walls, LONG_TABLE, count as usize);
                }
            }
            Vec::new()
        }
        Plan::Sitting(group) => {
            in_the_middle = Some(group);
            vec![SETTEE.cut_to(SHORT_SETTEE), DESK]
        }
        Plan::Pantry => {
            let by_floor = (floor / PANTRY_TO_A_COUNTER) as usize;
            let most = by_floor.clamp(PANTRY_COUNTERS, LARGE_PANTRY_COUNTERS);
            vec![COUNTER.up_to(most), SINK]
        }
        Plan::Bakery => vec![OVEN, COUNTER],
        Plan::Galley => {
            for fitter in fitters.iter_mut() {
                fitter.islands(walls);
            }
            vec![
                RANGE.to_each(GALLEY_TO_A_RANGE, GALLEY_RANGES),
                COUNTER.to_each(GALLEY_TO_A_COUNTER, GALLEY_COUNTERS),
                SINK,
            ]
        }
        Plan::Gymnasium => {
            for fitter in fitters.iter_mut() {
                fitter.machines(walls);
            }
            Vec::new()
        }
        Plan::Barber => vec![BARBERS_BASIN, SETTEE],
        Plan::Surgery => vec![BERTH, DESK, BASIN, SHELVES.up_to(1)],
        Plan::Office { money } => {
            let most = if floor >= LARGE_OFFICE { 2 } else { 1 };
            let mut specs = vec![DESK.up_to(most).apart(OFFICE_APART)];
            specs.extend(money.then_some(SAFE));
            specs
        }
        Plan::Turkish(Turkish::Cooling) => {
            let couches = SETTEE.to_each(COOLING_TO_A_COUCH, COUCHES);
            vec![couches.apart(BATHERS_APART), ARMCHAIR]
        }
        Plan::Turkish(Turkish::Hot) => {
            let chairs = ARMCHAIR.to_each(HOT_TO_A_CHAIR, HOT_CHAIRS);
            vec![chairs.apart(BATHERS_APART)]
        }
        Plan::Turkish(Turkish::Steam) => vec![WALL_BENCH],
        Plan::Turkish(Turkish::Shampooing) => vec![BERTH, BASIN],
    };
    for spec in specs {
        let most = spec.share_of(floor);
        let closets = spec.kind == FurnitureKind::WaterCloset;
        let mut left = most;
        for fitter in fitters.iter_mut() {
            left -= if closets {
                fitter.closets(walls, left)
            } else {
                fitter.place_up_to(walls, spec.up_to(left))
            };
        }
        if left == most && !closets {
            cut_short(fitters, walls, spec);
        }
    }
    if let Some(group) = in_the_middle {
        let _ = fitters
            .iter_mut()
            .any(|fitter| fitter.groups(walls, group, 1) == 1);
    }
}

/// What stands in a room's other cells.
fn standing_but(fitters: &[Fitter], cell: usize) -> Vec<Rect2> {
    let others = fitters.iter().enumerate().filter(|&(at, _)| at != cell);
    others
        .flat_map(|(_, other)| other.placed.iter().map(|piece| piece.blocker.area))
        .collect()
}

/// Before each set of wall bars hung in her, a body's lane all round: no piece stands there.
fn wall_bars(survey: &Survey, layout: &ShipLayout, body: Body) -> Vec<(Rect2, f64)> {
    service_fittings::placements(survey, None, None, None)
        .into_iter()
        .filter(|placed| placed.part == service_fittings::WALL_BARS)
        .map(|placed| {
            let at = crate::axes::to_sim(placed.place.w_axis.truncate());
            let kept = Rect2::new(Vec2::new(at.x, at.z), Vec2::ZERO)
                .grow(service_fittings::BAR_BAY * 0.5 + body.lane);
            (kept, layout.rooms[placed.room].floor_height)
        })
        .collect()
}

/// Before each gate of her lifts, a body's lane, as into any doorway.
fn lift_landings(layout: &ShipLayout, body: Body) -> Vec<(Rect2, f64)> {
    let mut lanes = Vec::new();
    for (lift, shaft) in layout.lifts.iter().zip(lift_look::shafts(layout)) {
        let Some(shaft) = shaft else {
            continue;
        };
        let out = Vec2::new(shaft.outward.x as f64, shaft.outward.z as f64) * body.lane;
        let lane = span(lift.from, lift.to + out);
        lanes.extend(shaft.landings.iter().map(|&floor| (lane, floor)));
    }
    lanes
}

/// The first cut of a piece that fits where no whole one did; across from a door last of all.
fn cut_short(fitters: &mut [Fitter], walls: &mut RoomWalls, spec: Spec) {
    let slept_in = matches!(spec.kind, FurnitureKind::Berth | FurnitureKind::Bunk);
    let across = Spec {
        faces_door: true,
        ..spec
    };
    let across = across.cuts().filter(|_| !slept_in);
    let _ = spec.cuts().chain(across).any(|cut| {
        let mut fitters = fitters.iter_mut();
        fitters.any(|fitter| fitter.place_up_to(walls, cut) == 1)
    });
}

/// Where her doors' leaves lie open on her bare floors, with their sills: kept free for them.
pub(crate) fn door_leaves(layout: &Arc<ShipLayout>) -> Vec<(Rect2, f64)> {
    let fittings = Fittings::new(&EveryPart, layout, ship_drawing::indoors(layout));
    door_fittings::lay_unleant(&fittings).map_or_else(Vec::new, |laid| {
        laid.leaves
            .iter()
            .map(|leaf| (leaf.lies, leaf.sill))
            .collect()
    })
}

/// Wider than any of her doorways, and a step's height: cells so open to each other are one room.
const WIDE_OPEN: f64 = 1.6;
const ONE_STEP: f64 = 0.35;

/// Whether `gap` parts two cells of one room: of one name, or of names that differ in whereabouts.
fn one_room(a: &ShipRoom, b: &ShipRoom, gap: (f64, f64)) -> bool {
    let step = (a.floor_height - b.floor_height).abs();
    let wide = gap.1 - gap.0 > WIDE_OPEN;
    (a.name == b.name && step < 0.05)
        || (wide
            && step < ONE_STEP
            && room_kinds::plain_name(&a.name) == room_kinds::plain_name(&b.name))
}

/// Her rooms whole: the pieces of one name open to each other, largest first.
pub(crate) fn whole_rooms(layout: &ShipLayout, walls: &mut RoomWalls) -> Vec<Vec<usize>> {
    let rooms = &layout.rooms;
    let mut whole_of: Vec<usize> = (0..rooms.len()).collect();
    fn root(whole_of: &mut [usize], mut at: usize) -> usize {
        while whole_of[at] != at {
            whole_of[at] = whole_of[whole_of[at]];
            at = whole_of[at];
        }
        at
    }
    for (index, room) in rooms.iter().enumerate() {
        for side in 0..4 {
            for gap in walls.gaps(index, side) {
                let beyond = walls.beyond(index, side, gap);
                if beyond < 0 {
                    continue;
                }
                if one_room(room, &rooms[beyond as usize], gap) {
                    let (a, b) = (
                        root(&mut whole_of, index),
                        root(&mut whole_of, beyond as usize),
                    );
                    whole_of[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let mut whole: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..rooms.len() {
        let at = root(&mut whole_of, index);
        whole.entry(at).or_default().push(index);
    }
    whole
        .into_values()
        .map(|mut room| {
            room.sort_by(|&a, &b| {
                rooms[b]
                    .area
                    .get_area()
                    .total_cmp(&rooms[a].area.get_area())
                    .then(a.cmp(&b))
            });
            room
        })
        .collect()
}

/// Her data's text with `made` in place of the furnished boxes it held.
fn furnished_text(text: &str, kept: usize, made: &[ShipBlocker]) -> String {
    const OPEN: &str = "  \"blockers\": [\n";
    const SPLIT: &str = "\n    },\n";
    const CLOSE: &str = "\n    }";
    let start = text.find(OPEN).expect("her blockers") + OPEN.len();
    let end = start + text[start..].find("\n  ]").expect("her blockers' end");
    let entries: Vec<&str> = text[start..end].split(SPLIT).collect();
    assert!(kept <= entries.len(), "fewer boxes in her text than kept");
    let all: Vec<String> = entries[..kept]
        .iter()
        .map(|entry| entry.trim_end_matches(CLOSE).to_owned())
        .chain(made.iter().map(entry_of))
        .collect();
    let close = if all.is_empty() { "" } else { CLOSE };
    format!(
        "{}{}{close}{}",
        &text[..start],
        all.join(SPLIT),
        &text[end..]
    )
}

/// Her data's text with each moved bonus spot's point where it lies now, its height kept.
fn spotted_text(text: &str, moved: &[(usize, Vec2)]) -> String {
    const OPEN: &str = "  \"bonus_spots\": [\n";
    const SPLIT: &str = "\n    },\n";
    const POINT: &str = "\"point\": [";
    if moved.is_empty() {
        return text.to_owned();
    }
    let start = text.find(OPEN).expect("her bonus spots") + OPEN.len();
    let end = start + text[start..].find("\n  ]").expect("her bonus spots' end");
    let mut entries: Vec<String> = text[start..end].split(SPLIT).map(str::to_owned).collect();
    for &(index, at) in moved {
        let entry = &entries[index];
        let from = entry.find(POINT).expect("a spot's point") + POINT.len();
        let to = from + entry[from..].find(']').expect("a point's end");
        let height = entry[from..to]
            .split(", ")
            .nth(1)
            .expect("a point's height");
        entries[index] = format!(
            "{}{}, {height}, {}{}",
            &entry[..from],
            number(at.x),
            number(at.y),
            &entry[to..]
        );
    }
    format!("{}{}{}", &text[..start], entries.join(SPLIT), &text[end..])
}

fn entry_of(blocker: &ShipBlocker) -> String {
    let area = blocker.area;
    let mut entry = String::new();
    let _ = write!(
        entry,
        "    {{\n      \"class\": \"ShipBlocker\",\n      \"shape\": 0,\n      \"area\": [{}, {}, {}, {}],\n      \
         \"centre\": [0, 0],\n      \"radius\": 0.0,\n      \"bottom\": {},\n      \"top\": {},\n      \
         \"fitted\": false,\n      \"name\": \"{}\"",
        number(area.position.x),
        number(area.position.y),
        number(area.size.x),
        number(area.size.y),
        number(blocker.bottom),
        number(blocker.top),
        blocker.name,
    );
    if blocker.loose {
        entry.push_str(LOOSE);
    }
    entry
}

/// How her data marks a loose blocker, after its name.
const LOOSE: &str = ",\n      \"loose\": true";

/// Her data's text with every free-standing piece not yet marked loose marked, and how many.
pub fn loosened_text(text: &str, layout: &ShipLayout) -> (String, usize) {
    const OPEN: &str = "  \"blockers\": [\n";
    const SPLIT: &str = "\n    },\n";
    const CLOSE: &str = "\n    }";
    let marked: Vec<usize> = room_furniture::of(layout)
        .iter()
        .filter(|piece| piece.kind.loose() && !piece.blocker.loose)
        .map(|piece| piece.index)
        .collect();
    if marked.is_empty() {
        return (text.to_owned(), 0);
    }
    let start = text.find(OPEN).expect("her blockers") + OPEN.len();
    let end = start + text[start..].find("\n  ]").expect("her blockers' end");
    let mut entries: Vec<String> = text[start..end]
        .split(SPLIT)
        .map(|entry| entry.trim_end_matches(CLOSE).to_owned())
        .collect();
    assert_eq!(entries.len(), layout.blockers.len(), "her blockers' text");
    for &index in &marked {
        entries[index].push_str(LOOSE);
    }
    let text = format!(
        "{}{}{CLOSE}{}",
        &text[..start],
        entries.join(SPLIT),
        &text[end..]
    );
    (text, marked.len())
}

/// As her data writes a number: four places at most, a whole one with its ".0".
pub fn number(value: f64) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0 + 0.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.1}")
    } else {
        format!("{rounded}")
    }
}

/// What her data reads back for a number this module writes.
fn as_written(value: f64) -> f64 {
    number(value).parse().expect("a number")
}

/// A top as written; a hair lower where the rounding alone would make furniture machinery.
fn top_written(bottom: f64, high: f64) -> f64 {
    let top = as_written(bottom + high);
    if high <= FURNITURE_HEIGHT && top - bottom > FURNITURE_HEIGHT {
        as_written(top - 0.0001)
    } else {
        top
    }
}

/// A piece placed, with what it keeps clear of the next.
struct Placed {
    blocker: ShipBlocker,
    apart: f64,
    /// Its front a body wide, where no later piece may stand.
    lane: Option<Rect2>,
}

/// Where along a wall a piece may stand, and the lane before it.
#[derive(Clone, Copy, Debug)]
struct Spot {
    area: Rect2,
    lane: Rect2,
    wall: Wall,
    from: f64,
}

impl Spot {
    /// The front room_check asks clear of walls, a hair wider: `RoomWalls::clear` trims a sliver.
    fn checked(&self, spec: &Spec) -> Rect2 {
        let trim = room_walls::SLIVER - AS_WRITTEN;
        let (from, to) = (self.from + trim, self.from + spec.long - trim);
        let far = spec.deep + SHORT_FRONT + AS_WRITTEN;
        self.wall.rect(from, to, spec.deep - AS_WRITTEN, far)
    }
}

/// A doorway's lane into a room, and as much of it as a piece across from it keeps clear.
struct Way {
    side: usize,
    /// Into another room or out, not on into more of its own.
    door: bool,
    lane: Rect2,
    facing: Rect2,
    /// Just inside it: where a body stands to use a piece across from it.
    threshold: Vec2,
}

impl Way {
    fn faced(&self, spec: &Spec, spot: &Spot) -> bool {
        spec.faces_door && self.door && spot.wall.side == (self.side + 2) % 4
    }
}

/// One room's pieces found a place one by one, each against a wall, its doors and lanes kept.
struct Fitter<'a> {
    layout: &'a Arc<ShipLayout>,
    room: &'a ShipRoom,
    /// Of its room in her layout.
    index: usize,
    body: Body,
    runs: Vec<Wall>,
    ways: Vec<Way>,
    /// Where its doors' leaves lie open, and before its wall bars.
    doors: Vec<Rect2>,
    /// Seats' spawns on its floor, and its neighbours' bonus spots.
    spots: Vec<Vec2>,
    /// Its own bonus spots, which a piece moves aside, by their index in her layout.
    bonuses: Vec<(usize, Vec2)>,
    /// Her stairs up from its floor or down through it.
    stairs: Vec<Rect2>,
    /// Her props on its floor: a saloon's tables and chairs.
    props: Vec<Rect2>,
    /// Where a body comes in, spawns or steps off a stair, its ways first.
    seeds: Vec<Vec2>,
    grid: Grid,
    placed: Vec<Placed>,
    /// What stands in its hall's other cells.
    beside: Vec<Rect2>,
}

impl<'a> Fitter<'a> {
    fn new(
        layout: &'a Arc<ShipLayout>,
        walls: &mut RoomWalls,
        index: usize,
        body: Body,
        leaves: &[(Rect2, f64)],
    ) -> Fitter<'a> {
        let room = &layout.rooms[index];
        let longest_first = |a: &Wall, b: &Wall| {
            b.length()
                .total_cmp(&a.length())
                .then(a.side.cmp(&b.side))
                .then(a.from.total_cmp(&b.from))
        };
        let mut runs = walls.of(index);
        let faces = solid_faces(layout, walls, index, &runs);
        runs.extend(faces);
        let mut runs = flush(runs);
        runs.sort_by(longest_first);
        let mut ways = Vec::new();
        let mut seeds = Vec::new();
        for side in 0..4 {
            let gaps = walls.gaps(index, side).into_iter();
            let parts: Vec<_> = gaps
                .flat_map(|gap| walls.passable(index, side, gap))
                .collect();
            for gap in parts {
                let a = room_walls::on_side(room, side, gap.0 - DOOR_SIDE, 0.0);
                let b = room_walls::on_side(room, side, gap.1 + DOOR_SIDE, body.lane);
                let short = room_walls::on_side(room, side, gap.1 + DOOR_SIDE, SHORT_FRONT);
                let middle = (gap.0 + gap.1) * 0.5;
                let beyond = walls.beyond(index, side, gap);
                let more = usize::try_from(beyond)
                    .is_ok_and(|beyond| one_room(room, &layout.rooms[beyond], gap));
                ways.push(Way {
                    side,
                    door: !more,
                    lane: span(a, b),
                    facing: span(a, short),
                    threshold: room_walls::on_side(room, side, middle, CELL * 0.5),
                });
                seeds.push(room_walls::on_side(room, side, middle, OPENING_IN));
            }
        }
        let doors: Vec<Rect2> = leaves
            .iter()
            .filter(|(leaf, sill)| {
                (sill - room.floor_height).abs() < 0.05 && leaf.intersects(room.area, false)
            })
            .map(|&(leaf, _)| leaf)
            .collect();
        let on_floor = |height: f64| (height - room.floor_height).abs() < 1.0;
        let spawns = layout.spawns.iter().filter(|spawn| on_floor(spawn.y));
        let plan = |at: &sim::vec3::Vec3| Vec2::new(at.x, at.z);
        let near = |at: &Vec2| room.area.grow(body.radius).has_point(*at);
        let about: Vec<(usize, Vec2)> = layout
            .bonus_spots
            .iter()
            .enumerate()
            .filter(|(_, spot)| on_floor(spot.point.y))
            .map(|(index, spot)| (index, plan(&spot.point)))
            .filter(|(_, at)| near(at))
            .collect();
        let own = |at: &Vec2| room.area.has_point(*at);
        let held = about.iter().filter(|(_, at)| !own(at));
        let spots: Vec<Vec2> = spawns
            .map(plan)
            .filter(near)
            .chain(held.map(|&(_, at)| at))
            .collect();
        let bonuses: Vec<(usize, Vec2)> = about.into_iter().filter(|(_, at)| own(at)).collect();
        seeds.extend(spots.iter().copied().filter(|&at| room.area.has_point(at)));
        let stairs = stairs_on(layout, room, body);
        seeds.extend(stairs.iter().flat_map(|stair| stair.ends.iter().copied()));
        let stairs: Vec<Rect2> = stairs.into_iter().map(|stair| stair.area).collect();
        let floor = (room.area, room.floor_height);
        let grid = Grid::new(layout, walls, floor, body, &stairs, &seeds);
        let standing = layout.props.iter().filter(|prop| on_floor(prop.pos.y));
        let props = standing
            .map(|prop| {
                let half = prop.half + Vec2::new(prop.radius, prop.radius);
                Rect2::new(plan(&prop.pos) - half, half * 2.0)
            })
            .filter(|prop| prop.intersects(room.area, false))
            .collect();
        Fitter {
            layout,
            room,
            index,
            body,
            runs,
            ways,
            doors,
            spots,
            bonuses,
            stairs,
            props,
            seeds,
            grid,
            placed: Vec::new(),
            beside: Vec::new(),
        }
    }

    fn standing(&self) -> impl Iterator<Item = Rect2> + '_ {
        let placed = self.placed.iter().map(|piece| piece.blocker.area);
        placed.chain(self.beside.iter().copied())
    }

    /// Where each of its bonuses lies with its pieces and `more` standing; None with no floor left.
    fn settled(&self, more: &[Rect2]) -> Option<Vec<(usize, Vec2)>> {
        let pieces: Vec<Rect2> = self.standing().chain(more.iter().copied()).collect();
        let covers = |at: Vec2, by: f64| pieces.iter().any(|piece| piece.grow(by).has_point(at));
        let radius = self.body.radius;
        if !self.bonuses.iter().any(|&(_, at)| covers(at, radius)) {
            return Some(self.bonuses.clone());
        }
        let walker = self.body.walker;
        let grown: Vec<Rect2> = pieces.iter().map(|piece| piece.grow(walker)).collect();
        let regions = self.grid.reach(&grown);
        let thresholds = self.ways.iter().map(|way| self.grid.cell(way.threshold));
        let reached: BTreeSet<usize> = thresholds
            .chain(self.grid.cells.iter().copied())
            .flatten()
            .map(|cell| regions[cell])
            .collect();
        let columns = self.grid.columns;
        let free: Vec<Vec2> = (0..regions.len())
            .filter(|&cell| regions[cell] != usize::MAX && reached.contains(&regions[cell]))
            .map(|cell| self.grid.middle(cell % columns, cell / columns))
            .filter(|&at| self.room.area.has_point(at) && !covers(at, radius + AS_WRITTEN))
            .collect();
        let nearest = |to: Vec2| {
            let by = |a: &Vec2, b: &Vec2| {
                a.distance_squared_to(to)
                    .total_cmp(&b.distance_squared_to(to))
            };
            let at = free.iter().copied().min_by(by)?;
            Some(Vec2::new(as_written(at.x), as_written(at.y)))
        };
        self.bonuses
            .iter()
            .map(|&(index, at)| {
                let at = if covers(at, radius) { nearest(at)? } else { at };
                Some((index, at))
            })
            .collect()
    }

    /// A bath, the longest that leaves a basin a place, else the longest; with its basin.
    fn bathroom(&mut self, walls: &mut RoomWalls) -> bool {
        let tight = Spec {
            faces_door: true,
            ..BATHTUB
        };
        let mut alone = None;
        for spec in std::iter::once(BATHTUB).chain(tight.cuts()) {
            let Some(spot) = self.find(walls, &spec) else {
                continue;
            };
            self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
            if self.place_up_to(walls, BASIN) == 1 {
                return true;
            }
            alone = alone.or(Some((spec, spot)));
            self.placed.pop();
        }
        let Some((spec, spot)) = alone else {
            return false;
        };
        self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
        true
    }

    /// Ranges standing free along a galley wide enough to walk round them, in rows across it.
    fn islands(&mut self, walls: &mut RoomWalls) {
        let area = self.room.area;
        let wide = area.size.x.min(area.size.y);
        if wide < ISLAND_ROOM {
            return;
        }
        let along_x = area.size.x >= area.size.y;
        let (low, high, across) = if along_x {
            (area.position.x, area.end().x, area.get_center().y)
        } else {
            (area.position.y, area.end().y, area.get_center().x)
        };
        let bays =
            RANGE_BAY * ((high - low - ISLAND_ENDS * 2.0).min(ISLAND_LONG) / RANGE_BAY).floor();
        let (low, high) = (low + ISLAND_ENDS, high - ISLAND_ENDS);
        let side = if along_x { 0 } else { 3 };
        let floor = self.room.floor_height;
        let runs = std::mem::take(&mut self.runs);
        let room = runs.first().map_or(0, |run| run.room);
        let rows = (((wide - ISLAND_ENDS) / ISLAND_PITCH) as usize).clamp(1, ISLAND_ROWS);
        for row in 0..rows {
            let off = (row as f64 - (rows - 1) as f64 * 0.5) * ISLAND_PITCH;
            let line = across + off - RANGE.deep * 0.5;
            let mut long = bays;
            while long >= RANGE.long - AS_WRITTEN {
                let spec = Spec { long, ..RANGE };
                let centred = ((low + high - long) * 0.5, (low + high + long) * 0.5);
                self.runs = [centred, (low, high)]
                    .into_iter()
                    .map(|(from, to)| Wall {
                        room,
                        floor,
                        side,
                        from,
                        to,
                        half: 0.0,
                        line,
                    })
                    .collect();
                if let Some(spot) = self.find(walls, &spec) {
                    self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
                    break;
                }
                long -= RANGE_BAY;
            }
        }
        self.runs = runs;
    }

    /// A mast or a pillar standing in a piece's front, by the square round it.
    fn masted(&self, lane: Rect2) -> bool {
        let floor = self.room.floor_height;
        self.layout.blockers.iter().any(|round| {
            round.shape != BlockerShape::Box
                && round.bottom < floor + self.body.head
                && round.top > floor + self.body.shin
                && Rect2::new(round.centre, Vec2::ZERO)
                    .grow(round.radius)
                    .intersects(lane, false)
        })
    }

    fn hall_seats(&self) -> usize {
        ((self.room.area.get_area() / HALL_TO_A_SEAT) as usize).min(HALL_SEATS)
    }

    fn machines(&mut self, walls: &mut RoomWalls) {
        for _ in 0..MACHINES_OF_EACH {
            for spec in MACHINES {
                if self.place_up_to(walls, spec) == 1 && self.runs.len() > 1 {
                    self.runs.swap(0, 1);
                }
            }
        }
    }

    fn place_up_to(&mut self, walls: &mut RoomWalls, spec: Spec) -> usize {
        for count in 0..spec.most {
            // A desk nobody can sit at is left out.
            let Some(spot) = self.find_where(walls, &spec, spec.seat.is_some()) else {
                return count;
            };
            let seat = spec
                .seat
                .and_then(|seat| Some((seat, self.seat(walls, &spot, &spec, seat)?)));
            self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
            if let Some((seat, area)) = seat {
                self.place(seat.kind, area, seat.high, STEP, None);
            }
        }
        spec.most
    }

    /// Where a seat stands before a piece at `desk`, her ways and her other pieces left be.
    fn seat(
        &mut self,
        walls: &mut RoomWalls,
        desk: &Spot,
        spec: &Spec,
        seat: Seat,
    ) -> Option<Rect2> {
        let middle = desk.from + spec.long * 0.5;
        let (low, high) = (middle - seat.wide * 0.5, middle + seat.wide * 0.5);
        let near = spec.deep + seat.off;
        let far = near + seat.deep;
        let area = desk.wall.rect(low, high, near, far);
        let beyond = desk.wall.rect(low, high, far, far + seat.clear);
        let room = self.room.area.grow(room_walls::SLIVER);
        let floor = self.room.floor_height;
        let kept = self.bare(walls, area, STEP, false)
            && (seat.clear == 0.0
                || room.encloses(beyond)
                    && walls.clear(beyond, floor + self.body.shin, floor + self.body.head))
            && self.leaves_ways(&[desk.area, area]);
        kept.then_some(area)
    }

    /// Whether an area is bare floor; to a hall's piece, where its cells meet is no way through it.
    fn bare(&self, walls: &mut RoomWalls, area: Rect2, apart: f64, hall: bool) -> bool {
        let floor = self.room.floor_height;
        let mut ways = self.ways.iter().filter(|way| way.door || !hall);
        let hair = area.grow(AS_WRITTEN);
        let round = area.grow(self.body.radius);
        let taken = |other: &Placed| {
            let front = other
                .lane
                .map(|lane| near_of(other.blocker.area, lane, SHORT_FRONT));
            other.blocker.area.grow(apart).intersects(area, false)
                || front
                    .is_some_and(|front| front.grow(-room_walls::SLIVER).intersects(area, false))
        };
        let crosses = |other: &Rect2| other.intersects(area, false);
        self.room.area.encloses(area)
            && !ways.any(|way| way.lane.intersects(hair, false))
            && !self.doors.iter().any(|door| door.intersects(hair, false))
            && !self.spots.iter().any(|&at| round.has_point(at))
            && !self.placed.iter().any(taken)
            && !self.stairs.iter().any(crosses)
            && !self.props.iter().any(crosses)
            && walls.clear(area, floor, floor + HEADROOM)
            && floored(self.layout, area, floor)
    }

    /// Whether its ways still lead through and its bonuses have a place, `pieces` standing too.
    fn leaves_ways(&self, pieces: &[Rect2]) -> bool {
        let walker = self.body.walker;
        let standing = self.standing().chain(pieces.iter().copied());
        let grown: Vec<Rect2> = standing.map(|at| at.grow(walker)).collect();
        self.grid.keeps_ways(&grown, &[], &self.stood_at()) && self.settled(pieces).is_some()
    }

    /// Where a body stands to use each of its pieces; a barman's lane is too narrow for the grid.
    fn stood_at(&self) -> Vec<Rect2> {
        let bar = FurnitureKind::BarCounter.name();
        let counters = self.placed.iter().filter(|other| other.blocker.name == bar);
        let counters: Vec<Rect2> = counters.map(|other| other.blocker.area).collect();
        let lanes = self.placed.iter().filter_map(|other| other.lane);
        lanes
            .map(|lane| lane.grow(IN_REACH))
            .filter(|lane| !counters.iter().any(|bar| bar.intersects(*lane, false)))
            .collect()
    }

    /// A rack of bottles and its counter, the longest pair that leaves its ways: whether one stands.
    fn bar(&mut self, walls: &mut RoomWalls) -> bool {
        BAR_LONG.into_iter().any(|long| {
            let counter = Seat {
                wide: long,
                ..BAR_COUNTER
            };
            self.place_up_to(walls, Spec { long, ..RACK }.seated(counter)) == 1
        })
    }

    /// Bunks standing free in rows, in pairs back to back, then singly, clear of `others`.
    fn rows(&mut self, walls: &mut RoomWalls, most: usize, others: &[Rect2]) {
        let area = self.room.area;
        let steps = |long: f64| (long / CELL) as usize;
        let mut left = most;
        for (abreast, along_x) in [(2, false), (2, true), (1, false), (1, true)] {
            let (size, beside) = if along_x {
                (Vec2::new(BUNK.long, BUNK.deep), Vec2::new(0.0, BUNK.deep))
            } else {
                (Vec2::new(BUNK.deep, BUNK.long), Vec2::new(BUNK.deep, 0.0))
            };
            for row in 0..steps(area.size.y) {
                for column in 0..steps(area.size.x) {
                    let at = area.position + Vec2::new(column as f64, row as f64) * CELL;
                    let bunks: Vec<Rect2> = (0..abreast)
                        .map(|nth| Rect2::new(at + beside * nth as f64, size))
                        .collect();
                    if abreast > left || !self.stand_free(walls, &bunks, others) {
                        continue;
                    }
                    for bunk in bunks {
                        self.place(BUNK.kind, bunk, BUNK.high, DORMITORY_AISLE, None);
                    }
                    left -= abreast;
                }
            }
        }
    }

    /// Whether bunks side by side have an aisle all round them, so none shuts a way.
    fn stand_free(&self, walls: &mut RoomWalls, bunks: &[Rect2], others: &[Rect2]) -> bool {
        let floor = self.room.floor_height;
        let whole = bunks.iter().fold(bunks[0], |all, &bunk| all.merge(bunk));
        let round = whole.grow(DORMITORY_AISLE);
        let meets = |other: &Rect2| other.intersects(round, false);
        let mut lanes = self.ways.iter().filter(|way| way.door).map(|way| way.lane);
        self.room.area.grow(-OFF_A_JOIN).encloses(whole)
            && !lanes.any(|lane| lane.intersects(whole, false))
            && !self.doors.iter().any(|door| door.intersects(whole, false))
            && !(self.spots.iter()).any(|&at| whole.grow(self.body.radius).has_point(at))
            && !self.placed.iter().any(|other| meets(&other.blocker.area))
            && !others.iter().chain(&self.stairs).any(meets)
            && walls.clear(round, floor, floor + HEADROOM)
            && floored(self.layout, whole, floor)
            && self.settled(bunks).is_some()
    }

    /// Tables standing free, spaced along its length, seats round each: how many stand.
    fn groups(&mut self, walls: &mut RoomWalls, group: Group, count: usize) -> usize {
        let area = self.room.area;
        let middle = area.get_center();
        (0..count)
            .filter(|&nth| {
                let share = (nth as f64 + 0.5) / count as f64;
                let near = if area.size.x >= area.size.y {
                    Vec2::new(area.position.x + area.size.x * share, middle.y)
                } else {
                    Vec2::new(middle.x, area.position.y + area.size.y * share)
                };
                self.group(walls, &group, near)
            })
            .count()
    }

    /// A table and its seats as near a place as they stand clear of all else.
    fn group(&mut self, walls: &mut RoomWalls, group: &Group, near: Vec2) -> bool {
        let hall = group.off_pieces > 0.0;
        let steps = (GROUP_REACH / GROUP_STEP) as i32;
        let mut offs: Vec<Vec2> = (-steps..=steps)
            .flat_map(|x| (-steps..=steps).map(move |z| Vec2::new(x as f64, z as f64) * GROUP_STEP))
            .collect();
        offs.sort_by(|a, b| {
            let (from_a, from_b) = (a.length_squared(), b.length_squared());
            from_a
                .total_cmp(&from_b)
                .then(a.x.total_cmp(&b.x))
                .then(a.y.total_cmp(&b.y))
        });
        let ways = group.ways(self.room.area.size.x >= self.room.area.size.y);
        for off in offs {
            for &way in &ways {
                let laid = group.laid(near + off, way);
                let apart = group.table.apart;
                if !laid.iter().all(|&area| self.bare(walls, area, apart, hall))
                    || !self.stands_off(walls, group, &laid)
                    || !self.leaves_ways(&laid)
                {
                    continue;
                }
                self.place(group.table.kind, laid[0], group.table.high, apart, None);
                for &seat in &laid[1..] {
                    self.place(group.seat.kind, seat, group.seat.high, STEP, None);
                }
                return true;
            }
        }
        false
    }

    /// Whether all of a group keeps as far off her own pieces and her walls as it is to.
    fn stands_off(&self, walls: &mut RoomWalls, group: &Group, laid: &[Rect2]) -> bool {
        let floor = self.room.floor_height;
        let whole = laid.iter().fold(laid[0], |all, &area| all.merge(area));
        let tall = |blocker: &ShipBlocker| blocker.top > floor + HEADROOM - room_walls::SLIVER;
        let low = |blocker: &ShipBlocker| !tall(blocker);
        let (near, round) = (whole.grow(group.off_pieces), whole.grow(group.off_walls));
        let beside = |other: &Rect2| other.intersects(near, false);
        let to = floor + HEADROOM;
        (group.off_pieces == 0.0
            || (!self.props.iter().chain(&self.beside).any(beside)
                && walls.clear_but(near, floor, to, &tall)))
            && (group.off_walls == 0.0 || walls.clear_but(round, floor, to, &low))
    }

    /// A piece on the nearest wall to `at` with room for it there, clear of its windows.
    fn stand_by(&mut self, walls: &mut RoomWalls, panes: &[Pane], spec: &Spec, at: Vec2) -> bool {
        let floor = self.room.floor_height;
        let fireplace = spec.kind == FurnitureKind::Fireplace;
        let tall = if fireplace { OVERMANTEL } else { spec.high };
        let steps = (HALL_REACH / STEP) as i32;
        let mut spots: Vec<Spot> = Vec::new();
        for wall in self.runs.clone() {
            let middle = if wall.along_x() { at.x } else { at.y };
            let first = middle - spec.long * 0.5;
            let spot = |step: i32| self.spot(wall, first + f64::from(step) * STEP, spec);
            let fits = |spot: &Spot| {
                spot.from >= wall.from && spot.from + spec.long <= wall.to + room_walls::SLIVER
            };
            spots.extend((-steps..=steps).map(spot).filter(fits));
        }
        let off = |spot: &Spot| spot.area.get_center().distance_to(at);
        spots.retain(|spot| off(spot) < HALL_REACH);
        spots.sort_by(|a, b| off(a).total_cmp(&off(b)));
        let glazed = |spot: &Spot| {
            let middle = spot.from + spec.long * 0.5;
            panes.iter().any(|pane| {
                (pane.room, pane.side) == (self.index, spot.wall.side)
                    && (pane.along - middle).abs() < (pane.wide + spec.long) * 0.5 + STEP
                    && pane.centre.y - pane.high * 0.5 < floor + tall
            })
        };
        spots.retain(|spot| !glazed(spot));
        for spot in spots {
            let headed = !fireplace || {
                let middle = spot.area.get_center();
                walls.deckhead(self.room, middle.x, middle.y) > floor + OVERMANTEL
                    && walls.clear(spot.area, floor, floor + OVERMANTEL)
            };
            if headed && self.room_at(walls, &spot, spec) {
                let seat = spec
                    .seat
                    .map(|seat| (seat, self.seat(walls, &spot, spec, seat)));
                if matches!(seat, Some((_, None))) {
                    continue;
                }
                self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
                if let Some((seat, Some(area))) = seat {
                    self.place(seat.kind, area, seat.high, STEP, None);
                }
                return true;
            }
        }
        false
    }

    /// WCs each in a cubicle of its own, or where none fits, one standing well off the rest.
    fn closets(&mut self, walls: &mut RoomWalls, most: usize) -> usize {
        let side = PARTITION_THICK + CUBICLE_SIDE;
        let long = CLOSET.long + side * 2.0;
        let lone = Spec {
            most: 1,
            ..CLOSET.apart(LONE_CLOSET)
        };
        let tight = Spec {
            front: Some(SHORT_FRONT),
            faces_door: true,
            ..lone
        };
        'closets: for count in 0..most {
            for deep in PARTITION_DEEP {
                let cubicle = Spec::new(FurnitureKind::WaterCloset, long, deep, 0.0, 1).apart(0.0);
                let Some(Spot { wall, from, .. }) = self.find(walls, &cubicle) else {
                    continue;
                };
                let to = from + long;
                let lane = wall.rect(from, to, CLOSET.deep, deep + self.body.lane);
                let closet = wall.rect(from + side, to - side, 0.0, CLOSET.deep);
                self.place(CLOSET.kind, closet, CLOSET.high, STEP, Some(lane));
                for (a, b) in [(from, from + PARTITION_THICK), (to - PARTITION_THICK, to)] {
                    let partition = wall.rect(a, b, 0.0, deep);
                    self.place_named(PARTITION, partition, PARTITION_HIGH, 0.0, None);
                }
                continue 'closets;
            }
            if self.place_up_to(walls, lone) == 0 && self.place_up_to(walls, tight) == 0 {
                return count;
            }
        }
        most
    }

    /// Mess tables as long as its walls allow, an aisle apart; a bench down each side is the table's.
    fn messes(&mut self, walls: &mut RoomWalls) {
        let aisle = self.body.lane;
        'tables: loop {
            for long in MESS_LENGTHS {
                let table = Spec::new(FurnitureKind::MessTable, long, MESS_DEPTH, TABLE_HEIGHT, 1);
                let Some(spot) = self.find(walls, &table.apart(aisle)) else {
                    continue;
                };
                let area = spot.wall.rect(spot.from, spot.from + long, 0.0, MESS_DEPTH);
                self.place(
                    FurnitureKind::MessTable,
                    area,
                    TABLE_HEIGHT,
                    aisle,
                    Some(spot.lane),
                );
                continue 'tables;
            }
            return;
        }
    }

    fn place(
        &mut self,
        kind: FurnitureKind,
        area: Rect2,
        high: f64,
        apart: f64,
        lane: Option<Rect2>,
    ) {
        self.place_named(kind.name(), area, high, apart, lane);
    }

    fn place_named(&mut self, name: &str, area: Rect2, high: f64, apart: f64, lane: Option<Rect2>) {
        let bottom = as_written(self.room.floor_height);
        let blocker = ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(
                as_written(area.position.x),
                as_written(area.position.y),
                as_written(area.size.x),
                as_written(area.size.y),
            ),
            bottom,
            top: top_written(bottom, high),
            name: name.to_owned(),
            loose: FurnitureKind::named(name).is_some_and(FurnitureKind::loose),
            ..ShipBlocker::default()
        };
        self.placed.push(Placed {
            blocker,
            apart,
            lane,
        });
    }

    fn find(&mut self, walls: &mut RoomWalls, spec: &Spec) -> Option<Spot> {
        self.find_where(walls, spec, false)
    }

    /// The first place along its walls a piece may stand; `seated`, with a chair before it.
    fn find_where(&mut self, walls: &mut RoomWalls, spec: &Spec, seated: bool) -> Option<Spot> {
        let runs = self.runs.clone();
        for wall in runs {
            let mut from = wall.from;
            while from + spec.long <= wall.to + room_walls::SLIVER {
                let spot = self.spot(wall, from, spec);
                let sat = |fitter: &mut Self, walls: &mut RoomWalls| {
                    spec.seat
                        .is_some_and(|seat| fitter.seat(walls, &spot, spec, seat).is_some())
                };
                if self.room_at(walls, &spot, spec) && (!seated || sat(self, walls)) {
                    return Some(spot);
                }
                from += STEP;
            }
        }
        None
    }

    fn spot(&self, wall: Wall, from: f64, spec: &Spec) -> Spot {
        let to = from + spec.long;
        let lane = spec.deep + spec.front.unwrap_or(self.body.lane);
        Spot {
            area: wall.rect(from, to, 0.0, spec.deep),
            lane: wall.rect(from, to, spec.deep, lane),
            wall,
            from,
        }
    }

    fn room_at(&mut self, walls: &mut RoomWalls, spot: &Spot, spec: &Spec) -> bool {
        let Spot { area, lane, .. } = *spot;
        let (high, apart) = (spec.high, spec.apart);
        let room = self.room.area.grow(room_walls::SLIVER);
        let floor = self.room.floor_height;
        let inner = area.grow(-room_walls::SLIVER);
        let ahead = lane.grow(-room_walls::SLIVER);
        if !room.encloses(area)
            || !room.encloses(lane)
            || self.ways.iter().any(|way| {
                let kept = if way.faced(spec, spot) {
                    way.facing
                } else {
                    way.lane
                };
                kept.intersects(area.grow(AS_WRITTEN), false)
            })
            || self
                .doors
                .iter()
                .any(|door| door.intersects(area.grow(AS_WRITTEN), false))
            || self
                .spots
                .iter()
                .any(|&at| area.grow(self.body.radius).has_point(at))
            || self
                .props
                .iter()
                .any(|prop| prop.intersects(area, false) || prop.intersects(ahead, false))
        {
            return false;
        }
        for other in &self.placed {
            let checked = AS_WRITTEN - room_walls::SLIVER;
            let their_lane = other
                .lane
                .is_some_and(|lane| lane.grow(checked).intersects(area, false));
            if their_lane
                || other
                    .blocker
                    .area
                    .grow(apart.max(other.apart))
                    .intersects(inner, false)
                || other.blocker.area.intersects(ahead, false)
            {
                return false;
            }
        }
        if !walls.clear(
            area.grow(room_walls::SLIVER - 0.001),
            floor,
            floor + HEADROOM.max(high),
        ) || !walls.clear(ahead, floor + self.body.shin, floor + self.body.head)
            || !walls.clear(spot.checked(spec), floor + KNEES, floor + self.body.head)
            || !floored(self.layout, area, floor)
            || self.masted(lane)
            || self
                .stairs
                .iter()
                .any(|stair| stair.intersects(area, false) || stair.intersects(ahead, false))
        {
            return false;
        }
        let walker = self.body.walker;
        let standing = self.standing().chain([area]);
        let grown: Vec<Rect2> = standing.map(|at| at.grow(walker)).collect();
        let faced: Vec<(usize, usize)> = self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| way.faced(spec, spot))
            .filter_map(|(seed, way)| Some((seed, self.grid.open_cell(way.threshold)?)))
            .collect();
        let mut stood = self.stood_at();
        stood.push(lane.grow(IN_REACH));
        self.grid.keeps_ways(&grown, &faced, &stood) && self.settled(&[area]).is_some()
    }
}

/// Runs end to end along one side as one run, at the face of the prouder: a hand's breadth at most.
fn flush(mut runs: Vec<Wall>) -> Vec<Wall> {
    const PROUD: f64 = 0.1;
    runs.sort_by(|a, b| a.side.cmp(&b.side).then(a.from.total_cmp(&b.from)));
    let mut whole: Vec<Wall> = Vec::new();
    for run in runs {
        match whole.last_mut() {
            Some(last)
                if last.side == run.side
                    && run.from - last.to < room_walls::SLIVER
                    && (last.half - run.half).abs() < PROUD =>
            {
                last.to = last.to.max(run.to);
                last.half = last.half.max(run.half);
            }
            _ => whole.push(run),
        }
    }
    whole
}

/// A trunk's or casing's upright face along a room's side: a wall to stand a piece against.
fn solid_faces(
    layout: &ShipLayout,
    walls: &mut RoomWalls,
    index: usize,
    runs: &[Wall],
) -> Vec<Wall> {
    let room = &layout.rooms[index];
    let (area, floor) = (room.area, room.floor_height);
    let corner = runs.iter().map(|run| run.half).fold(0.03, f64::max);
    let mut faces = Vec::new();
    for found in walls.near(area.grow(room_walls::INSIDE_BY)) {
        let solid = &layout.blockers[found];
        let plan = solid.area;
        if solid.shape != BlockerShape::Box
            || room_walls::is_wall(solid)
            || solid.bottom > floor + 0.05
            || solid.top < floor + HEADROOM
        {
            continue;
        }
        for side in 0..4usize {
            let (line, into) = match side {
                0 => (area.position.y, plan.end().y - area.position.y),
                1 => (area.end().x, area.end().x - plan.position.x),
                2 => (area.end().y, area.end().y - plan.position.y),
                _ => (area.position.x, plan.end().x - area.position.x),
            };
            if into.abs() > room_walls::INSIDE_BY {
                continue;
            }
            let (low, high, from, to) = if side.is_multiple_of(2) {
                (area.position.x, area.end().x, plan.position.x, plan.end().x)
            } else {
                (area.position.y, area.end().y, plan.position.y, plan.end().y)
            };
            let (from, to) = (from.max(low + corner), to.min(high - corner));
            if to - from > room_walls::SLIVER {
                faces.push(Wall {
                    room: index,
                    floor,
                    side,
                    from,
                    to,
                    half: into.max(0.0),
                    line,
                });
            }
        }
    }
    faces
}

/// A stair a room's floor meets: its plan, shut to a walker, and where a body steps on or off it.
struct Stair {
    area: Rect2,
    ends: Vec<Vec2>,
}

fn stairs_on(layout: &ShipLayout, room: &ShipRoom, body: Body) -> Vec<Stair> {
    let floor = room.floor_height;
    let off = body.walker + CELL * 1.5;
    let near = room.area.grow(off);
    let stair = |ramp: &ShipRamp| {
        // A boiler room's ladder passes under four rooms: what of it is near this floor counts.
        let area = stair_steps::plan_between(ramp, floor - UNDER_A_FLOOR, floor + body.head)?;
        let meets = ramp.base() < floor + body.head
            && ramp.start_height.max(ramp.end_height) > floor - ON_FLOOR
            && area.intersects(near, false);
        if !meets {
            return None;
        }
        let (low, high, middle) = (ramp.area.position, ramp.area.end(), ramp.area.get_center());
        let ends = [(ramp.start_height, true), (ramp.end_height, false)]
            .into_iter()
            .filter(|(height, _)| (height - floor).abs() < ON_FLOOR)
            .map(|(_, start)| match (ramp.axis, start) {
                (RampAxis::X, true) => Vec2::new(low.x - off, middle.y),
                (RampAxis::X, false) => Vec2::new(high.x + off, middle.y),
                (RampAxis::Z, true) => Vec2::new(middle.x, low.y - off),
                (RampAxis::Z, false) => Vec2::new(middle.x, high.y + off),
            })
            .collect();
        Some(Stair { area, ends })
    };
    layout.ramps.iter().filter_map(stair).collect()
}

/// As much of a piece's lane as lies within `deep` of the piece.
fn near_of(piece: Rect2, lane: Rect2, deep: f64) -> Rect2 {
    let reach = piece.grow(deep);
    let from = Vec2::new(
        lane.position.x.max(reach.position.x),
        lane.position.y.max(reach.position.y),
    );
    let to = Vec2::new(
        lane.end().x.min(reach.end().x),
        lane.end().y.min(reach.end().y),
    );
    span(from, to)
}

fn span(a: Vec2, b: Vec2) -> Rect2 {
    Rect2::new(Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::ZERO)
        .expand(Vec2::new(a.x.max(b.x), a.y.max(b.y)))
}

/// Whether her floor at its height lies under all of an area.
fn floored(layout: &ShipLayout, area: Rect2, floor: f64) -> bool {
    let mut covered = 0.0;
    for platform in &layout.platforms {
        if (platform.height - floor).abs() >= 0.05 || !platform.area.intersects(area, false) {
            continue;
        }
        let low = Vec2::new(
            area.position.x.max(platform.area.position.x),
            area.position.y.max(platform.area.position.y),
        );
        let high = Vec2::new(
            area.end().x.min(platform.area.end().x),
            area.end().y.min(platform.area.end().y),
        );
        covered += (high.x - low.x).max(0.0) * (high.y - low.y).max(0.0);
    }
    covered >= area.get_area() - 0.001
}

/// A room's floor in cells, those a body's middle could stand on as it was.
struct Grid {
    origin: Vec2,
    columns: usize,
    rows: usize,
    open: Vec<bool>,
    /// Per seed its cell, and each cell's region as she was laid out.
    cells: Vec<Option<usize>>,
    met: Vec<usize>,
}

impl Grid {
    fn new(
        layout: &ShipLayout,
        walls: &mut RoomWalls,
        (area, floor): (Rect2, f64),
        body: Body,
        stairs: &[Rect2],
        seeds: &[Vec2],
    ) -> Grid {
        let columns = ((area.size.x / CELL).ceil() as usize).max(1);
        let rows = ((area.size.y / CELL).ceil() as usize).max(1);
        let standing: Vec<Rect2> = walls
            .near(area)
            .into_iter()
            .map(|index| &layout.blockers[index])
            .filter(|blocker| blocker.bottom < floor + body.head && blocker.top > floor + body.shin)
            .map(|blocker| room_walls::plan_of(blocker).grow(body.walker))
            .chain(stairs.iter().map(|stair| stair.grow(body.walker)))
            .collect();
        let mut grid = Grid {
            origin: area.position,
            columns,
            rows,
            open: vec![true; columns * rows],
            cells: Vec::new(),
            met: Vec::new(),
        };
        for row in 0..rows {
            for column in 0..columns {
                let at = grid.middle(column, row);
                grid.open[row * columns + column] =
                    !standing.iter().any(|blocker| blocker.has_point(at));
            }
        }
        grid.cells = seeds
            .iter()
            .map(|&seed| grid.cell(seed).filter(|&cell| grid.open[cell]))
            .collect();
        grid.met = grid.reach(&[]);
        grid
    }

    fn middle(&self, column: usize, row: usize) -> Vec2 {
        self.origin + Vec2::new((column as f64 + 0.5) * CELL, (row as f64 + 0.5) * CELL)
    }

    fn open_cell(&self, at: Vec2) -> Option<usize> {
        self.cell(at).filter(|&cell| self.open[cell])
    }

    fn cell(&self, at: Vec2) -> Option<usize> {
        let off = (at - self.origin) / CELL;
        if off.x < 0.0 || off.y < 0.0 {
            return None;
        }
        let (column, row) = (off.x as usize, off.y as usize);
        (column < self.columns && row < self.rows).then_some(row * self.columns + column)
    }

    /// Round `grown` seeds that met still meet, only slivers are walled off, one gets to each `stood`.
    fn keeps_ways(&self, grown: &[Rect2], moved: &[(usize, usize)], stood: &[Rect2]) -> bool {
        let now = self.reach(grown);
        let before = &self.met;
        let mut cells = self.cells.clone();
        for &(seed, cell) in moved {
            cells[seed] = Some(cell);
        }
        for (a, &cell_a) in cells.iter().enumerate() {
            let Some(cell_a) = cell_a else {
                continue;
            };
            if now[cell_a] == usize::MAX {
                return false;
            }
            for &cell_b in cells.iter().skip(a + 1).flatten() {
                if before[cell_a] == before[cell_b] && now[cell_a] != now[cell_b] {
                    return false;
                }
            }
        }
        let seeded = |regions: &[usize]| -> BTreeSet<usize> {
            cells.iter().flatten().map(|&cell| regions[cell]).collect()
        };
        let (was, is) = (seeded(before), seeded(&now));
        let mut walled_off: BTreeMap<usize, usize> = BTreeMap::new();
        for (&region, &old) in now.iter().zip(before) {
            if region != usize::MAX && !is.contains(&region) && was.contains(&old) {
                *walled_off.entry(region).or_default() += 1;
            }
        }
        let gets_to = |stood: &Rect2| {
            is.is_empty()
                || (0..now.len()).any(|cell| {
                    is.contains(&now[cell])
                        && stood.has_point(self.middle(cell % self.columns, cell / self.columns))
                })
        };
        walled_off.values().all(|&cells| cells <= SLIVER_CELLS) && stood.iter().all(gets_to)
    }

    /// Each open cell's region, numbered; usize::MAX for a cell shut.
    fn reach(&self, grown: &[Rect2]) -> Vec<usize> {
        let count = self.columns * self.rows;
        let mut region = vec![usize::MAX; count];
        let open: Vec<bool> = (0..count)
            .map(|cell| {
                self.open[cell] && {
                    let at = self.middle(cell % self.columns, cell / self.columns);
                    !grown.iter().any(|area| area.has_point(at))
                }
            })
            .collect();
        let mut next = 0;
        let mut queue = Vec::new();
        for start in 0..count {
            if !open[start] || region[start] != usize::MAX {
                continue;
            }
            region[start] = next;
            queue.push(start);
            while let Some(cell) = queue.pop() {
                let (column, row) = (cell % self.columns, cell / self.columns);
                let mut visit = |other: usize| {
                    if open[other] && region[other] == usize::MAX {
                        region[other] = next;
                        queue.push(other);
                    }
                };
                if column > 0 {
                    visit(cell - 1);
                }
                if column + 1 < self.columns {
                    visit(cell + 1);
                }
                if row > 0 {
                    visit(cell - self.columns);
                }
                if row + 1 < self.rows {
                    visit(cell + self.columns);
                }
            }
            next += 1;
        }
        region
    }
}
