//! Her machinery spaces dressed (tools/models/machinery.py), each part inside its box.

use crate::door_leaf::Leaf;
use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::house_trim;
use crate::machinery::{self, Found, Piece};
use crate::paint::Finish;
use crate::room_sides::{Side, HEADROOM};
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec2::Vec2;

pub(crate) const ENGINE_BAY: &str = "engine_bay";
pub(crate) const CONTROLS: &str = "engine_controls";
pub(crate) const AUXILIARY: &str = "aux_machine";
pub(crate) const CONDENSER: &str = "condenser";
pub(crate) const SHELL: &str = "boiler_shell";
pub const FRONT: &str = "boiler_front";
/// Its middle furnace's firing door open on the coals.
pub const FIRED_FRONT: &str = "boiler_front_fired";
/// Of so many fronts the first two are fired: a boiler's two ends share their meshes (ADR 0469).
const FIRED_IN: usize = 10;
pub(crate) const UPTAKE: &str = "boiler_uptake";
pub(crate) const SIDE_PIPE: &str = "side_pipe";
pub(crate) const BRACKET: &str = "pipe_bracket";
pub(crate) const FLANGE: &str = "pipe_flange";
pub const GAUGE_BOARD: &str = "gauge_board";
pub const BUCKETS: &str = "fire_buckets";
pub(crate) const COAL: &str = "coal_face";
pub(crate) const TOOLS: &str = "stoking_tools";
pub(crate) const TURBINE: &str = "lp_turbine";
pub(crate) const CASTING: &[&str] = &[ENGINE_BAY, AUXILIARY, CONDENSER, SHELL, UPTAKE];
const PARTS: [&str; 16] = [
    ENGINE_BAY,
    CONTROLS,
    AUXILIARY,
    CONDENSER,
    SHELL,
    FRONT,
    FIRED_FRONT,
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

/// Long (X), deep (Y) and high, as made in tools/models/machinery.py.
pub const BAY_BOX: GVec3 = GVec3::new(2.0, 2.0, 3.0);
pub const AUXILIARY_BOX: GVec3 = GVec3::new(1.0, 1.0, 1.5);
pub const CONDENSER_BOX: GVec3 = GVec3::new(4.0, 1.2, 2.0);
pub const SHELL_BOX: GVec3 = GVec3::new(6.0, 4.8, 4.8);
pub const UPTAKE_BOX: GVec3 = GVec3::new(6.0, 4.8, 1.0);

/// Made along her (X), its exhaust trunk out to both sides.
pub const TURBINE_BOX: GVec3 = GVec3::new(5.6, 7.6, 6.6);

/// Out of the shell's end; a front is as wide and high as its shell.
pub const FRONT_DEPTH: f32 = 0.12;
pub const FRONT_CIRCLE: f32 = 4.7;

/// Metres a bulkhead boiler's shell stands out before its front; the shell as made is SHELL_MADE.
pub(crate) const STUB: f32 = 0.09;
pub const SHELL_MADE: f32 = 5.76;

/// Front and all.
pub(crate) fn set_in_depth(radius: f64) -> f64 {
    STUB as f64 + radius * FRONT_DEPTH as f64 * 2.0 / FRONT_CIRCLE as f64
}

/// Made for an engine this broad, drawn smaller on a smaller one, over its crankcase.
pub(crate) const CONTROLS_BREADTH: f32 = 1.4;
pub(crate) const CONTROLS_DEEP: f32 = 0.1;
pub(crate) const CASE_SHARE: f32 = 0.24;

/// The pipe along a side her shell is beyond: at most PIPE_HEIGHT, clear of the deck over it.
pub(crate) const PIPE_HEIGHT: f64 = 2.1;
pub(crate) const PIPE_CLEAR: f64 = 0.04;
pub(crate) const BRACKET_SPAN: f64 = 1.5;
pub(crate) const FLANGE_SPAN: f64 = 4.0;

pub(crate) const COAL_HEAP: f64 = 2.6;
pub(crate) const COAL_TILE: f64 = 1.0;
pub(crate) const TOOLS_WIDTH: f64 = 0.6;

#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub part: &'static str,
    pub place: Mat4,
    pub room: &'a ShipRoom,
    /// None for one on a wall.
    pub blocker: Option<usize>,
}

