//! Her door frames and open leaves; no leaf stands where a body's centre can come.

use crate::axes;
use crate::cabin_fittings;
use crate::door_leaf::Leaf;
use crate::fittings::{stand, stand_scaled, Coats, Fittings};
use crate::hinge_swing::{self, Hinge};
use crate::paint::Finish;
use crate::plan_grid::PlanGrid;
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;

/// The doorway the models were made for, which a leaf is scaled from.
pub const WIDE: f32 = 1.1;
pub const HIGH: f32 = 2.1;

pub(crate) const PIN_OUT: f32 = 0.085;
pub(crate) const PIN_ASIDE: f32 = 0.045;
pub(crate) const WOOD_PIN_OUT: f32 = 0.012;

pub(crate) const STEEL_LEAF: &str = "steel_leaf";
pub(crate) const WOOD_LEAF: &str = "wood_leaf";
pub(crate) const CASTING: &[&str] = &[STEEL_LEAF, WOOD_LEAF];
pub const CURTAIN: &str = "door_curtain";

pub const BAR: f32 = 0.15;
pub const CORNER: f32 = 0.26;
pub const BAND: f32 = 0.06;

pub(crate) const OPEN_DEG: f32 = 176.0;
pub(crate) const LEAF_OFF: f64 = 0.2;

/// Short of where a body's centre comes (the rules' body radius, 0.4).
pub(crate) const SWING_OFF: f64 = 0.3;

pub(crate) const WALL_THICK: f64 = 0.3;
pub(crate) const NARROWEST: f64 = 0.55;
pub(crate) const WIDEST: f64 = 1.6;
pub const LOWEST: f64 = 1.7;

/// A doorway higher has a board over its door.
pub(crate) const TALLEST: f64 = 2.2;

const NEAR: f64 = 0.011;

/// This far in from either jamb a doorway is open: the walls either side of it overlap by less.
const IN_A_JAMB: f64 = 0.1;

/// Furthest a side wall's face may stand back from the jamb for a leaf to rest on it.
const SIDE_GAP: f64 = SWING_OFF;

/// The rules' body radius: no nearer a wall does a body's centre come.
const BODY: f64 = 0.4;

/// Furthest a side wall may stand off the jamb for a leaf to lean on it.
const LEAN_GAP: f64 = 0.6;

/// Between a leant leaf's edge and the side wall it rests on.
const LEAN_REST: f64 = 0.03;

/// Wall a leaf folded back takes past its own width.
const FOLD_ROOM: f64 = 0.08;

/// A pair's narrowest leaf.
const NARROW_LEAF: f64 = 0.4;

/// A window's middle kept this far off a leaf.
const WINDOW_CLEAR: f64 = 0.35;

/// Past where port_fittings sees a window's face as behind a leaf, its wall REACH off its middle.
const WINDOW_WIDE: f64 = crate::port_fittings::REACH + WALL_THICK + 0.3;

/// A ladder falling further than this, metres, goes down past the next deck.
const TRUNK_DEEP: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    Watertight,
    #[default]
    Steel,
    Wood,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doorway {
    pub along_x: bool,
    /// Jambs along the wall; `low` and `high` are the wall's faces across it.
    pub from: f64,
    pub to: f64,
    pub low: f64,
    pub high: f64,
    pub sill: f64,
    pub head: f64,
    /// Unbroken wall before the first jamb and after the second.
    pub before: f64,
    pub after: f64,
    pub kind: Kind,
}

impl Doorway {
    pub fn width(&self) -> f64 {
        self.to - self.from
    }

    pub fn point(&self, along: f64, across: f64, height: f64) -> Vec3 {
        if self.along_x {
            Vec3::new(along, height, across)
        } else {
            Vec3::new(across, height, along)
        }
    }
}

pub fn doorways(layout: &ShipLayout) -> Vec<Doorway> {
    let mut found = Vec::new();
    let cells = layout.structure.clone().map(CellMap::new);
    let walls: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|b| b.shape == BlockerShape::Box && b.area.size.x.min(b.area.size.y) <= WALL_THICK)
        .collect();

    // Filed by line: a large ship has thousands of walls.
    let lines = Lines::new(&walls);
    for (first_index, first) in walls.iter().enumerate() {
        if first.top - first.bottom < LOWEST {
            continue;
        }
        for along_x in [true, false] {
            if thick(first, along_x) > WALL_THICK {
                continue;
            }
            let fellows = lines.of(&walls, first, along_x);
            let mut second: Option<&ShipBlocker> = None;
            for &(index, other) in &fellows {
                if index == first_index
                    || other.top - other.bottom < LOWEST
                    || !same_line(first, other, along_x)
                    || (other.bottom - first.bottom).abs() > NEAR
                    || start(other, along_x) < end(first, along_x) - NEAR
                {
                    continue;
                }
                if second.is_none_or(|s| start(other, along_x) < start(s, along_x)) {
                    second = Some(other);
                }
            }
            let Some(second) = second else {
                continue;
            };
            let from = end(first, along_x);
            let to = start(second, along_x);
            if to - from < NARROWEST || to - from > WIDEST {
                continue;
            }
            let mut doorway = Doorway {
                along_x,
                from,
                to,
                low: if along_x {
                    first.area.position.y
                } else {
                    first.area.position.x
                },
                high: if along_x {
                    first.area.end().y
                } else {
                    first.area.end().x
                },
                sill: first.bottom,
                head: 0.0,
                before: from - start(first, along_x),
                after: end(second, along_x) - to,
                kind: Kind::Steel,
            };
            let middle = (from + to) * 0.5;
            let across = (doorway.low + doorway.high) * 0.5;
            let centre = doorway.point(middle, across, doorway.sill);
            let at = Vec2::new(centre.x, centre.z);
            if !floored(layout, at, doorway.sill)
                || crate::lift_look::is_gate(layout, at, doorway.sill)
            {
                continue;
            }

            // A gap open to the deckhead is a passage; a wall in line on a deck above is no head.
            let jambs_top = first.top.max(second.top);
            let mut head = f64::INFINITY;
            for &(_, over) in &fellows {
                if same_line(first, over, along_x)
                    && over.bottom >= doorway.sill + LOWEST
                    && over.bottom < jambs_top - NEAR
                    && start(over, along_x) < to - NEAR
                    && end(over, along_x) > from + NEAR
                {
                    head = head.min(over.bottom);
                }
            }
            doorway.head = head;
            if head.is_infinite() || head - doorway.sill < LOWEST || filled(layout, &doorway) {
                continue;
            }
            doorway.kind = kind_of(layout, cells.as_ref(), &doorway);
            found.push(doorway);
        }
    }
    found
}

