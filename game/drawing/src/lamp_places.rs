//! Where a room's lamp hangs and on what, from her layout alone (Unity's `LampPlaces`): under
//! the deckhead over the room's middle where there is one within reach — an opal globe in a
//! brass gallery where people live, a caged well-glass fitting everywhere else —, else the
//! caged fitting on the nearest of the room's walls, else under whatever deckhead there is,
//! however high. A room with none of them keeps its light where it always was, with no fitting
//! to show for it. The fitting's sizes are its model's (tools/models/lamps.py). Ship space, the
//! sim's axes, in the sim's doubles: what is placed here is held to the C# to the bit.
//!
//! **Client glue.** None: `ship_lamps::plan` reads it, and `lamp_fittings` hangs each fitting.

use crate::room_kind::RoomKind;
use crate::ship_drawing::DECK_THICKNESS;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::spatial_index::SpatialIndex;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// How far under its base on the deckhead the middle of the globe hangs.
pub(crate) const GLOBE_DROP: f64 = 0.159;

/// How far out of its mounting face the middle of the caged fitting's lamp is.
pub const LAMP_OUT: f64 = 0.115;

/// The radius of the opal globe, and of the caged fitting's bulb: what glows.
pub const GLOBE_RADIUS: f64 = 0.085;
pub(crate) const BULB_RADIUS: f64 = 0.030;

/// A deckhead is one a lamp hangs from when it is at least this far over the floor, and within
/// reach when no further.
pub const HEADROOM: f64 = 1.7;
pub const REACH: f64 = 3.2;

/// How high over the floor a lamp on a wall is, how much wall it needs to each side of it, and
/// how thick a wall may be.
pub const ON_WALL: f64 = 2.0;
pub(crate) const WALL_CLEAR: f64 = 0.12;
pub(crate) const WALL_THICK: f64 = 0.5;

const SHARES: [f64; 5] = [0.0, 0.5, -0.5, 0.8, -0.8];

/// Where a lamp of no fitting hangs over its room's floor: ShipLamps' old height.
pub const BARE: f64 = 2.12;

/// A lamp hung (Unity's `LampPlaces.Hung`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hung {
    /// The middle of what glows: where the light is.
    pub light: Vec3,
    /// The middle of the fitting's mounting face, and the way out of it toward the light.
    pub mount: Vec3,
    pub out: Vec3,
    /// Whether it is the opal globe, and whether there is a fitting at all.
    pub globe: bool,
    pub fitted: bool,
    /// How many filament lamps it carries — a great room's electrolier more than one —, and how
    /// far it must light: 0 for a lamp's own reach (`ship_lamps::reaching`).
    pub bulbs: i32,
    pub reach: f64,
}

impl Hung {
    /// A lamp of one bulb lighting a lamp's own reach.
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

    /// The same lamp with so many bulbs, lighting so far.
    pub(crate) fn carrying(&self, bulbs: i32, reach: f64) -> Hung {
        Hung {
            bulbs,
            reach,
            ..*self
        }
    }

    /// The radius of what glows.
    pub fn radius(&self) -> f64 {
        if self.globe {
            GLOBE_RADIUS
        } else {
            BULB_RADIUS
        }
    }
}

/// A room is lit by one lamp for every so many metres of it each way, so no corner of the
/// square each lights is further from it, along the floor, than a lamp lights
/// (`ship_lamps::RANGE`): a cabin or a corridor has the one, a liner's saloon a score.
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

/// A great room — a dining saloon, a public room, a saloon, a landing, an engine room or a
/// stokehold (`great`) — is lit as a cabin is: each of its lamps an electrolier of as many
/// bulbs as give the floor of its square LIGHTING lumens to the square metre, and reaching
/// MARGIN times as far as the far corner of its square. A lamp hung higher than
/// `ship_lamps::HEIGHT` carries as many more again as the square of how much higher it is.
/// Never more than MOST_BULBS, nor further than REACH_MOST.
pub const LIGHTING: f64 = 90.0;
pub const MOST_BULBS: i32 = 16;
pub(crate) const MARGIN: f64 = 1.4;
pub const REACH_MOST: f64 = 12.0;

/// Whether a room of a kind is a great room, lit by electroliers.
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

/// How many bulbs a great room's lamp carries over a square of its floor so large, hung so high over it.
pub fn bulbs(square: Vec2, drop: f64) -> i32 {
    let over = f64::max(1.0, drop / crate::ship_lamps::HEIGHT);
    let bulbs = square.x * square.y * LIGHTING / crate::ship_lamps::LUMENS as f64 * over * over;
    // C#'s Math.Round: half to even.
    (bulbs.round_ties_even() as i32).clamp(1, MOST_BULBS)
}

/// How far a great room's lamp must light, hung so high over the middle of a square of its floor so large.
pub fn reaching(square: Vec2, drop: f64) -> f64 {
    let far = ((square.x * square.x * 0.25) + (square.y * square.y * 0.25) + (drop * drop)).sqrt();
    f64::max(
        crate::ship_lamps::RANGE as f64,
        f64::min(REACH_MOST, far * MARGIN),
    )
}

/// Every lamp of a room of a kind (`all`), a great room's each an electrolier lighting its square.
pub fn all_of_kind(
    layout: &ShipLayout,
    room: &ShipRoom,
    cells: Option<&CellMap>,
    kind: RoomKind,
    overhead: Option<&Overhead>,
) -> Vec<Hung> {
    let mut lamps = all(layout, room, cells, overhead);
    if !great(kind) {
        return lamps;
    }

    let square = Vec2::new(
        room.area.size.x / along(room.area.size.x) as f64,
        room.area.size.y / along(room.area.size.y) as f64,
    );
    for lamp in &mut lamps {
        let drop = lamp.light.y - room.floor_height;
        *lamp = lamp.carrying(bulbs(square, drop), reaching(square, drop));
    }

    lamps
}

