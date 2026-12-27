//! A 1912 deckhouse's dressing beyond its trim (ADR 0043), clear of what her data stands there.

use crate::axes;
use crate::boat_fittings;
use crate::deck_fittings;
use crate::deck_light_places;
use crate::door_fittings;
use crate::fittings::{facing, stand, stand_scaled, way, Coats, Fittings, Kit};
use crate::house_trim::{self, Face, PortLights};
use crate::maths::fnv1a;
use crate::paint::Finish;
use crate::port_fittings;
use crate::rails;
use crate::room_sides;
use crate::vent_fittings;
use crate::wall_dresser::BUCKETS_HALF;
use glam::{Vec2 as GVec2, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;

pub const LEAF: &str = "wood_leaf";
pub(crate) const FRAME_BAR: &str = "wood_frame_bar";
pub(crate) const FRAME_BLOCK: &str = "wood_frame_block";
pub(crate) const SILL: &str = "wood_sill";
pub const LAMP: &str = crate::lamp_fittings::CAGED;
pub const BUCKETS: &str = crate::machinery_fittings::BUCKETS;
const PARTS: [&str; 12] = [
    port_fittings::OUTER,
    port_fittings::WINDOW,
    LEAF,
    FRAME_BAR,
    FRAME_BLOCK,
    SILL,
    LAMP,
    BUCKETS,
    deck_fittings::BENCH,
    deck_fittings::SKYLIGHT_BAY,
    deck_fittings::SKYLIGHT_END,
    vent_fittings::MUSHROOM,
];

/// DOOR_SHIFT: how far either way a door may move to find a clear place.
pub const DOOR_WIDE: f64 = 0.85;
pub(crate) const DOOR_HIGH: f64 = 2.0;
pub(crate) const DOOR_WALL: f64 = 2.25;
pub(crate) const DOOR_END: f64 = 2.4;
pub(crate) const DOOR_PITCH: f64 = 9.0;
pub(crate) const DOOR_SHIFT: f64 = 1.1;

/// The wooden leaf is modelled behind its hinge's plane, as it lies in a doorway.
pub(crate) const LEAF_BACK: f32 = 0.055;

pub(crate) const WINDOW_DOOR_GAP: f64 = 0.3;

/// In front of the pane's glass, behind its frame; each window's drop by a hash of its place.
pub(crate) const BLIND_OUT: f32 = 0.0075;
pub(crate) const BLIND_LEAST: f32 = 0.2;
pub(crate) const BLIND_MOST: f32 = 0.65;

/// The window frame's Dark mesh.
pub(crate) const GLASS_WIDE: f32 = 0.55;
pub(crate) const GLASS_HIGH: f32 = 0.6;

pub(crate) const LAMP_UP: f64 = 2.2;
pub(crate) const LAMP_UNDER_TOP: f64 = 0.3;
pub(crate) const LAMP_LOWEST: f64 = 1.95;
pub(crate) const LAMP_PITCH: f64 = 5.0;
pub(crate) const LAMP_FACE: f64 = 2.0;
/// From a lamp to the middle of a window as high as it, and how one is moved for that.
const LAMP_ASIDE: f64 = port_fittings::HALL_REACH.half + 0.09;
const LAMP_STEP: f64 = 0.05;
const LAMP_STEPS: usize = 16;

/// CLEAR_WAY: kept before a bench for a body to pass (its radius is 0.4).
pub(crate) const BENCH_LONG: f64 = 1.8;
pub const BENCH_DEEP: f64 = 0.55;
pub(crate) const BENCH_FACE: f64 = 4.0;
pub(crate) const BENCH_PITCH: f64 = 6.0;
pub(crate) const BENCH_END: f64 = 1.2;
pub const CLEAR_WAY: f64 = 0.9;

/// The rack's half length is `wall_dresser::BUCKETS_HALF`.
pub(crate) const BUCKETS_FACE: f64 = 5.0;
pub(crate) const BUCKETS_ASIDE: f64 = 1.4;
pub(crate) const BUCKETS_TOP: f64 = 1.35;

/// How far before a face nothing may stand.
pub const WINDOW_BEFORE: f64 = 0.8;
pub const DOOR_BEFORE: f64 = 1.0;
pub(crate) const LAMP_BEFORE: f64 = 0.35;
pub(crate) const BUCKETS_BEFORE: f64 = 0.45;

/// Round ports on a casing's face too low for a window (WINDOW_WALL); the kit's at their size.
pub(crate) const PORT_WALL: f64 = 1.1;
pub(crate) const PORT_UNDER_TOP: f64 = 0.45;
pub(crate) const PORT_PITCH: f64 = 1.4;
pub(crate) const PORT_END: f64 = 0.6;
pub(crate) const PORT_HALF: f64 = 0.21;

/// How high a raised roof round her wall may lie and still be the deck before its face.
pub(crate) const RAISED_MOST: f64 = 1.5;

pub(crate) const FACE_END: f64 = 0.4;

/// A rail along the wall and the turn its ends are made fast by (tools/models/boatdeck.py).
pub const RAIL: &str = "storm_rail";
pub const RAIL_TURN: &str = "storm_rail_end";
pub const RAIL_BAY: f64 = 1.2;
pub const RAIL_UP: f64 = 0.92;
/// What of the wall it and its brackets take, over the floor; and how far out of it.
const RAIL_RISE: [f64; 2] = [0.82, 0.96];
pub const RAIL_OUT: f64 = 0.11;
/// Its turn's length, and how far that keeps from a corner or a door.
const RAIL_END: f64 = 0.1;
const RAIL_GAP: f64 = 0.15;
const RAIL_STEP: f64 = 0.1;

pub(crate) const ROOF_NARROWEST: f64 = 1.8;
pub const ROOF_EDGE: f64 = 0.35;
pub(crate) const ROOF_CLEAR: f64 = 0.3;

/// Bays of the kit's, 1 m each.
pub(crate) const SKYLIGHT_BAYS: usize = 2;
pub(crate) const SKYLIGHT_PITCH: f64 = 7.0;

/// Tried in turn where something stands where a skylight is wanted.
pub(crate) const SKYLIGHT_SHIFTS: [f64; 7] = [0.0, 1.5, -1.5, 3.0, -3.0, 4.5, -4.5];

/// Cowls at the ends of a roof COWL_ROOF long, mouths to her bow; mushrooms at the corners.
pub(crate) const COWL_ROOF: f64 = 5.0;
pub(crate) const COWL_SCALE: f32 = 0.6;
pub(crate) const MUSHROOM_HALF: f64 = 0.37;

/// Each piece by where along the face it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dressing {
    pub doors: Vec<f64>,
    pub windows: Vec<f64>,
    pub lamps: Vec<f64>,
    pub benches: Vec<f64>,
    pub buckets: Vec<f64>,
    pub ports: Vec<f64>,
    /// Each run by where it starts and its bays.
    pub rails: Vec<(f64, usize)>,
    /// Her deck the wall stands on, or a raised roof's round a casing standing up through it.
    pub floor: f64,
    /// Over the floor.
    pub lamp_up: f64,
    pub port_up: f64,
}

