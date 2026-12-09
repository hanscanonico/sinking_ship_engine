//! The beams under each room's deckhead (Unity's `DeckheadBeams`).
//!
//! Unity's beams kept clear of the lamps hung under a deckhead (`LampPlaces.All`, package
//! C3). Until that lands, `of` takes those lamps as a function given (`HungLamps`), or none.

use crate::axes;
use crate::drawn_apart::DrawnApart;
use crate::mesh_builder::MeshBuilder;
use crate::neighbourhood::Neighbourhood;
use crate::paint::ShipPaint;
use crate::room_kind::RoomKind;
use crate::room_lining::{self, RoomLining};
use crate::room_sides;
use crate::ship_drawing;
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How a room's beams are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Make {
    None,
    Steel,
    Timber,
    Cased,
}

/// How deep a machinery's beams stand under the deck's top (Unity's `Machinery.Beams`, C2).
pub(crate) const MACHINERY_BEAMS: f64 = 0.2;

/// How far apart a hold's frames are, and those of the spaces under her lower decks (Unity's
/// `HoldFittings.FrameSpacing` and `LowerSpacing`, C2).
pub const FRAME_SPACING: f64 = 1.1;
pub(crate) const LOWER_SPACING: f64 = 0.6;

/// A metre apart where no frames of a room are drawn to say otherwise (ShipArt.BEAM_SPACING).
pub const SPACING: f64 = 1.0;

/// How deep a beam is under the deck's underside: down to Machinery.Beams under its top.
pub const DEPTH: f64 = MACHINERY_BEAMS - ship_drawing::DECK_THICKNESS as f64;

/// A steel beam: its web's thickness, its flange's width and thickness.
pub(crate) const WEB: f64 = 0.012;
pub(crate) const FLANGE: f64 = 0.085;
pub(crate) const FLANGE_THICK: f64 = 0.014;

/// A timber beam's width, and a cased one's.
pub(crate) const TIMBER: f64 = 0.16;
pub(crate) const CASED: f64 = 0.22;

/// A beam keeps this far off a lamp hung under the deckhead (LampPlaces), and is no shorter
/// than this.
pub(crate) const LAMP_CLEAR: f64 = 0.12;
pub(crate) const SHORTEST: f64 = 0.3;

/// How far apart across a room the deck over a beam is looked at.
pub const STEP: f64 = 0.1;

/// A beam keeps this far off a wall that runs beside it, and runs beside one when they share
/// this much of their length.
pub(crate) const WALL_CLEAR: f64 = 0.03;
pub(crate) const BESIDE: f64 = 0.3;

/// The mounts of the lamps hung fitted under a room's deckhead, looking down (Unity's
/// `LampPlaces.All`, its hung lamps that are fitted and whose out is down), asked of the
/// layout near the room, the room and her cells.
pub(crate) type HungLamps<'a> = &'a dyn Fn(&ShipLayout, &ShipRoom, &CellMap) -> Vec<Vec3>;

/// One beam: its footprint in her plan, the underside of the deck over it, its own underside,
/// how it is made and painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub area: Rect2,
    pub top: f64,
    pub bottom: f64,
    pub make: Make,
    pub paint: ShipPaint,
    pub room: usize,
}

/// How a room of a kind makes its beams.
pub(crate) fn for_kind(kind: RoomKind) -> Make {
    match kind {
        RoomKind::Hold => Make::Timber,
        RoomKind::Dining | RoomKind::Public | RoomKind::Staircase | RoomKind::FirstCorridor => {
            Make::Cased
        }
        RoomKind::Squash => Make::None,
        _ => Make::Steel,
    }
}

/// A beam's paint, by its deckhead's: the same plate or timber, but white paint for a
/// deckhead of matchboard, whose boards would stand on end up a beam's sides.
pub fn paint(overhead: ShipPaint) -> ShipPaint {
    if overhead == ShipPaint::CabinWall || overhead == ShipPaint::Pine {
        ShipPaint::Ceiling
    } else {
        overhead
    }
}

/// The width of a beam made so.
pub fn width(make: Make) -> f64 {
    match make {
        Make::Timber => TIMBER,
        Make::Cased => CASED,
        _ => FLANGE,
    }
}