/// How many lamps a room has along a side of it so long.
pub fn along(length: f64) -> i32 {
    i32::max(1, (length / SPACING).ceil() as i32)
}

/// Every lamp of a room: the one of `of` where it needs only one; else one over the middle of
/// each square of a grid laid over it, under the deckhead there wherever one is within reach,
/// else under however high a deckhead it has — none where it is open to the sky —, or the one
/// of `of` where no square has a deckhead at all.
pub fn all(
    layout: &ShipLayout,
    room: &ShipRoom,
    cells: Option<&CellMap>,
    overhead: Option<&Overhead>,
) -> Vec<Hung> {
    let across = along(room.area.size.x);
    let down = along(room.area.size.y);
    let mut lamps = Vec::new();
    if across * down == 1 {
        lamps.push(of(layout, room, cells, overhead));
        return lamps;
    }

    let floor = room.floor_height;
    for i in 0..across {
        for j in 0..down {
            // The square's middle, else the first of a few points about it under a deckhead
            // within reach; else under the first deckhead there is, however high (as `of`).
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
                let deckhead = deckhead(layout, at, floor, overhead);
                if deckhead.is_nan() {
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

/// A room's one lamp.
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
    let deckhead = deckhead(layout, middle, floor, overhead);
    if !deckhead.is_nan() && deckhead - floor <= REACH {
        return under(middle, deckhead, lived);
    }

    if let Some((mount, outward)) = wall(layout, room, floor + ON_WALL, overhead) {
        return Hung::new(mount + (outward * LAMP_OUT), mount, outward, false, true);
    }

    if deckhead.is_nan() {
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

/// A layout's platforms and box blockers indexed over her plane (SpatialIndex), so that
/// `deckhead` and `wall` look only at those near a point and not at every one she has: each
/// handed back in the order a scan of every one meets them, so each answers as that scan does,
/// to the bit. Made for one layout.
pub struct Overhead {
    platforms: SpatialIndex,
    blockers: SpatialIndex,
}

impl Overhead {
    /// How many metres square a cell of the index is: a cabin or two.
    pub const CELL: f64 = 4.0;

    /// How far past a wall's reach (WALL_CLEAR) the blockers about a point are asked for.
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
        }
    }

    /// The platforms that may stand over a point, by number, ascending.
    pub(crate) fn platforms_over(&self, point: Vec2) -> Vec<i32> {
        self.platforms.near(
            Rect2::new(point, Vec2::ZERO),
            f64::NEG_INFINITY,
            f64::INFINITY,
        )
    }

    /// The box blockers that may reach a box, by number, ascending.
    pub(crate) fn blockers_near(&self, area: Rect2) -> Vec<i32> {
        self.blockers.near(area, f64::NEG_INFINITY, f64::INFINITY)
    }
}

/// The underside of the lowest deck or roof over a point that leaves headroom over a floor — a
/// platform's, DECK_THICKNESS under its height as it is drawn, or a blocker's that stands over
/// the point —, or NaN where the point is open to the sky.
pub fn deckhead(layout: &ShipLayout, point: Vec2, floor: f64, overhead: Option<&Overhead>) -> f64 {
    let mut lowest = f64::NAN;
    let near = overhead.map(|o| o.platforms_over(point));
    let count = near.as_ref().map_or(layout.platforms.len(), Vec::len);
    for at in 0..count {
        let platform = &layout.platforms[near.as_ref().map_or(at, |n| n[at] as usize)];
        let under = platform.height - DECK_THICKNESS as f64;
        if under >= floor + HEADROOM
            && platform.contains(point.x, point.y)
            && not_as_low(under, lowest)
        {
            lowest = under;
        }
    }

    let near = overhead.map(|o| o.blockers_near(Rect2::new(point, Vec2::ZERO)));
    let count = near.as_ref().map_or(layout.blockers.len(), Vec::len);
    for at in 0..count {
        let blocker = &layout.blockers[near.as_ref().map_or(at, |n| n[at] as usize)];
        if blocker.shape == BlockerShape::Box
            && blocker.bottom >= floor + HEADROOM
            && blocker.area.has_point(point)
            && not_as_low(blocker.bottom, lowest)
        {
            lowest = blocker.bottom;
        }
    }

    lowest
}

/// The nearest of a room's four sides that has a wall where a lamp would hang — a box blocker
/// standing through that height at the side's middle, with room for the fitting to each side
/// —: the point on its face toward the room, and the way into the room.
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
        // The side's middle first, then a quarter and most of the way to each end of it.
        let runs = Vec2::new(way.y.abs(), way.x.abs());
        let length = if way.x.abs() > 0.0 { half.y } else { half.x };
        for share in SHARES {
            let side = middle + (way * away(way, half)) + (runs * (length * share));
            let about = WALL_CLEAR + Overhead::SLACK;
            let near = overhead.map(|o| {
                o.blockers_near(Rect2::from_xywh(
                    side.x - about,
                    side.y - about,
                    about * 2.0,
                    about * 2.0,
                ))
            });
            let count = near.as_ref().map_or(layout.blockers.len(), Vec::len);
            for at in 0..count {
                let blocker = &layout.blockers[near.as_ref().map_or(at, |n| n[at] as usize)];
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

                // Its face toward the room: the one the way out of the room comes to first.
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
