//! Each of her rooms checked for sense: a way in, and furniture as a room would hold it (ADR 0148).

use crate::deck_floor::DeckFloor;
use crate::door_fittings::Doorway;
use crate::fittings::{EveryPart, Fittings};
use crate::furnishing;
use crate::furniture_kind::FurnitureKind;
use crate::room_furniture::{self, Piece};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_walls::{self, RoomWalls, SLIVER};
use crate::survey::Survey;
use crate::{axes, door_fittings, ship_drawing, ship_fittings};
use sim::ai::walk_graph::WalkGraph;
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_railing::ShipRailing;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::{IndexRules, RoomIndex, Shared, Surfaces};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Kept clear before a piece's front, to stand or sit at it.
const FRONT: f64 = 0.5;

/// Before a desk, where its chair stands.
const DESK_SEAT: f64 = 1.0;

/// Round a table, where its seats stand.
const TABLE_SEAT: f64 = 0.8;

/// Two WCs nearer than a cubicle's width stand side by side unless a partition parts them.
const CUBICLE: f64 = 0.6;

/// A partition between WCs stands at least this high.
const PARTITION: f64 = 1.2;

/// Past a doorway's wall faces, where the rooms either side of it are looked for.
const DOOR_PROBE: f64 = 0.3;

/// A part set on its floor stands this far under it at most, in her data's rounding.
const UNDER: f64 = 0.05;

/// Less is her data's rounding or a piece set snug to its wall.
const OVERLAP: f64 = 0.05;

/// A doorway narrowed by more than this is reported.
const NARROWED: f64 = 0.05;

/// What the drawing seats a body on, its armchairs, settees and benches among them.
const SEATS: [&str; 4] = ["armchair", "bench_seat", "settee", "dining_chair"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    NoWayIn,
    CutOff,
    NoDoor,
    DoorwayBlocked,
    PiecesOverlap,
    FacesAWall,
    OutOfPlace,
    ClosetsSideBySide,
    DeskWithoutChair,
    TableWithoutSeats,
    Missing,
    ShutAway,
}

impl Rule {
    pub const ALL: [Rule; 12] = [
        Rule::NoWayIn,
        Rule::CutOff,
        Rule::NoDoor,
        Rule::DoorwayBlocked,
        Rule::PiecesOverlap,
        Rule::FacesAWall,
        Rule::OutOfPlace,
        Rule::ClosetsSideBySide,
        Rule::DeskWithoutChair,
        Rule::TableWithoutSeats,
        Rule::Missing,
        Rule::ShutAway,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Rule::NoWayIn => "no_way_in",
            Rule::CutOff => "cut_off",
            Rule::NoDoor => "no_door",
            Rule::DoorwayBlocked => "doorway_blocked",
            Rule::PiecesOverlap => "pieces_overlap",
            Rule::FacesAWall => "faces_a_wall",
            Rule::OutOfPlace => "out_of_place",
            Rule::ClosetsSideBySide => "closets_side_by_side",
            Rule::DeskWithoutChair => "desk_without_chair",
            Rule::TableWithoutSeats => "table_without_seats",
            Rule::Missing => "missing",
            Rule::ShutAway => "shut_away",
        }
    }

    pub fn named(name: &str) -> Option<Rule> {
        Rule::ALL.into_iter().find(|rule| rule.name() == name)
    }

    /// What the rule holds a room to, in a line.
    pub fn asks(self) -> &'static str {
        match self {
            Rule::NoWayIn => "a room a body can walk into: no doorway, stair or hatch leads in",
            Rule::CutOff => "its ways in lead somewhere: none reaches a spawn, only rooms as shut",
            Rule::NoDoor => {
                "a cabin, bath, lavatory or dormitory has a door or a curtain: none hangs"
            }
            Rule::DoorwayBlocked => "its doorways left passable: something solid stands in one",
            Rule::PiecesOverlap => "its pieces standing apart: one stands inside another or a wall",
            Rule::FacesAWall => "a piece's front kept clear to use it: a wall or a piece is there",
            Rule::OutOfPlace => "a piece in a room of its use: a WC in a mess, a berth in a galley",
            Rule::ClosetsSideBySide => "WCs in cubicles: two stand side by side, no partition",
            Rule::DeskWithoutChair => "a desk with a seat before it: none is there",
            Rule::TableWithoutSeats => "a table with seats round it: none is there",
            Rule::Missing => "what its name says is there: a lavatory with no WC, a cabin no berth",
            Rule::ShutAway => "a way to all it holds: walls shut in a piece, a ware or a bonus",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: Rule,
    pub room: usize,
    /// In her plan (x, z).
    pub at: Vec2,
    pub says: String,
}

/// Every finding on her, by room and then rule; `grid` is the sim's, for her walk graph.
pub fn check(layout: &Arc<ShipLayout>, rules: &BrawlRules, grid: &Arc<IndexRules>) -> Vec<Finding> {
    let mut found = access(layout, rules, grid);
    found.extend(furniture(layout, rules));
    found.sort_by(|a, b| a.room.cmp(&b.room).then(a.rule.cmp(&b.rule)));
    found
}

/// The ways into each of her whole rooms.
struct Ways {
    entered: Vec<bool>,
    /// From a spawn, on foot.
    reached: Vec<bool>,
    gaps: Vec<i32>,
    stairs: Vec<i32>,
}