/// Not a boat (BoatFittings draws it), nor a named piece of her gear (a crane's house).
pub fn dressed(layout: &ShipLayout, wall: &ShipBlocker) -> bool {
    wall.name.is_empty() && !boat_fittings::is_boat(layout, wall)
}

/// A casing's face gets doors, windows and buckets too; a house's with a room has her data's.
pub fn dressing(
    layout: &ShipLayout,
    face: &Face,
    lights: &[f64],
    indoors: &dyn Fn(GVec3) -> bool,
    leaves: &[(Rect2, f64)],
) -> Dressing {
    if !dressed(layout, &face.wall) {
        return Dressing::default();
    }
    Before::of(layout, face, indoors, leaves).map_or_else(Dressing::default, |before| {
        dressing_on(layout, &before, lights)
    })
}

pub(crate) fn dressing_on(layout: &ShipLayout, before: &Before, lights: &[f64]) -> Dressing {
    let mut dressing = Dressing::default();
    let face = before.face;
    dressing.floor = before.floor;
    let high = face.wall.top - before.floor;
    let length = face.to - face.from;
    let middle = (face.from + face.to) * 0.5;
    let mut taken: Vec<(f64, f64)> = lights
        .iter()
        .map(|&at| {
            (
                at - port_fittings::WIDE as f64 * 0.5,
                at + port_fittings::WIDE as f64 * 0.5,
            )
        })
        .collect();
    if !face.room && high >= DOOR_WALL {
        dressing.doors = doors_on(before, &mut taken);

        // Fire buckets beside an end's door.
        if !face.along_x && length >= BUCKETS_FACE {
            for aside in [BUCKETS_ASIDE, -BUCKETS_ASIDE] {
                let at = middle + aside;
                let (from, to) = (at - BUCKETS_HALF, at + BUCKETS_HALF);
                if fits(face, &taken, from, to)
                    && before.clear(from, to, 0.0, BUCKETS_TOP, BUCKETS_BEFORE)
                {
                    dressing.buckets.push(at);
                    taken.push((from - 0.1, to + 0.1));
                    break;
                }
            }
        }

        // Windows, at house_trim's pitch, where nothing stands before them.
        if high >= house_trim::WINDOW_WALL {
            let half = port_fittings::WIDE as f64 * 0.5;
            let top = house_trim::WINDOW_UP + port_fittings::HIGH as f64 * 0.5;
            for at in pitched(face, house_trim::WINDOW_END, house_trim::WINDOW_PITCH) {
                if free(&taken, at - half, at + half)
                    && before.clear(at - half - 0.05, at + half + 0.05, 0.0, top, WINDOW_BEFORE)
                {
                    dressing.windows.push(at);
                }
            }
            taken.extend(dressing.windows.iter().map(|&at| (at - half, at + half)));
        }
    }

    // A casing standing up through a raised roof: too low for windows.
    if !face.room && (PORT_WALL..house_trim::WINDOW_WALL).contains(&high) {
        let port_up = high - PORT_UNDER_TOP;
        dressing.port_up = port_up;
        for at in pitched(face, PORT_END, PORT_PITCH) {
            let (from, to) = (at - PORT_HALF, at + PORT_HALF);
            if free(&taken, from, to)
                && before.clear(
                    from - 0.05,
                    to + 0.05,
                    0.0,
                    port_up + PORT_HALF,
                    WINDOW_BEFORE,
                )
            {
                dressing.ports.push(at);
            }
        }
    }

    // A lamp every LAMP_PITCH, over a head's height: over a door or a window as it comes.
    let looks = crate::ship_looks::of(&layout.resource_name);
    let lamp_up = LAMP_UP.min(high - LAMP_UNDER_TOP);
    dressing.lamp_up = lamp_up;
    if lamp_up >= LAMP_LOWEST && length >= LAMP_FACE {
        dressing.lamps = lamps_on(before, lights, lamp_up, looks.white_houses);
    }

    if looks.white_houses && face.along_x && high >= house_trim::WINDOW_WALL {
        let half = DOOR_WIDE * 0.5 + 0.1;
        let doors: Vec<(f64, f64)> = (dressing.doors.iter())
            .map(|&at| (at - half, at + half))
            .collect();
        let [low, high] = RAIL_RISE;
        dressing.rails = runs(face, |from, to| {
            free(&doors, from, to) && before.clear(from, to, low, high, RAIL_OUT)
        });
    }

    if looks.benches && face.along_x && length >= BENCH_FACE {
        dressing.benches = benches_on(before, &dressing.doors);
    }
    dressing
}