/// Whether a third wall or a casing stands in the gap between two: a leaf hung on plain panels.
fn filled(layout: &ShipLayout, doorway: &Doorway) -> bool {
    let breast = doorway.sill + LOWEST * 0.5;
    let across = (doorway.low + doorway.high) * 0.5;
    let middle = (doorway.from + doorway.to) * 0.5;
    let along = [doorway.from + IN_A_JAMB, middle, doorway.to - IN_A_JAMB];
    let points = along.map(|along| doorway.point(along, across, doorway.sill));
    layout.blockers.iter().any(|b| {
        b.shape == BlockerShape::Box
            && b.name.is_empty()
            && b.bottom < breast
            && b.top > breast
            && (points.iter()).any(|at| b.area.grow(NEAR).has_point(Vec2::new(at.x, at.z)))
    })
}

/// How far a leaf stands open: folded back flat on its own wall, or square to it on a side wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Open {
    #[default]
    Back,
    Square,
    /// Two leaves sharing the doorway, each folded back from its own jamb.
    Pair,
    /// Past square, its edge on a side wall too far off for a square leaf (ADR 0258).
    Leant,
}

impl Open {
    /// `lean`: how far past square a leant leaf stands.
    fn angle(self, lean: f32) -> f32 {
        match self {
            Open::Back | Open::Pair => OPEN_DEG.to_radians(),
            Open::Square => std::f32::consts::FRAC_PI_2,
            Open::Leant => std::f32::consts::FRAC_PI_2 + lean,
        }
    }

    /// Between the leaf and the wall it rests on.
    fn off_wall(self) -> f32 {
        match self {
            Open::Back | Open::Pair => std::f32::consts::PI - OPEN_DEG.to_radians(),
            Open::Square | Open::Leant => 0.0,
        }
    }
}

/// Laid out before any is set down, so `dress_run` can set runs down on workers side by side.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub doorways: Vec<Doorway>,
    /// The face (0 low, 1 high) and whether at the From jamb; -1 for no leaf.
    pub faces: Vec<i32>,
    pub at_from: Vec<bool>,
    pub open: Vec<Open>,
    /// Radians past square, for a leaf leant.
    pub lean: Vec<f32>,
    /// The cloth of the curtain hung where no leaf has a wall to lie against (ADR 0412).
    pub curtains: Vec<Option<Finish>>,
    pub leaves: Vec<Leaf>,
}

impl Laid {
    /// With a leaf, a curtain, or her own watertight door.
    pub fn is_hung(&self, at: usize) -> bool {
        self.faces[at] >= 0
            || self.curtains[at].is_some()
            || self.doorways[at].kind == Kind::Watertight
    }
}

/// None where the kit has no frames.
pub fn lay(fittings: &Fittings) -> Option<Laid> {
    lay_as(fittings, true)
}

/// As her furnisher laid them on her bare floors: her data was furnished before any leaf leant.
pub(crate) fn lay_unleant(fittings: &Fittings) -> Option<Laid> {
    lay_as(fittings, false)
}

fn lay_as(fittings: &Fittings, leaning: bool) -> Option<Laid> {
    let layout = fittings.layout();
    let kit = fittings.kit();
    if !kit.has("steel_frame_bar") || !kit.has("wood_frame_bar") {
        return None;
    }
    let doorways = doorways(layout);
    let count = doorways.len();
    let mut laid = Laid {
        doorways,
        faces: vec![-1; count],
        at_from: vec![false; count],
        open: vec![Open::Back; count],
        lean: vec![0.0; count],
        curtains: vec![None; count],
        ..Laid::default()
    };
    let standing = Standing::new(layout);
    for at in 0..count {
        if laid.doorways[at].kind != Kind::Watertight {
            fold_back(fittings, &mut laid, at, &standing);
        }
    }

    // Only once every leaf that folds back has its wall, so none is put off it.
    for at in 0..count {
        if laid.doorways[at].kind == Kind::Wood && laid.faces[at] < 0 {
            square_or_pair(fittings, &mut laid, at, &standing);
        }
    }
    if leaning {
        // Last, so a leaf leant takes no wall another folds back on or stands square to.
        let first = laid.leaves.len();
        let mut leant = Vec::new();
        for at in 0..count {
            if laid.doorways[at].kind == Kind::Wood
                && laid.faces[at] < 0
                && lean(fittings, &mut laid, at, &standing)
            {
                leant.push(at);
            }
        }
        if !leant.is_empty() {
            give_way(fittings, &mut laid, first, &leant);
        }
    }
    if kit.has(CURTAIN) {
        for at in 0..count {
            if laid.faces[at] < 0 {
                laid.curtains[at] = curtain(fittings, &laid.doorways[at]);
            }
        }
    }
    Some(laid)
}

/// What a leafless doorway is curtained with, if a body shuts itself into a room beside it.
fn curtain(fittings: &Fittings, doorway: &Doorway) -> Option<Finish> {
    if doorway.kind != Kind::Wood {
        return None;
    }
    let layout = fittings.layout();
    let kinds = fittings.survey().kinds();
    let beside = [doorway.low - 0.3, doorway.high + 0.3];
    let shut: Vec<usize> = beside
        .iter()
        .filter_map(|&across| room_at(layout, doorway, across))
        .filter(|&room| room_kinds::wants_a_door(&layout.rooms[room], kinds[room]))
        .collect();
    let says = |what: Says| {
        let mut rooms = shut.iter().map(|&room| &layout.rooms[room]);
        rooms.any(|room| room_kinds::says(&room.name, what))
    };
    if shut.is_empty() {
        return None;
    }
    let washed = |&room: &usize| matches!(kinds[room], RoomKind::Bath | RoomKind::Service);
    Some(if shut.iter().any(washed) {
        Finish::Linen
    } else if says(Says::FirstClass) || says(Says::Parlour) {
        Finish::Upholstery
    } else if says(Says::SecondClass) || says(Says::Officers) {
        Finish::Baize
    } else {
        Finish::Serge
    })
}

pub fn dress(fittings: &mut Fittings) {
    let Some(laid) = lay(fittings) else {
        return;
    };
    for &leaf in &laid.leaves {
        fittings.add_leaf(leaf);
    }
    dress_run(fittings, &laid, 0, laid.doorways.len());
}

