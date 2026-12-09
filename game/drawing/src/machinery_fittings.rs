//! Her machinery spaces dressed (Machinery says what is where), in the models of
//! tools/models/machinery.py (Unity's `MachineryFittings`): an engine's box in so many
//! cylinders' bays along it (Machinery::bays), each scaled along its axes to its share of the
//! box, its driver's controls on its after face; a condenser's or a pump's box in its model
//! scaled to the box; a boiler's box as a Scotch boiler lying along it, its shell as high as the
//! box is broad, the uptake over it to the box's top, and a furnace front on each fired end; a
//! boiler set in a bulkhead as the end of its shell standing STUB out of the bulkhead on its
//! saddles, its front on it, drawn to its radius — a front's fire, its Fire finish, left to
//! FurnaceFires, which puts it out as the water comes; a turbine's box as a low-pressure
//! turbine, its shaft along her. On their walls: a pipe along each side her shell is beyond
//! over a head's height, clear of her stairs; a gauge board and fire buckets on the after
//! bulkhead; and in a boiler room the coal heaped against its forward bulkhead, the cross
//! bunker's, up to COAL_HEAP but in its doorways, a shovel and a rake hung on it. Everything
//! stands inside its box or no deeper on its wall than a wall fitting (D6). And nothing stands
//! out through her drawn shell: where her data's box reaches past it what dresses it is
//! brought in onto her plating (`Placement::fit_to_shell`, ShipDrawing.Fitted).

use crate::fittings::{stand_scaled, way, Coats, Fittings, Kit};
use crate::machinery::{self, Found, Piece};
use crate::paint::Finish;
use crate::room_sides::{Side, HEADROOM};
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;

pub(crate) const ENGINE_BAY: &str = "engine_bay";
pub(crate) const CONTROLS: &str = "engine_controls";
pub(crate) const AUXILIARY: &str = "aux_machine";
pub(crate) const CONDENSER: &str = "condenser";
pub(crate) const SHELL: &str = "boiler_shell";
pub const FRONT: &str = "boiler_front";
pub(crate) const UPTAKE: &str = "boiler_uptake";
pub(crate) const SIDE_PIPE: &str = "side_pipe";
pub(crate) const BRACKET: &str = "pipe_bracket";
pub(crate) const FLANGE: &str = "pipe_flange";
pub(crate) const GAUGE_BOARD: &str = "gauge_board";
pub const BUCKETS: &str = "fire_buckets";
pub(crate) const COAL: &str = "coal_face";
pub(crate) const TOOLS: &str = "stoking_tools";
pub(crate) const TURBINE: &str = "lp_turbine";
const PARTS: [&str; 15] = [
    ENGINE_BAY,
    CONTROLS,
    AUXILIARY,
    CONDENSER,
    SHELL,
    FRONT,
    UPTAKE,
    SIDE_PIPE,
    BRACKET,
    FLANGE,
    GAUGE_BOARD,
    BUCKETS,
    COAL,
    TOOLS,
    TURBINE,
];

/// The box each part is made to: long (its X), deep (its Y) and high (tools/models/machinery.py).
pub const BAY_BOX: GVec3 = GVec3::new(2.0, 2.0, 3.0);
pub const AUXILIARY_BOX: GVec3 = GVec3::new(1.0, 1.0, 1.5);
pub const CONDENSER_BOX: GVec3 = GVec3::new(4.0, 1.2, 2.0);
pub const SHELL_BOX: GVec3 = GVec3::new(6.0, 4.8, 4.8);
pub const UPTAKE_BOX: GVec3 = GVec3::new(6.0, 4.8, 1.0);

/// The turbine is made along her (its X), its exhaust trunk out to both sides.
pub const TURBINE_BOX: GVec3 = GVec3::new(5.6, 7.6, 6.6);

/// A front: as wide and as high as its shell is (SHELL_BOX), its circle FRONT_CIRCLE across,
/// standing FRONT_DEPTH out of the shell's end.
pub const FRONT_DEPTH: f32 = 0.12;
pub const FRONT_CIRCLE: f32 = 4.7;

/// How far a boiler set in a bulkhead stands out of it before its front, in metres: the end of
/// its shell, on the ends of its saddles, the shell model drawn that short (its length as made
/// between its flat ends).
pub(crate) const STUB: f32 = 0.09;
pub const SHELL_MADE: f32 = 5.76;