fn free(taken: &[(f64, f64)], from: f64, to: f64) -> bool {
    taken.iter().all(|&(a, b)| b <= from || a >= to)
}

fn fits(face: &Face, taken: &[(f64, f64)], from: f64, to: f64) -> bool {
    from > face.from + FACE_END && to < face.to - FACE_END && free(taken, from, to)
}

/// An end's in its middle, a long side's every DOOR_PITCH.
fn doors_on(before: &Before, taken: &mut Vec<(f64, f64)>) -> Vec<f64> {
    let face = before.face;
    let length = face.to - face.from;
    let middle = (face.from + face.to) * 0.5;
    let mut doors = Vec::new();
    let wanted: Vec<f64> = if !face.along_x {
        if length >= DOOR_END {
            vec![middle]
        } else {
            Vec::new()
        }
    } else {
        let count = (length / DOOR_PITCH).floor() as usize;
        (0..count)
            .map(|index| face.from + length * (index as f64 + 0.5) / count as f64)
            .collect()
    };
    for at in wanted {
        for shift in [0.0, DOOR_SHIFT, -DOOR_SHIFT] {
            let at = at + shift;
            let (from, to) = (at - DOOR_WIDE * 0.5 - 0.1, at + DOOR_WIDE * 0.5 + 0.1);
            if fits(face, taken, from, to)
                && before.clear(from, to, 0.0, DOOR_HIGH + 0.1, DOOR_BEFORE)
            {
                doors.push(at);
                taken.push((from - WINDOW_DOOR_GAP, to + WINDOW_DOOR_GAP));
                break;
            }
        }
    }
    doors
}

fn lamps_on(before: &Before, lights: &[f64], lamp_up: f64, white: bool) -> Vec<f64> {
    let face = before.face;
    let length = face.to - face.from;
    let mut lamps = Vec::new();
    let count = ((length / LAMP_PITCH).round() as usize).max(1);
    for index in 0..count {
        let wanted = face.from + length * (index as f64 + 0.5) / count as f64;
        let at = if white {
            between(lights, wanted)
        } else {
            wanted
        };
        if before.clear(
            at - 0.12,
            at + 0.12,
            lamp_up - 0.15,
            lamp_up + 0.15,
            LAMP_BEFORE,
        ) {
            lamps.push(at);
        }
    }
    lamps
}

