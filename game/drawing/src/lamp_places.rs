//! Where a room's lamp hangs, from her layout alone; held to the C# to the bit.

use crate::grand_stair::Grand;
use crate::her_measures::DECK_THICKNESS;
use crate::room_kind::RoomKind;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::spatial_index::SpatialIndex;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// Under the globe's base on the deckhead to its middle.
pub(crate) const GLOBE_DROP: f64 = 0.159;

/// Out of its mounting face to the middle of the caged fitting's lamp.
pub const LAMP_OUT: f64 = 0.115;

pub const GLOBE_RADIUS: f64 = 0.085;
pub(crate) const BULB_RADIUS: f64 = 0.030;

/// A lamp hangs from a deckhead at least HEADROOM over the floor, within reach up to REACH.
pub const HEADROOM: f64 = 1.7;
/// A crawl space's: the steamer's tank top lies 0.7 m over her double bottom's floor.
pub const CRAWL_HEADROOM: f64 = 0.4;
pub const REACH: f64 = 3.2;

/// A wall lamp's height, the wall it needs to each side, and the thickest wall it takes.
pub const ON_WALL: f64 = 2.0;
pub(crate) const WALL_CLEAR: f64 = 0.12;
pub(crate) const WALL_THICK: f64 = 0.5;
/// Metres of wall round a lift's shaft, its front's the thickest.
const SHAFT_WALL: f64 = 0.25;

const SHARES: [f64; 5] = [0.0, 0.5, -0.5, 0.8, -0.8];

/// A lamp of no fitting over its room's floor: ShipLamps' old height.
pub const BARE: f64 = 2.12;

/// Unity's `LampPlaces.Hung`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hung {
    pub light: Vec3,
    pub mount: Vec3,
    pub out: Vec3,
    pub globe: bool,
    pub fitted: bool,
    pub bulbs: i32,
    /// 0 for a lamp's own reach (`ship_lamps::reaching`).
    pub reach: f64,
}

impl Hung {
    pub fn new(light: Vec3, mount: Vec3, out: Vec3, globe: bool, fitted: bool) -> Hung {
        Hung {
            light,
            mount,
            out,
            globe,
            fitted,
            bulbs: 1,
            reach: 0.0,
        }
    }

    pub(crate) fn carrying(&self, bulbs: i32, reach: f64) -> Hung {
        Hung {
            bulbs,
            reach,
            ..*self
        }
    }

    pub fn radius(&self) -> f64 {
        if self.globe {
            GLOBE_RADIUS
        } else {
            BULB_RADIUS
        }
    }
}

/// One lamp per this many metres each way, so no corner is past `ship_lamps::RANGE`.
pub const SPACING: f64 = 8.0;

/// Where in its square a lamp may hang, as shares of the square from its middle: the middle first.
const WITHIN: [(f64, f64); 17] = [
    (0.0, 0.0),
    (0.0, 0.3),
    (0.0, -0.3),
    (0.3, 0.0),
    (-0.3, 0.0),
    (0.3, 0.3),
    (-0.3, 0.3),
    (0.3, -0.3),
    (-0.3, -0.3),
    (0.0, 0.45),
    (0.0, -0.45),
    (0.45, 0.0),
    (-0.45, 0.0),
    (0.45, 0.45),
    (-0.45, 0.45),
    (0.45, -0.45),
    (-0.45, -0.45),
];

/// Lumens a square metre under a great room's electrolier.
pub const LIGHTING: f64 = 90.0;
pub const MOST_BULBS: i32 = 16;
pub(crate) const MARGIN: f64 = 1.4;
pub const REACH_MOST: f64 = 12.0;

/// A great room is lit by electroliers.
pub fn great(kind: RoomKind) -> bool {
    matches!(
        kind,
        RoomKind::Dining
            | RoomKind::Public
            | RoomKind::Saloon
            | RoomKind::Staircase
            | RoomKind::Engine
            | RoomKind::Boiler
    )
}