/// How far a boiler set in a bulkhead stands out of it, front and all, at a radius.
pub(crate) fn set_in_depth(radius: f64) -> f64 {
    STUB as f64 + radius * FRONT_DEPTH as f64 * 2.0 / FRONT_CIRCLE as f64
}

/// The controls are made for an engine this broad and this high, and drawn smaller on a smaller
/// one; they stand on its after face over its crankcase.
pub(crate) const CONTROLS_BREADTH: f32 = 1.4;
pub(crate) const CONTROLS_DEEP: f32 = 0.1;
pub(crate) const CASE_SHARE: f32 = 0.24;

/// The pipe along a side her shell is beyond: its height over the floor at most, clear of the
/// deck over it, a bracket every BRACKET_SPAN, a flange every FLANGE_SPAN.
pub(crate) const PIPE_HEIGHT: f64 = 2.1;
pub(crate) const PIPE_CLEAR: f64 = 0.04;
pub(crate) const BRACKET_SPAN: f64 = 1.5;
pub(crate) const FLANGE_SPAN: f64 = 4.0;

/// The coal heaped against a bunker's face: how high, in tiles of COAL_TILE, and the stoking
/// tools' width.
pub(crate) const COAL_HEAP: f64 = 2.6;
pub(crate) const COAL_TILE: f64 = 1.0;
pub(crate) const TOOLS_WIDTH: f64 = 0.6;

/// One part set down: which, where, the room it dresses, and the box it dresses (its index), or
/// None for one on a wall.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub part: &'static str,
    pub place: Mat4,
    pub room: &'a ShipRoom,
    pub blocker: Option<usize>,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.layout();
    let fit = layout
        .structure
        .as_ref()
        .is_some_and(|s| s.sections.len() > 1);
    let indoors = fittings.indoors();
    let placed = placements(
        layout,
        indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool),
    );
    fittings.keeping_cuts(|fittings| {
        fittings.fit_to_shell = fit;
        for placed in placed {
            let middle = placed.room.area.get_center();
            let probe = crate::axes::point_of(middle.x, placed.room.floor_height + 1.0, middle.y);
            // A front's fire is FurnaceFires', to burn and to go out.
            let but = if placed.part == FRONT {
                Some(Finish::Fire)
            } else {
                None
            };
            fittings.add_probed(placed.part, placed.place, probe, but);
        }
    });
}

/// Every part her machinery spaces are dressed in, each with its place.
pub fn placements<'a>(
    layout: &'a ShipLayout,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
) -> Vec<Placed<'a>> {
    let mut placed = Vec::new();
    for space in machinery::of(layout, indoors) {
        for found in &space.machines {
            machine(found, &mut placed);
        }
        for boiler in &space.boilers {
            let side = &space.sides[boiler.side];
            let scale = (boiler.radius * 2.0 / FRONT_CIRCLE as f64) as f32;
            let stub = STUB;

            // The shell's end, its axis out of the bulkhead: across the shell model is the way out.
            let into = -side.outward;
            let shell = side.at(boiler.along, 0.0, stub as f64 * 0.5);
            put(
                &mut placed,
                space.room,
                None,
                SHELL,
                Vec2::new(shell.x, shell.z),
                shell.y,
                Vec2::new(into.y, -into.x),
                GVec3::new(stub / SHELL_MADE, scale, scale),
            );
            let foot = side.at(boiler.along, 0.0, stub as f64);
            put(
                &mut placed,
                space.room,
                None,
                FRONT,
                Vec2::new(foot.x, foot.z),
                foot.y,
                into,
                GVec3::ONE * scale,
            );
        }
        walls(layout, &space, &mut placed);
    }
    placed
}