/// Read off the bots' walk graph.
fn ways_in(
    layout: &Arc<ShipLayout>,
    rules: &BrawlRules,
    grid: &Arc<IndexRules>,
    whole: &[usize],
) -> Ways {
    let surfaces = Shared::new(Surfaces::new(
        Arc::clone(layout),
        Some(Arc::clone(grid)),
        None,
    ));
    let graph = WalkGraph::new(
        Arc::clone(layout),
        surfaces.clone(),
        Arc::new(rules.clone()),
    );
    let zones = graph.zone_count().max(0) as usize;
    let whole_at = |zone: i32| {
        let room = graph.room_of(zone);
        (room >= 0).then(|| whole[room as usize])
    };
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); zones];
    let mut entered = vec![false; layout.rooms.len()];
    for portal in graph.portals() {
        let (a, b) = (portal.from_zone, portal.to_zone);
        if a < 0 || b < 0 || a as usize >= zones || b as usize >= zones {
            continue;
        }
        next[a as usize].push(b as usize);
        next[b as usize].push(a as usize);
        let (whole_a, whole_b) = (whole_at(a), whole_at(b));
        if whole_a != whole_b {
            for room in [whole_a, whole_b].into_iter().flatten() {
                entered[room] = true;
            }
        }
    }
    let spawned = layout.spawns.iter().filter_map(|&spawn| {
        let under = surfaces.borrow();
        let surface = under.under(spawn, rules.step_height, Surfaces::NONE);
        usize::try_from(graph.zone_at(spawn, surface)).ok()
    });
    let spawned = spawned.filter(|&zone| zone < zones).collect();
    let mut reached = vec![false; layout.rooms.len()];
    for zone in spread(&next, spawned) {
        if let Some(room) = whole_at(zone as i32) {
            reached[room] = true;
        }
    }
    let mut gaps = vec![0; layout.rooms.len()];
    let mut stairs = vec![0; layout.rooms.len()];
    let mut seen = BTreeSet::new();
    for portal in graph.portals() {
        let (a, b) = (whole_at(portal.from_zone), whole_at(portal.to_zone));
        let (low, high) = (
            portal.from_zone.min(portal.to_zone),
            portal.from_zone.max(portal.to_zone),
        );
        let middle = (portal.entry + portal.exit) * 0.5;
        let key = (
            low,
            high,
            (middle.x * 10.0).round() as i64,
            (middle.z * 10.0).round() as i64,
        );
        if a == b || !seen.insert(key) {
            continue;
        }
        let ways = if portal.ramp >= 0 {
            &mut stairs
        } else {
            &mut gaps
        };
        for room in [a, b].into_iter().flatten() {
            ways[room] += 1;
        }
    }
    Ways {
        entered,
        reached,
        gaps,
        stairs,
    }
}

/// Every zone reached from those in `queue`, by each zone's `next`.
fn spread(next: &[Vec<usize>], mut queue: Vec<usize>) -> BTreeSet<usize> {
    let mut reached: BTreeSet<usize> = queue.iter().copied().collect();
    while let Some(zone) = queue.pop() {
        queue.extend(next[zone].iter().copied().filter(|&z| reached.insert(z)));
    }
    reached
}

/// Whether a body can walk into each of her rooms.
pub fn access(
    layout: &Arc<ShipLayout>,
    rules: &BrawlRules,
    grid: &Arc<IndexRules>,
) -> Vec<Finding> {
    let mut walls = Survey::new(layout).walls();
    let whole = whole_of(layout, &mut walls);
    let Ways {
        entered,
        reached,
        gaps,
        stairs,
    } = ways_in(layout, rules, grid, &whole);
    let (frames, doors) = doors_of(layout, &whole);
    let kinds = Survey::new(layout).kinds().to_vec();
    let mut found = Vec::new();
    for (index, room) in layout.rooms.iter().enumerate() {
        if whole[index] != index {
            continue;
        }
        let at = room.area.get_center();
        if entered[index] && doors[index] == 0 && room_kinds::wants_a_door(room, kinds[index]) {
            let frame = match frames[index] {
                0 => String::new(),
                count => format!(", {count} doorway(s) framed with nothing hung"),
            };
            found.push(Finding {
                rule: Rule::NoDoor,
                room: index,
                at,
                says: format!(
                    "entered by {} opening(s) and {} stair(s), through no door{frame}",
                    gaps[index], stairs[index]
                ),
            });
        }
        if !entered[index] {
            found.push(Finding {
                rule: Rule::NoWayIn,
                room: index,
                at,
                says: format!("{:.1} m², no way in", area_of(layout, &whole, index)),
            });
        } else if !reached[index] && !layout.spawns.is_empty() {
            found.push(Finding {
                rule: Rule::CutOff,
                room: index,
                at,
                says: "its ways in reach no spawn".to_owned(),
            });
        }
    }
    found
}

/// Her rooms' furniture held to sense, without her walk graph.
pub fn furniture(layout: &Arc<ShipLayout>, rules: &BrawlRules) -> Vec<Finding> {
    let mut look = Look::new(layout, rules);
    let mut found = Vec::new();
    look.doorways(&mut found);
    look.railed(&mut found);
    look.overlaps(&mut found);
    look.fronts(&mut found);
    look.places(&mut found);
    look.closets(&mut found);
    look.seats(&mut found);
    look.missing(&mut found);
    look.shut_away(&mut found);
    found.sort_by(|a, b| {
        (a.room, a.rule, &a.says)
            .cmp(&(b.room, b.rule, &b.says))
            .then(a.at.x.total_cmp(&b.at.x))
            .then(a.at.y.total_cmp(&b.at.y))
    });
    found.dedup();
    found
}

