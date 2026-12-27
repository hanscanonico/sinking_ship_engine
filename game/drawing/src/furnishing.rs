//! Her plain rooms furnished in her data: boxes named for their furniture (ADR 0134).

mod fitter;
mod grid;
mod plans;
mod text;

pub use text::loosened_text;

use fitter::{span, Fitter};
use grid::Grid;
use plans::*;
use text::{furnished_text, spotted_text};

use crate::door_fittings;
use crate::fittings::{EveryPart, Fittings};
use crate::furniture_kind::FurnitureKind;
use crate::lift_look;
use crate::room_furniture;
use crate::room_kinds;
use crate::room_walls::RoomWalls;
use crate::service_fittings;
use crate::ship_drawing;
use crate::survey::Survey;
use crate::wall_dresser::Pane;
use glam::Vec3 as GVec3;
use sim::ai::bot_floor_way::BotFloorWay;
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use std::collections::BTreeMap;
use std::sync::Arc;

const STEP: f64 = 0.05;

const CELL: f64 = 0.1;

/// Up to here over its floor nothing may stand where a piece goes.
const HEADROOM: f64 = 2.0;

/// Before a berth cut short: room to stand at it, if not to pass (room_check's front).
const SHORT_FRONT: f64 = 0.5;

/// A mess table with the bench its model carries down each side, as her third-class tables.
const MESS_DEPTH: f64 = 0.9;
const TABLE_HEIGHT: f64 = 0.75;
const MESS_LENGTHS: [f64; 7] = [4.0, 3.5, 3.0, 2.5, 2.0, 1.5, 1.2];

/// A WC's cubicle: a partition either side, standing out from its wall past the WC's front.
pub const PARTITION: &str = "wc_partition";
/// Out from its wall, the deepest that fits; the WC is 0.7 deep.
const PARTITION_DEEP: [f64; 3] = [1.2, 1.0, 0.9];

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