/// Clear of its doors and leaves, under its windows as they come.
fn benches_on(before: &Before, doors: &[f64]) -> Vec<f64> {
    let face = before.face;
    let mut benches = Vec::new();
    let ways: Vec<(f64, f64)> = doors
        .iter()
        .map(|&at| (at - DOOR_WIDE * 0.5 - 0.5, at + DOOR_WIDE * 0.5 + 0.5))
        .collect();
    for at in pitched(face, BENCH_END, BENCH_PITCH) {
        let (from, to) = (at - BENCH_LONG * 0.5 - 0.05, at + BENCH_LONG * 0.5 + 0.05);
        if free(&ways, from, to) && before.clear(from, to, 0.0, 1.0, BENCH_DEEP + CLEAR_WAY) {
            benches.push(at);
        }
    }
    benches
}

/// The place nearest `wanted` where a lamp clears her tallest windows, or that itself.
fn between(lights: &[f64], wanted: f64) -> f64 {
    let steps = 0..=LAMP_STEPS;
    let shifts = steps.flat_map(|step| [1.0, -1.0].map(|way| way * step as f64 * LAMP_STEP));
    let clear = |at: &f64| lights.iter().all(|light| (light - at).abs() >= LAMP_ASIDE);
    let mut places = shifts.map(|shift| wanted + shift);
    places.find(clear).unwrap_or(wanted)
}

/// Whole bays of rail in the middle of each stretch of the wall that is clear.
fn runs(face: &Face, clear: impl Fn(f64, f64) -> bool) -> Vec<(f64, usize)> {
    let low = face.from + RAIL_GAP;
    let steps = ((face.to - RAIL_GAP - low) / RAIL_STEP).floor().max(0.0) as usize;
    let place = |step: usize| low + step as f64 * RAIL_STEP;
    let mut runs = Vec::new();
    let mut from = 0;
    for step in 0..=steps {
        if step < steps && clear(place(step), place(step + 1)) {
            continue;
        }
        let bays = ((place(step) - place(from) - 2.0 * RAIL_END) / RAIL_BAY).floor();
        if step > from && bays >= 1.0 {
            let start = (place(from) + place(step) - bays * RAIL_BAY) * 0.5;
            runs.push((start, bays as usize));
        }
        from = step + 1;
    }
    runs
}

/// As many as fit at `pitch`, their row in the middle, none nearer than `end` to an end.
fn pitched(face: &Face, end: f64, pitch: f64) -> Vec<f64> {
    let room = face.to - face.from - 2.0 * end;
    if room < 0.0 {
        return Vec::new();
    }
    let count = (room / pitch).floor() as usize + 1;
    let first = (face.from + face.to) * 0.5 - (count - 1) as f64 * pitch * 0.5;
    (0..count)
        .map(|index| first + index as f64 * pitch)
        .collect()
}

/// What stands before a face, out to REACH.
pub(crate) struct Before<'a> {
    face: &'a Face,
    pub floor: f64,
    /// All but its own wall.
    solids: Vec<(Rect2, f64, f64)>,
    /// Plan, lowest, highest.
    ramps: Vec<(Rect2, f64, f64)>,
    rails: Vec<(Vec2, Vec2)>,
    decks: Vec<Rect2>,
    /// Along it from, to; low, high.
    openings: Vec<[f64; 4]>,
    leaves: Vec<Rect2>,
    indoors: &'a dyn Fn(GVec3) -> bool,
}

const REACH: f64 = BENCH_DEEP + CLEAR_WAY + 0.1;

impl<'a> Before<'a> {
    pub fn of(
        layout: &'a ShipLayout,
        face: &'a Face,
        indoors: &'a dyn Fn(GVec3) -> bool,
        leaves: &[(Rect2, f64)],
    ) -> Option<Before<'a>> {
        let foot = face.wall.bottom;
        let near = strip(face, face.from - 0.5, face.to + 0.5, REACH + 0.5);