pub fn is_front(part: &str) -> bool {
    part == FRONT || part == FIRED_FRONT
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
        fittings.leaves(),
    );
    fittings.keeping_cuts(|fittings| {
        fittings.fit_to_shell = fit;
        for placed in placed {
            let middle = placed.room.area.get_center();
            let probe = crate::axes::point_of(middle.x, placed.room.floor_height + 1.0, middle.y);
            // A front's fire is FurnaceFires', to burn and to go out.
            let but = is_front(placed.part).then_some(Finish::Fire);
            fittings.add_probed(placed.part, placed.place, probe, but);
        }
    });
}

pub fn placements<'a>(
    layout: &'a ShipLayout,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    leaves: &[Leaf],
) -> Vec<Placed<'a>> {
    let mut placed = Vec::new();
    let mut panes = None;
    for space in machinery::of(layout, indoors) {
        for found in &space.machines {
            machine(found, &mut placed);
        }
        for boiler in &space.boilers {
            let side = &space.sides[boiler.side];
            let scale = (boiler.radius * 2.0 / FRONT_CIRCLE as f64) as f32;
            let stub = STUB;

            // Its axis out of the bulkhead: across the shell model is the way out.
            let into = -side.outward;
            let shell = side.at(boiler.along, 0.0, stub as f64 * 0.5);
            put(
                &mut placed,
                space.room,
                None,
                SHELL,
                footing(Vec2::new(shell.x, shell.z), shell.y),
                Vec2::new(into.y, -into.x),
                GVec3::new(stub / SHELL_MADE, scale, scale),
            );
            let foot = side.at(boiler.along, 0.0, stub as f64);
            put(
                &mut placed,
                space.room,
                None,
                FRONT,
                footing(Vec2::new(foot.x, foot.z), foot.y),
                into,
                GVec3::ONE * scale,
            );
        }
        let panes = panes.get_or_insert_with(|| glass(layout, indoors));
        walls(layout, &space, panes, leaves, &mut placed);
    }
    let fronts = placed.iter_mut().filter(|placed| placed.part == FRONT);
    for (_, front) in fronts.enumerate().filter(|(at, _)| at % FIRED_IN < 2) {
        front.part = FIRED_FRONT;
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
                    footing(spot, machine.bottom),
                    facing,
                    GVec3::new(bay, breadth, height) / BAY_BOX,
                );
            }
            let size = 1.0f32
                .min(breadth / CONTROLS_BREADTH)
                .min(height / BAY_BOX.z);
            let after = middle - along * (length * 0.5 - CONTROLS_DEEP * size) as f64;
            put(
                placed,
                room,
                index,
                CONTROLS,
                footing(after, machine.bottom + (height * CASE_SHARE) as f64),
                -along,
                GVec3::ONE * size,
            );
        }
        Piece::Condenser => put(
            placed,
            room,
            index,
            CONDENSER,
            footing(middle, machine.bottom),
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
                footing(middle, machine.bottom),
                Vec2::new(0.0, -1.0),
                GVec3::new(area.size.x as f32, area.size.y as f32, height) / TURBINE_BOX,
            );
        }
        Piece::Auxiliary => put(
            placed,
            room,
            index,
            AUXILIARY,
            footing(middle, machine.bottom),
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
                footing(middle, machine.bottom),
                facing,
                scale,
            );
            if height - shell > 0.05 {
                put(
                    placed,
                    room,
                    index,
                    UPTAKE,
                    footing(middle, machine.bottom + shell as f64),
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
                    footing(at, machine.bottom),
                    end,
                    GVec3::new(breadth / SHELL_BOX.y, scale.x, shell / SHELL_BOX.z),
                );
            }
        }
    }
}