/// Not where the leaves lie (Fittings::leaves): whoever laid them out keeps that.
pub(crate) fn dress_run(fittings: &mut Fittings, laid: &Laid, first: usize, end: usize) {
    for at in first..end {
        let doorway = &laid.doorways[at];
        let along = axes::point(doorway.point(1.0, 0.0, 0.0));
        let up = GVec3::Y;
        let width = doorway.width() as f32;
        let tall = doorway.head - doorway.sill;
        let door = tall.min(if tall > TALLEST { HIGH as f64 } else { TALLEST }) as f32;
        let over = tall as f32 - door;
        let thick = (doorway.high - doorway.low) as f32;
        for side in 0..2 {
            let face = if side == 0 { doorway.low } else { doorway.high };
            let outward = axes::point(doorway.point(0.0, if side == 0 { -1.0 } else { 1.0 }, 0.0));
            let from = axes::point(doorway.point(doorway.from, face, doorway.sill));
            let to = axes::point(doorway.point(doorway.to, face, doorway.sill));
            let inside = fittings.inside((from + to) * 0.5 + outward * 0.3 + up);
            if doorway.kind == Kind::Wood {
                wooden(
                    fittings,
                    [from, to, along, outward, up],
                    width,
                    door,
                    inside,
                );
            } else {
                steel(
                    fittings,
                    [from, to, along, outward, up],
                    width,
                    door,
                    inside,
                    doorway.kind == Kind::Watertight,
                );
            }
            if side == 0 && doorway.kind == Kind::Wood {
                // The board that lines the doorway through the wall, and the one over the door.
                let sized = GVec3::new(1.0, thick, door);
                fittings.add(
                    "wood_lining",
                    stand_scaled(from, along, outward, up, sized),
                    inside,
                );
                fittings.add(
                    "wood_lining",
                    stand_scaled(to, -along, outward, up, sized),
                    inside,
                );
                fittings.add(
                    "wood_lining",
                    stand_scaled(
                        from + up * door,
                        -up,
                        outward,
                        along,
                        GVec3::new(1.0, thick, width),
                    ),
                    inside,
                );
            }
            if side == 0 && over > 0.02 {
                let painted = match doorway.kind {
                    Kind::Wood => None,
                    Kind::Watertight => Some(Finish::Iron),
                    Kind::Steel => Some(Finish::White),
                };
                fittings.add_coated(
                    "wood_transom",
                    stand_scaled(
                        from + up * door,
                        along,
                        outward,
                        up,
                        GVec3::new(width, thick / 0.07, over),
                    ),
                    inside,
                    Coats {
                        painted,
                        ..Coats::default()
                    },
                );
            }
        }
        if laid.faces[at] >= 0 {
            let (side, at_from) = (laid.faces[at], laid.at_from[at]);
            let open = (laid.open[at], laid.lean[at]);
            set_leaves(fittings, doorway, door, side, at_from, open);
        }
        if let Some(cloth) = laid.curtains[at] {
            hang_curtain(fittings, doorway, door, cloth);
        }
    }
}

/// Drawn back to the jamb with the less wall beside it, in the wall's own thickness.
fn hang_curtain(fittings: &mut Fittings, doorway: &Doorway, door: f32, cloth: Finish) {
    let (jamb, into) = if doorway.before <= doorway.after {
        (doorway.from, 1.0)
    } else {
        (doorway.to, -1.0)
    };
    let across = (doorway.low + doorway.high) * 0.5;
    let foot = axes::point(doorway.point(jamb, across, doorway.sill));
    let along = axes::point(doorway.point(into, 0.0, 0.0));
    let scale = GVec3::new(doorway.width() as f32 / WIDE, 1.0, door / HIGH);
    let inside = fittings.inside(foot + along * (WIDE * 0.5) + GVec3::Y);
    fittings.add_coated(
        CURTAIN,
        stand_scaled(foot, along, along.cross(GVec3::Y), GVec3::Y, scale),
        inside,
        Coats {
            covered: Some(cloth),
            ..Coats::default()
        },
    );
}

/// The steel frame: `ways` is from, to, along, outward and up.
fn steel(
    fittings: &mut Fittings,
    ways: [GVec3; 5],
    width: f32,
    door: f32,
    inside: bool,
    watertight: bool,
) {
    let [from, to, along, outward, up] = ways;
    let painted = Coats {
        painted: if watertight || inside {
            Some(Finish::Iron)
        } else {
            None
        },
        ..Coats::default()
    };
    let rounded = !watertight && width > 2.0 * CORNER + 0.05 && door > CORNER + 0.3;
    let run = if rounded { door - CORNER } else { door };
    let mut pieces = ((run / BAR).round() as i32).max(1);
    let jamb = GVec3::new(1.0, 1.0, run / pieces as f32 / BAR);
    for piece in 0..pieces {
        let rise = up * (run * piece as f32 / pieces as f32);
        fittings.add_coated(
            "steel_frame_bar",
            stand_scaled(from + rise, along, outward, up, jamb),
            inside,
            painted.clone(),
        );
        fittings.add_coated(
            "steel_frame_bar",
            stand_scaled(to + rise, -along, outward, up, jamb),
            inside,
            painted.clone(),
        );
    }
    let head = from + up * door;
    let reach = if rounded { CORNER } else { -BAND };
    if rounded {
        fittings.add_coated(
            "steel_frame_corner",
            stand(head, along, outward, up),
            inside,
            painted.clone(),
        );
        fittings.add_coated(
            "steel_frame_corner",
            stand(to + up * door, -along, outward, up),
            inside,
            painted.clone(),
        );
    }
    let span = width - 2.0 * reach;
    pieces = ((span / BAR).round() as i32).max(1);
    let lintel = GVec3::new(1.0, 1.0, span / pieces as f32 / BAR);
    for piece in 0..pieces {
        let at = head + along * (reach + span * piece as f32 / pieces as f32);
        fittings.add_coated(
            "steel_frame_bar",
            stand_scaled(at, -up, outward, along, lintel),
            inside,
            painted.clone(),
        );
    }
    fittings.add(
        "steel_sill",
        stand_scaled(from, along, outward, up, GVec3::new(width, 1.0, 1.0)),
        inside,
    );
}