/// Where a room's first beam may stand along her, and how far apart they are: at its frames,
/// else on the metre.
fn frames(kind: RoomKind, room: &ShipRoom) -> (f64, f64) {
    match kind {
        RoomKind::Hold => (room.area.position.x + FRAME_SPACING * 0.5, FRAME_SPACING),
        RoomKind::Tank | RoomKind::Shaft | RoomKind::Steering | RoomKind::Locker => (
            room.area.position.x + LOWER_SPACING * 0.5,
            LOWER_SPACING * 2.0,
        ),
        _ => ((room.area.position.x / SPACING).ceil() * SPACING, SPACING),
    }
}

/// The lowest deck over a point of her plan at least RoomLining.LeastHead over a floor; None
/// under the sky.
pub fn over(layout: &ShipLayout, point: Vec2, floor: f64) -> Option<&ShipPlatform> {
    let mut lowest: Option<&ShipPlatform> = None;
    for platform in &layout.platforms {
        if platform.height >= floor + room_lining::LEAST_HEAD
            && platform.contains(point.x, point.y)
            && lowest.is_none_or(|l| platform.height < l.height)
        {
            lowest = Some(platform);
        }
    }
    lowest
}

/// The highest floor or tread of hers under a footprint, lower than a height; -infinity where
/// none is.
pub fn underfoot(layout: &ShipLayout, area: Rect2, under: f64) -> f64 {
    let mut highest = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        if platform.height < under && platform.area.intersects(area, false) {
            highest = highest.max(platform.height);
        }
    }
    for ramp in &layout.ramps {
        if !ramp.area.intersects(area, false) {
            continue;
        }
        let both = overlap(ramp.area, area);
        for at in 0..4 {
            let corner = corner(both, at);
            let height = ramp.height_at(corner.x, corner.y);
            if height < under {
                highest = highest.max(height);
            }
        }
    }
    highest
}

/// A corner of a rectangle of her plan, in the order they are asked in: its position, its
/// end, then the two others, x of the one and z of the other.
fn corner(area: Rect2, at: usize) -> Vec2 {
    match at {
        0 => area.position,
        1 => area.end(),
        2 => Vec2::new(area.position.x, area.end().y),
        _ => Vec2::new(area.end().x, area.position.y),
    }
}

/// Where two rectangles of her plan overlap; empty-sized where they do not.
pub(crate) fn overlap(one: Rect2, other: Rect2) -> Rect2 {
    let x = one.position.x.max(other.position.x);
    let z = one.position.y.max(other.position.y);
    let to_x = one.end().x.min(other.end().x);
    let to_z = one.end().y.min(other.end().y);
    Rect2::from_xywh(x, z, (to_x - x).max(0.0), (to_z - z).max(0.0))
}

