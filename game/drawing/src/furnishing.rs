//! Her plain rooms furnished in her data: boxes named for their furniture (ADR 0134).

use crate::cabin_fittings;
use crate::door_fittings;
use crate::fittings::{EveryPart, Fittings};
use crate::furniture_kind::FurnitureKind;
use crate::lift_look;
use crate::room_furniture::{
    self, BERTH_LENGTH, BERTH_RISE, BERTH_WIDTH, FURNITURE_HEIGHT, ON_FLOOR, SHORT_BERTH,
};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_walls::{self, RoomWalls, Wall};
use crate::service_fittings;
use crate::ship_drawing;
use crate::survey::Survey;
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

/// Up to here over its floor nothing may stand where a piece goes.
const HEADROOM: f64 = 2.0;

/// Past a doorway's jambs grown by `Body::walker`.
const OPENING_IN: f64 = 0.5;

/// Before a berth cut short: room to stand at it, if not to pass (room_check's front).
const SHORT_FRONT: f64 = 0.5;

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
}

#[derive(Clone, Copy, Debug)]
struct Seat {
    kind: FurnitureKind,
    wide: f64,
    deep: f64,
    high: f64,
    /// Left between the piece and its seat.
    off: f64,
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
}

const BERTH: Spec = Spec::new(
    FurnitureKind::Berth,
    BERTH_LENGTH,
    BERTH_WIDTH,
    BERTH_RISE,
    1,
);
const DESK: Spec = Spec::new(FurnitureKind::WritingDesk, 1.0, 0.55, 0.76, 1).seated(Seat {
    kind: FurnitureKind::Chair,
    wide: 0.45,
    deep: 0.45,
    high: 0.9,
    off: 0.0,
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
    });
const BATHTUB: Spec = Spec::new(FurnitureKind::Bathtub, 1.7, 0.75, 0.6, 1);
/// A hip bath's length: the shortest a bath is cut to.
const SHORT_BATH: f64 = 1.2;
const BASIN: Spec = Spec::new(FurnitureKind::WashBasin, 0.6, 0.5, 1.0, 1).apart(0.2);
const CLOSET: Spec = Spec::new(FurnitureKind::WaterCloset, 0.5, 0.7, 1.0, 4).apart(0.4);
const SHELVES: Spec = Spec::new(FurnitureKind::LinenShelves, 1.0, 0.5, 1.15, 4);
const OVEN: Spec = Spec::new(FurnitureKind::BakeOven, 1.6, 1.2, 1.2, 2).apart(0.3);
const COUNTER: Spec = Spec::new(FurnitureKind::Counter, 1.5, 0.7, 1.0, 2);
const SETTEE: Spec = Spec::new(FurnitureKind::Settee, 2.0, 0.8, 0.45, 1).apart(0.3);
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

/// What a plain room is furnished with, by its name and kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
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
    },
    Sitting,
    Pantry,
    /// Ranges and counters along its walls by its size, and ranges standing free in a wide one.
    Galley,
    /// Its machines along its two longest walls, turn about, clear of its wall bars.
    Gymnasium,
    /// Two basins, a chair before each, and a settee to wait on.
    Barber,
    /// A couch, the surgeon's desk, a basin and a press.
    Surgery,
    /// A desk and its chair; two in a large one.
    Office,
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
        });
    }
    if name.contains("sitting room") || name.contains("private promenade") {
        return Some(Plan::Sitting);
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
        return Some(Plan::Office);
    }
    if let Some(part) = Turkish::named(&name).filter(|_| says(Says::TurkishBath)) {
        return Some(Plan::Turkish(part));
    }
    if says(Says::Washing) {
        return Some(if name.contains("wash place") {
            Plan::WashPlace
        } else {
            Plan::Lavatory
        });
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
        RoomKind::Service if name.contains("linen room") || name.contains("linen drying") => {
            Some(Plan::Linen)
        }
        RoomKind::Service
            if name.contains("pantry")
                || name.contains("scullery")
                || name.contains("galley store")
                || name.contains("servery")
                || name.contains("workshop")
                || name.contains("butcher's shop")
                || name.ends_with(" bar") =>
        {
            Some(Plan::Pantry)
        }
        RoomKind::Service if name.contains("bake") => Some(Plan::Bakery),
        RoomKind::Service if says(Says::Galley) => Some(Plan::Galley),
        _ => None,
    }
}