        // Its wall's deck, or the highest raised roof it stands up through.
        let middle = (face.from + face.to) * 0.5;
        let out = face.plane + face.side as f64 * 0.3;
        let point = if face.along_x {
            Vec2::new(middle, out)
        } else {
            Vec2::new(out, middle)
        };
        let floor = layout
            .platforms
            .iter()
            .filter(|p| {
                p.height > foot - 0.05
                    && p.height < foot + RAISED_MOST
                    && p.area.grow(0.01).has_point(point)
            })
            .map(|p| p.height)
            .fold(f64::NAN, f64::max);
        if floor.is_nan() {
            return None;
        }
        let solids = layout
            .blockers
            .iter()
            .filter(|b| {
                !(b.area == face.wall.area
                    && b.bottom == face.wall.bottom
                    && b.top == face.wall.top)
            })
            .map(|b| (crate::room_walls::plan_of(b), b.bottom, b.top))
            .filter(|(area, _, top)| *top > floor + 0.02 && area.intersects(near, false))
            .collect();
        let ramps = layout
            .ramps
            .iter()
            .map(|r| {
                (
                    r.area,
                    r.start_height.min(r.end_height),
                    r.start_height.max(r.end_height),
                )
            })
            .filter(|(area, _, high)| *high > floor - 0.5 && area.intersects(near, false))
            .collect();
        let rails = room_sides::rails_on(layout, floor)
            .filter(|&(a, b)| near.intersects(Rect2::from_xywh(a.x, a.y, 0.0, 0.0).expand(b), true))
            .collect();
        let decks = room_sides::decks_on(layout, floor, near);
        let mut openings = Vec::new();
        if let Some(structure) = &layout.structure {
            let across = if face.along_x { 2 } else { 0 };
            for opening in &structure.openings {
                if opening.facing() != across {
                    continue;
                }
                let (plane, at, wide) = if face.along_x {
                    (opening.centre.z, opening.centre.x, opening.size.x)
                } else {
                    (opening.centre.x, opening.centre.z, opening.size.z)
                };
                if (plane - face.plane).abs() > house_trim::PORT_REACH {
                    continue;
                }
                let low = opening.centre.y - opening.size.y * 0.5 - floor;
                let high = opening.centre.y + opening.size.y * 0.5 - floor;
                if high < 0.0 || low > face.wall.top - floor {
                    continue;
                }
                openings.push([at - wide * 0.5, at + wide * 0.5, low, high]);
            }
        }
        let leaves = leaves
            .iter()
            .filter(|(leaf, at)| (at - floor).abs() < 0.3 && leaf.intersects(near, false))
            .map(|(leaf, _)| *leaf)
            .collect();
        Some(Before {
            face,
            floor,
            solids,
            ramps,
            rails,
            decks,
            openings,
            leaves,
            indoors,
        })
    }

    /// Deck under it all, open air before it, nothing of hers within `deep` in its way.
    pub fn clear(&self, from: f64, to: f64, low: f64, high: f64, deep: f64) -> bool {
        let face = self.face;
        let ahead = strip(face, from, to, deep);
        let (bottom, top) = (self.floor + low, self.floor + high);
        let under = |along: f64, out: f64| {
            let point = if face.along_x {
                Vec2::new(along, face.plane + face.side as f64 * out)
            } else {
                Vec2::new(face.plane + face.side as f64 * out, along)
            };
            self.decks
                .iter()
                .any(|deck| deck.grow(0.01).has_point(point))
        };
        let out = deep.max(0.3);
        let middle = (from + to) * 0.5;
        if ![from, middle, to]
            .iter()
            .all(|&along| under(along, 0.1) && under(along, out - 0.05))
        {
            return false;
        }
        let probe = if face.along_x {
            axes::point_of(
                middle,
                self.floor + 1.0,
                face.plane + face.side as f64 * 0.3,
            )
        } else {
            axes::point_of(
                face.plane + face.side as f64 * 0.3,
                self.floor + 1.0,
                middle,
            )
        };
        if (self.indoors)(probe) {
            return false;
        }
        let solid = self
            .solids
            .iter()
            .any(|&(area, b, t)| b < top && t > bottom + 0.02 && area.intersects(ahead, false));
        let stair = self
            .ramps
            .iter()
            .any(|&(area, b, t)| b < top && t > bottom - 0.5 && area.intersects(ahead, false));
        let rail = self.rails.iter().any(|&(a, b)| crosses(ahead, a, b));
        let leaf = self.leaves.iter().any(|leaf| leaf.intersects(ahead, false));
        let opening = self
            .openings
            .iter()
            .any(|&[a, b, l, h]| b > from - 0.1 && a < to + 0.1 && h > low && l < high);
        !(solid || stair || rail || leaf || opening)
    }
}

fn strip(face: &Face, from: f64, to: f64, deep: f64) -> Rect2 {
    let near = face.plane;
    let far = face.plane + face.side as f64 * deep;
    let (low, high) = (near.min(far), near.max(far));
    if face.along_x {
        Rect2::from_xywh(from, low, to - from, high - low)
    } else {
        Rect2::from_xywh(low, from, high - low, to - from)
    }
}

