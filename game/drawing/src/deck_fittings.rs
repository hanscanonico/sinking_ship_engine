//! What stands on her open decks, on every box DeckFurniture says is a piece of it (Unity's
//! `DeckFittings`): the model of its kind (tools/models/deck.py) set down on the box's foot and
//! scaled along each of its axes to the box, so its sides stand where the box's do and its top
//! is the box's (D6) — but a bench's back and arms, which stand over its seat under a step, as
//! the Godot game's. A skylight's box taller than RAISED is a raised skylight: a steel casing
//! in so many bays, painted white as her houses, up to a skylight of its own height on it. A
//! skylight is so many bays along its longer side between its two ends, a seat locker so many
//! bays, so neither is stretched past its look; a hatch's coaming under its tarpaulin is drawn
//! CLEAT_OUT inside its box all round, in bays of its boards along it, its tarpaulin tarred and
//! its coaming painted as her houses (TARRED), and its cleats stand in that margin at their own
//! size, CLEAT_SPAN apart at most, over its battens. A bench and a locker face away from what
//! stands at their backs (DeckFurniture.BackOf). The box is what a body is held off; the model
//! only dresses it.

use crate::deck_furniture::{self, Found, Piece};
use crate::fittings::{stand_scaled, way, Coats, Fittings, Kit};
use crate::paint::Finish;
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;

pub const SKYLIGHT_BAY: &str = "skylight_bay";
pub(crate) const SKYLIGHT_END: &str = "skylight_end";
pub(crate) const LOCKER_BAY: &str = "locker_bay";
pub const BENCH: &str = "deck_bench";
pub const HATCH: &str = "hatch_cover";
pub(crate) const CLEAT: &str = "hatch_cleat";
pub(crate) const POST: &str = "towing_post";
pub(crate) const CASING: &str = "skylight_casing";
const PARTS: [&str; 8] = [
    SKYLIGHT_BAY,
    SKYLIGHT_END,
    LOCKER_BAY,
    BENCH,
    HATCH,
    CLEAT,
    POST,
    CASING,
];

/// The box each part is made to: long (its X), deep (its Y) and high (tools/models/deck.py).
pub const SKYLIGHT_BOX: GVec3 = GVec3::new(1.0, 1.0, 0.6);
pub const END_BOX: GVec3 = GVec3::new(0.06, 1.0, 0.6);
pub const LOCKER_BOX: GVec3 = GVec3::new(0.9, 0.5, 0.45);
pub const BENCH_BOX: GVec3 = GVec3::new(1.8, 0.55, 0.45);
pub const HATCH_BOX: GVec3 = GVec3::new(2.0, 2.0, 0.6);
pub const POST_BOX: GVec3 = GVec3::new(0.6, 0.6, 1.0);
pub const CASING_BOX: GVec3 = GVec3::new(1.0, 1.0, 0.5);

/// A skylight's box taller than this is a raised skylight: a casing up to its skylight,
/// SKYLIGHT_BOX's height under the box's top.
pub(crate) const RAISED: f32 = 0.8;

/// How far a hatch's cleats stand out of its coaming, how far apart they are at most and how
/// far in from its corners.
pub(crate) const CLEAT_OUT: f32 = 0.05;
pub(crate) const CLEAT_SPAN: f32 = 0.8;
pub(crate) const CLEAT_IN: f32 = 0.25;

/// How far a hatch's bay runs on under the next, at a join.
pub(crate) const BAY_LAP: f32 = 0.05;

/// How far under the coaming's top its battens' foot is, on the model's coaming.
pub(crate) const BATTEN_FOOT: f32 = 0.175;

/// A hatch's canvas in tarred tarpaulin, its coaming and battens painted white as her houses;
/// its cleats left dark.
pub(crate) const TARRED: [(Finish, Finish); 2] = [
    (Finish::Canvas, Finish::Tarpaulin),
    (Finish::Iron, Finish::White),
];

/// One part set down: which, where, for which box (its index among her blockers).
#[derive(Clone, Debug)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub blocker: usize,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let indoors = fittings.indoors();
    let placements = placements(
        fittings.layout(),
        indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool),
    );
    for placed in placements {
        let coats = if placed.part == HATCH {
            Coats::recoated(&TARRED)
        } else {
            Coats::default()
        };
        fittings.add_coated(placed.part, placed.place, false, coats);
    }
}

/// The boxes drawn as what stands on her open decks (their indices among her blockers): what
/// ShipDrawing leaves to these models.
pub fn drawn(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<usize> {
    deck_furniture::of(layout, indoors)
        .iter()
        .map(|f| f.index)
        .collect()
}

/// Every part what stands on her open decks is drawn in, each with its place.
pub fn placements(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Placed> {
    let mut placed = Vec::new();
    for found in deck_furniture::of(layout, indoors) {
        place(&found, &mut placed);
    }
    placed
}

/// What sets a part down for one box.
struct Putter<'p> {
    bottom: f64,
    blocker: usize,
    placed: &'p mut Vec<Placed>,
}

impl Putter<'_> {
    /// A part set down at a point of her plan facing a way, drawn to a size against the one it
    /// is made to, lifted off the box's foot.
    fn put(
        &mut self,
        part: &'static str,
        at: Vec2,
        facing: Vec2,
        size: GVec3,
        made: GVec3,
        lift: f64,
    ) {
        let across = Vec2::new(-facing.y, facing.x);
        let scale = size / made;
        let foot = crate::axes::point_of(at.x, self.bottom + lift, at.y);
        let place = stand_scaled(foot, way(across), way(facing), GVec3::Y, scale);
        self.placed.push(Placed {
            part,
            place,
            blocker: self.blocker,
        });
    }
}