fn machine<'a>(found: &Found<'a>, placed: &mut Vec<Placed<'a>>) {
    let machine = found.blocker;
    let index = Some(found.index);
    let area = machine.area;
    let along_x = area.size.x >= area.size.y;
    let along = if along_x {
        Vec2::new(1.0, 0.0)
    } else {
        Vec2::new(0.0, 1.0)
    };
    let facing = if along_x {
        Vec2::new(0.0, -1.0)
    } else {
        Vec2::new(1.0, 0.0)
    };
    let length = area.size.x.max(area.size.y) as f32;
    let breadth = area.size.x.min(area.size.y) as f32;
    let height = (machine.top - machine.bottom) as f32;
    let middle = area.get_center();
    let room = found.room;
    match found.piece {
        Piece::Engine => {
            let bays = machinery::bays(machine);
            let bay = length / bays as f32;
            for at in 0..bays {
                let spot = middle + along * ((at as f32 + 0.5) * bay - length * 0.5) as f64;
                put(
                    placed,
                    room,
                    index,
                    ENGINE_BAY,
                    spot,
                    machine.bottom,
                    facing,
                    GVec3::new(bay, breadth, height) / BAY_BOX,
                );
            }
            // The driver's station on its after face, inside the box.
            let size = 1.0f32
                .min(breadth / CONTROLS_BREADTH)
                .min(height / BAY_BOX.z);
            let after = middle - along * (length * 0.5 - CONTROLS_DEEP * size) as f64;
            put(
                placed,
                room,
                index,
                CONTROLS,
                after,
                machine.bottom + (height * CASE_SHARE) as f64,
                -along,
                GVec3::ONE * size,
            );
        }
        Piece::Condenser => put(
            placed,
            room,
            index,
            CONDENSER,
            middle,
            machine.bottom,
            facing,
            GVec3::new(length, breadth, height) / CONDENSER_BOX,
        ),
        Piece::Turbine => {
            // Its shaft along her, whichever way the box is the longer.
            put(
                placed,
                room,
                index,
                TURBINE,
                middle,
                machine.bottom,
                Vec2::new(0.0, -1.0),
                GVec3::new(area.size.x as f32, area.size.y as f32, height) / TURBINE_BOX,
            );
        }
        Piece::Auxiliary => put(
            placed,
            room,
            index,
            AUXILIARY,
            middle,
            machine.bottom,
            facing,
            GVec3::new(length, breadth, height) / AUXILIARY_BOX,
        ),
        Piece::Boiler => {
            let shell = height.min(breadth);
            let scale = GVec3::new(length, breadth, shell) / SHELL_BOX;
            put(
                placed,
                room,
                index,
                SHELL,
                middle,
                machine.bottom,
                facing,
                scale,
            );
            if height - shell > 0.05 {
                put(
                    placed,
                    room,
                    index,
                    UPTAKE,
                    middle,
                    machine.bottom + shell as f64,
                    facing,
                    GVec3::new(length, breadth, height - shell) / UPTAKE_BOX,
                );
            }
            for &end in &found.fired {
                let at = middle + end * (length * 0.5 - FRONT_DEPTH * scale.x) as f64;
                put(
                    placed,
                    room,
                    index,
                    FRONT,
                    at,
                    machine.bottom,
                    end,
                    GVec3::new(breadth / SHELL_BOX.y, scale.x, shell / SHELL_BOX.z),
                );
            }
        }
    }
}

/// What hangs on a machinery space's walls.
fn walls<'a>(layout: &ShipLayout, space: &machinery::Space<'a>, placed: &mut Vec<Placed<'a>>) {
    let room = space.room;
    let boilers = space
        .machines
        .first()
        .is_some_and(|m| m.piece == Piece::Boiler);
    for side in &space.sides {
        if side.length() < 1.0 {
            continue;
        }
        let inward = -side.outward;
        if side.hull {
            let foot = side.at(side.middle(), 0.0, 0.0);
            let deck = machinery::deckhead(layout, Vec2::new(foot.x, foot.z), room.floor_height);
            let room_for = if deck.is_nan() {
                f64::INFINITY
            } else {
                deck - room.floor_height
            };
            let height = PIPE_HEIGHT.min(room_for - machinery::BEAMS - PIPE_CLEAR - 0.05);
            if height >= HEADROOM {
                for (from, to) in
                    side.clear_of_stairs(layout, side.from + 0.05, side.to - 0.05, height, 1.0)
                {
                    pipe(placed, room, side, from, to, height);
                }
            }
        } else if side.outward.x < 0.0 {
            // The after bulkhead: a gauge board and the fire buckets by its middle, where a wall
            // stands behind them.
            let board = side.middle() - 0.6;
            let buckets = side.middle() + 0.6;
            if side.backed(board - 0.4, board + 0.4, 1.2, 1.7) {
                let at = side.at(board, 0.0, 0.0);
                put(
                    placed,
                    room,
                    None,
                    GAUGE_BOARD,
                    Vec2::new(at.x, at.z),
                    at.y,
                    inward,
                    GVec3::ONE,
                );
            }
            if side.backed(buckets - 0.45, buckets + 0.45, 0.8, 1.3) {
                let at = side.at(buckets, 0.0, 0.0);
                put(
                    placed,
                    room,
                    None,
                    BUCKETS,
                    Vec2::new(at.x, at.z),
                    at.y,
                    inward,
                    GVec3::ONE,
                );
            }
        } else if boilers && side.outward.x > 0.0 {
            coal_face(placed, room, side);
        }
    }
}