pub fn bulbs(square: Vec2, drop: f64) -> i32 {
    let over = f64::max(1.0, drop / HEIGHT);
    let bulbs = square.x * square.y * LIGHTING / LUMENS as f64 * over * over;
    // C#'s Math.Round: half to even.
    (bulbs.round_ties_even() as i32).clamp(1, MOST_BULBS)
}

pub fn reaching(square: Vec2, drop: f64) -> f64 {
    let far = ((square.x * square.x * 0.25) + (square.y * square.y * 0.25) + (drop * drop)).sqrt();
    f64::max(RANGE as f64, f64::min(REACH_MOST, far * MARGIN))
}

pub fn all_of_kind(
    layout: &ShipLayout,
    room: &ShipRoom,
    cells: Option<&CellMap>,
    kind: RoomKind,
    overhead: Option<&Overhead>,
) -> Vec<Hung> {
    let mut lamps = all(layout, room, cells, overhead);
    if great(kind) {
        let square = Vec2::new(
            room.area.size.x / along(room.area.size.x) as f64,
            room.area.size.y / along(room.area.size.y) as f64,
        );
        for lamp in &mut lamps {
            let drop = lamp.light.y - room.floor_height;
            *lamp = lamp.carrying(bulbs(square, drop), reaching(square, drop));
        }
    }

    let flames = flames(layout, room, overhead);
    if !flames.is_empty() {
        // They light a hall its stair fills, in place of a bare light in the middle of the steps.
        lamps.retain(|lamp| lamp.fitted);
        lamps.extend(flames);
    }
    lamps
}

/// Those on the piers of the grand staircases that climb from a room's floor.
fn flames(layout: &ShipLayout, room: &ShipRoom, overhead: Option<&Overhead>) -> Vec<Hung> {
    let of = |stairs: &Grand| -> Vec<Hung> {
        let here = stairs.flames().filter(|flame| {
            (flame.floor - room.floor_height).abs() < 0.1
                && (room.area).has_point(Vec2::new(flame.light.x, flame.light.z))
        });
        here.map(|flame| Hung::new(flame.light, flame.light, Vec3::DOWN, false, false))
            .collect()
    };
    match overhead {
        Some(over) => of(&over.stairs),
        None => of(&Grand::of(layout)),
    }
}

pub fn along(length: f64) -> i32 {
    i32::max(1, (length / SPACING).ceil() as i32)
}

/// One over each square of a grid laid over her, else the one of `of`.
pub fn all(
    layout: &ShipLayout,
    room: &ShipRoom,
    cells: Option<&CellMap>,
    overhead: Option<&Overhead>,
) -> Vec<Hung> {
    let across = along(room.area.size.x);
    let down = along(room.area.size.y);
    let floor = room.floor_height;
    let mut lamps = Vec::new();
    if across * down == 1 && !in_a_well(layout, room.area.get_center(), floor, overhead) {
        if let Some(shaft) = shaft_at(layout, room.area.get_center(), overhead) {
            lamps = fore_and_aft_of(shaft, layout, room, cells, overhead);
        }
        if lamps.is_empty() {
            lamps.push(of(layout, room, cells, overhead));
        }
        return lamps;
    }

    for i in 0..across {
        for j in 0..down {
            // The first point under a deckhead within reach, else the first deckhead at all.
            let square = Vec2::new(
                room.area.size.x / across as f64,
                room.area.size.y / down as f64,
            );
            let mut high: Option<Vec2> = None;
            let mut highest = f64::NAN;
            let mut hung = false;
            for &(sx, sy) in &WITHIN {
                let at = room.area.position
                    + Vec2::new(
                        square.x * (i as f64 + 0.5 + sx),
                        square.y * (j as f64 + 0.5 + sy),
                    );
                let deckhead = deckhead_leaving(layout, at, floor, headroom(room), overhead);
                if deckhead.is_nan()
                    || shaft_at(layout, at, overhead).is_some()
                    || in_a_well(layout, at, floor, overhead)
                {
                    continue;
                }

                if deckhead - floor > REACH {
                    if high.is_none() {
                        high = Some(at);
                        highest = deckhead;
                    }

                    continue;
                }

                lamps.push(under(
                    at,
                    deckhead,
                    lived(layout, cells, Vec3::new(at.x, floor + BARE, at.y)),
                ));
                hung = true;
                break;
            }

            if let (false, Some(over)) = (hung, high) {
                lamps.push(under(over, highest, false));
            }
        }
    }

    if lamps.is_empty() {
        lamps.push(of(layout, room, cells, overhead));
    }

    lamps
}