/// What a room holds as the checks read it: its solid pieces, and the parts drawn in it.
#[derive(Clone, Debug, Default)]
pub struct Contents {
    pub pieces: Vec<(FurnitureKind, Rect2)>,
    pub drawn: BTreeMap<String, usize>,
}

/// Per room.
pub fn contents(layout: &Arc<ShipLayout>, rules: &BrawlRules) -> Vec<Contents> {
    let look = Look::new(layout, rules);
    (0..layout.rooms.len())
        .map(|room| {
            let mut drawn = BTreeMap::new();
            for part in &look.drawn_in[room] {
                *drawn.entry(part.part.clone()).or_default() += 1;
            }
            Contents {
                pieces: look.pieces_in[room]
                    .iter()
                    .map(|&at| (look.pieces[at].kind, look.pieces[at].blocker.area))
                    .collect(),
                drawn,
            }
        })
        .collect()
}

/// Per whole room, its framed doorways and those of them hung with a leaf or a curtain.
fn doors_of(layout: &Arc<ShipLayout>, whole: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let mut frames = vec![0; layout.rooms.len()];
    let mut doors = vec![0; layout.rooms.len()];
    let fittings = Fittings::new(&EveryPart, layout, ship_drawing::indoors(layout));
    let Some(laid) = door_fittings::lay(&fittings) else {
        return (frames, doors);
    };
    for (index, doorway) in laid.doorways.iter().enumerate() {
        let sides: BTreeSet<usize> = beside(layout, doorway).map(|room| whole[room]).collect();
        for room in sides {
            frames[room] += 1;
            doors[room] += usize::from(laid.is_hung(index));
        }
    }
    (frames, doors)
}

/// The rooms either side of a doorway; her open deck is none.
fn beside<'a>(layout: &'a ShipLayout, doorway: &'a Doorway) -> impl Iterator<Item = usize> + 'a {
    let middle = (doorway.from + doorway.to) * 0.5;
    let sides = [doorway.low - DOOR_PROBE, doorway.high + DOOR_PROBE];
    sides.into_iter().filter_map(move |across| {
        let at = doorway.point(middle, across, doorway.sill);
        let rooms = layout.rooms.iter().enumerate();
        rooms
            .filter(|(_, room)| room.holds(at, SLIVER * 5.0))
            .max_by(|a, b| a.1.floor_height.total_cmp(&b.1.floor_height))
            .map(|(room, _)| room)
    })
}

/// Each room's index of the whole room it is a piece of (its first, largest piece).
fn whole_of(layout: &ShipLayout, walls: &mut RoomWalls) -> Vec<usize> {
    let mut whole = vec![0; layout.rooms.len()];
    for cells in furnishing::whole_rooms(layout, walls) {
        for &cell in &cells {
            whole[cell] = cells[0];
        }
    }
    whole
}

fn area_of(layout: &ShipLayout, whole: &[usize], index: usize) -> f64 {
    let rooms = layout.rooms.iter().enumerate();
    rooms
        .filter(|&(cell, _)| whole[cell] == index)
        .map(|(_, room)| room.area.get_area())
        .sum()
}

/// A part the families draw, where it stands in her plan.
struct Drawn {
    part: String,
    at: Vec2,
}

struct Look<'a> {
    layout: &'a Arc<ShipLayout>,
    kinds: Vec<RoomKind>,
    walls: RoomWalls,
    whole: Vec<usize>,
    pieces: Vec<Piece<'a>>,
    /// Per room, its pieces' indices into `pieces`.
    pieces_in: Vec<Vec<usize>>,
    drawn_in: Vec<Vec<Drawn>>,
    lane: f64,
    shin: f64,
    head: f64,
}

impl<'a> Look<'a> {
    fn new(layout: &'a Arc<ShipLayout>, rules: &BrawlRules) -> Look<'a> {
        let survey = Survey::new(layout);
        let kinds = survey.kinds().to_vec();
        let mut walls = survey.walls();
        let whole = whole_of(layout, &mut walls);
        let pieces = room_furniture::of(layout);
        let mut pieces_in = vec![Vec::new(); layout.rooms.len()];
        for (index, piece) in pieces.iter().enumerate() {
            pieces_in[piece.room_index].push(index);
        }
        let mut drawn_in: Vec<Vec<Drawn>> = (0..layout.rooms.len()).map(|_| Vec::new()).collect();
        let mut fittings =
            Fittings::new(&EveryPart, layout, ship_drawing::indoors(layout)).with_rules(rules);
        ship_fittings::dress(&mut fittings);
        gather(
            &fittings,
            &RoomIndex::new(Arc::clone(layout)),
            &mut drawn_in,
        );
        Look {
            layout,
            kinds,
            walls,
            whole,
            pieces,
            pieces_in,
            drawn_in,
            lane: rules.body_radius * 2.0,
            shin: rules.step_height,
            head: rules.body_height,
        }
    }

    /// A loose prop of one of `kinds` standing on a room's floor: the match draws it by its kind.
    fn loose_in(&self, room: usize, kinds: &[&str]) -> bool {
        let room = self.room(room);
        self.layout.props.iter().any(|prop| {
            kinds.contains(&prop.kind.as_str())
                && (prop.pos.y - room.floor_height).abs() < UNDER
                && room.area.has_point(Vec2::new(prop.pos.x, prop.pos.z))
        })
    }

    fn room(&self, index: usize) -> &'a ShipRoom {
        &self.layout.rooms[index]
    }