/// Her lights and her houses' windows.
fn glass(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<ShipOpening> {
    let mut panes = Vec::new();
    for opening in layout.structure.iter().flat_map(|s| &s.openings) {
        match opening.kind {
            OpeningKind::Porthole => panes.extend(house_trim::ports(layout, opening)),
            OpeningKind::Window => panes.push(opening.clone()),
            _ => {}
        }
    }
    panes.extend(crate::traced_lights::others(layout));
    if let Some(indoors) = indoors {
        let hung = house_trim::house_windows(layout, indoors);
        panes.extend(hung.into_iter().map(|(window, _, _)| window));
    }
    panes
}

fn walls<'a>(
    layout: &ShipLayout,
    space: &machinery::Space<'a>,
    panes: &[ShipOpening],
    leaves: &[Leaf],
    placed: &mut Vec<Placed<'a>>,
) {
    let room = space.room;
    let boilers = space
        .machines
        .first()
        .is_some_and(|m| m.piece == Piece::Boiler);
    for side in &space.sides {
        if side.length() < 1.0 {
            continue;
        }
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
        } else if boilers && side.outward.x > 0.0 {
            coal_face(placed, room, side);
        }
    }
    hung(layout, space, panes, leaves, boilers, placed);
}

/// Metres: half its width, what of the wall must back it, off the side's middle.
struct Hung {
    part: &'static str,
    half: f64,
    low: f64,
    high: f64,
    off: f64,
}

const HUNG: [Hung; 2] = [
    Hung {
        part: GAUGE_BOARD,
        half: 0.4,
        low: 1.2,
        high: 1.7,
        off: -0.6,
    },
    Hung {
        part: BUCKETS,
        half: 0.45,
        low: 0.8,
        high: 1.3,
        off: 0.6,
    },
];

/// Metres along a side between the places a hung fitting is tried at.
const HUNG_STEP: f64 = 0.2;

/// Metres in front of a bulkhead a machine must leave free for a fitting to hang there.
const HUNG_FRONT: f64 = 0.6;
const HUNG_OUT: f64 = 0.2;

/// A gauge board and fire buckets: aft, else forward, else on a side (ADR 0276).
fn hung<'a>(
    layout: &ShipLayout,
    space: &machinery::Space<'a>,
    panes: &[ShipOpening],
    leaves: &[Leaf],
    boilers: bool,
    placed: &mut Vec<Placed<'a>>,
) {
    let rank = |side: &Side| match side.outward.x {
        x if x < 0.0 => 0,
        x if x > 0.0 => 1,
        _ => 2,
    };
    let mut order: Vec<usize> = (0..space.sides.len())
        .filter(|&index| {
            let side = &space.sides[index];
            // A boiler room's forward bulkhead is its coal face.
            side.length() >= 1.0 && !(boilers && side.outward.x > 0.0)
        })
        .collect();
    // A bulkhead between rooms before her side or a house's wall.
    order.sort_by_key(|&index| (space.sides[index].hull, rank(&space.sides[index]), index));
    let mut taken: Vec<(usize, f64, f64)> = Vec::new();
    for Hung {
        part,
        half,
        low,
        high,
        off,
    } in HUNG
    {
        // Beside what already hangs, where it can.
        let mut sides = order.clone();
        if let Some(&(first, _, _)) = taken.first() {
            sides.sort_by_key(|&index| index != first);
        }
        let found = sides.iter().find_map(|&index| {
            let side = &space.sides[index];
            let fits = |at: f64| {
                at - half >= side.from + 0.05
                    && at + half <= side.to - 0.05
                    && !taken
                        .iter()
                        .any(|&(on, was, wide)| on == index && (at - was).abs() < half + wide + 0.1)
                    && free(layout, space, panes, index, at, half, low, high)
                    && !leaves.iter().any(|leaf| {
                        let before = before(side, at - half, at + half, HUNG_OUT);
                        leaf.sweeps(before, side.floor)
                    })
            };
            let start = side.middle() + off;
            let steps = (side.length() / HUNG_STEP).ceil() as i32;
            (0..=steps)
                .flat_map(|step| [step, -step])
                .map(|step| start + step as f64 * HUNG_STEP)
                .find(|&at| fits(at))
                .map(|at| (index, at))
        });
        let Some((index, at)) = found else {
            continue;
        };
        taken.push((index, at, half));
        let side = &space.sides[index];
        let foot = side.at(at, 0.0, 0.0);
        put(
            placed,
            space.room,
            None,
            part,
            footing(Vec2::new(foot.x, foot.z), foot.y),
            -side.outward,
            GVec3::ONE,
        );
    }
}