/// Sampled, finely enough for a rail or a ladder against a piece's plan.
pub(crate) fn crosses(area: Rect2, a: Vec2, b: Vec2) -> bool {
    let steps = ((a.distance_to(b) / 0.1).ceil() as usize).max(1);
    (0..=steps).any(|step| area.has_point(a.lerp(b, step as f64 / steps as f64)))
}

/// In her plan.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoofDressing {
    pub top: f64,
    pub along: Vec2,
    pub skylights: Vec<Vec2>,
    pub cowls: Vec<Vec2>,
    pub mushrooms: Vec<Vec2>,
}

/// For `house_trim::is_roof`'s roofs.
pub fn roof(
    layout: &ShipLayout,
    wall: &ShipBlocker,
    indoors: &dyn Fn(GVec3) -> bool,
) -> Option<RoofDressing> {
    if !dressed(layout, wall) || !house_trim::is_roof(layout, wall, indoors) {
        return None;
    }
    let area = wall.area;
    if area.size.x.min(area.size.y) < ROOF_NARROWEST {
        return None;
    }
    let top = wall.top + house_trim::ROOF_THICK as f64;
    let on: Vec<Rect2> = layout
        .blockers
        .iter()
        .filter(|b| !std::ptr::eq(*b, wall) && b.top > top && b.bottom < top + 2.0)
        // They run along ROOF_EDGE's margin.
        .filter(|b| !rails::on_a_roof(b))
        .map(crate::room_walls::plan_of)
        .filter(|p| p.intersects(area, false))
        .map(|p| p.grow(ROOF_CLEAR))
        .collect();
    let inside = area.grow(-ROOF_EDGE);
    let mut taken: Vec<Rect2> = Vec::new();
    let mut clear = |piece: Rect2| {
        let free =
            inside.encloses(piece) && on.iter().chain(&taken).all(|o| !o.intersects(piece, false));
        if free {
            taken.push(piece.grow(ROOF_CLEAR));
        }
        free
    };
    let along_x = area.size.x >= area.size.y;
    let along = Vec2::axis(along_x);
    let across = Vec2::new(along.y, along.x);
    let (long, wide) = if along_x {
        (area.size.x, area.size.y)
    } else {
        (area.size.y, area.size.x)
    };
    let middle = area.get_center();
    let square = |at: Vec2, half_long: f64, half_wide: f64| {
        let half = along * half_long + across * half_wide;
        Rect2::from_xywh(at.x - half.x, at.y - half.y, 2.0 * half.x, 2.0 * half.y)
    };
    let mut dressing = RoofDressing {
        top,
        along,
        ..RoofDressing::default()
    };

    // Skylights down its middle, each where wanted or as near as it is clear.
    let sky_long = SKYLIGHT_BAYS as f64 * deck_fittings::SKYLIGHT_BOX.x as f64
        + 2.0 * deck_fittings::END_BOX.x as f64;
    let sky_wide = deck_fittings::SKYLIGHT_BOX.y as f64;
    let ends = MUSHROOM_HALF * 2.0 + 0.2;
    let room = long - 2.0 * ROOF_EDGE - 2.0 * ends;
    if room >= sky_long && wide - 2.0 * ROOF_EDGE >= sky_wide + 0.2 {
        let count = ((room / SKYLIGHT_PITCH).floor() as usize).max(1);
        let reach = (room - sky_long) * 0.5;
        for index in 0..count {
            let wanted = room * ((index as f64 + 0.5) / count as f64 - 0.5);
            for shift in SKYLIGHT_SHIFTS {
                let offset = wanted + shift;
                if offset.abs() > reach + 1e-9 {
                    continue;
                }
                let at = middle + along * offset;
                if clear(square(at, sky_long * 0.5, sky_wide * 0.5)) {
                    dressing.skylights.push(at);
                    break;
                }
            }
        }
    }

    // A mushroom vent at each corner.
    let corner = MUSHROOM_HALF + 0.05;
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = middle
            + along * (a * (long * 0.5 - ROOF_EDGE - corner))
            + across * (b * (wide * 0.5 - ROOF_EDGE - corner));
        if clear(square(at, MUSHROOM_HALF, MUSHROOM_HALF)) {
            dressing.mushrooms.push(at);
        }
    }

    // A cowl at each end of a long roof, between its corners' mushrooms.
    let cowl_half = 0.55 * COWL_SCALE as f64;
    if long >= COWL_ROOF {
        let reach = long * 0.5 - ROOF_EDGE - cowl_half - 0.05;
        for end in [-1.0, 1.0] {
            let at = middle + along * (end * reach);
            if clear(square(at, cowl_half, cowl_half)) {
                dressing.cowls.push(at);
            }
        }
    }
    Some(dressing)
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let Some(indoors) = fittings.indoors() else {
        return;
    };
    let layout = fittings.layout();
    let lights = PortLights::new(layout);
    let leaves = fittings.leaf_floors();
    for (index, wall) in layout.blockers.iter().enumerate() {
        if !dressed(layout, wall) {
            continue;
        }
        for face in house_trim::faces(wall, Some(&*indoors)) {
            let mut lit = house_trim::ports_in(&face, &lights);
            lit.extend(house_trim::windows(&face, &lit, &lights));
            let dressing = dressing(layout, &face, &lit, &*indoors, &leaves);
            set_face(fittings, &face, &dressing, index);
        }
        if let Some(roof) = roof(layout, wall, &*indoors) {
            set_roof(fittings, &roof);
        }
    }
    hang_door_lamps(fittings, layout);
}