/// Every box her data names for a piece of furniture: all of them this module's own.
pub fn is_furnished(blocker: &ShipBlocker) -> bool {
    FurnitureKind::named(&blocker.name).is_some() || blocker.name == PARTITION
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
    let mut made = Vec::new();
    let mut moved = Vec::new();
    for cells in whole_rooms(layout, &mut walls) {
        let Some(plan) = plan_of(&layout.rooms[cells[0]], kinds[cells[0]]) else {
            continue;
        };
        let not_plain = |walls: &mut RoomWalls, cell: usize| {
            let room = &layout.rooms[cell];
            let boxes = walls.boxes_at(room, 0.0).into_iter();
            let mut highs = boxes.map(|index| &layout.blockers[index]);
            // Higher, it is a trunk or a lift's thick wall and no piece of hers.
            room.crawl_space || highs.any(|piece| piece.top - piece.bottom < HEADROOM)
        };
        // Her own pieces in one cell leave its others to be furnished (ADR 0248).
        let cells: Vec<usize> = cells
            .into_iter()
            .filter(|&cell| !not_plain(&mut walls, cell))
            .collect();
        if cells.is_empty() {
            continue;
        }
        let mut fitters: Vec<Fitter> = cells
            .iter()
            .map(|&cell| Fitter::new(layout, &mut walls, cell, body, &leaves))
            .collect();
        let floor = |cells: &[usize]| -> f64 {
            let areas = cells.iter().map(|&cell| layout.rooms[cell].area.get_area());
            areas.sum()
        };
        let specs: Vec<Spec> = match plan {
            Plan::Mess => {
                for fitter in &mut fitters {
                    fitter.messes(&mut walls);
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
                let bathed = fitters.iter_mut().any(|fitter| fitter.bathroom(&mut walls));
                if !bathed {
                    let _ = fitters
                        .iter_mut()
                        .any(|fitter| fitter.place_up_to(&mut walls, BASIN) == 1);
                }
                Vec::new()
            }
            Plan::Lavatory => vec![CLOSET, Spec { most: 2, ..BASIN }],
            Plan::WashPlace => vec![Spec { most: 6, ..BASIN }],
            Plan::Linen => vec![SHELVES],
            Plan::Hall { plain } => {
                let seat = if plain { WALL_BENCH } else { SETTEE };
                for fitter in &mut fitters {
                    let most = fitter.hall_seats();
                    fitter.place_up_to(&mut walls, Spec { most, ..seat }.apart(HALL_APART));
                }
                Vec::new()
            }
            Plan::Sitting => vec![SETTEE, ARMCHAIR],
            Plan::Pantry => {
                let by_floor = (floor(&cells) / PANTRY_TO_A_COUNTER) as usize;
                let most = by_floor.clamp(PANTRY_COUNTERS, LARGE_PANTRY_COUNTERS);
                vec![Spec { most, ..COUNTER }]
            }
            Plan::Bakery => vec![OVEN, COUNTER],
            Plan::Galley => {
                for fitter in &mut fitters {
                    fitter.islands(&mut walls);
                }
                let floor: f64 = cells
                    .iter()
                    .map(|&cell| layout.rooms[cell].area.get_area())
                    .sum();
                let share = |to_each: f64, most: usize| ((floor / to_each) as usize).clamp(1, most);
                vec![
                    Spec {
                        most: share(GALLEY_TO_A_RANGE, GALLEY_RANGES),
                        ..RANGE
                    },
                    Spec {
                        most: share(GALLEY_TO_A_COUNTER, GALLEY_COUNTERS),
                        ..COUNTER
                    },
                ]
            }
            Plan::Gymnasium => {
                for fitter in &mut fitters {
                    fitter.machines(&mut walls);
                }
                Vec::new()
            }
            Plan::Barber => vec![BARBERS_BASIN, SETTEE],
            Plan::Surgery => vec![BERTH, DESK, BASIN, Spec { most: 1, ..SHELVES }],
            Plan::Office => {
                let most = if floor(&cells) >= LARGE_OFFICE { 2 } else { 1 };
                vec![Spec { most, ..DESK }.apart(OFFICE_APART)]
            }
            Plan::Turkish(Turkish::Cooling) => {
                let most = ((floor(&cells) / COOLING_TO_A_COUCH) as usize).clamp(1, COUCHES);
                vec![Spec { most, ..SETTEE }.apart(BATHERS_APART), ARMCHAIR]
            }
            Plan::Turkish(Turkish::Hot) => {
                let most = ((floor(&cells) / HOT_TO_A_CHAIR) as usize).clamp(1, HOT_CHAIRS);
                vec![Spec { most, ..ARMCHAIR }.apart(BATHERS_APART)]
            }
            Plan::Turkish(Turkish::Steam) => vec![WALL_BENCH],
            Plan::Turkish(Turkish::Shampooing) => vec![BERTH, BASIN],
        };
        for spec in specs {
            let mut left = spec.most;
            for fitter in &mut fitters {
                left -= if spec.kind == FurnitureKind::WaterCloset {
                    fitter.closets(&mut walls, left)
                } else {
                    fitter.place_up_to(&mut walls, Spec { most: left, ..spec })
                };
            }
            if spec.kind == FurnitureKind::Berth && left == spec.most {
                short_berth(&mut fitters, &mut walls);
            }
        }
        for fitter in fitters {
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

/// Before each set of wall bars hung in her, a body's lane all round: no piece stands there.
fn wall_bars(survey: &Survey, layout: &ShipLayout, body: Body) -> Vec<(Rect2, f64)> {
    service_fittings::placements(survey, None, None, None, None)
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

/// The longest berth that fits, cut a step at a time, where no whole one does.
fn short_berth(fitters: &mut [Fitter], walls: &mut RoomWalls) {
    let cuts = ((BERTH_LENGTH - SHORT_BERTH) / STEP).round() as usize;
    for cut in 1..=cuts {
        let spec = Spec {
            long: BERTH_LENGTH - cut as f64 * STEP,
            most: 1,
            front: Some(SHORT_FRONT),
            ..BERTH
        };
        for fitter in fitters.iter_mut() {
            if fitter.place_up_to(walls, spec) == 1 {
                return;
            }
        }
    }
}

/// Where her doors' leaves lie open on her bare floors, with their sills: kept free for them.
pub(crate) fn door_leaves(layout: &Arc<ShipLayout>) -> Vec<(Rect2, f64)> {
    let fittings = Fittings::new(&EveryPart, layout, ship_drawing::indoors(layout));
    door_fittings::lay_unleant(&fittings).map_or_else(Vec::new, |laid| {
        laid.leaves.into_iter().zip(laid.leaves_at).collect()
    })
}

/// Her rooms whole: the pieces of one name on one floor open to each other, largest first.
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
                let other = &rooms[beyond as usize];
                if other.name == room.name && (other.floor_height - room.floor_height).abs() < 0.05
                {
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
    grid: Grid,
    placed: Vec<Placed>,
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
        runs.sort_by(longest_first);
        let mut faces = solid_faces(layout, walls, index, &runs);
        faces.sort_by(longest_first);
        runs.extend(faces);
        let mut ways = Vec::new();
        let mut seeds = Vec::new();
        for side in 0..4 {
            for gap in walls.gaps(index, side) {
                if !walls.opens(index, side, gap) {
                    continue;
                }
                let a = room_walls::on_side(room, side, gap.0 - DOOR_SIDE, 0.0);
                let b = room_walls::on_side(room, side, gap.1 + DOOR_SIDE, body.lane);
                let short = room_walls::on_side(room, side, gap.1 + DOOR_SIDE, SHORT_FRONT);
                let middle = (gap.0 + gap.1) * 0.5;
                let beyond = walls.beyond(index, side, gap);
                let more = usize::try_from(beyond).is_ok_and(|beyond| {
                    let other = &layout.rooms[beyond];
                    other.name == room.name && (other.floor_height - room.floor_height).abs() < 0.05
                });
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
        let grid = Grid::new(layout, walls, room, body, &stairs, &seeds);
        Fitter {
            layout,
            room,
            body,
            runs,
            ways,
            doors,
            spots,
            bonuses,
            stairs: stairs.into_iter().map(|stair| stair.area).collect(),
            grid,
            placed: Vec::new(),
        }
    }

    /// Where each of its bonuses lies with its pieces and `more` standing; None with no floor left.
    fn settled(&self, more: &[Rect2]) -> Option<Vec<(usize, Vec2)>> {
        let pieces: Vec<Rect2> = self
            .placed
            .iter()
            .map(|piece| piece.blocker.area)
            .chain(more.iter().copied())
            .collect();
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
            front: Some(SHORT_FRONT),
            faces_door: true,
            ..BATHTUB
        };
        let cuts = ((BATHTUB.long - SHORT_BATH) / STEP).round() as usize;
        let cut = (0..=cuts).map(|cut| Spec {
            long: BATHTUB.long - cut as f64 * STEP,
            ..tight
        });
        let mut alone = None;
        for spec in std::iter::once(BATHTUB).chain(cut) {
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
            let seated = spec.seat.and_then(|_| self.find_where(walls, &spec, true));
            let Some(spot) = seated.or_else(|| self.find(walls, &spec)) else {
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
        let area = desk.wall.rect(low, high, near, near + seat.deep);
        let floor = self.room.floor_height;
        let hair = area.grow(AS_WRITTEN);
        let taken = |other: &Placed| {
            let front = other
                .lane
                .map(|lane| near_of(other.blocker.area, lane, SHORT_FRONT));
            other.blocker.area.grow(STEP).intersects(area, false)
                || front
                    .is_some_and(|front| front.grow(-room_walls::SLIVER).intersects(area, false))
        };
        let spots = &self.spots;
        if !self.room.area.encloses(area)
            || self.ways.iter().any(|way| way.lane.intersects(hair, false))
            || self.doors.iter().any(|door| door.intersects(hair, false))
            || spots
                .iter()
                .any(|&at| area.grow(self.body.radius).has_point(at))
            || self.placed.iter().any(taken)
            || self
                .stairs
                .iter()
                .any(|stair| stair.intersects(area, false))
            || !walls.clear(area, floor, floor + HEADROOM)
            || !floored(self.layout, area, floor)
        {
            return None;
        }
        let walker = self.body.walker;
        let pieces = self.placed.iter().map(|other| other.blocker.area);
        let both = [desk.area, area];
        let grown: Vec<Rect2> = pieces.chain(both).map(|at| at.grow(walker)).collect();
        let kept = self.grid.keeps_ways(&grown, &[]) && self.settled(&both).is_some();
        kept.then_some(area)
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
                let to = from + spec.long;
                let spot = Spot {
                    area: wall.rect(from, to, 0.0, spec.deep),
                    lane: wall.rect(
                        from,
                        to,
                        spec.deep,
                        spec.deep + spec.front.unwrap_or(self.body.lane),
                    ),
                    wall,
                    from,
                };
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
        let mut grown: Vec<Rect2> = self
            .placed
            .iter()
            .map(|other| other.blocker.area.grow(walker))
            .collect();
        grown.push(area.grow(walker));
        let faced: Vec<(usize, usize)> = self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| way.faced(spec, spot))
            .filter_map(|(seed, way)| Some((seed, self.grid.open_cell(way.threshold)?)))
            .collect();
        self.grid.keeps_ways(&grown, &faced) && self.settled(&[area]).is_some()
    }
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
    let meets = |ramp: &&ShipRamp| {
        ramp.base() < floor + body.head
            && ramp.start_height.max(ramp.end_height) > floor - ON_FLOOR
            && ramp.area.intersects(room.area.grow(off), false)
    };
    let stair = |ramp: &ShipRamp| {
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
        Stair {
            area: ramp.area,
            ends,
        }
    };
    layout.ramps.iter().filter(meets).map(stair).collect()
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
        room: &ShipRoom,
        body: Body,
        stairs: &[Stair],
        seeds: &[Vec2],
    ) -> Grid {
        let area = room.area;
        let columns = ((area.size.x / CELL).ceil() as usize).max(1);
        let rows = ((area.size.y / CELL).ceil() as usize).max(1);
        let floor = room.floor_height;
        let standing: Vec<Rect2> = walls
            .near(area)
            .into_iter()
            .map(|index| &layout.blockers[index])
            .filter(|blocker| blocker.bottom < floor + body.head && blocker.top > floor + body.shin)
            .map(|blocker| room_walls::plan_of(blocker).grow(body.walker))
            .chain(stairs.iter().map(|stair| stair.area.grow(body.walker)))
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

    /// Seeds that met still meet round `grown`, and no floor a seed reached is walled off.
    fn keeps_ways(&self, grown: &[Rect2], moved: &[(usize, usize)]) -> bool {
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
        (0..now.len()).all(|cell| {
            now[cell] == usize::MAX || is.contains(&now[cell]) || !was.contains(&before[cell])
        })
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