    /// The rooms that make up the whole room `index` heads.
    fn cells(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.whole.len()).filter(move |&cell| self.whole[cell] == index)
    }

    /// The first box standing in `area` between those heights, but `except`: what it is.
    fn in_the_way(
        &mut self,
        area: Rect2,
        bottom: f64,
        top: f64,
        except: &[usize],
    ) -> Option<(usize, String)> {
        let layout = Arc::clone(self.layout);
        let inner = area.grow(-SLIVER);
        self.walls
            .near(area)
            .into_iter()
            .filter(|index| !except.contains(index))
            .find(|&index| {
                let blocker = &layout.blockers[index];
                blocker.top > bottom + SLIVER
                    && blocker.bottom < top - SLIVER
                    && room_walls::plan_of(blocker).intersects(inner, false)
            })
            .map(|index| (index, self.what(index)))
    }

    fn what(&self, blocker: usize) -> String {
        let box_ = &self.layout.blockers[blocker];
        if let Some(piece) = self.pieces.iter().find(|piece| piece.index == blocker) {
            return piece.kind.name().to_owned();
        }
        if room_furniture::is_wall(box_) {
            return "a wall".to_owned();
        }
        if box_.name.is_empty() {
            let size = box_.area.size;
            format!(
                "a box {:.1} × {:.1} × {:.1} m",
                size.x,
                size.y,
                box_.top - box_.bottom
            )
        } else {
            format!("\"{}\"", box_.name)
        }
    }

    /// Whether bare deck lies past a gap into no room, and no plating or casing fills it.
    fn leads_out(&mut self, room: &ShipRoom, side: usize, gap: (f64, f64)) -> bool {
        let floor = room.floor_height;
        let past = room_walls::on_side(room, side, (gap.0 + gap.1) * 0.5, -FRONT);
        let step = Rect2::new(past, Vec2::ZERO).grow(SLIVER * 2.0);
        self.layout.platforms.iter().any(|platform| {
            (platform.height - floor).abs() < self.shin && platform.area.has_point(past)
        }) && self.walls.clear(step, floor + self.shin, floor + self.head)
    }

    /// A piece facing the doorway from its front's depth in or more: what the way leads to.
    fn led_to(&self, blocker: usize, room: &ShipRoom, side: usize) -> bool {
        let Some(piece) = self.pieces.iter().find(|piece| piece.index == blocker) else {
            return false;
        };
        let plan = piece.blocker.area;
        let line = room_walls::line_of(room, side);
        let depth = match side {
            0 => plan.position.y - line,
            1 => line - plan.end().x,
            2 => line - plan.end().y,
            _ => plan.position.x - line,
        };
        piece.facing.dot(room_walls::OUTWARD[side]) > 0.5 && depth >= FRONT - SLIVER
    }

    /// A framed doorway a railing runs across: one opened onto the side of a stair (ADR 0412).
    fn railed(&self, found: &mut Vec<Finding>) {
        let layout = self.layout;
        for doorway in door_fittings::doorways(layout) {
            let gap = (doorway.from, doorway.to);
            let on_sill = |rail: &&ShipRailing| {
                let deck = layout.platforms.get(rail.platform as usize);
                deck.is_some_and(|deck| (deck.height - doorway.sill).abs() < self.shin)
            };
            let along = |at: Vec2| if doorway.along_x { at.x } else { at.y };
            for (near, far) in [
                (doorway.low - self.lane, doorway.low),
                (doorway.high, doorway.high + self.lane),
            ] {
                let plan = |along: f64, across: f64| {
                    let at = doorway.point(along, across, doorway.sill);
                    Vec2::new(at.x, at.z)
                };
                let lane = span(plan(gap.0, near), plan(gap.1, far)).grow(-SLIVER);
                let rails = layout.railings.iter().filter(on_sill);
                let taken: Vec<(f64, f64)> = rails
                    .filter(|rail| span(rail.from, rail.to).intersects(lane, true))
                    .map(|rail| (along(rail.from), along(rail.to)))
                    .map(|(a, b)| (a.min(b).max(gap.0), a.max(b).min(gap.1)))
                    .collect();
                let free = widest_free(gap, taken);
                let Some(room) = beside(layout, &doorway).next() else {
                    continue;
                };
                if free < doorway.width().min(self.lane) {
                    found.push(Finding {
                        rule: Rule::DoorwayBlocked,
                        room,
                        at: plan((gap.0 + gap.1) * 0.5, (doorway.low + doorway.high) * 0.5),
                        says: format!(
                            "a {:.2} m doorway opens on a railing: {free:.2} m of it is free",
                            doorway.width()
                        ),
                    });
                }
            }
        }
    }

    /// A doorway narrower than a body, or than it was, for something standing in it.
    fn doorways(&mut self, found: &mut Vec<Finding>) {
        let layout = Arc::clone(self.layout);
        for (index, room) in layout.rooms.iter().enumerate() {
            let floor = room.floor_height;
            for side in 0..4 {
                for gap in self.walls.gaps(index, side) {
                    let beyond = self.walls.beyond(index, side, gap);
                    let inside = beyond >= 0 && self.whole[beyond as usize] == self.whole[index];
                    if inside
                        || !self.walls.opens(index, side, gap)
                        || beyond < 0 && !self.leads_out(room, side, gap)
                    {
                        continue;
                    }
                    let a = room_walls::on_side(room, side, gap.0, 0.0);
                    let b = room_walls::on_side(room, side, gap.1, self.lane);
                    let door = span(a, b);
                    let mut taken: Vec<(f64, f64, String)> = Vec::new();
                    for blocker in self.walls.near(door) {
                        let box_ = &layout.blockers[blocker];
                        let plan = room_walls::plan_of(box_);
                        if room_furniture::is_wall(box_)
                            || box_.in_a_stair()
                            || box_.top <= floor + self.shin
                            || box_.bottom >= floor + self.head
                            || !plan.intersects(door.grow(-SLIVER), false)
                            || self.led_to(blocker, room, side)
                        {
                            continue;
                        }
                        let (from, to) = if side % 2 == 0 {
                            (plan.position.x, plan.end().x)
                        } else {
                            (plan.position.y, plan.end().y)
                        };
                        taken.push((from.max(gap.0), to.min(gap.1), self.what(blocker)));
                    }
                    if taken.is_empty() {
                        continue;
                    }
                    let wide = gap.1 - gap.0;
                    let free = widest_free(gap, taken.iter().map(|t| (t.0, t.1)).collect());
                    if free < wide.min(self.lane) - NARROWED {
                        let what: BTreeSet<&str> = taken.iter().map(|t| t.2.as_str()).collect();
                        let what: Vec<&str> = what.into_iter().collect();
                        let to = match beyond {
                            -1 => "her open deck".to_owned(),
                            room => format!("#{room} \"{}\"", layout.rooms[room as usize].name),
                        };
                        found.push(Finding {
                            rule: Rule::DoorwayBlocked,
                            room: index,
                            at: (a + b) * 0.5,
                            says: format!(
                                "the {wide:.2} m way to {to} on its {} side has {free:.2} m free: {}",
                                SIDES[side],
                                what.join(", ")
                            ),
                        });
                    }
                }
            }
        }
    }

    /// A piece standing inside another piece, a wall or any of her boxes.
    fn overlaps(&mut self, found: &mut Vec<Finding>) {
        let layout = Arc::clone(self.layout);
        for at in 0..self.pieces.len() {
            let piece = &self.pieces[at];
            let (index, area, room) = (piece.index, piece.blocker.area, piece.room_index);
            let (bottom, top) = (piece.blocker.bottom, piece.blocker.top);
            let name = piece.kind.name();
            for other in self.walls.near(area.grow(-SLIVER)) {
                let box_ = &layout.blockers[other];
                let a_piece = self.pieces.iter().any(|p| p.index == other);
                if other == index
                    || (a_piece && other < index)
                    || box_.top <= bottom + SLIVER
                    || box_.bottom >= top - SLIVER
                {
                    continue;
                }
                let plan = room_walls::plan_of(box_);
                let shared = overlap(plan, area);
                if shared.x < OVERLAP || shared.y < OVERLAP {
                    continue;
                }
                found.push(Finding {
                    rule: Rule::PiecesOverlap,
                    room,
                    at: area.get_center(),
                    says: format!(
                        "{name} stands {:.2} m into {}",
                        shared.x.min(shared.y),
                        self.what(other)
                    ),
                });
            }
        }
    }

    /// A piece used from its front, its front against a wall, her side or another piece.
    fn fronts(&mut self, found: &mut Vec<Finding>) {
        let layout = self.layout;
        for at in 0..self.pieces.len() {
            let piece = self.pieces[at].clone();
            if !has_a_front(piece.kind) {
                continue;
            }
            let room = piece.room;
            let front = before(piece.blocker.area, piece.facing, 0.0, FRONT);
            let floor = room.floor_height;
            // A large room is traced in cells: a front may lie in the next.
            let within = |at: Vec2| {
                let mut cells = layout.rooms.iter().zip(&self.whole);
                cells.any(|(cell, &whole)| {
                    whole == self.whole[piece.room_index] && cell.area.grow(SLIVER).has_point(at)
                })
            };
            let (low, high) = (front.position, front.end());
            let turned = [Vec2::new(high.x, low.y), Vec2::new(low.x, high.y)];
            let what = if !room.area.grow(SLIVER).encloses(front)
                && ![low, high].into_iter().chain(turned).all(within)
            {
                Some("her room's side".to_owned())
            } else {
                let fine: Vec<usize> = self
                    .pieces
                    .iter()
                    .filter(|other| fine_before(piece.kind, other.kind))
                    .map(|other| other.index)
                    .chain([piece.index])
                    .collect();
                self.in_the_way(front, floor + 0.1, floor + self.head, &fine)
                    .map(|(_, what)| what)
            };
            if let Some(what) = what {
                found.push(Finding {
                    rule: Rule::FacesAWall,
                    room: piece.room_index,
                    at: piece.blocker.area.get_center(),
                    says: format!(
                        "{} faces {what} within {FRONT} m of its front",
                        piece.kind.name()
                    ),
                });
            }
        }
    }

    /// A piece in a room of another use.
    fn places(&mut self, found: &mut Vec<Finding>) {
        for piece in &self.pieces {
            let kind = self.kinds[piece.room_index];
            if !belongs(piece.kind, piece.room, kind) {
                found.push(Finding {
                    rule: Rule::OutOfPlace,
                    room: piece.room_index,
                    at: piece.blocker.area.get_center(),
                    says: format!("{} in a room of kind {kind:?}", piece.kind.name()),
                });
            }
        }
    }

    /// WCs nearer each other than a cubicle, no partition between them.
    fn closets(&mut self, found: &mut Vec<Finding>) {
        for head in 0..self.layout.rooms.len() {
            if self.whole[head] != head {
                continue;
            }
            let closets: Vec<(Rect2, f64)> = self
                .cells(head)
                .flat_map(|cell| self.pieces_in[cell].iter())
                .map(|&at| &self.pieces[at])
                .filter(|piece| piece.kind == FurnitureKind::WaterCloset)
                .map(|piece| (piece.blocker.area, piece.blocker.bottom))
                .collect();
            let mut beside: BTreeSet<usize> = BTreeSet::new();
            let mut nearest = f64::INFINITY;
            for a in 0..closets.len() {
                for b in a + 1..closets.len() {
                    let ((one, floor), (two, _)) = (closets[a], closets[b]);
                    let apart = gap_between(one, two);
                    if apart >= CUBICLE {
                        continue;
                    }
                    let between = span(one.get_center(), two.get_center()).grow(0.01);
                    let parted = self
                        .walls
                        .near(between)
                        .into_iter()
                        .map(|index| &self.layout.blockers[index])
                        .any(|box_| {
                            room_furniture::is_wall(box_)
                                && box_.bottom <= floor + SLIVER
                                && box_.top >= floor + PARTITION
                                && box_.area.intersects(between, false)
                        });
                    if !parted {
                        beside.extend([a, b]);
                        nearest = nearest.min(apart);
                    }
                }
            }
            if !beside.is_empty() {
                found.push(Finding {
                    rule: Rule::ClosetsSideBySide,
                    room: head,
                    at: closets[*beside.first().unwrap_or(&0)].0.get_center(),
                    says: format!(
                        "{} WCs side by side, {nearest:.2} m apart, no partition between",
                        beside.len()
                    ),
                });
            }
        }
    }

    /// Desks and tables with nothing to sit on at them.
    fn seats(&mut self, found: &mut Vec<Finding>) {
        for piece in &self.pieces {
            let area = piece.blocker.area;
            let (rule, near) = match piece.kind {
                FurnitureKind::WritingDesk => (
                    Rule::DeskWithoutChair,
                    before(area, piece.facing, -0.1, DESK_SEAT),
                ),
                // A mess table is not asked: its model carries a bench down each side.
                FurnitureKind::Table | FurnitureKind::CardTable => {
                    (Rule::TableWithoutSeats, area.grow(TABLE_SEAT))
                }
                _ => continue,
            };
            let whole = self.whole[piece.room_index];
            let cells: Vec<usize> = self.cells(whole).collect();
            let seated = cells.iter().any(|&cell| {
                let solid = self.pieces_in[cell].iter().map(|&at| &self.pieces[at]);
                let drawn = self.drawn_in[cell].iter();
                solid
                    .filter(|other| is_seat(other.kind))
                    .any(|other| other.blocker.area.intersects(near, false))
                    || drawn
                        .filter(|d| SEATS.contains(&d.part.as_str()))
                        .any(|d| near.has_point(d.at))
            });
            if !seated {
                found.push(Finding {
                    rule,
                    room: piece.room_index,
                    at: area.get_center(),
                    says: format!("{} with no seat at it", piece.kind.name()),
                });
            }
        }
    }

    /// A room whose name or kind says it holds a piece it has nowhere in it.
    fn missing(&mut self, found: &mut Vec<Finding>) {
        for head in 0..self.layout.rooms.len() {
            if self.whole[head] != head {
                continue;
            }
            let room = self.room(head);
            let Some(need) = needs(room, self.kinds[head]) else {
                continue;
            };
            let cells: Vec<usize> = self.cells(head).collect();
            let has = cells.iter().any(|&cell| {
                self.pieces_in[cell]
                    .iter()
                    .any(|&at| need.kinds.contains(&self.pieces[at].kind))
                    || self.drawn_in[cell]
                        .iter()
                        .any(|d| need.parts.contains(&d.part.as_str()))
                    || self.loose_in(cell, need.parts)
            });
            if !has {
                found.push(Finding {
                    rule: Rule::Missing,
                    room: head,
                    at: room.area.get_center(),
                    says: format!("{} with no {}", need.room, need.piece),
                });
            }
        }
    }

    /// What nobody sees and nobody takes: her lavatories' closets were walled into their blocks.
    fn shut_away(&mut self, found: &mut Vec<Finding>) {
        let mut floors: BTreeMap<i64, DeckFloor> = BTreeMap::new();
        for (index, room) in self.layout.rooms.iter().enumerate() {
            if room.crawl_space {
                continue;
            }
            let height = room.floor_height;
            let floor = floors
                .entry((height / SLIVER).round() as i64)
                .or_insert_with(|| DeckFloor::of(self.layout, height));
            let pieces = self.pieces_in[index].iter().map(|&at| {
                let piece = &self.pieces[at];
                (piece.blocker.area.get_center(), piece.kind.name())
            });
            let wares = self.layout.props.iter();
            let wares = wares
                .filter(|ware| room.holds(ware.pos, UNDER))
                .map(|ware| (Vec2::new(ware.pos.x, ware.pos.z), ware.kind.as_str()));
            let bonuses = self.layout.bonus_spots.iter();
            let bonuses = bonuses
                .filter(|spot| spot.room == index as i32)
                .map(|spot| (Vec2::new(spot.point.x, spot.point.z), "a bonus"));
            for (at, what) in pieces.chain(wares).chain(bonuses) {
                if floor.shuts_in(at) {
                    found.push(Finding {
                        rule: Rule::ShutAway,
                        room: index,
                        at,
                        says: format!("{what} stands where walls leave no way to it"),
                    });
                }
            }
        }
    }
}

