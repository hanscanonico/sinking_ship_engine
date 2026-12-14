//! Her door frames and open leaves; no leaf stands where a body's centre can come.

use crate::axes;
use crate::fittings::{stand, stand_scaled, Coats, Fittings};
use crate::hinge_swing::{self, Hinge};
use crate::paint::Finish;
use crate::plan_grid::PlanGrid;
use crate::room_kind::RoomKind;
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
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

/// Furthest a side wall's face may stand back from the jamb for a leaf to rest on it.
const SIDE_GAP: f64 = SWING_OFF;

/// Wall a leaf folded back takes past its own width.
const FOLD_ROOM: f64 = 0.08;

/// A pair's narrowest leaf.
const NARROW_LEAF: f64 = 0.4;

/// A window's middle kept this far off a leaf.
const WINDOW_CLEAR: f64 = 0.35;

/// Past where port_fittings sees a window's face as behind a leaf, its wall REACH off its middle.
const WINDOW_WIDE: f64 = crate::port_fittings::REACH + WALL_THICK + 0.3;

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
            if !floored(layout, Vec2::new(centre.x, centre.z), doorway.sill) {
                continue;
            }

            // A gap open to the deckhead is a passage; a wall in line on a deck above is no head.
            let jambs_top = first.top.max(second.top);
            let mut head = f64::INFINITY;
            for &(_, over) in &fellows {
                if same_line(first, over, along_x)
                    && over.bottom >= doorway.sill + LOWEST
                    && over.bottom <= jambs_top + NEAR
                    && start(over, along_x) < to - NEAR
                    && end(over, along_x) > from + NEAR
                {
                    head = head.min(over.bottom);
                }
            }
            doorway.head = head;
            if head.is_infinite() || head - doorway.sill < LOWEST {
                continue;
            }
            doorway.kind = kind_of(layout, cells.as_ref(), &doorway);
            found.push(doorway);
        }
    }
    found
}

/// How far a leaf stands open: folded back flat on its own wall, or square to it on a side wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Open {
    #[default]
    Back,
    Square,
    /// Two leaves sharing the doorway, each folded back from its own jamb.
    Pair,
}

impl Open {
    fn angle(self) -> f32 {
        match self {
            Open::Back | Open::Pair => OPEN_DEG.to_radians(),
            Open::Square => std::f32::consts::FRAC_PI_2,
        }
    }