/// All but their glass, which the game draws as the cell behind each is lit.
fn hang_door_lamps(fittings: &mut Fittings, layout: &ShipLayout) {
    let Some(structure) = layout.structure.clone() else {
        return;
    };
    for lamp in deck_light_places::over_doors(layout, &CellMap::new(structure)) {
        let (at, out) = (axes::point(lamp.mount), axes::point(lamp.out));
        let bare = Coats::only(Finish::Iron);
        fittings.add_coated(LAMP, facing(at, out, GVec3::Y), false, bare);
    }
}

/// A face as its pieces are set on it.
struct Front<'a> {
    face: &'a Face,
    foot: f64,
    outward: GVec3,
    across: GVec3,
}

impl<'a> Front<'a> {
    fn of(face: &'a Face, foot: f64) -> Self {
        let side = face.side as f32;
        let outward = if face.along_x {
            GVec3::Z * side
        } else {
            GVec3::X * side
        };
        Front {
            face,
            foot,
            outward,
            across: GVec3::Y.cross(outward),
        }
    }

    fn on(&self, along: f64, up: f64) -> GVec3 {
        if self.face.along_x {
            axes::point_of(along, self.foot + up, self.face.plane)
        } else {
            axes::point_of(self.face.plane, self.foot + up, along)
        }
    }

    fn doors(&self, fittings: &mut Fittings, doors: &[f64]) {
        let Front {
            outward, across, ..
        } = *self;
        let proud = port_fittings::PROUD;
        for &at in doors {
            let middle = self.on(at, 0.0);
            let half = across * (DOOR_WIDE as f32 * 0.5);
            let (from, to) = (
                middle - half + outward * proud,
                middle + half + outward * proud,
            );
            door_fittings::wooden(
                fittings,
                [from, to, across, outward, GVec3::Y],
                DOOR_WIDE as f32,
                DOOR_HIGH as f32,
                false,
            );
            let scale = GVec3::new(
                DOOR_WIDE as f32 / door_fittings::WIDE,
                1.0,
                DOOR_HIGH as f32 / door_fittings::HIGH,
            );
            fittings.add(
                LEAF,
                stand_scaled(
                    middle - half + outward * LEAF_BACK,
                    across,
                    outward,
                    GVec3::Y,
                    scale,
                ),
                false,
            );
        }
    }

    fn rails(&self, fittings: &mut Fittings, rails: &[(f64, usize)]) {
        let Front {
            outward, across, ..
        } = *self;
        if fittings.kit().has(RAIL) && fittings.kit().has(RAIL_TURN) {
            for &(start, bays) in rails {
                for bay in 0..bays {
                    let at = self.on(start + (bay as f64 + 0.5) * RAIL_BAY, RAIL_UP);
                    fittings.add(RAIL, stand(at, across, outward, GVec3::Y), false);
                }
                for (at, end) in [(start, -1.0), (start + bays as f64 * RAIL_BAY, 1.0)] {
                    let away = axes::BOW * end;
                    let turn = stand(self.on(at, RAIL_UP), away, outward, GVec3::Y);
                    fittings.add(RAIL_TURN, turn, false);
                }
            }
        }
    }