/// `ways` as `steel`'s.
pub(crate) fn wooden(
    fittings: &mut Fittings,
    ways: [GVec3; 5],
    width: f32,
    door: f32,
    inside: bool,
) {
    let [from, to, along, outward, up] = ways;
    let tall = GVec3::new(1.0, 1.0, door);
    let head = up * door;
    fittings.add(
        "wood_frame_bar",
        stand_scaled(from, along, outward, up, tall),
        inside,
    );
    fittings.add(
        "wood_frame_bar",
        stand_scaled(to, -along, outward, up, tall),
        inside,
    );
    fittings.add(
        "wood_frame_block",
        stand(from + head, along, outward, up),
        inside,
    );
    fittings.add(
        "wood_frame_block",
        stand(to + head, -along, outward, up),
        inside,
    );
    fittings.add(
        "wood_frame_bar",
        stand_scaled(
            from + head,
            -up,
            outward,
            along,
            GVec3::new(1.0, 1.0, width),
        ),
        inside,
    );
    fittings.add(
        "wood_sill",
        stand_scaled(from, along, outward, up, GVec3::new(width, 1.0, 1.0)),
        inside,
    );
}

/// A steel door opens onto the weather where it can; where none fits, no leaf yet.
fn fold_back(fittings: &Fittings, laid: &mut Laid, at: usize, standing: &Standing) {
    let doorway = &laid.doorways[at];
    let mut sides = [0, 1];
    let probe = axes::point(doorway.point(
        (doorway.from + doorway.to) * 0.5,
        doorway.low - 0.3,
        doorway.sill + 1.0,
    ));
    if doorway.kind != Kind::Wood && fittings.inside(probe) {
        sides = [1, 0];
    }
    for windows in [Some(WINDOW_CLEAR), None] {
        if try_open(fittings, laid, at, standing, (Open::Back, sides, windows)) {
            return;
        }
    }
}

/// A wooden door with no wall to fold back on, into its room rather than its passage; no window.
fn square_or_pair(fittings: &Fittings, laid: &mut Laid, at: usize, standing: &Standing) {
    let sides = inward_first(fittings, &laid.doorways[at]);
    for open in [Open::Square, Open::Pair] {
        let windows = Some(WINDOW_WIDE);
        if try_open(fittings, laid, at, standing, (open, sides, windows)) {
            return;
        }
    }
}

/// What a cabin is for: a leaf leant never costs a room one of these.
const KEPT: [&str; 3] = [
    crate::furniture_fittings::BERTH,
    cabin_fittings::FOLDED,
    cabin_fittings::WASHSTAND,
];

/// The leaves leant (from `first`, at the doorways `leant`) taken back where they cost a room one.
fn give_way(fittings: &Fittings, laid: &mut Laid, first: usize, leant: &[usize]) {
    let indoors = fittings.indoors();
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool);
    let kept = |leaves: &[Leaf]| {
        let mut rooms: HashMap<usize, usize> = HashMap::new();
        let placed = cabin_fittings::placements(fittings.survey(), sorting, Some(leaves));
        for placed in placed {
            if KEPT.contains(&placed.part) {
                *rooms.entry(placed.room).or_insert(0) += 1;
            }
        }
        rooms
    };
    let without = kept(&laid.leaves[..first]);
    let with = kept(&laid.leaves);
    let rooms = &fittings.layout().rooms;
    for (nth, &at) in leant.iter().enumerate().rev() {
        let Leaf { lies, sill, .. } = laid.leaves[first + nth];
        let middle = lies.get_center();
        let costs = rooms.iter().enumerate().any(|(index, room)| {
            (room.floor_height - sill).abs() < 0.3
                && room.area.grow(0.05).has_point(middle)
                && with.get(&index).copied().unwrap_or(0)
                    < without.get(&index).copied().unwrap_or(0)
        });
        if costs {
            laid.leaves.remove(first + nth);
            laid.faces[at] = -1;
            laid.open[at] = Open::Back;
            laid.lean[at] = 0.0;
        }
    }
}

/// A wooden door with no wall to fold back on or stand square to: leant on a side wall further off.
fn lean(fittings: &Fittings, laid: &mut Laid, at: usize, standing: &Standing) -> bool {
    let doorway = laid.doorways[at].clone();
    let layout = fittings.layout();
    for side in inward_first(fittings, &doorway) {
        if !leans_into(fittings, &doorway, side) {
            continue;
        }
        for at_from in [true, false] {
            let Some((lies, past)) = leant(standing, &doorway, side, at_from) else {
                continue;
            };
            let windows = Some(WINDOW_WIDE);
            if !clear(layout, standing, lies, doorway.sill, &laid.leaves, windows) {
                continue;
            }
            laid.leaves
                .push(leaf(&doorway, lies, (side, at_from), doorway.width()));
            laid.faces[at] = side;
            laid.at_from[at] = at_from;
            laid.open[at] = Open::Leant;
            laid.lean[at] = past;
            return true;
        }
    }
    false
}

/// Into a room of one's own or of her work: never across a passage, a stair or a public room.
fn leans_into(fittings: &Fittings, doorway: &Doorway, side: i32) -> bool {
    let across = if side == 0 {
        doorway.low - 0.3
    } else {
        doorway.high + 0.3
    };
    let kinds = fittings.survey().kinds();
    room_at(fittings.layout(), doorway, across).is_some_and(|room| {
        matches!(
            kinds[room],
            RoomKind::Cabin
                | RoomKind::Bath
                | RoomKind::Berths
                | RoomKind::Service
                | RoomKind::Steerage
                | RoomKind::Hold
        )
    })
}

/// The room on a doorway's sill, `across` its wall's plan from the doorway's middle.
fn room_at(layout: &ShipLayout, doorway: &Doorway, across: f64) -> Option<usize> {
    let at = doorway.point((doorway.from + doorway.to) * 0.5, across, doorway.sill);
    layout.rooms.iter().position(|room| {
        (room.floor_height - doorway.sill).abs() < 0.05
            && room.area.has_point(Vec2::new(at.x, at.z))
    })
}

/// Where a leaf leant would lie and how far past square; None with no side wall it may rest on.
fn leant(standing: &Standing, doorway: &Doorway, side: i32, at_from: bool) -> Option<(Rect2, f32)> {
    let face = if side == 0 { doorway.low } else { doorway.high };
    let away = if side == 0 { -1.0 } else { 1.0 };
    let width = doorway.width();
    let jamb = if at_from { doorway.from } else { doorway.to };
    let into = if at_from { 1.0 } else { -1.0 };
    let gap = side_gap(standing, doorway, jamb, into, (face, face + away * 0.3))?;
    let past = ((gap - LEAN_REST) / width).asin();
    let reach = width * past.cos();
    // How far the leaf keeps off the nearest spot a centre comes to, BODY off both walls.
    let off = (BODY / reach + BODY / gap - 1.0) / (reach.powi(-2) + gap.powi(-2)).sqrt();
    if off < BODY - SWING_OFF {
        return None;
    }
    let across = (face, face + away * (reach + 0.1));
    if !side_wall(
        standing,
        doorway,
        jamb,
        into,
        across,
        (gap - NEAR, gap + NEAR),
    ) {
        return None;
    }
    let along = (jamb + into * 0.015, jamb - into * (gap - 0.015));
    let lies = span(doorway, along, (face + away * 0.015, across.1));
    Some((lies, past as f32))
}