/// Her rooms' beams (Unity's `Of`), under their deckheads, room by room in her layout's order;
/// only those of the rooms from the one number and short of the other — a run of her body on
/// a worker of its own (BodyRun) —, what stands near each room found in a neighbourhood given
/// — one thread's, as a worker drawing her body keeps one (ShipDrawing.Sorting) — or made for
/// it. The lamps hung under each room's deckhead given, or none.
#[allow(clippy::too_many_arguments)]
pub fn of(
    layout: &Arc<ShipLayout>,
    linings: &mut RoomLining,
    cells: &CellMap,
    apart: Option<&DrawnApart>,
    from_room: usize,
    to_room: usize,
    neighbourhood: Option<&mut Neighbourhood>,
    lamps_of: Option<HungLamps>,
) -> Vec<Beam> {
    let mut beams = Vec::new();
    let mut made;
    let neighbourhood = match neighbourhood {
        Some(given) => given,
        None => {
            made = Neighbourhood::new(Arc::clone(layout));
            &mut made
        }
    };
    let mut lamps: Vec<Vec3> = Vec::new();
    // The decks over the room, each with its index in her layout, and the floors and stairs
    // under it.
    let mut over: Vec<(usize, ShipPlatform)> = Vec::new();
    let mut near = ShipLayout::default();
    for index in from_room..to_room.min(layout.rooms.len()) {
        let kind = linings.kinds()[index];
        let make = for_kind(kind);
        if make == Make::None {
            continue;
        }
        let room = &layout.rooms[index];
        let paint = paint(linings.of_room(index, cells).overhead);
        let half = width(make) * 0.5;
        let (local, indices) = neighbourhood.near_with_indices(room.area, 1.0);
        lamps.clear();
        if let Some(lamps_of) = lamps_of {
            lamps.extend(lamps_of(local, room, cells));
        }

        // Only the decks over the room and the floors and stairs under it are asked of.
        let around = room.area.grow(0.01);
        over.clear();
        near.platforms.clear();
        near.ramps.clear();
        for (at, platform) in local.platforms.iter().enumerate() {
            if !platform.area.intersects(around, false) {
                continue;
            }
            if platform.height >= room.floor_height + room_lining::LEAST_HEAD {
                over.push((indices.platforms[at], platform.clone()));
            }
            near.platforms.push(platform.clone());
        }
        for ramp in &local.ramps {
            if ramp.area.intersects(around, false) {
                near.ramps.push(ramp.clone());
            }
        }

        let (first, step) = frames(kind, room);
        let area = room.area;
        let samples = ((area.size.y / STEP).ceil() as i32).max(1);
        let gap = area.size.y / samples as f64;
        let mut x = first + ((area.position.x + half - first) / step).ceil() * step;
        while x <= area.end().x - half {
            // Across the room under one deck at a time: her decks are strips, stepped where
            // she narrows.
            let mut start = f64::NAN;
            let mut height = f64::NAN;
            for sample in 0..=samples {
                let z = area.position.y + (sample as f64 + 0.5) * gap;
                let mut deck = if sample == samples {
                    f64::NAN
                } else {
                    deck_over(&over, apart, x, half, z)
                };
                // Its own deckhead: no room of hers between, as a cabin over a hold whose
                // deck has a gap.
                if !deck.is_nan() && between(local, &indices.rooms, index, room, x, z, deck) {
                    deck = f64::NAN;
                }
                // C#'s `!(deck == height)`: true where either is NaN.
                if !start.is_nan() && deck != height {
                    let from = area.position.y.max(start - gap * 0.5);
                    let to = area.end().y.min(z - gap * 0.5);
                    let beam = Rect2::from_xywh(x - half, from, half * 2.0, to - from);
                    let top = height - ship_drawing::DECK_THICKNESS as f64;
                    let bottom = height - MACHINERY_BEAMS;
                    if to - from >= SHORTEST
                        && underfoot(&near, beam, bottom) + room_sides::HEADROOM <= bottom
                        && !near_a_lamp(&lamps, beam, top)
                        && !along_a_wall(local, beam, bottom)
                    {
                        beams.push(Beam {
                            area: beam,
                            top,
                            bottom,
                            make,
                            paint,
                            room: index,
                        });
                    }
                    start = f64::NAN;
                }
                if !deck.is_nan() && start.is_nan() {
                    start = z;
                    height = deck;
                }
            }
            x += step;
        }
    }
    beams
}

/// Whether a beam would stand in or against a wall of hers that runs beside it under the
/// deck — a bulkhead on the frame it stands on —, where their faces would fight; a wall
/// it only meets end on is no matter.
fn along_a_wall(near: &ShipLayout, beam: Rect2, bottom: f64) -> bool {
    let grown = beam.grow(WALL_CLEAR);
    near.blockers.iter().any(|blocker| {
        if blocker.shape != BlockerShape::Box || blocker.top < bottom || blocker.bottom > bottom {
            return false;
        }
        let both = overlap(grown, blocker.area);
        both.size.x > 0.0 && both.size.y > BESIDE
    })
}

/// The height of the lowest of some decks (each with its index in her layout) over a line
/// across her at x and z, the whole of a beam's width: NaN where none is, the decks over its
/// two sides differ, or the lowest is drawn apart or a slab.
fn deck_over(
    decks: &[(usize, ShipPlatform)],
    apart: Option<&DrawnApart>,
    x: f64,
    half: f64,
    z: f64,
) -> f64 {
    let mut found = f64::NAN;
    for end in 0..2 {
        let at = if end == 0 { x - half } else { x + half };
        let mut lowest: Option<&(usize, ShipPlatform)> = None;
        for deck in decks {
            if deck.1.contains(at, z) && lowest.is_none_or(|l| deck.1.height < l.1.height) {
                lowest = Some(deck);
            }
        }
        let Some((index, lowest)) = lowest else {
            return f64::NAN;
        };
        if lowest.slab
            || apart.is_some_and(|a| a.platforms.contains(index))
            || (!found.is_nan() && lowest.height != found)
        {
            return f64::NAN;
        }
        found = lowest.height;
    }
    found
}