/// A pipe along a side from one distance along it to another, at a height over the floor: in
/// lengths between flanges, on its brackets.
fn pipe<'a>(
    placed: &mut Vec<Placed<'a>>,
    room: &'a ShipRoom,
    side: &Side,
    from: f64,
    to: f64,
    height: f64,
) {
    let inward = -side.outward;
    let lengths = (((to - from) / FLANGE_SPAN).ceil() as i32).max(1);
    let each = (to - from) / lengths as f64;
    for index in 0..lengths {
        let middle = from + (index as f64 + 0.5) * each;
        let at = side.at(middle, height, 0.0);
        put(
            placed,
            room,
            None,
            SIDE_PIPE,
            Vec2::new(at.x, at.z),
            at.y,
            inward,
            GVec3::new(each as f32, 1.0, 1.0),
        );
        if index > 0 {
            let joint = side.at(from + index as f64 * each, height, 0.08);
            put(
                placed,
                room,
                None,
                FLANGE,
                Vec2::new(joint.x, joint.z),
                joint.y,
                inward,
                GVec3::ONE,
            );
        }
    }
    let brackets = (((to - from) / BRACKET_SPAN).floor() as i32).max(1);
    for index in 0..=brackets {
        let along = from + 0.1 + (to - from - 0.2) * index as f64 / brackets as f64;
        let at = side.at(along, height, 0.0);
        put(
            placed,
            room,
            None,
            BRACKET,
            Vec2::new(at.x, at.z),
            at.y,
            inward,
            GVec3::ONE,
        );
    }
}

/// Coal heaped against a bunker's face up to COAL_HEAP but in its doorways, its stoking tools
/// hung on it where a wall stands behind them.
fn coal_face<'a>(placed: &mut Vec<Placed<'a>>, room: &'a ShipRoom, side: &Side) {
    let inward = -side.outward;
    let columns = ((side.length() / COAL_TILE).floor() as i32).max(1);
    let rows = ((COAL_HEAP / COAL_TILE).round() as i32).max(1);
    let wide = (side.length() / columns as f64) as f32;
    let high = (COAL_HEAP / rows as f64) as f32;
    for column in 0..columns {
        let along = side.from + (column as f64 + 0.5) * wide as f64;
        for row in 0..rows {
            let (low, top) = ((row as f32 * high) as f64, ((row + 1) as f32 * high) as f64);
            if !side.backed(
                along - wide as f64 * 0.5,
                along + wide as f64 * 0.5,
                low,
                top,
            ) {
                continue;
            }
            let at = side.at(along, (row as f32 * high) as f64, 0.0);
            put(
                placed,
                room,
                None,
                COAL,
                Vec2::new(at.x, at.z),
                at.y,
                inward,
                GVec3::new(wide / COAL_TILE as f32, 1.0, high / COAL_TILE as f32),
            );
        }
    }
    let mut along = side.from + 0.5;
    while along < side.to - TOOLS_WIDTH {
        if side.backed(
            along - TOOLS_WIDTH * 0.5,
            along + TOOLS_WIDTH * 0.5,
            0.0,
            2.0,
        ) {
            let at = side.at(along, 0.0, 0.05);
            put(
                placed,
                room,
                None,
                TOOLS,
                Vec2::new(at.x, at.z),
                at.y,
                inward,
                GVec3::ONE,
            );
            break;
        }
        along += 0.5;
    }
}

/// A part set down at a point of her plan and a height, its front facing a way of her plan,
/// scaled along its own axes.
#[allow(clippy::too_many_arguments)]
fn put<'a>(
    placed: &mut Vec<Placed<'a>>,
    room: &'a ShipRoom,
    blocker: Option<usize>,
    part: &'static str,
    at: Vec2,
    bottom: f64,
    facing: Vec2,
    scale: GVec3,
) {
    let across = Vec2::new(-facing.y, facing.x);
    let foot = crate::axes::point_of(at.x, bottom, at.y);
    placed.push(Placed {
        part,
        place: stand_scaled(foot, way(across), way(facing), GVec3::Y, scale),
        room,
        blocker,
    });
}

/// Coats a front's fire is set down without (FurnaceFires burns it).
pub fn front_coats() -> Coats {
    Coats::but(Finish::Fire)
}