const SIDES: [&str; 4] = ["low z", "high x", "high z", "low x"];

/// Every placement of `fittings` and its parts apart, filed by the room under it.
fn gather(fittings: &Fittings<'_>, rooms: &RoomIndex, into: &mut [Vec<Drawn>]) {
    for placement in fittings.placements.iter().filter(|p| p.inside) {
        let at = axes::to_sim(placement.at());
        let probe = axes::to_sim(placement.probe);
        let room = rooms.room_around(Vec3::new(probe.x, at.y.max(probe.y), probe.z), UNDER);
        if room >= 0 {
            into[room as usize].push(Drawn {
                part: placement.part.to_string(),
                at: Vec2::new(at.x, at.z),
            });
        }
    }
    for apart in fittings.aparts().values() {
        gather(apart, rooms, into);
    }
}

fn span(a: Vec2, b: Vec2) -> Rect2 {
    Rect2::new(Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::ZERO)
        .expand(Vec2::new(a.x.max(b.x), a.y.max(b.y)))
}

/// The strip before a box's side that `facing` points out of, from `near` to `far` off it.
fn before(area: Rect2, facing: Vec2, near: f64, far: f64) -> Rect2 {
    let middle = area.get_center();
    let half_deep = facing.dot(area.size).abs() * 0.5;
    let along = Vec2::new(facing.y.abs(), facing.x.abs());
    let half_long = along.dot(area.size).abs() * 0.5 - SLIVER;
    let face = middle + facing * half_deep;
    span(
        face + facing * near - along * half_long,
        face + facing * far + along * half_long,
    )
}