fn shafts(layout: &ShipLayout) -> Vec<Rect2> {
    let walled = |car: usize| layout.blockers[car].area.grow(SHAFT_WALL);
    layout.cars().into_iter().map(walled).collect()
}

fn shaft_at(layout: &ShipLayout, point: Vec2, overhead: Option<&Overhead>) -> Option<Rect2> {
    let holds = |shaft: &Rect2| shaft.has_point(point);
    match overhead {
        Some(over) => over.shafts.iter().copied().find(holds),
        None => shafts(layout).into_iter().find(holds),
    }
}

/// Whether a grand staircase climbs there or opens over it.
fn in_a_well(layout: &ShipLayout, at: Vec2, floor: f64, overhead: Option<&Overhead>) -> bool {
    match overhead {
        Some(over) => over.stairs.takes(at, floor),
        None => Grand::of(layout).takes(at, floor),
    }
}

/// Under the deckheads before and behind a lift's shaft that takes up a room's middle.
fn fore_and_aft_of(
    shaft: Rect2,
    layout: &ShipLayout,
    room: &ShipRoom,
    cells: Option<&CellMap>,
    overhead: Option<&Overhead>,
) -> Vec<Hung> {
    let floor = room.floor_height;
    let ways = [
        room.area.position.x + shaft.position.x,
        shaft.end().x + room.area.end().x,
    ];
    let hung = |ends: f64| {
        let at = Vec2::new(ends * 0.5, room.area.get_center().y);
        // A shaft against a wall of the room's leaves no place on that side.
        if !room.area.grow(-SHAFT_WALL).has_point(at) {
            return None;
        }
        let deckhead = deckhead_leaving(layout, at, floor, headroom(room), overhead);
        // NaN is under no deck.
        (deckhead - floor <= REACH).then(|| {
            let globe = lived(layout, cells, Vec3::new(at.x, floor + BARE, at.y));
            under(at, deckhead, globe)
        })
    };
    ways.into_iter().filter_map(hung).collect()
}

fn lived(layout: &ShipLayout, cells: Option<&CellMap>, point: Vec3) -> bool {
    let cell = cells.map_or(CellMap::NONE, |cells| cells.cell_at(point));
    cell != CellMap::NONE
        && layout
            .structure
            .as_ref()
            .expect("cells of her structure")
            .cells[cell as usize]
            .kind
            == CellKind::Accommodation
}

pub fn of(
    layout: &ShipLayout,
    room: &ShipRoom,
    cells: Option<&CellMap>,
    overhead: Option<&Overhead>,
) -> Hung {
    let middle = room.area.get_center();
    let floor = room.floor_height;
    let bare = Vec3::new(middle.x, floor + BARE, middle.y);
    let lived = lived(layout, cells, bare);
    let deckhead = deckhead_leaving(layout, middle, floor, headroom(room), overhead);
    let well = in_a_well(layout, middle, floor, overhead);
    if !well && !deckhead.is_nan() && deckhead - floor <= REACH {
        return under(middle, deckhead, lived);
    }

    if let Some((mount, outward)) = wall(layout, room, floor + ON_WALL, overhead) {
        return Hung::new(mount + (outward * LAMP_OUT), mount, outward, false, true);
    }

    if well || deckhead.is_nan() {
        Hung::new(bare, bare, Vec3::DOWN, false, false)
    } else {
        under(middle, deckhead, false)
    }
}

