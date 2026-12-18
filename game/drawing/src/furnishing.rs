//! Her plain rooms furnished in her data: boxes named for their furniture (ADR 0134).

use crate::cabin_fittings;
use crate::door_fittings;
use crate::fittings::{EveryPart, Fittings};
use crate::furniture_kind::FurnitureKind;
use crate::room_furniture::{BERTH_LENGTH, BERTH_RISE, BERTH_WIDTH, ON_FLOOR, SHORT_BERTH};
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

const BENCH_DEPTH: f64 = 0.35;
const BENCH_HEIGHT: f64 = 0.45;
const TABLE_DEPTH: f64 = 0.8;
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
const DESK: Spec = Spec::new(FurnitureKind::WritingDesk, 1.0, 0.55, 0.76, 1);
const BATHTUB: Spec = Spec::new(FurnitureKind::Bathtub, 1.7, 0.75, 0.6, 1);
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
    /// Its machines along its two longest walls, turn about, clear of its wall bars.
    Gymnasium,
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
                || name.contains("servery")
                || name.contains("workshop")
                || name.ends_with(" bar") =>
        {
            Some(Plan::Pantry)
        }
        RoomKind::Service if name.contains("bake") => Some(Plan::Bakery),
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
    let made = furnish(&Arc::new(bare), Body::of(rules));
    (furnished_text(text, kept, &made), made)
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

/// Every plain room of an unfurnished layout given the pieces its plan holds that fit.
fn furnish(layout: &Arc<ShipLayout>, body: Body) -> Vec<ShipBlocker> {
    let survey = Survey::new(layout);
    let kinds = survey.kinds().to_vec();
    let mut walls = survey.walls();
    let mut leaves = door_leaves(layout);
    leaves.extend(wall_bars(&survey, layout, body));
    let mut made = Vec::new();
    for cells in whole_rooms(layout, &mut walls) {
        let Some(plan) = plan_of(&layout.rooms[cells[0]], kinds[cells[0]]) else {
            continue;
        };
        let not_plain = |walls: &mut RoomWalls, cell: usize| {
            let room = &layout.rooms[cell];
            room.crawl_space || !walls.boxes_at(room, 0.0).is_empty()
        };
        if cells.iter().any(|&cell| not_plain(&mut walls, cell)) {
            continue;
        }
        let mut fitters: Vec<Fitter> = cells
            .iter()
            .map(|&cell| Fitter::new(layout, &mut walls, cell, body, &leaves))
            .collect();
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
            Plan::Bathroom => vec![BATHTUB, BASIN],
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
            Plan::Pantry => vec![Spec {
                most: PANTRY_COUNTERS,
                ..COUNTER
            }],
            Plan::Bakery => vec![OVEN, COUNTER],
            Plan::Gymnasium => {
                for fitter in &mut fitters {
                    fitter.machines(&mut walls);
                }
                Vec::new()
            }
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
        made.extend(
            fitters
                .into_iter()
                .flat_map(|fitter| fitter.placed.into_iter().map(|placed| placed.blocker)),
        );
    }
    made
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
fn door_leaves(layout: &Arc<ShipLayout>) -> Vec<(Rect2, f64)> {
    let fittings = Fittings::new(&EveryPart, layout, ship_drawing::indoors(layout));
    door_fittings::lay(&fittings).map_or_else(Vec::new, |laid| {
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
    entry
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
    /// Seats' spawns and bonus spots on its floor.
    spots: Vec<Vec2>,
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
        let mut runs = walls.of(index);
        runs.sort_by(|a, b| {
            b.length()
                .total_cmp(&a.length())
                .then(a.side.cmp(&b.side))
                .then(a.from.total_cmp(&b.from))
        });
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
        let bonuses = layout
            .bonus_spots
            .iter()
            .filter(|spot| on_floor(spot.point.y));
        let spots: Vec<Vec2> = spawns
            .copied()
            .chain(bonuses.map(|spot| spot.point))
            .map(|at| Vec2::new(at.x, at.z))
            .filter(|&at| room.area.grow(body.radius).has_point(at))
            .collect();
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
            stairs: stairs.into_iter().map(|stair| stair.area).collect(),
            grid,
            placed: Vec::new(),
        }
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
            let Some(spot) = self.find(walls, &spec) else {
                return count;
            };
            self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
        }
        spec.most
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

    /// Tables with a bench either side, as long as its walls allow, an aisle apart.
    fn messes(&mut self, walls: &mut RoomWalls) {
        let deep = BENCH_DEPTH * 2.0 + KNEES * 2.0 + TABLE_DEPTH;
        let aisle = self.body.lane;
        'sets: loop {
            for long in MESS_LENGTHS {
                let set = Spec::new(FurnitureKind::MessTable, long, deep, TABLE_HEIGHT, 1);
                let Some(spot) = self.find(walls, &set.apart(aisle)) else {
                    continue;
                };
                let (wall, from, to) = (spot.wall, spot.from, spot.from + long);
                let table = BENCH_DEPTH + KNEES;
                let layers = [
                    (FurnitureKind::Bench, 0.0, BENCH_DEPTH, BENCH_HEIGHT),
                    (
                        FurnitureKind::MessTable,
                        table,
                        table + TABLE_DEPTH,
                        TABLE_HEIGHT,
                    ),
                    (FurnitureKind::Bench, deep - BENCH_DEPTH, deep, BENCH_HEIGHT),
                ];
                for (kind, near, far, high) in layers {
                    let lane = (far == deep).then_some(spot.lane);
                    self.place(kind, wall.rect(from, to, near, far), high, aisle, lane);
                }
                continue 'sets;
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
        let blocker = ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(
                as_written(area.position.x),
                as_written(area.position.y),
                as_written(area.size.x),
                as_written(area.size.y),
            ),
            bottom: as_written(self.room.floor_height),
            top: as_written(self.room.floor_height + high),
            name: name.to_owned(),
            ..ShipBlocker::default()
        };
        self.placed.push(Placed {
            blocker,
            apart,
            lane,
        });
    }

    /// The first place along its longest walls, from their low end, a piece may stand.
    fn find(&mut self, walls: &mut RoomWalls, spec: &Spec) -> Option<Spot> {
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
                if self.room_at(walls, &spot, spec) {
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
            let their_lane = other
                .lane
                .is_some_and(|lane| lane.grow(-room_walls::SLIVER).intersects(inner, false));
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
        self.grid.keeps_ways(&grown, &faced)
    }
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