/// How far off the jamb's far side the nearest upright face stands, if past a square leaf's reach.
fn side_gap(
    standing: &Standing,
    doorway: &Doorway,
    jamb: f64,
    into: f64,
    across: (f64, f64),
) -> Option<f64> {
    let (low, high) = (across.0.min(across.1), across.0.max(across.1));
    let a = doorway.point(jamb - into * LEAN_GAP, low, 0.0);
    let b = doorway.point(jamb, high, 0.0);
    let near = Rect2::new(Vec2::new(a.x.min(b.x), a.z.min(b.z)), Vec2::ZERO)
        .expand(Vec2::new(a.x.max(b.x), a.z.max(b.z)));
    let mut nearest = f64::INFINITY;
    for held in standing.filed.over(near) {
        for (blocker, stands) in held {
            if blocker.bottom > doorway.sill + NEAR
                || blocker.top < doorway.sill + LOWEST
                || !stands.intersects(near, true)
            {
                continue;
            }
            let (from, to) = if doorway.along_x {
                (stands.position.x, stands.end().x)
            } else {
                (stands.position.y, stands.end().y)
            };
            let off = (jamb - if into > 0.0 { to } else { from }) * into;
            if off > SIDE_GAP && off <= LEAN_GAP {
                nearest = nearest.min(off);
            }
        }
    }
    nearest.is_finite().then_some(nearest)
}

/// `way`: how it opens, the faces in turn, and how far off a window if not over it.
fn try_open(
    fittings: &Fittings,
    laid: &mut Laid,
    at: usize,
    standing: &Standing,
    way: (Open, [i32; 2], Option<f64>),
) -> bool {
    let (open, sides, windows) = way;
    let doorway = laid.doorways[at].clone();
    let layout = fittings.layout();
    for side in sides {
        for at_from in [true, false] {
            let Some(lies) = lies_of(standing, &doorway, side, at_from, open) else {
                continue;
            };
            let free = |&(leaf, ..): &(Rect2, bool, f64)| {
                clear(layout, standing, leaf, doorway.sill, &laid.leaves, windows)
            };
            if !lies.iter().all(free) {
                continue;
            }
            let hung = |(lies, at_from, wide)| leaf(&doorway, lies, (side, at_from), wide);
            laid.leaves.extend(lies.into_iter().map(hung));
            laid.faces[at] = side;
            laid.at_from[at] = at_from;
            laid.open[at] = open;
            return true;
        }
    }
    false
}

/// The face away from a passage first: a cabin's door opens into the cabin.
fn inward_first(fittings: &Fittings, doorway: &Doorway) -> [i32; 2] {
    let layout = fittings.layout();
    let kinds = fittings.survey().kinds();
    let passage = |across: f64| {
        room_at(layout, doorway, across).is_some_and(|room| {
            matches!(
                kinds[room],
                RoomKind::Passage | RoomKind::FirstCorridor | RoomKind::Staircase
            )
        })
    };
    if passage(doorway.low - 0.3) && !passage(doorway.high + 0.3) {
        [1, 0]
    } else {
        [0, 1]
    }
}

fn leaf(doorway: &Doorway, lies: Rect2, (side, at_from): (i32, bool), wide: f64) -> Leaf {
    let face = if side == 0 { doorway.low } else { doorway.high };
    let away = if side == 0 { -1.0 } else { 1.0 };
    let jamb = if at_from { doorway.from } else { doorway.to };
    let into = if at_from { 1.0 } else { -1.0 };
    let pin = doorway.point(jamb, face, 0.0);
    let quarter = span(
        doorway,
        (jamb, jamb + into * wide),
        (face, face + away * wide),
    );
    Leaf {
        lies,
        sill: doorway.sill,
        pin: Vec2::new(pin.x, pin.z),
        wide,
        swings: quarter.merge(lies),
    }
}

/// Where a leaf, or a pair's two, would lie open, whether at the From jamb, and how wide each.
fn lies_of(
    standing: &Standing,
    doorway: &Doorway,
    side: i32,
    at_from: bool,
    open: Open,
) -> Option<Vec<(Rect2, bool, f64)>> {
    let wood = doorway.kind == Kind::Wood;
    let off = if wood { 0.1 } else { LEAF_OFF };
    let face = if side == 0 { doorway.low } else { doorway.high };
    let away = if side == 0 { -1.0 } else { 1.0 };
    let flat = (face + away * 0.015, face + away * off);
    let width = doorway.width();
    let back = |at_from: bool, wide: f64| {
        folded_back(doorway, flat, at_from, wide).map(|lies| (lies, at_from, wide))
    };
    match open {
        Open::Back => Some(vec![back(at_from, width)?]),
        Open::Pair if at_from => {
            let first = split(doorway)?;
            Some(vec![back(true, first)?, back(false, width - first)?])
        }
        Open::Pair => None,
        Open::Square if wood => {
            let jamb = if at_from { doorway.from } else { doorway.to };
            let into = if at_from { 1.0 } else { -1.0 };
            let reach = face + away * (width + 0.1);
            if !side_wall(
                standing,
                doorway,
                jamb,
                into,
                (face, reach),
                (-NEAR, SIDE_GAP),
            ) {
                return None;
            }
            let along = (jamb + into * 0.015, jamb + into * off);
            Some(vec![(
                span(doorway, along, (flat.0, reach)),
                at_from,
                width,
            )])
        }
        // A steel leaf's pin stands aside in its frame, where a side wall would be.
        Open::Square => None,
        Open::Leant => None,
    }
}

/// `across`: off the wall face, near and far; None where the wall beside is too short.
fn folded_back(doorway: &Doorway, across: (f64, f64), at_from: bool, width: f64) -> Option<Rect2> {
    let wall = if at_from {
        doorway.before
    } else {
        doorway.after
    };
    if wall < width + FOLD_ROOM {
        return None;
    }
    let jamb = if at_from { doorway.from } else { doorway.to };
    let far = if at_from {
        jamb - width - 0.1
    } else {
        jamb + width + 0.1
    };
    Some(span(doorway, (jamb, far), across))
}

/// A pair's From leaf: half the doorway, or less where the wall beside it is shorter.
fn split(doorway: &Doorway) -> Option<f64> {
    let width = doorway.width();
    let least = (width - (doorway.after - FOLD_ROOM)).max(NARROW_LEAF);
    let most = (doorway.before - FOLD_ROOM).min(width - NARROW_LEAF);
    (least <= most).then(|| (width * 0.5).clamp(least, most))
}