/// How far two boxes overlap along each axis; negative where they do not.
fn overlap(a: Rect2, b: Rect2) -> Vec2 {
    Vec2::new(
        a.end().x.min(b.end().x) - a.position.x.max(b.position.x),
        a.end().y.min(b.end().y) - a.position.y.max(b.position.y),
    )
}

/// The nearest distance between two boxes' edges in plan.
fn gap_between(a: Rect2, b: Rect2) -> f64 {
    let apart = overlap(a, b) * -1.0;
    Vec2::new(apart.x.max(0.0), apart.y.max(0.0)).length()
}

/// The widest stretch of a doorway nothing in `taken` stands across.
fn widest_free(gap: (f64, f64), mut taken: Vec<(f64, f64)>) -> f64 {
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut widest: f64 = 0.0;
    let mut from = gap.0;
    for (start, end) in taken {
        widest = widest.max(start - from);
        from = from.max(end);
    }
    widest.max(gap.1 - from)
}

fn has_a_front(kind: FurnitureKind) -> bool {
    kind.against_a_wall()
        || matches!(
            kind,
            FurnitureKind::WritingDesk | FurnitureKind::Settee | FurnitureKind::Armchair
        )
}

fn is_seat(kind: FurnitureKind) -> bool {
    matches!(
        kind,
        FurnitureKind::Armchair
            | FurnitureKind::Settee
            | FurnitureKind::Bench
            | FurnitureKind::Chair
    )
}