fn under(middle: Vec2, deckhead: f64, globe: bool) -> Hung {
    let mount = Vec3::new(middle.x, deckhead, middle.y);
    let drop = if globe { GLOBE_DROP } else { LAMP_OUT };
    Hung::new(mount + (Vec3::DOWN * drop), mount, Vec3::DOWN, globe, true)
}

/// Handed back in a full scan's order, so the answer is the scan's to the bit.
pub struct Overhead {
    platforms: SpatialIndex,
    blockers: SpatialIndex,
    /// Her lifts' shafts with the walls round them.
    shafts: Vec<Rect2>,
    stairs: Grand,
}

impl Overhead {
    /// Metres: a cabin or two.
    pub const CELL: f64 = 4.0;

    /// Past WALL_CLEAR, the blockers about a point asked for.
    pub(crate) const SLACK: f64 = 0.01;

    pub fn new(layout: &ShipLayout) -> Overhead {
        let bounds = SpatialIndex::bounds_of(layout);
        let index =
            || SpatialIndex::new(bounds, Self::CELL, Vec2::ZERO, f64::INFINITY, f64::INFINITY);
        let mut platforms = index();
        let mut blockers = index();
        for (at, platform) in layout.platforms.iter().enumerate() {
            platforms.insert(at as i32, platform.area, f64::NEG_INFINITY, f64::INFINITY);
        }

        for (at, blocker) in layout.blockers.iter().enumerate() {
            if blocker.shape == BlockerShape::Box {
                blockers.insert(at as i32, blocker.area, f64::NEG_INFINITY, f64::INFINITY);
            }
        }

        Overhead {
            platforms,
            blockers,
            shafts: shafts(layout),
            stairs: Grand::of(layout),
        }
    }

    pub(crate) fn platforms_over(&self, point: Vec2) -> Vec<i32> {
        self.platforms.near(
            Rect2::new(point, Vec2::ZERO),
            f64::NEG_INFINITY,
            f64::INFINITY,
        )
    }

    pub(crate) fn blockers_near(&self, area: Rect2) -> Vec<i32> {
        self.blockers.near(area, f64::NEG_INFINITY, f64::INFINITY)
    }
}

/// The lowest underside over a point leaving headroom over a floor; NaN where open to the sky.
pub fn deckhead(layout: &ShipLayout, point: Vec2, floor: f64, overhead: Option<&Overhead>) -> f64 {
    deckhead_leaving(layout, point, floor, HEADROOM, overhead)
}

/// The headroom a room's lamps hang over: a crawl space's deckhead is lower than any other's.
fn headroom(room: &ShipRoom) -> f64 {
    if room.crawl_space {
        CRAWL_HEADROOM
    } else {
        HEADROOM
    }
}

fn deckhead_leaving(
    layout: &ShipLayout,
    point: Vec2,
    floor: f64,
    headroom: f64,
    overhead: Option<&Overhead>,
) -> f64 {
    let mut lowest = f64::NAN;
    let near = overhead.map(|o| o.platforms_over(point));
    let count = near.as_ref().map_or(layout.platforms.len(), Vec::len);
    for at in 0..count {
        let platform = &layout.platforms[near.as_ref().map_or(at, |n| n[at] as usize)];
        let under = platform.height - DECK_THICKNESS as f64;
        if under >= floor + headroom
            && !platform.in_a_stair()
            && platform.contains(point.x, point.y)
            && not_as_low(under, lowest)
        {
            lowest = under;
        }
    }

    let near = overhead.map(|o| o.blockers_near(Rect2::new(point, Vec2::ZERO)));
    for blocker in blockers_of(layout, near.as_deref()) {
        if blocker.shape == BlockerShape::Box
            && blocker.bottom >= floor + headroom
            && !blocker.in_a_stair()
            && blocker.area.has_point(point)
            && not_as_low(blocker.bottom, lowest)
        {
            lowest = blocker.bottom;
        }
    }

    lowest
}