    /// Between the leaf and the wall it rests on.
    fn off_wall(self) -> f32 {
        match self {
            Open::Back | Open::Pair => std::f32::consts::PI - OPEN_DEG.to_radians(),
            Open::Square => 0.0,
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
    pub leaves: Vec<Rect2>,
    pub leaves_at: Vec<f64>,
}

/// None where the kit has no frames.
pub fn lay(fittings: &Fittings) -> Option<Laid> {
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
    Some(laid)
}

pub fn dress(fittings: &mut Fittings) {
    let Some(laid) = lay(fittings) else {
        return;
    };
    for (leaf, &at) in laid.leaves.iter().zip(&laid.leaves_at) {
        fittings.add_leaf(*leaf, at);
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
            set_leaves(fittings, doorway, door, side, at_from, laid.open[at]);
        }
    }
}

/// The rest of the leaf back in the wall (DoorLeaves.Leaf's box is what shows); ship space.
pub fn slide(door: &ShipOpening, shut: f64) -> glam::Mat4 {
    let axis = door.facing();
    let along = if axis == 0 { 2 } else { 0 };
    let mut lead = door.centre;
    lead = lead.with(
        along,
        door.centre[along] - door.size[along] * 0.5 + door.size[along] * shut,
    );
    lead = lead.with(1, door.centre.y - door.size.y * 0.5);
    let runs = axes::point(Vec3::new(0.0, 0.0, 0.0).with(along, 1.0));
    // Unity's LookRotation(Cross(up, runs), up): the leaf's back (+z) that way.
    let outward = -crate::fittings::cross(GVec3::Y, runs);
    let across = GVec3::Y.cross(outward);
    stand_scaled(
        axes::point(lead),
        across,
        outward,
        GVec3::Y,
        GVec3::new(
            door.size[along] as f32 / WIDE,
            1.0,
            door.size.y as f32 / HIGH,
        ),
    )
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
            let free = |leaf: &Rect2| {
                let (taken, taken_at) = (&laid.leaves, &laid.leaves_at);
                clear(
                    layout,
                    standing,
                    *leaf,
                    doorway.sill,
                    taken,
                    taken_at,
                    windows,
                )
            };
            if !lies.iter().all(free) {
                continue;
            }
            laid.leaves_at.extend(lies.iter().map(|_| doorway.sill));
            laid.leaves.extend(lies);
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
        let at = doorway.point((doorway.from + doorway.to) * 0.5, across, doorway.sill);
        let mut rooms = layout.rooms.iter();
        rooms
            .position(|room| {
                (room.floor_height - doorway.sill).abs() < 0.05
                    && room.area.has_point(Vec2::new(at.x, at.z))
            })
            .is_some_and(|room| {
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

/// Where a leaf, or a pair's two, would lie open; None where it has no wall to rest on.
fn lies_of(
    standing: &Standing,
    doorway: &Doorway,
    side: i32,
    at_from: bool,
    open: Open,
) -> Option<Vec<Rect2>> {
    let wood = doorway.kind == Kind::Wood;
    let off = if wood { 0.1 } else { LEAF_OFF };
    let face = if side == 0 { doorway.low } else { doorway.high };
    let away = if side == 0 { -1.0 } else { 1.0 };
    let flat = (face + away * 0.015, face + away * off);
    let width = doorway.width();
    match open {
        Open::Back => Some(vec![folded_back(doorway, flat, at_from, width)?]),
        Open::Pair if at_from => {
            let first = split(doorway)?;
            Some(vec![
                folded_back(doorway, flat, true, first)?,
                folded_back(doorway, flat, false, width - first)?,
            ])
        }
        Open::Pair => None,
        Open::Square if wood => {
            let jamb = if at_from { doorway.from } else { doorway.to };
            let into = if at_from { 1.0 } else { -1.0 };
            let reach = face + away * (width + 0.1);
            if !side_wall(standing, doorway, jamb, into, (face, reach)) {
                return None;
            }
            Some(vec![span(
                doorway,
                (jamb + into * 0.015, jamb + into * off),
                (flat.0, reach),
            )])
        }
        // A steel leaf's pin stands aside in its frame, where a side wall would be.
        Open::Square => None,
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

/// An upright face off the jamb's far side, along all of `across`, for a leaf to rest on.
fn side_wall(
    standing: &Standing,
    doorway: &Doorway,
    jamb: f64,
    into: f64,
    across: (f64, f64),
) -> bool {
    let (low, high) = (across.0.min(across.1), across.0.max(across.1));
    let a = doorway.point(jamb - into * SIDE_GAP, low, 0.0);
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
            if (face - jamb) * into > NEAR || (jamb - face) * into > SIDE_GAP {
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
    open: Open,
) {
    let width = doorway.width();
    if open == Open::Pair {
        let first = split(doorway).expect("a pair laid where it splits");
        for (at_from, wide) in [(true, first), (false, width - first)] {
            set_leaf(fittings, doorway, door, (side, at_from), wide, Open::Back);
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
    open: Open,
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
    let swung = open.angle();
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
    open: Open,
) -> Hinge {
    let swung = open.angle();
    let across = along * swung.cos() + outward * swung.sin();
    let off_wall = along * swung.sin() - outward * swung.cos();
    let axis = across.cross(off_wall).normalize();
    let pin_out = if wood { WOOD_PIN_OUT } else { PIN_OUT };
    let gap = if open == Open::Square { SIDE_GAP } else { 0.0 };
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
    taken: &[Rect2],
    taken_at: &[f64],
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
    for index in 0..taken.len() {
        if (taken_at[index] - sill).abs() < 2.0 && taken[index].intersects(lies, false) {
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
    for side in [doorway.low - 0.3, doorway.high + 0.3] {
        let cell = cells.cell_at(doorway.point(middle, side, doorway.sill + 1.0));
        if cell == CellMap::NONE || structure.cells[cell as usize].kind != CellKind::Accommodation {
            return Kind::Steel;
        }
    }
    Kind::Wood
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
        let hinge = hinge(pin, GVec3::X, GVec3::Z, 0.8, true, Open::Back);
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
        let above = wall(0.0, 5.1, 5.5, 8.25);
        assert!(
            doorways(&gap_with(vec![above])).is_empty(),
            "a gap open to its deckhead is a passage, whatever stands in line over the deck"
        );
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