fn is_table(kind: FurnitureKind) -> bool {
    matches!(
        kind,
        FurnitureKind::Table
            | FurnitureKind::CardTable
            | FurnitureKind::MessTable
            | FurnitureKind::WritingDesk
    )
}

/// What may stand before a piece's front: a seat's table, a desk's or a piano's chair.
fn fine_before(kind: FurnitureKind, other: FurnitureKind) -> bool {
    match kind {
        FurnitureKind::Settee | FurnitureKind::Armchair => is_table(other) || is_seat(other),
        FurnitureKind::WritingDesk | FurnitureKind::UprightPiano => is_seat(other),
        FurnitureKind::WashBasin => other == FurnitureKind::BarberChair,
        _ => false,
    }
}

/// Whether a piece belongs in a room of that name and kind; the kinds not listed go anywhere.
fn belongs(piece: FurnitureKind, room: &ShipRoom, kind: RoomKind) -> bool {
    let name = room.name.to_lowercase();
    let says = |what: Says| room_kinds::says(&room.name, what);
    let washing = says(Says::Washing) || kind == RoomKind::Bath || name.contains("bath");
    let sleeping = matches!(
        kind,
        RoomKind::Cabin | RoomKind::Berths | RoomKind::Steerage
    );
    let cooking = says(Says::Galley) || name.contains("bake") || name.contains("kitchen");
    let sick = says(Says::Hospital) || name.contains("surgery");
    match piece {
        FurnitureKind::WaterCloset | FurnitureKind::Bathtub => washing,
        FurnitureKind::WashBasin => washing || sleeping || sick || name.contains("barber"),
        FurnitureKind::BarberChair => name.contains("barber"),
        FurnitureKind::Berth => sleeping || sick || name.contains("shampooing"),
        FurnitureKind::Bunk => sleeping,
        FurnitureKind::BakeOven => cooking,
        FurnitureKind::GymRower | FurnitureKind::GymCycle | FurnitureKind::GymHorse => {
            name.contains("gymnasium")
        }
        FurnitureKind::LinenShelves => {
            matches!(kind, RoomKind::Service | RoomKind::Locker) || name.contains("linen") || sick
        }
        FurnitureKind::BarCounter => room_kinds::is_bar(&name),
        FurnitureKind::Dynamo | FurnitureKind::Pump => kind == RoomKind::Engine,
        FurnitureKind::Tank => matches!(kind, RoomKind::Tank | RoomKind::Engine),
        _ => true,
    }
}