    /// Of the house numbered `index`.
    fn windows(&self, fittings: &mut Fittings, windows: &[f64], index: usize) {
        let Front {
            outward, across, ..
        } = *self;
        let proud = port_fittings::PROUD;
        let up = house_trim::WINDOW_UP;
        let window = port_fittings::window_parts(fittings)[0];
        for (count, &at) in windows.iter().enumerate() {
            let middle = self.on(at, up) + outward * proud;
            fittings.add_coated(
                window,
                stand(middle, across, outward, GVec3::Y),
                false,
                Coats {
                    glazed: Some(Finish::Curtained),
                    ..Coats::default()
                },
            );
            // Its blind, drawn part way down behind the glass: each window's own.
            let share = fnv1a(&[
                index as u64,
                self.face.side as u64,
                self.face.along_x as u64,
                count as u64,
            ]) as f32
                / u32::MAX as f32;
            let down = GLASS_HIGH * (BLIND_LEAST + (BLIND_MOST - BLIND_LEAST) * share);
            let glass = middle + outward * (BLIND_OUT - proud);
            let half = across * (GLASS_WIDE * 0.5);
            let top = GVec3::Y * (GLASS_HIGH * 0.5);
            let bottom = top - GVec3::Y * down;
            fittings.add_quad(
                [
                    glass - half + top,
                    glass + half + top,
                    glass + half + bottom,
                    glass - half + bottom,
                ],
                [
                    GVec2::new(0.0, 0.0),
                    GVec2::new(GLASS_WIDE, 0.0),
                    GVec2::new(GLASS_WIDE, down),
                    GVec2::new(0.0, down),
                ],
                outward,
                false,
                Finish::Blind,
            );
        }
    }
}

fn set_face(fittings: &mut Fittings, face: &Face, dressing: &Dressing, index: usize) {
    let front = Front::of(face, dressing.floor);
    let Front {
        outward, across, ..
    } = front;
    let on = |along: f64, up: f64| front.on(along, up);
    let proud = port_fittings::PROUD;

    front.doors(fittings, &dressing.doors);
    front.rails(fittings, &dressing.rails);
    front.windows(fittings, &dressing.windows, index);

    for &at in &dressing.ports {
        let middle = on(at, dressing.port_up) + outward * proud;
        let coats = Coats {
            glazed: Some(Finish::Curtained),
            ..port_fittings::rim(fittings, axes::to_sim(middle))
        };
        let place = stand(middle, across, outward, GVec3::Y);
        fittings.add_coated(port_fittings::OUTER, place, false, coats);
    }

    for &at in &dressing.lamps {
        fittings.add_coated(
            LAMP,
            facing(
                on(at, dressing.lamp_up) + outward * proud,
                outward,
                GVec3::Y,
            ),
            false,
            Coats::recoated(&[
                (Finish::Glow, Finish::DeckLamp),
                (Finish::Glass, Finish::DeckLamp),
            ]),
        );
    }

    let bench_out = (BENCH_DEEP * 0.5) as f32 + house_trim::COAMING_PROUD + 0.02;
    for &at in &dressing.benches {
        fittings.add(
            deck_fittings::BENCH,
            stand(on(at, 0.0) + outward * bench_out, across, outward, GVec3::Y),
            false,
        );
    }

    for &at in &dressing.buckets {
        fittings.add(
            BUCKETS,
            stand(on(at, 0.0) + outward * proud, across, outward, GVec3::Y),
            false,
        );
    }
}

/// Skylights as DeckFittings lays them, vents as VentFittings stands them.
fn set_roof(fittings: &mut Fittings, roof: &RoofDressing) {
    let top = roof.top;
    let outward = Vec2::new(roof.along.y, -roof.along.x);
    let along = roof.along;
    let end = deck_fittings::END_BOX.x as f64;
    let bay = deck_fittings::SKYLIGHT_BOX.x as f64;
    let length = SKYLIGHT_BAYS as f64 * bay + 2.0 * end;
    let put = |fittings: &mut Fittings, part: &'static str, at: Vec2| {
        let foot = axes::point_of(at.x, top, at.y);
        let across = Vec2::new(-outward.y, outward.x);
        fittings.add(
            part,
            stand(foot, way(across), way(outward), GVec3::Y),
            false,
        );
    };
    for &middle in &roof.skylights {
        for index in 0..SKYLIGHT_BAYS {
            let offset = -length * 0.5 + end + bay * (index as f64 + 0.5);
            put(
                fittings,
                deck_fittings::SKYLIGHT_BAY,
                middle + along * offset,
            );
        }
        for side in [-1.0, 1.0] {
            put(
                fittings,
                deck_fittings::SKYLIGHT_END,
                middle + along * (side * (length - end) * 0.5),
            );
        }
    }
    let bow = axes::BOW;
    let starboard = axes::STARBOARD;
    for &at in &roof.mushrooms {
        let foot = axes::point_of(at.x, top, at.y);
        fittings.add(
            vent_fittings::MUSHROOM,
            stand(foot, starboard, bow, GVec3::Y),
            false,
        );
    }
    if fittings.kit().has(vent_fittings::COWL) {
        for &at in &roof.cowls {
            let foot = axes::point_of(at.x, top, at.y);
            fittings.add(
                vent_fittings::COWL,
                stand_scaled(foot, starboard, bow, GVec3::Y, GVec3::ONE * COWL_SCALE),
                false,
            );
        }
    }
}