/// A wall behind it, no glass in it, no stair beside it, no boiler set in, no machine before it.
#[expect(
    clippy::too_many_arguments,
    reason = "a place on a side and what must be clear of it"
)]
fn free(
    layout: &ShipLayout,
    space: &machinery::Space,
    panes: &[ShipOpening],
    index: usize,
    at: f64,
    half: f64,
    low: f64,
    high: f64,
) -> bool {
    let side = &space.sides[index];
    // Her shell backs a side she is beyond; a house's wall there has doorways, so its walls must.
    let walled = Side {
        hull: side.hull && side.walls.is_empty(),
        ..side.clone()
    };
    if !walled.backed(at - half, at + half, low, high) {
        return false;
    }
    let along_x = side.along.x != 0.0;
    let glazed = |pane: &ShipOpening| {
        let (c, size) = (pane.centre, pane.size);
        let (along, plane, wide) = match along_x {
            true => (c.x, c.z, size.x),
            false => (c.z, c.x, size.z),
        };
        (plane - side.face).abs() < 0.7
            && (along - at).abs() < half + wide * 0.5 + 0.1
            && c.y - size.y * 0.5 < side.floor + high
            && c.y + size.y * 0.5 > side.floor + low
    };
    if panes.iter().any(glazed) {
        return false;
    }
    let wide = half * 2.0;
    if side
        .clear_of_stairs(layout, at - half, at + half, high, wide - 0.01)
        .is_empty()
    {
        return false;
    }
    let set_in = |boiler: &machinery::SetIn| {
        boiler.side == index && (boiler.along - at).abs() < boiler.radius + half
    };
    if space.boilers.iter().any(set_in) {
        return false;
    }
    let front = before(side, at - half, at + half, HUNG_FRONT);
    let stands = |found: &Found| {
        let blocker = found.blocker;
        blocker.bottom < side.floor + high
            && blocker.top > side.floor + low
            && blocker.area.intersects(front, false)
    };
    !space.machines.iter().any(stands)
}

/// The plan before a stretch of a side, `deep` out of it.
fn before(side: &Side, from: f64, to: f64, deep: f64) -> Rect2 {
    let (near, far) = (side.at(from, 0.0, 0.0), side.at(to, 0.0, deep));
    Rect2::new(
        Vec2::new(near.x.min(far.x), near.z.min(far.z)),
        Vec2::new((far.x - near.x).abs(), (far.z - near.z).abs()),
    )
}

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
            footing(Vec2::new(at.x, at.z), at.y),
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
                footing(Vec2::new(joint.x, joint.z), joint.y),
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
            footing(Vec2::new(at.x, at.z), at.y),
            inward,
            GVec3::ONE,
        );
    }
}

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
                footing(Vec2::new(at.x, at.z), at.y),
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
                footing(Vec2::new(at.x, at.z), at.y),
                inward,
                GVec3::ONE,
            );
            break;
        }
        along += 0.5;
    }
}

fn put<'a>(
    placed: &mut Vec<Placed<'a>>,
    room: &'a ShipRoom,
    blocker: Option<usize>,
    part: &'static str,
    foot: GVec3,
    facing: Vec2,
    scale: GVec3,
) {
    let across = Vec2::new(-facing.y, facing.x);
    placed.push(Placed {
        part,
        place: stand_scaled(foot, way(across), way(facing), GVec3::Y, scale),
        room,
        blocker,
    });
}

fn footing(at: Vec2, bottom: f64) -> GVec3 {
    crate::axes::point_of(at.x, bottom, at.y)
}