/// Whether another room of hers stands over a point of a room's floor and under a deck over
/// it: its floor between them. The rooms near it, with their indices in her layout, and the
/// room's own index.
pub fn between(
    near: &ShipLayout,
    indices: &[usize],
    index: usize,
    room: &ShipRoom,
    x: f64,
    z: f64,
    deck: f64,
) -> bool {
    near.rooms.iter().zip(indices).any(|(other, &at)| {
        at != index
            && other.floor_height > room.floor_height + 0.5
            && other.floor_height < deck - room_lining::LEAST_HEAD
            && other.area.has_point(Vec2::new(x, z))
    })
}

fn near_a_lamp(lamps: &[Vec3], area: Rect2, top: f64) -> bool {
    let near = area.grow(LAMP_CLEAR);
    lamps
        .iter()
        .any(|lamp| (lamp.y - top).abs() < 0.05 && near.has_point(Vec2::new(lamp.x, lamp.z)))
}

/// Beams into a builder, each as it is made, in its own paint whatever the room's coat
/// would make of it: not cut at a dado, and not fitted to her shell where it stands
/// wholly inside it.
pub fn draw(mesh: &mut MeshBuilder, beams: &[Beam]) {
    let fit = mesh.fit.clone();
    mesh.keeping_modes(|mesh| {
        mesh.coat = None;
        mesh.dado = None;
        for beam in beams {
            mesh.fit = match &fit {
                Some(fit) if !inside(fit.as_ref(), beam) => Some(Arc::clone(fit)),
                _ => None,
            };
            let paint = beam.paint.index();
            let area = beam.area;
            if beam.make == Make::Steel {
                let x = area.get_center().x;
                hanging(
                    mesh,
                    paint,
                    Rect2::from_xywh(x - WEB * 0.5, area.position.y, WEB, area.size.y),
                    beam.bottom + FLANGE_THICK,
                    beam.top,
                );
                hanging(mesh, paint, area, beam.bottom, beam.bottom + FLANGE_THICK);
            } else {
                hanging(mesh, paint, area, beam.bottom, beam.top);
            }
        }
    });
}

/// Whether every corner of a beam stands where her shell leaves it be.
fn inside(fit: &(dyn Fn(GVec3) -> GVec3 + Send + Sync), beam: &Beam) -> bool {
    for y in [beam.bottom, beam.top] {
        for at in 0..4 {
            let corner = corner(beam.area, at);
            let point = axes::point_of(corner.x, y, corner.y);
            if (fit(point) - point).length_squared() > 1e-10 {
                return false;
            }
        }
    }
    true
}

/// A box under a deck over a footprint from one height to another: its underside, its sides
/// and its ends; its top against the deck, unseen.
fn hanging(mesh: &mut MeshBuilder, paint: usize, area: Rect2, low: f64, high: f64) {
    let a = axes::point_of(area.position.x, low, area.position.y);
    let b = axes::point_of(area.end().x, low, area.position.y);
    let c = axes::point_of(area.end().x, low, area.end().y);
    let d = axes::point_of(area.position.x, low, area.end().y);
    let rise = GVec3::Y * (high - low) as f32;
    mesh.quad(paint, a, b, c, d, GVec3::NEG_Y);
    mesh.quad(
        paint,
        a,
        b,
        b + rise,
        a + rise,
        axes::point_of(0.0, 0.0, -1.0),
    );
    mesh.quad(
        paint,
        d,
        c,
        c + rise,
        d + rise,
        axes::point_of(0.0, 0.0, 1.0),
    );
    mesh.quad(
        paint,
        a,
        d,
        d + rise,
        a + rise,
        axes::point_of(-1.0, 0.0, 0.0),
    );
    mesh.quad(
        paint,
        b,
        c,
        c + rise,
        b + rise,
        axes::point_of(1.0, 0.0, 0.0),
    );
}