fn place(found: &Found, placed: &mut Vec<Placed>) {
    let blocker = found.blocker;
    let area = blocker.area;
    let middle = area.get_center();
    let height = (blocker.top - blocker.bottom) as f32;

    // The way its front faces, and its length across that.
    let mut outward = found.facing;
    if found.piece != Piece::Bench && found.piece != Piece::Locker {
        outward = if area.size.x >= area.size.y {
            Vec2::new(0.0, -1.0)
        } else {
            Vec2::new(1.0, 0.0)
        };
    }
    let along = Vec2::new(-outward.y, outward.x);
    let length = along.dot(area.size).abs() as f32;
    let depth = outward.dot(area.size).abs() as f32;
    let mut put = Putter {
        bottom: blocker.bottom,
        blocker: found.index,
        placed,
    };
    match found.piece {
        Piece::Bench => put.put(
            BENCH,
            middle,
            outward,
            GVec3::new(length, depth, height),
            BENCH_BOX,
            0.0,
        ),
        Piece::Post => put.put(
            POST,
            middle,
            Vec2::new(0.0, -1.0),
            GVec3::new(area.size.x as f32, area.size.y as f32, height),
            POST_BOX,
            0.0,
        ),
        Piece::Locker => bays(
            &mut put,
            LOCKER_BAY,
            LOCKER_BOX,
            [length, depth, height],
            middle,
            along,
            outward,
            0.0,
        ),
        Piece::Skylight => {
            // A tall box is a raised skylight: its casing, painted as her houses, up to a
            // skylight of its own height.
            let casing = if height > RAISED {
                height - SKYLIGHT_BOX.z
            } else {
                0.0
            };
            let light = height - casing;
            if casing > 0.0 {
                bays(
                    &mut put,
                    CASING,
                    CASING_BOX,
                    [length, depth, casing],
                    middle,
                    along,
                    outward,
                    0.0,
                );
            }
            let end = END_BOX.x.min(length * 0.1);
            bays(
                &mut put,
                SKYLIGHT_BAY,
                SKYLIGHT_BOX,
                [length - 2.0 * end, depth, light],
                middle,
                along,
                outward,
                casing as f64,
            );
            for side in [-1.0, 1.0] {
                let at = middle + along * (side * ((length - end) as f64 * 0.5));
                put.put(
                    SKYLIGHT_END,
                    at,
                    outward,
                    GVec3::new(end, depth, light),
                    END_BOX,
                    casing as f64,
                );
            }
        }
        Piece::Hatch => hatches(&mut put, length, depth, height, middle, along, outward),
    }
}

/// A long piece as so many bays of its made length along it, each drawn to its share; `size`
/// is its length, depth and height.
#[allow(clippy::too_many_arguments)]
fn bays(
    put: &mut Putter,
    part: &'static str,
    made: GVec3,
    size: [f32; 3],
    middle: Vec2,
    along: Vec2,
    outward: Vec2,
    lift: f64,
) {
    let [length, depth, height] = size;
    let count = ((length / made.x).round() as i32).max(1);
    let bay = length / count as f32;
    for index in 0..count {
        let offset = ((index as f32 + 0.5) * bay - length * 0.5) as f64;
        put.put(
            part,
            middle + along * offset,
            outward,
            GVec3::new(bay, depth, height),
            made,
            lift,
        );
    }
}

/// A hatch's coaming under its tarpaulin inside its box by CLEAT_OUT, and its cleats round it.
fn hatches(
    put: &mut Putter,
    length: f32,
    depth: f32,
    height: f32,
    middle: Vec2,
    along: Vec2,
    outward: Vec2,
) {
    let inner = (length - 2.0 * CLEAT_OUT).max(0.1);
    let wide = (depth - 2.0 * CLEAT_OUT).max(0.1);

    // In bays of its made length, so its boards' seams under the tarpaulin keep their pitch
    // however long it is, each drawn BAY_LAP longer at either end, so the next bay's tarpaulin
    // closes over the join and no coaming shows through it.
    let bays = ((inner / HATCH_BOX.x).round() as i32).max(1);
    let bay = inner / bays as f32;
    let lap = if bays > 1 { BAY_LAP } else { 0.0 };
    for each in 0..bays {
        let from = each as f32 * bay - if each > 0 { lap } else { 0.0 };
        let to = (each + 1) as f32 * bay + if each < bays - 1 { lap } else { 0.0 };
        let offset = (from + to) as f64 * 0.5 - inner as f64 * 0.5;
        put.put(
            HATCH,
            middle + along * offset,
            outward,
            GVec3::new(to - from, wide, height),
            HATCH_BOX,
            0.0,
        );
    }
    let batten = (height - BATTEN_FOOT * height / HATCH_BOX.z).max(0.0);
    for (face, span, off) in [
        (outward, inner, wide * 0.5),
        (-outward, inner, wide * 0.5),
        (along, wide, inner * 0.5),
        (-along, wide, inner * 0.5),
    ] {
        let run = Vec2::new(-face.y, face.x);
        let reach = span - 2.0 * CLEAT_IN;
        let count = if reach <= 0.0 {
            1
        } else {
            ((reach / CLEAT_SPAN).ceil() as i32 + 1).max(2)
        };
        for index in 0..count {
            let t = if count == 1 {
                0.0
            } else {
                -reach as f64 * 0.5 + reach as f64 * index as f64 / (count - 1) as f64
            };
            let at = middle + face * off as f64 + run * t;
            put.put(CLEAT, at, face, GVec3::ONE, GVec3::ONE, batten as f64);
        }
    }
}