/// A piece a room's name or kind promises.
struct Need {
    room: &'static str,
    piece: &'static str,
    kinds: &'static [FurnitureKind],
    parts: &'static [&'static str],
}

impl Need {
    const fn of(room: &'static str, piece: &'static str, kinds: &'static [FurnitureKind]) -> Need {
        Need {
            room,
            piece,
            kinds,
            parts: &[],
        }
    }
}

fn needs(room: &ShipRoom, kind: RoomKind) -> Option<Need> {
    let name = room.name.to_lowercase();
    let says = |what: Says| room_kinds::says(&room.name, what);
    const BASINS: Need = Need {
        room: "a wash place",
        piece: "basin",
        kinds: &[FurnitureKind::WashBasin],
        parts: &["wash_basin", "washstand"],
    };
    const BERTHS: Need = Need {
        room: "a sleeping room",
        piece: "berth",
        kinds: &[FurnitureKind::Berth, FurnitureKind::Bunk],
        parts: &["berth", "folded_berth"],
    };
    const PROMISED: [(&str, Need); 7] = [
        (
            "soiled linen",
            Need::of("a soiled linen room", "hamper", &[FurnitureKind::Hamper]),
        ),
        (
            "cloak room",
            Need::of("a cloak room", "coat rack", &[FurnitureKind::CoatRack]),
        ),
        (
            "wardrobe room",
            Need::of("a wardrobe room", "wardrobe", &[FurnitureKind::Wardrobe]),
        ),
        (
            "printer's room",
            Need::of("a printer's room", "press", &[FurnitureKind::PrintingPress]),
        ),
        (
            "carpenter's shop",
            Need::of("a workshop", "bench", &[FurnitureKind::WorkBench]),
        ),
        (
            "ash place",
            Need::of("an ash place", "hoist", &[FurnitureKind::AshHoist]),
        ),
        (
            "tank room",
            Need::of("a tank room", "tank", &[FurnitureKind::Tank]),
        ),
    ];
    if says(Says::Washing) {
        return Some(if name.contains("wash place") {
            BASINS
        } else {
            Need {
                room: "a lavatory",
                piece: "WC",
                kinds: &[FurnitureKind::WaterCloset],
                parts: &["water_closet"],
            }
        });
    }
    if (name.contains("bathroom") || name.contains("bath room"))
        && !says(Says::TurkishBath)
        && !says(Says::SwimmingBath)
    {
        return Some(Need {
            room: "a bathroom",
            piece: "bath",
            kinds: &[FurnitureKind::Bathtub],
            parts: &["bathtub"],
        });
    }
    if name.contains("bake") && kind == RoomKind::Service {
        return Some(Need {
            room: "a bakery",
            piece: "oven",
            kinds: &[FurnitureKind::BakeOven],
            parts: &["bake_oven"],
        });
    }
    if room_kinds::is_bar(&name) && !name.contains("pantry") {
        const SERVED: Need = Need::of(
            "a bar",
            "counter",
            &[FurnitureKind::BarCounter, FurnitureKind::Counter],
        );
        return Some(SERVED);
    }
    if let Some((_, need)) = PROMISED.into_iter().find(|(word, _)| name.contains(word)) {
        return Some(need);
    }
    let beside_a_galley = name.contains("scullery") || name.contains("galley store");
    if says(Says::Galley) && !beside_a_galley {
        return Some(Need {
            room: "a galley",
            piece: "range",
            kinds: &[FurnitureKind::Range],
            parts: &["range_bay"],
        });
    }
    if name.contains("linen room") {
        return Some(Need {
            room: "a linen room",
            piece: "linen press",
            kinds: &[FurnitureKind::LinenShelves],
            parts: &["linen_shelves"],
        });
    }
    if name.contains("barber") {
        return Some(Need {
            room: "a barber's shop",
            piece: "chair",
            kinds: &[FurnitureKind::BarberChair],
            parts: &["barber_chair"],
        });
    }
    if name.contains("gymnasium") {
        return Some(Need {
            room: "a gymnasium",
            piece: "machine",
            kinds: &[
                FurnitureKind::GymRower,
                FurnitureKind::GymCycle,
                FurnitureKind::GymHorse,
            ],
            parts: &["gym_rower", "gym_cycle", "gym_horse"],
        });
    }
    if kind == RoomKind::Dining || (kind == RoomKind::Saloon && says(Says::Mess)) {
        return Some(Need {
            room: "a dining room or mess",
            piece: "table",
            kinds: &[
                FurnitureKind::Table,
                FurnitureKind::MessTable,
                FurnitureKind::CardTable,
            ],
            parts: &["table_cloth", "table_board", "mess_table", "dining_table"],
        });
    }
    matches!(kind, RoomKind::Cabin | RoomKind::Berths).then_some(BERTHS)
}