/// The plan between two spans, along the doorway and across it.
fn span(doorway: &Doorway, along: (f64, f64), across: (f64, f64)) -> Rect2 {
    let a = doorway.point(along.0.min(along.1), across.0.min(across.1), 0.0);
    let b = doorway.point(along.0.max(along.1), across.0.max(across.1), 0.0);
    Rect2::from_xywh(a.x, a.z, b.x - a.x, b.z - a.z)
}

/// An upright face `within` so far off the jamb's far side, along all of `across`.
fn side_wall(
    standing: &Standing,
    doorway: &Doorway,
    jamb: f64,
    into: f64,
    across: (f64, f64),
    within: (f64, f64),
) -> bool {
    let (low, high) = (across.0.min(across.1), across.0.max(across.1));
    let a = doorway.point(jamb - into * within.1, low, 0.0);
    let b = doorway.point(jamb, high, 0.0);
    let near = Rect2::new(Vec2::new(a.x.min(b.x), a.z.min(b.z)), Vec2::ZERO)
        .expand(Vec2::new(a.x.max(b.x), a.z.max(b.z)));
    let mut spans = Vec::new();
    for held in standing.filed.over(near) {
        for (blocker, stands) in held {
            if blocker.bottom > doorway.sill + NEAR
                || blocker.top < doorway.sill + LOWEST
                || !stands.intersects(near, true)
            {
                continue;
            }
            let (from, to, start, end) = if doorway.along_x {
                (
                    stands.position.x,
                    stands.end().x,
                    stands.position.y,
                    stands.end().y,
                )
            } else {
                (
                    stands.position.y,
                    stands.end().y,
                    stands.position.x,
                    stands.end().x,
                )
            };
            let face = if into > 0.0 { to } else { from };
            let off = (jamb - face) * into;
            if off < within.0 || off > within.1 {
                continue;
            }
            spans.push((start, end));
        }
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut covered = low + NEAR;
    for (start, end) in spans {
        if start > covered {
            break;
        }
        covered = covered.max(end);
    }
    covered >= high - NEAR
}

/// Its leaf, or a pair's two sharing the doorway as `split` gives it.
fn set_leaves(
    fittings: &mut Fittings,
    doorway: &Doorway,
    door: f32,
    side: i32,
    at_from: bool,
    open: (Open, f32),
) {
    let width = doorway.width();
    if open.0 == Open::Pair {
        let first = split(doorway).expect("a pair laid where it splits");
        for (at_from, wide) in [(true, first), (false, width - first)] {
            set_leaf(
                fittings,
                doorway,
                door,
                (side, at_from),
                wide,
                (Open::Back, 0.0),
            );
        }
    } else {
        set_leaf(fittings, doorway, door, (side, at_from), width, open);
    }
}

/// `hung`: the face (0 low, 1 high) and whether at the From jamb.
fn set_leaf(
    fittings: &mut Fittings,
    doorway: &Doorway,
    door: f32,
    hung: (i32, bool),
    width: f64,
    open: (Open, f32),
) {
    let (side, at_from) = hung;
    let wood = doorway.kind == Kind::Wood;
    let face = if side == 0 { doorway.low } else { doorway.high };
    let away = if side == 0 { -1.0 } else { 1.0 };
    let jamb = if at_from { doorway.from } else { doorway.to };
    let along = axes::point(doorway.point(if at_from { 1.0 } else { -1.0 }, 0.0, 0.0));
    let outward = axes::point(doorway.point(0.0, away, 0.0));
    let corner = axes::point(doorway.point(jamb, face, doorway.sill));
    let scale = GVec3::new(width as f32 / WIDE, 1.0, door / HIGH);
    let pin = if wood {
        corner + outward * WOOD_PIN_OUT
    } else {
        corner - along * (PIN_ASIDE * scale.x) + outward * PIN_OUT
    };
    let swung = open.0.angle(open.1);
    let across = along * swung.cos() + outward * swung.sin();
    let facing = outward * swung.cos() - along * swung.sin();
    let inside = fittings.inside(corner + outward * 0.3 + GVec3::Y);
    fittings.add_hinged(
        if wood { WOOD_LEAF } else { STEEL_LEAF },
        stand_scaled(pin, across, facing, GVec3::Y, scale),
        inside,
        Coats {
            painted: if wood || !inside {
                None
            } else {
                Some(Finish::Iron)
            },
            ..Coats::default()
        },
        hinge(pin, along, outward, width, wood, open),
    );
    if !wood {
        for height in [0.38f32, 1.72] {
            fittings.add(
                "steel_hinge",
                stand(
                    pin + GVec3::Y * (height * scale.z),
                    along,
                    outward,
                    GVec3::Y,
                ),
                inside,
            );
        }
    }
}

/// `along`: from its jamb into the doorway; `outward`: off the wall into the leaf's room.
pub fn hinge(
    pin: GVec3,
    along: GVec3,
    outward: GVec3,
    width: f64,
    wood: bool,
    open: (Open, f32),
) -> Hinge {
    let swung = open.0.angle(open.1);
    let open = open.0;
    let across = along * swung.cos() + outward * swung.sin();
    let off_wall = along * swung.sin() - outward * swung.cos();
    let axis = across.cross(off_wall).normalize();
    let pin_out = if wood { WOOD_PIN_OUT } else { PIN_OUT };
    // A leaf leant rests on its wall: it has nowhere to swing.
    let gap = match open {
        Open::Square => SIDE_GAP,
        Open::Leant => SWING_OFF,
        Open::Back | Open::Pair => 0.0,
    };
    let reach = ((SWING_OFF - pin_out as f64 - gap) / width)
        .clamp(0.0, 1.0)
        .asin() as f32;
    let high = (reach - open.off_wall()).max(0.0);
    Hinge::leaf(
        pin,
        axis,
        across * width as f32,
        0.0,
        high,
        hinge_swing::DOOR,
    )
}

/// Floor under all of it, nothing standing in it, and no window within `windows` if given.
fn clear(
    layout: &ShipLayout,
    standing: &Standing,
    lies: Rect2,
    sill: f64,
    taken: &[Leaf],
    windows: Option<f64>,
) -> bool {
    let middle = lies.get_center();
    if !floored(layout, middle, sill)
        || !floored(layout, lies.position, sill)
        || !floored(layout, lies.end(), sill)
    {
        return false;
    }
    if standing.any(lies, sill) {
        return false;
    }
    for ramp in &layout.ramps {
        if ramp.area.intersects(lies, false)
            && ramp.start_height.min(ramp.end_height) < sill + 2.0
            && ramp.start_height.max(ramp.end_height) > sill - 0.05
        {
            return false;
        }
    }
    for leaf in taken {
        if (leaf.sill - sill).abs() < 2.0 && leaf.lies.intersects(lies, false) {
            return false;
        }
    }
    if let Some(structure) = &layout.structure {
        if let Some(margin) = windows {
            let wide = lies.grow(margin);
            for opening in &structure.openings {
                if (opening.kind == OpeningKind::Window || opening.kind == OpeningKind::Porthole)
                    && opening.centre.y > sill
                    && opening.centre.y < sill + 2.2
                    && wide.has_point(Vec2::new(opening.centre.x, opening.centre.z))
                {
                    return false;
                }
            }
        }
    }
    true
}

/// Her blockers filed by plan square, edges and all, so `clear` asks only those where it lies.
struct Standing<'a> {
    filed: PlanGrid<(&'a ShipBlocker, Rect2)>,
}

impl<'a> Standing<'a> {
    const SQUARE: f64 = 2.0;

    fn new(layout: &'a ShipLayout) -> Self {
        let mut filed = PlanGrid::new(Self::SQUARE);
        for blocker in &layout.blockers {
            let stands = crate::room_walls::plan_of(blocker);
            filed.file(stands, (blocker, stands));
        }
        Self { filed }
    }

    /// Only blockers spanning from under the sill's height to over its foot.
    fn any(&self, lies: Rect2, sill: f64) -> bool {
        for held in self.filed.over(lies) {
            for (blocker, stands) in held {
                if blocker.top <= sill + 0.1 || blocker.bottom >= sill + 2.0 {
                    continue;
                }
                if stands.intersects(lies, false) {
                    return true;
                }
            }
        }
        false
    }
}

fn kind_of(layout: &ShipLayout, cells: Option<&CellMap>, doorway: &Doorway) -> Kind {
    let middle = (doorway.from + doorway.to) * 0.5;
    let across = (doorway.low + doorway.high) * 0.5;
    let (Some(structure), Some(cells)) = (&layout.structure, cells) else {
        return Kind::Steel;
    };
    for opening in &structure.openings {
        if opening.kind == OpeningKind::WatertightDoor
            && opening
                .centre
                .distance_to(doorway.point(middle, across, opening.centre.y))
                < 0.3
            && opening.centre.y > doorway.sill
            && opening.centre.y < doorway.head
        {
            return Kind::Watertight;
        }
    }
    let sides = [doorway.low - 0.3, doorway.high + 0.3];
    let lived = sides.iter().all(|&side| {
        let cell = cells.cell_at(doorway.point(middle, side, doorway.sill + 1.0));
        cell != CellMap::NONE && structure.cells[cell as usize].kind == CellKind::Accommodation
    });
    // A named cabin's door is a cabin's, in whatever compartment her data has it.
    let cabin = |side: &f64| {
        let at = doorway.point(middle, *side, doorway.sill);
        layout.rooms.iter().any(|room| {
            (room.floor_height - doorway.sill).abs() < 0.3
                && room.area.has_point(Vec2::new(at.x, at.z))
                && crate::room_kinds::says(&room.name, crate::room_kinds::Says::Stateroom)
        })
    };
    // A casing's, at the head of a ladder up from her boiler rooms (ADR 0412).
    let trunk = sides.iter().any(|&side| {
        let at = doorway.point(middle, side, doorway.sill);
        layout.ramps.iter().any(|ramp| {
            ramp.area.has_point(Vec2::new(at.x, at.z))
                && (doorway.sill - ramp.height_at(at.x, at.z)).abs() < 0.5
                && doorway.sill - ramp.base() > TRUNK_DEEP
        })
    });
    if !trunk && (lived || sides.iter().any(cabin)) {
        Kind::Wood
    } else {
        Kind::Steel
    }
}

pub(crate) fn floored(layout: &ShipLayout, point: Vec2, height: f64) -> bool {
    layout
        .platforms
        .iter()
        .any(|p| (p.height - height).abs() < 0.05 && p.contains(point.x, point.y))
}

fn thick(wall: &ShipBlocker, along_x: bool) -> f64 {
    if along_x {
        wall.area.size.y
    } else {
        wall.area.size.x
    }
}

fn start(wall: &ShipBlocker, along_x: bool) -> f64 {
    if along_x {
        wall.area.position.x
    } else {
        wall.area.position.y
    }
}

fn end(wall: &ShipBlocker, along_x: bool) -> f64 {
    if along_x {
        wall.area.end().x
    } else {
        wall.area.end().y
    }
}

/// Filed in steps of NEAR across: a step and the next hold every wall of a line (`same_line`).
struct Lines {
    by_step: [HashMap<i64, Vec<usize>>; 2],
}

impl Lines {
    fn new(walls: &[&ShipBlocker]) -> Self {
        let mut by_step: [HashMap<i64, Vec<usize>>; 2] = [HashMap::new(), HashMap::new()];
        for (index, wall) in walls.iter().enumerate() {
            for axis in 0..2 {
                by_step[axis]
                    .entry(Self::step(wall, axis == 0))
                    .or_default()
                    .push(index);
            }
        }
        Self { by_step }
    }

    fn of<'w>(
        &self,
        walls: &[&'w ShipBlocker],
        wall: &ShipBlocker,
        along_x: bool,
    ) -> Vec<(usize, &'w ShipBlocker)> {
        let axis = if along_x { 0 } else { 1 };
        let step = Self::step(wall, along_x);
        let mut found = Vec::new();
        for near in step - 1..=step + 1 {
            if let Some(those) = self.by_step[axis].get(&near) {
                found.extend_from_slice(those);
            }
        }
        found.sort_unstable();
        found
            .into_iter()
            .filter(|&index| same_line(wall, walls[index], along_x))
            .map(|index| (index, walls[index]))
            .collect()
    }

    fn step(wall: &ShipBlocker, along_x: bool) -> i64 {
        ((if along_x {
            wall.area.position.y
        } else {
            wall.area.position.x
        }) / NEAR)
            .floor() as i64
    }
}

fn same_line(a: &ShipBlocker, b: &ShipBlocker, along_x: bool) -> bool {
    if along_x {
        (a.area.position.y - b.area.position.y).abs() < NEAR
            && (a.area.end().y - b.area.end().y).abs() < NEAR
    } else {
        (a.area.position.x - b.area.position.x).abs() < NEAR
            && (a.area.end().x - b.area.end().x).abs() < NEAR
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hinge_swing::{Swing, STEP};

    /// A 0.8 m wooden leaf at the origin, doorway along +x, room toward +z; hinge and far edge.
    fn leaf() -> (Hinge, GVec3) {
        let pin = GVec3::ZERO;
        let hinge = hinge(pin, GVec3::X, GVec3::Z, 0.8, true, (Open::Back, 0.0));
        let swung = OPEN_DEG.to_radians();
        let edge = pin + (GVec3::X * swung.cos() + GVec3::Z * swung.sin()) * 0.8;
        (hinge, edge)
    }

    fn off_wall(point: GVec3) -> f64 {
        point.z as f64 + WOOD_PIN_OUT as f64
    }

    /// A wall along x at z 0, `long` metres from x `from`, standing from `bottom` to `top`.
    fn wall(from: f64, long: f64, bottom: f64, top: f64) -> ShipBlocker {
        ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(from, 0.0, long, 0.06),
            bottom,
            top,
            ..ShipBlocker::default()
        }
    }

    /// Two walls 2.75 m high either side of a 1.1 m gap, on a deck from z -3 to 3.
    fn gap_with(over: Vec<ShipBlocker>) -> ShipLayout {
        let mut layout = ShipLayout::default();
        layout.platforms.push(sim::ship_platform::ShipPlatform {
            area: Rect2::from_xywh(-1.0, -3.0, 6.0, 6.0),
            ..Default::default()
        });
        layout.blockers = vec![wall(0.0, 2.0, 0.0, 2.75), wall(3.1, 2.0, 0.0, 2.75)];
        layout.blockers.extend(over);
        layout
    }

    #[test]
    fn a_head_over_the_gap_makes_it_a_doorway_and_a_wall_a_deck_above_does_not() {
        let lintel = wall(2.0, 1.1, 2.1, 2.75);
        let found = doorways(&gap_with(vec![lintel]));
        assert_eq!(found.len(), 1, "a doorway under its lintel");
        assert!((found[0].head - 2.1).abs() < 1e-9);
        for from in [2.75, 5.5] {
            let above = wall(0.0, 5.1, from, from + 2.75);
            assert!(
                doorways(&gap_with(vec![above])).is_empty(),
                "a gap open to its deckhead is a passage, whatever stands in line over the deck"
            );
        }
    }

    /// Forty-five of the Titanic's frames stood about a wall, some with a leaf (ADR 0412).
    #[test]
    fn a_gap_a_third_wall_fills_is_no_doorway_and_one_it_fills_in_part_is() {
        let behind = |from: f64, long: f64| {
            let mut third = wall(from, long, 0.0, 2.75);
            third.area.position.y += third.area.size.y * 0.5;
            gap_with(vec![wall(2.0, 1.1, 2.1, 2.75), third])
        };
        assert!(doorways(&behind(1.5, 2.1)).is_empty(), "plain wall");
        assert_eq!(doorways(&behind(1.0, 1.0)).len(), 1, "a wall beside it");
    }

    /// The gap's doorway (x 2.0 to 3.1) with a side wall so far past its To jamb, into +z.
    fn beside_a_side_wall(gap: f64) -> (ShipLayout, Doorway) {
        let mut layout = gap_with(vec![wall(2.0, 1.1, 2.1, 2.75)]);
        layout.blockers.push(ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(3.1 + gap, 0.06, 0.06, 2.5),
            bottom: 0.0,
            top: 2.75,
            ..ShipBlocker::default()
        });
        let doorway = doorways(&layout).remove(0);
        (layout, doorway)
    }

    #[test]
    fn a_leaf_leans_on_a_side_wall_past_the_reach_of_a_square_one() {
        let (layout, doorway) = beside_a_side_wall(0.45);
        let standing = Standing::new(&layout);
        let (lies, past) = leant(&standing, &doorway, 1, false).expect("a leaf leant");
        let reach = doorway.width() * (past as f64).cos();
        assert!(
            (doorway.width() * (past as f64).sin() - (0.45 - LEAN_REST)).abs() < 1e-6,
            "its edge rests on the side wall"
        );
        assert!((lies.position.x - 3.085).abs() < 1e-6 && (lies.end().x - 3.535).abs() < 1e-6);
        assert!((lies.end().y - (0.06 + reach + 0.1)).abs() < 1e-6);
        assert!(
            leant(&standing, &doorway, 1, true).is_none(),
            "no side wall by its From jamb"
        );
    }

    #[test]
    fn no_leaf_leans_where_a_square_one_stands_or_a_body_could_come_behind_it() {
        for gap in [0.2, 0.58, 0.9] {
            let (layout, doorway) = beside_a_side_wall(gap);
            let standing = Standing::new(&layout);
            assert!(
                leant(&standing, &doorway, 1, false).is_none(),
                "a side wall {gap} m off"
            );
        }
    }

    #[test]
    fn a_leaf_swings_off_its_wall_no_further_than_it_may() {
        let (hinge, edge) = leaf();
        assert!(
            (hinge.axis.y.abs() - 1.0).abs() < 1e-5,
            "upright in her frame"
        );
        assert_eq!(hinge.low, 0.0, "it lies against its wall as set down");
        assert!(hinge.high > 0.1 && hinge.high < 0.5, "{}", hinge.high);
        let farthest = hinge.turned(hinge.high).transform_point3(edge);
        assert!(
            (off_wall(farthest) - SWING_OFF).abs() < 1e-3,
            "its far edge at the most SWING_OFF off: {}",
            off_wall(farthest)
        );
        assert!(off_wall(edge) < off_wall(farthest));
    }

    #[test]
    fn a_list_toward_the_room_swings_it_out_and_one_toward_the_wall_holds_it_there() {
        let (hinge, _) = leaf();
        let listed = |toward_room: f32| {
            let turn = glam::Quat::from_rotation_x(toward_room.to_radians());
            turn.inverse() * GVec3::NEG_Y * crate::maths::GRAVITY
        };
        assert!(listed(6.0).z > 0.0, "downhill toward the room");
        let mut swing = Swing::default();
        for _ in 0..(5.0 / STEP) as i32 {
            swing.step(&hinge, |_| listed(6.0));
        }
        assert_eq!(swing.angle, hinge.high, "out against its stop");
        for _ in 0..(5.0 / STEP) as i32 {
            swing.step(&hinge, |_| listed(-6.0));
        }
        assert_eq!(swing.angle, 0.0, "back against its wall");
        assert!(swing.still());
    }
}