/// The nearest side's wall a lamp hangs on: the point on its face, and the way into the room.
pub fn wall(
    layout: &ShipLayout,
    room: &ShipRoom,
    height: f64,
    overhead: Option<&Overhead>,
) -> Option<(Vec3, Vec3)> {
    let middle = room.area.get_center();
    let half = room.area.size * 0.5;
    let mut ways = [
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(0.0, -1.0),
    ];
    // Stable, as C#'s insertion sort of so few is.
    ways.sort_by(|a, b| away(*a, half).total_cmp(&away(*b, half)));
    for way in ways {
        let runs = Vec2::new(way.y.abs(), way.x.abs());
        let length = if way.x.abs() > 0.0 { half.y } else { half.x };
        for share in SHARES {
            let side = middle + (way * away(way, half)) + (runs * (length * share));
            if in_a_well(layout, side, room.floor_height, overhead) {
                continue;
            }
            let about = WALL_CLEAR + Overhead::SLACK;
            let near = overhead.map(|o| {
                o.blockers_near(Rect2::from_xywh(
                    side.x - about,
                    side.y - about,
                    about * 2.0,
                    about * 2.0,
                ))
            });
            for blocker in blockers_of(layout, near.as_deref()) {
                if blocker.shape != BlockerShape::Box
                    || blocker.bottom > height - WALL_CLEAR
                    || blocker.top < height + WALL_CLEAR
                {
                    continue;
                }

                let area = blocker.area;
                let end = area.end();
                let along_x = way.x == 0.0;
                let thick = if along_x { area.size.y } else { area.size.x };
                let (from, to) = if along_x {
                    (area.position.x, end.x)
                } else {
                    (area.position.y, end.y)
                };
                let (along, across) = if along_x {
                    (side.x, side.y)
                } else {
                    (side.y, side.x)
                };
                let (low, high) = if along_x {
                    (area.position.y, end.y)
                } else {
                    (area.position.x, end.x)
                };
                if thick > WALL_THICK
                    || along < from + WALL_CLEAR
                    || along > to - WALL_CLEAR
                    || across < low - WALL_CLEAR
                    || across > high + WALL_CLEAR
                {
                    continue;
                }

                let face = if (if along_x { way.y } else { way.x }) > 0.0 {
                    low
                } else {
                    high
                };
                let mount = if along_x {
                    Vec3::new(along, height, face)
                } else {
                    Vec3::new(face, height, along)
                };
                return Some((mount, Vec3::new(-way.x, 0.0, -way.y)));
            }
        }
    }

    None
}

/// C#'s `!(a >= b)`: true where either is NaN, as where none is lower yet.
fn not_as_low(a: f64, b: f64) -> bool {
    !matches!(
        a.partial_cmp(&b),
        Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
    )
}

fn away(way: Vec2, half: Vec2) -> f64 {
    if way.x.abs() > 0.0 {
        half.x
    } else {
        half.y
    }
}

/// Those told by index, or all of hers.
fn blockers_of<'a>(
    layout: &'a ShipLayout,
    near: Option<&'a [i32]>,
) -> impl Iterator<Item = &'a sim::ship_blocker::ShipBlocker> {
    let count = near.map_or(layout.blockers.len(), <[i32]>::len);
    (0..count).map(move |at| &layout.blockers[near.map_or(at, |n| n[at] as usize)])
}

/// A filament lamp of some seventy candlepower in an opal globe.
pub const LUMENS: f32 = 900.0;
pub const RANGE: f32 = 6.0;

/// Metres over the floor a lamp hangs with no fittings.
pub const HEIGHT: f64 = 2.12;

/// By room index (C3's `LampPlaces.All`).
pub type Lamps<'l> = &'l dyn Fn(usize) -> Vec<Hung>;
