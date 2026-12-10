//! Where a seat's eye stands over its feet, ducked under what is low over it (ADR 0079), and
//! whether her solids clip it (ADR 0054): one answer for the client's eye, the layout's test,
//! the soak and the replay checker. The eye meets her as drawn: one within `NEAR` sees through.

use crate::rect2::Rect2;
use crate::ship_blocker::BlockerShape;
use crate::ship_layout::ShipLayout;
use crate::ship_ramp::RampAxis;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How high over its feet a seat's eye stands, in metres (Unity's `MatchView.EyeHeight`).
pub const EYE_HEIGHT: f64 = 1.6;

/// The eye's near plane, in metres: what is nearer the camera than this is not drawn, and
/// what is behind it shows through.
pub const NEAR: f64 = 0.05;

/// How deep under its treads a stair is drawn: its stringers' depth.
pub const STAIR_DEPTH: f64 = 0.25;

/// The headroom an eye needs over the feet: its height, and its near plane over it.
pub const NEEDED: f64 = EYE_HEIGHT + NEAR;

/// How far under what is low over it a ducked eye is kept, past its near plane (ADR 0079).
pub const DUCK_CLEAR: f64 = 0.05;

/// How near the edge of what is low over it the eye is ducked all the way: the near plane and
/// a tick's walk, so the way drawn between two ticks is ducked where it passes under the edge.
pub const DUCK_FULL: f64 = 0.22;

/// How near that edge the eye starts to duck. Under a body's radius: a body a solid holds back
/// never ducks for it.
pub const DUCK_REACH: f64 = 0.38;

/// The lowest an eye ducks, and where a crawler's stands over its feet: clear in the lowest
/// space the sim lets a body into, 0.8 m under a deck drawn 0.2 m deep.
pub const CRAWL_EYE: f64 = 0.5;

/// The lowest a body standing has its eye ducked: under less the sim has it crawl, or holds it
/// back. What an eye would stand lower under, it does not duck for before it is under it.
pub const STOOP: f64 = 1.3;

/// How far ahead along its going an eye looks for what it will duck under, in seconds.
pub const LOOK_AHEAD: f64 = 0.25;

/// The farthest ahead it looks, in metres, however fast it goes.
pub const LOOKED: f64 = 1.76;

/// A solid of her layout, by its index there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Solid {
    /// A deck's slab.
    Platform(usize),
    /// A stair.
    Ramp(usize),
    Blocker(usize),
}

impl Solid {
    /// Its kind and index, and a deck's or a blocker's name where it has one: `platform 46
    /// "cabin floor"`, `ramp 20`, `blocker 3`.
    pub fn name(&self, layout: &ShipLayout) -> String {
        let named = |kind: &str, index: usize, name: &str| {
            if name.is_empty() {
                format!("{kind} {index}")
            } else {
                format!("{kind} {index} \"{name}\"")
            }
        };
        match *self {
            Solid::Platform(i) => named(
                "platform",
                i,
                layout.platforms.get(i).map_or("", |p| p.name.as_str()),
            ),
            Solid::Ramp(i) => format!("ramp {i}"),
            Solid::Blocker(i) => named(
                "blocker",
                i,
                layout.blockers.get(i).map_or("", |b| b.name.as_str()),
            ),
        }
    }
}

/// The lowest solid over a point, and how far its underside is over the point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overhead {
    pub solid: Solid,
    pub headroom: f64,
}

/// A solid an eye is in or within `NEAR` of, and the eye's height over its underside there
/// (positive where the eye is above it: through its underside) and under its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub solid: Solid,
    pub over_underside: f64,
    pub under_top: f64,
}

/// A surface of a Surfaces of a layout, by its number there (platforms, then ramps, then
/// blocker tops, then crates' lids), as a reader names it: `platform 46 "cabin floor"`,
/// `ramp 20`, `blocker 3 top`, `crate lid 2`.
pub fn surface_name(layout: &ShipLayout, surface: i32) -> String {
    let platforms = layout.platforms.len() as i32;
    let ramps = layout.ramps.len() as i32;
    let blockers = layout.blockers.len() as i32;
    if surface < 0 {
        format!("no surface ({surface})")
    } else if surface < platforms {
        Solid::Platform(surface as usize).name(layout)
    } else if surface < platforms + ramps {
        Solid::Ramp((surface - platforms) as usize).name(layout)
    } else if surface < platforms + ramps + blockers {
        format!(
            "{} top",
            Solid::Blocker((surface - platforms - ramps) as usize).name(layout)
        )
    } else {
        format!("crate lid {}", surface - platforms - ramps - blockers)
    }
}

/// Where the eye of a body with its feet at a point stands: on its own upright, as high as the
/// world's up (`up`, unit, in the feet's space) carries it `EYE_HEIGHT`, and no higher than
/// `height` (`EyeRoom::eye_height`). The client leans the rest off the upright (`eye_hold`).
pub fn eye_over(feet: Vec3, up: Vec3, height: f64) -> Vec3 {
    Vec3::new(feet.x, feet.y + rise(up.y, height), feet.z)
}

/// How far up its body's upright an eye stands: as far as the world's up, `up_y` of it along
/// the upright, carries it `EYE_HEIGHT`, at most `height`.
pub fn rise(up_y: f64, height: f64) -> f64 {
    SimMath::min(up_y * EYE_HEIGHT, height)
}

/// How far along the world's up an eye stands over its feet for that rise: `EYE_HEIGHT`, or
/// only as far as carries it `height` up its body's upright.
pub fn reach(up_y: f64, height: f64) -> f64 {
    if up_y * EYE_HEIGHT <= height {
        EYE_HEIGHT
    } else {
        height / up_y
    }
}

/// Where an eye settles under `room` (`EyeRoom::eye_height`): as high as that, a crawler's no
/// higher than `CRAWL_EYE`. The eye follows the body down where the sim makes it crawl.
pub fn settled(room: f64, crawling: bool) -> f64 {
    if crawling {
        SimMath::min(room, CRAWL_EYE)
    } else {
        room
    }
}

/// Every solid of a layout, in its order: decks, stairs, blockers.
pub fn solids(layout: &ShipLayout) -> impl Iterator<Item = Solid> {
    (0..layout.platforms.len())
        .map(Solid::Platform)
        .chain((0..layout.ramps.len()).map(Solid::Ramp))
        .chain((0..layout.blockers.len()).map(Solid::Blocker))
}

/// A solid's footprint as a rectangle in the ship's x/z plane: a round blocker's square.
pub fn footprint(layout: &ShipLayout, solid: Solid) -> Rect2 {
    match solid {
        Solid::Platform(i) => layout.platforms[i].area,
        Solid::Ramp(i) => layout.ramps[i].area,
        Solid::Blocker(i) => {
            let b = &layout.blockers[i];
            if b.shape == BlockerShape::Box {
                b.area
            } else {
                Rect2::new(
                    b.centre - Vec2::new(b.radius, b.radius),
                    Vec2::new(b.radius, b.radius) * 2.0,
                )
            }
        }
    }
}

/// A blocker's top as her layout has it: every one standing whole.
fn as_laid(_: usize, top: f64) -> f64 {
    top
}

fn holds(area: Rect2, x: f64, z: f64) -> bool {
    let end = area.end();
    x >= area.position.x && x <= end.x && z >= area.position.y && z <= end.y
}

/// Whether a solid's footprint, grown by a margin all round, is over a point.
fn over(layout: &ShipLayout, solid: Solid, x: f64, z: f64, grow: f64) -> bool {
    match solid {
        Solid::Platform(i) => holds(layout.platforms[i].area.grow(grow), x, z),
        Solid::Ramp(i) => holds(layout.ramps[i].area.grow(grow), x, z),
        Solid::Blocker(i) => {
            let blocker = &layout.blockers[i];
            match blocker.shape {
                BlockerShape::Box => holds(blocker.area.grow(grow), x, z),
                BlockerShape::Cylinder => {
                    Vec2::new(x, z).distance_to(blocker.centre) <= blocker.radius + grow
                }
            }
        }
    }
}

/// How far a solid's footprint must be grown to be over a point: 0 within it.
fn away(layout: &ShipLayout, solid: Solid, x: f64, z: f64) -> f64 {
    if let Solid::Blocker(i) = solid {
        let blocker = &layout.blockers[i];
        if blocker.shape == BlockerShape::Cylinder {
            let from = Vec2::new(x, z).distance_to(blocker.centre);
            return SimMath::max(from - blocker.radius, 0.0);
        }
    }
    let area = footprint(layout, solid);
    let end = area.end();
    let dx = SimMath::max(area.position.x - x, x - end.x);
    let dz = SimMath::max(area.position.y - z, z - end.y);
    SimMath::max(SimMath::max(dx, dz), 0.0)
}

/// A solid's underside and top as drawn at the point of it nearest a point: a stair's lowest
/// and highest within a margin along its run. A blocker's top is `top_of`'s.
fn drawn(
    layout: &ShipLayout,
    solid: Solid,
    x: f64,
    z: f64,
    grow: f64,
    top_of: &dyn Fn(usize, f64) -> f64,
) -> (f64, f64) {
    match solid {
        Solid::Platform(i) => {
            let deck = &layout.platforms[i];
            (deck.height - layout.deck_thickness, deck.height)
        }
        Solid::Ramp(i) => {
            let ramp = &layout.ramps[i];
            let (a, b) = match ramp.axis {
                RampAxis::X => (ramp.height_at(x - grow, z), ramp.height_at(x + grow, z)),
                RampAxis::Z => (ramp.height_at(x, z - grow), ramp.height_at(x, z + grow)),
            };
            (SimMath::min(a, b) - STAIR_DEPTH, SimMath::max(a, b))
        }
        Solid::Blocker(i) => {
            let blocker = &layout.blockers[i];
            let top = SimMath::max(top_of(i, blocker.top), blocker.bottom);
            (blocker.bottom, top)
        }
    }
}

/// Where a solid stands at a point, grown by a margin all round: its underside and top there, or
/// `None` where its grown footprint is not over the point. A blocker's top is `top_of`'s.
fn span(
    layout: &ShipLayout,
    solid: Solid,
    x: f64,
    z: f64,
    grow: f64,
    top_of: &dyn Fn(usize, f64) -> f64,
) -> Option<(f64, f64)> {
    if !over(layout, solid, x, z, grow) {
        return None;
    }
    let (low, high) = drawn(layout, solid, x, z, grow, top_of);
    Some((low - grow, high + grow))
}

/// 0 at 0 or under, 1 at 1 or over, eased between with no corner at either end.
fn eased(t: f64) -> f64 {
    let t = SimMath::clamp(t, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Her solids as the eye meets them, over a layout (hers, a piece's, or a frame's: Faces),
/// on a grid of square cells so a question looks only at those near its point. Built once a
/// layout; each cell's solids in layout order.
#[derive(Debug)]
pub struct EyeRoom {
    layout: Arc<ShipLayout>,
    origin: Vec2,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<Solid>>,
}

impl EyeRoom {
    /// The side of a cell, in metres.
    pub const CELL: f64 = 2.0;

    pub fn new(layout: Arc<ShipLayout>) -> Self {
        let mut bounds: Option<Rect2> = None;
        for solid in solids(&layout) {
            let area = footprint(&layout, solid).grow(DUCK_REACH);
            bounds = Some(bounds.map_or(area, |b| b.merge(area)));
        }
        let bounds = bounds.unwrap_or_default();
        let cells_of = |length: f64| ((length / Self::CELL).floor() as usize) + 1;
        let (columns, rows) = (cells_of(bounds.size.x), cells_of(bounds.size.y));
        let mut room = EyeRoom {
            origin: bounds.position,
            columns,
            rows,
            cells: vec![Vec::new(); columns * rows],
            layout: Arc::clone(&layout),
        };
        for solid in solids(&layout) {
            let area = footprint(&layout, solid).grow(DUCK_REACH);
            let (c0, r0) = room.cell_of(area.position.x, area.position.y);
            let end = area.end();
            let (c1, r1) = room.cell_of(end.x, end.y);
            for row in r0..=r1 {
                for column in c0..=c1 {
                    room.cells[row * columns + column].push(solid);
                }
            }
        }
        room
    }

    pub fn layout(&self) -> &Arc<ShipLayout> {
        &self.layout
    }

    /// The cell a point is in, held to the grid.
    fn cell_of(&self, x: f64, z: f64) -> (usize, usize) {
        let at = |v: f64, from: f64, count: usize| {
            (SimMath::max(((v - from) / Self::CELL).floor(), 0.0) as usize).min(count - 1)
        };
        (
            at(x, self.origin.x, self.columns),
            at(z, self.origin.y, self.rows),
        )
    }

    /// The solids whose footprints, grown by `DUCK_REACH`, reach the cell of a point, in layout
    /// order: every one that may be over it, or round it as near as an eye ducks for.
    pub fn near(&self, x: f64, z: f64) -> &[Solid] {
        if !x.is_finite() || !z.is_finite() {
            return &[];
        }
        let (column, row) = self.cell_of(x, z);
        &self.cells[row * self.columns + column]
    }

    /// The lowest underside of her solids more than `underfoot` over a point (layout space, up y)
    /// and how far over it that is, `None` with none; the eye has its room at `NEEDED` or more.
    /// A deck's edge within `NEAR` beside the eye is not over it: that is `clipped`'s.
    pub fn headroom(&self, feet: Vec3, underfoot: f64) -> Option<Overhead> {
        let mut lowest: Option<Overhead> = None;
        for &solid in self.near(feet.x, feet.z) {
            let Some((underside, _)) = span(&self.layout, solid, feet.x, feet.z, 0.0, &as_laid)
            else {
                continue;
            };
            let room = underside - feet.y;
            if room > underfoot && lowest.is_none_or(|l| room < l.headroom) {
                lowest = Some(Overhead {
                    solid,
                    headroom: room,
                });
            }
        }
        lowest
    }

    /// The first of her solids, in layout order, an eye is in or within `NEAR` of (in her
    /// layout's space): what the camera would draw from inside, or cut open. `None` where the
    /// eye is clear of all of them.
    pub fn clipped(&self, eye: Vec3) -> Option<Clip> {
        self.clipped_with(eye, &as_laid)
    }

    /// [`clipped`](Self::clipped) with each blocker standing to the top `top_of` gives it (its
    /// index, its layout's top): as a pose has her funnels, a fallen one's blocker standing
    /// only to where it broke off (`Surfaces::blocker_top`, `FallenFunnels::top_of`).
    pub fn clipped_with(&self, eye: Vec3, top_of: &dyn Fn(usize, f64) -> f64) -> Option<Clip> {
        for &solid in self.near(eye.x, eye.z) {
            let Some((low, high)) = span(&self.layout, solid, eye.x, eye.z, NEAR, top_of) else {
                continue;
            };
            if eye.y >= low && eye.y <= high {
                return Some(Clip {
                    solid,
                    over_underside: eye.y - (low + NEAR),
                    under_top: (high - NEAR) - eye.y,
                });
            }
        }
        None
    }

    /// How high over its feet an eye may stand (ADR 0079): `EYE_HEIGHT` where it has room, and
    /// under what is drawn low over the feet, more than `underfoot` up, `NEAR` and `DUCK_CLEAR`
    /// under its underside; never under `CRAWL_EYE`. Eased in from `DUCK_REACH` off its edge.
    pub fn eye_height(&self, feet: Vec3, underfoot: f64) -> f64 {
        self.eye_height_with(feet, underfoot, &as_laid)
    }

    /// [`eye_height`](Self::eye_height) with each blocker standing to the top `top_of` gives it,
    /// as [`clipped_with`](Self::clipped_with) has them.
    pub fn eye_height_with(
        &self,
        feet: Vec3,
        underfoot: f64,
        top_of: &dyn Fn(usize, f64) -> f64,
    ) -> f64 {
        self.under(feet, underfoot, top_of, f64::NEG_INFINITY)
    }

    /// The height an eye may stand at under her solids near its feet, those it would stand
    /// lower than `least` under left out.
    fn under(
        &self,
        feet: Vec3,
        underfoot: f64,
        top_of: &dyn Fn(usize, f64) -> f64,
        least: f64,
    ) -> f64 {
        let mut height = EYE_HEIGHT;
        for &solid in self.near(feet.x, feet.z) {
            let away = away(&self.layout, solid, feet.x, feet.z);
            if away >= DUCK_REACH {
                continue;
            }
            let (low, _) = drawn(&self.layout, solid, feet.x, feet.z, NEAR, top_of);
            // What the feet stand on or step onto is not over them.
            if low - feet.y <= underfoot {
                continue;
            }
            let under = low - NEAR - DUCK_CLEAR - feet.y;
            if under >= height || under < least {
                continue;
            }
            let off = eased((away - DUCK_FULL) / (DUCK_REACH - DUCK_FULL));
            height = SimMath::min(height, under + (EYE_HEIGHT - under) * off);
        }
        SimMath::max(height, CRAWL_EYE)
    }

    /// The lowest an eye may stand from its feet on along its `going` (metres a second) for
    /// `LOOK_AHEAD` seconds, `LOOKED` at the most: what the view starts to duck for before it
    /// is under it. Ahead, only what it stoops under (`STOOP`); sampled `DUCK_FULL` apart.
    pub fn eye_height_ahead(
        &self,
        feet: Vec3,
        going: Vec3,
        underfoot: f64,
        top_of: &dyn Fn(usize, f64) -> f64,
    ) -> f64 {
        let mut lowest = self.eye_height_with(feet, underfoot, top_of);
        let length = going.length() * LOOK_AHEAD;
        if !length.is_finite() || length < 1e-6 {
            return lowest;
        }
        let way = going * (LOOK_AHEAD * SimMath::min(1.0, LOOKED / length));
        let steps = (SimMath::min(length, LOOKED) / DUCK_FULL).ceil() as usize;
        for step in 1..=steps {
            let at = feet + way * (step as f64 / steps as f64);
            lowest = SimMath::min(lowest, self.under(at, underfoot, top_of, STOOP));
        }
        lowest
    }
}

/// The solids of each piece of hers in each frame (`EyeRoom`), kept until its layout changes:
/// what the eye check and the client's eye both ask every tick.
#[derive(Debug, Default)]
pub struct EyeRooms {
    rooms: BTreeMap<(i32, i32), EyeRoom>,
}

impl EyeRooms {
    pub fn new() -> Self {
        EyeRooms::default()
    }

    /// The solids of a piece in a frame whose layout is `layout`: built at the first asking,
    /// and again once the layout is another.
    pub fn of(&mut self, piece: i32, up: i32, layout: &Arc<ShipLayout>) -> &EyeRoom {
        let room = self
            .rooms
            .entry((piece, up))
            .or_insert_with(|| EyeRoom::new(Arc::clone(layout)));
        if !Arc::ptr_eq(room.layout(), layout) {
            *room = EyeRoom::new(Arc::clone(layout));
        }
        room
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ship_blocker::ShipBlocker;
    use crate::ship_platform::ShipPlatform;
    use crate::ship_ramp::ShipRamp;

    fn room() -> EyeRoom {
        EyeRoom::new(Arc::new(layout()))
    }

    fn layout() -> ShipLayout {
        ShipLayout {
            deck_thickness: 0.2,
            platforms: vec![
                ShipPlatform {
                    area: Rect2::from_xywh(0.0, 0.0, 10.0, 10.0),
                    height: 0.0,
                    ..ShipPlatform::default()
                },
                ShipPlatform {
                    name: "over".to_owned(),
                    area: Rect2::from_xywh(0.0, 0.0, 5.0, 10.0),
                    height: 2.0,
                    slab: true,
                    ..ShipPlatform::default()
                },
            ],
            ramps: vec![ShipRamp {
                area: Rect2::from_xywh(5.0, 0.0, 4.0, 1.0),
                axis: RampAxis::X,
                start_height: 0.0,
                end_height: 2.0,
                ..ShipRamp::default()
            }],
            blockers: vec![ShipBlocker {
                shape: BlockerShape::Cylinder,
                centre: Vec2::new(8.0, 8.0),
                radius: 0.5,
                bottom: 0.0,
                top: 3.0,
                ..ShipBlocker::default()
            }],
            ..ShipLayout::default()
        }
    }

    #[test]
    fn headroom_is_to_the_slab_underside() {
        let over = room()
            .headroom(Vec3::new(1.0, 0.0, 1.0), 0.35)
            .expect("a deck over");
        assert_eq!(over.solid, Solid::Platform(1));
        assert!((over.headroom - 1.8).abs() < 1e-9);
        assert!(room().headroom(Vec3::new(7.0, 0.0, 5.0), 0.35).is_none());
    }

    #[test]
    fn an_eye_through_a_slab_is_clipped_and_one_under_it_is_not() {
        let l = room();
        let through = l.clipped(Vec3::new(1.0, 1.9, 1.0)).expect("in the slab");
        assert_eq!(through.solid, Solid::Platform(1));
        assert!(through.over_underside > 0.0);
        assert_eq!(
            l.clipped(Vec3::new(1.0, 1.76, 1.0)).map(|c| c.solid),
            Some(Solid::Platform(1))
        );
        assert!(l.clipped(Vec3::new(1.0, 1.7, 1.0)).is_none());
        // Beside the slab's edge, within the near plane of it.
        assert!(l.clipped(Vec3::new(5.03, 1.9, 5.0)).is_some());
        assert!(l.clipped(Vec3::new(5.1, 1.9, 5.0)).is_none());
    }

    #[test]
    fn a_round_blocker_clips_within_its_radius_and_the_near_plane() {
        let l = room();
        assert_eq!(
            l.clipped(Vec3::new(8.54, 1.6, 8.0)).map(|c| c.solid),
            Some(Solid::Blocker(0))
        );
        assert!(l.clipped(Vec3::new(8.6, 1.6, 8.0)).is_none());
    }

    #[test]
    fn a_blocker_cut_down_clips_only_to_its_top_as_given() {
        // A fallen funnel's blocker stands only to where it broke off: an eye in what was its
        // round is clear of it over that (the soak's freighter and small Titanic, 2026-12-08).
        let l = room();
        let eye = Vec3::new(8.0, 1.6, 8.0);
        assert_eq!(l.clipped(eye).map(|c| c.solid), Some(Solid::Blocker(0)));
        let broken_at = |blocker: usize, top: f64| if blocker == 0 { 0.5 } else { top };
        assert!(l.clipped_with(eye, &broken_at).is_none());
        let low = Vec3::new(8.0, 0.4, 8.0);
        assert_eq!(
            l.clipped_with(low, &broken_at).map(|c| c.solid),
            Some(Solid::Blocker(0))
        );
        // Never cut under its bottom.
        let gone = |_: usize, _: f64| -100.0;
        assert!(l.clipped_with(eye, &gone).is_none());
    }

    #[test]
    fn a_stair_clips_an_eye_in_its_treads() {
        let l = room();
        // Half-way up the stair its treads are at 1.0.
        assert_eq!(
            l.clipped(Vec3::new(7.0, 0.9, 0.5)).map(|c| c.solid),
            Some(Solid::Ramp(0))
        );
        assert!(l.clipped(Vec3::new(7.0, 0.6, 0.5)).is_none());
    }

    /// A step's height, as her rules have it.
    const STEP: f64 = 0.35;

    /// A deck at 0 from x 0 to 20, with a deck over it from x 0 to 5 whose top is `top` up,
    /// and a stair from x 12 to 16 rising from 1.5 to 3.5.
    fn low(top: f64) -> EyeRoom {
        EyeRoom::new(Arc::new(ShipLayout {
            deck_thickness: 0.2,
            platforms: vec![
                ShipPlatform {
                    area: Rect2::from_xywh(0.0, 0.0, 20.0, 10.0),
                    height: 0.0,
                    ..ShipPlatform::default()
                },
                ShipPlatform {
                    area: Rect2::from_xywh(0.0, 0.0, 5.0, 10.0),
                    height: top,
                    slab: true,
                    ..ShipPlatform::default()
                },
            ],
            ramps: vec![ShipRamp {
                area: Rect2::from_xywh(12.0, 0.0, 4.0, 1.0),
                axis: RampAxis::X,
                start_height: 1.5,
                end_height: 3.5,
                ..ShipRamp::default()
            }],
            ..ShipLayout::default()
        }))
    }

    fn feet(x: f64) -> Vec3 {
        Vec3::new(x, 0.0, 5.0)
    }

    #[test]
    fn an_eye_with_room_to_stand_stands() {
        // Nothing over it; a deck whose underside leaves it NEEDED and more; and one just under.
        assert_eq!(low(1.75).eye_height(feet(10.0), STEP), EYE_HEIGHT);
        assert_eq!(low(2.0).eye_height(feet(1.0), STEP), EYE_HEIGHT);
        let needed = NEEDED + DUCK_CLEAR + 0.2;
        assert_eq!(low(needed + 1e-9).eye_height(feet(1.0), STEP), EYE_HEIGHT);
        assert!(low(needed - 0.01).eye_height(feet(1.0), STEP) < EYE_HEIGHT);
    }

    #[test]
    fn under_a_low_deck_the_eye_ducks_clear_of_its_underside() {
        // Its underside 1.55 over the feet: the near plane and the margin under that.
        let room = low(1.75);
        let height = room.eye_height(feet(1.0), STEP);
        assert!(
            (height - (1.55 - NEAR - DUCK_CLEAR)).abs() < 1e-9,
            "{height}"
        );
        let eye = eye_over(feet(1.0), Vec3::UP, height);
        assert!(room.clipped(eye).is_none());
        // Standing, it would be in the slab.
        let upright = eye_over(feet(1.0), Vec3::UP, EYE_HEIGHT);
        assert_eq!(
            room.clipped(upright).map(|c| c.solid),
            Some(Solid::Platform(1))
        );
    }

    #[test]
    fn in_a_crawl_space_the_eye_follows_the_body_down() {
        // A metre deep, 0.8 as drawn: the eye may stand under its deck, and a crawler's does
        // at CRAWL_EYE.
        let room = low(1.0);
        let height = room.eye_height(feet(1.0), STEP);
        assert!((height - 0.7).abs() < 1e-9, "{height}");
        assert_eq!(settled(height, true), CRAWL_EYE);
        assert_eq!(settled(height, false), height);
        for height in [height, CRAWL_EYE] {
            let eye = eye_over(feet(1.0), Vec3::UP, height);
            assert!(room.clipped(eye).is_none(), "{height}");
        }
        // The lowest the sim lets a body into, 0.8 deep and 0.6 as drawn: still clear.
        let lowest = low(0.8);
        let height = lowest.eye_height(feet(1.0), STEP);
        assert!((height - CRAWL_EYE).abs() < 1e-9, "{height}");
        let eye = eye_over(feet(1.0), Vec3::UP, height);
        assert!(lowest.clipped(eye).is_none());
        assert_eq!(settled(0.4, true), 0.4);
    }

    #[test]
    fn the_eye_never_ducks_under_a_crawlers() {
        // Lower than the sim lets a body into: the eye stops at CRAWL_EYE, and is clipped.
        let room = low(0.7);
        let height = room.eye_height(feet(1.0), STEP);
        assert_eq!(height, CRAWL_EYE);
        assert!(room
            .clipped(eye_over(feet(1.0), Vec3::UP, height))
            .is_some());
        for top in [0.4, 0.6, 0.9, 1.2, 1.6, 1.9, 2.5] {
            for x in [0.0, 2.0, 4.9, 5.1, 5.3, 6.0] {
                let height = low(top).eye_height(feet(x), STEP);
                assert!((CRAWL_EYE..=EYE_HEIGHT).contains(&height), "{top} {x}");
            }
        }
    }

    #[test]
    fn the_eye_ducks_evenly_as_its_feet_come_under_a_decks_edge() {
        for top in [1.75, 1.0] {
            let room = low(top);
            let under = room.eye_height(feet(4.0), STEP);
            // Standing until DUCK_REACH off the edge, ducked all the way from DUCK_FULL off it.
            assert_eq!(
                room.eye_height(feet(5.0 + DUCK_REACH + 0.001), STEP),
                EYE_HEIGHT
            );
            assert!(room.eye_height(feet(5.0 + DUCK_REACH - 0.01), STEP) < EYE_HEIGHT);
            assert!((room.eye_height(feet(5.0 + DUCK_FULL), STEP) - under).abs() < 1e-9);
            // No jump on the way in, a centimetre a step, and never back up.
            let steepest = 1.5 * (EYE_HEIGHT - under) / (DUCK_REACH - DUCK_FULL);
            let mut last = EYE_HEIGHT;
            for i in 0..=200 {
                let x = 6.0 - i as f64 * 0.01;
                let height = room.eye_height(feet(x), STEP);
                assert!(height <= last + 1e-12, "{top} at {x}: up again");
                assert!(
                    last - height <= steepest * 0.01 + 1e-9,
                    "{top} at {x}: {last} to {height}"
                );
                // Wherever its edge is within the near plane, the eye is clear of it.
                let eye = eye_over(feet(x), Vec3::UP, height);
                assert!(room.clipped(eye).is_none(), "{top} at {x}");
                last = height;
            }
        }
    }

    #[test]
    fn what_the_feet_stand_on_or_step_onto_is_not_ducked_for() {
        // On the upper deck; and beside a deck a step up, its slab at the shins.
        assert_eq!(
            low(1.0).eye_height(Vec3::new(1.0, 1.0, 5.0), STEP),
            EYE_HEIGHT
        );
        assert_eq!(low(0.3).eye_height(feet(5.1), STEP), EYE_HEIGHT);
        assert_eq!(low(0.3).eye_height(feet(4.0), STEP), EYE_HEIGHT);
        // A blocker from the deck up, beside the feet: a wall, nothing to duck under.
        assert_eq!(
            room().eye_height(Vec3::new(8.6, 0.0, 8.0), STEP),
            EYE_HEIGHT
        );
    }

    #[test]
    fn under_a_stair_the_eye_ducks_under_its_stringers() {
        // Its treads at 1.5 + (x - 12) / 2, drawn STAIR_DEPTH deep; the lower within NEAR.
        let room = low(3.0);
        let at = Vec3::new(12.5, 0.0, 0.5);
        let underside = 1.5 + (0.5 - NEAR) / 2.0 - STAIR_DEPTH;
        let height = room.eye_height(at, STEP);
        assert!(
            (height - (underside - NEAR - DUCK_CLEAR)).abs() < 1e-9,
            "{height}"
        );
        assert!(room.clipped(eye_over(at, Vec3::UP, height)).is_none());
        assert_eq!(
            room.clipped(eye_over(at, Vec3::UP, EYE_HEIGHT))
                .map(|c| c.solid),
            Some(Solid::Ramp(0))
        );
        // Further up its run there is room; and on its treads it is underfoot.
        assert_eq!(room.eye_height(Vec3::new(14.0, 0.0, 0.5), STEP), EYE_HEIGHT);
        assert_eq!(room.eye_height(Vec3::new(14.0, 2.5, 0.5), STEP), EYE_HEIGHT);
    }

    #[test]
    fn a_blocker_cut_down_is_ducked_under_only_to_its_bottom() {
        // A beam overhead from 1.5 up: ducked under, as it stands or cut down to its bottom.
        let mut beamed = layout();
        beamed.blockers[0].bottom = 1.5;
        let room = EyeRoom::new(Arc::new(beamed));
        let at = Vec3::new(8.0, 0.0, 8.0);
        let height = room.eye_height(at, STEP);
        assert!(
            (height - (1.5 - NEAR - DUCK_CLEAR)).abs() < 1e-9,
            "{height}"
        );
        let gone = |_: usize, _: f64| -100.0;
        assert_eq!(room.eye_height_with(at, STEP, &gone), height);
        assert!(room
            .clipped_with(eye_over(at, Vec3::UP, height), &gone)
            .is_none());
    }

    #[test]
    fn an_eye_leant_by_her_list_ducks_only_as_far_as_it_still_has_to() {
        // Upright it rises 1.6; listing, the world's up carries it less up its own upright.
        assert_eq!(rise(1.0, EYE_HEIGHT), EYE_HEIGHT);
        assert_eq!(rise(1.0, 1.45), 1.45);
        assert!((rise(0.8, 1.45) - 1.28).abs() < 1e-12);
        assert_eq!(rise(0.95, 1.45), 1.45);
        let eye = eye_over(feet(1.0), Vec3::new(0.6, 0.8, 0.0), 1.45);
        assert!((eye - Vec3::new(1.0, 1.28, 5.0)).length() < 1e-12);
        // As far along the world's up as carries it that far up its upright.
        for (up_y, height) in [
            (1.0, 1.6),
            (1.0, 1.45),
            (0.8, 1.45),
            (0.95, 1.45),
            (0.5, 0.5),
        ] {
            let along = reach(up_y, height);
            assert!((along * up_y - rise(up_y, height)).abs() < 1e-12);
            assert!(along <= EYE_HEIGHT);
        }
        assert_eq!(reach(-0.2, 1.45), EYE_HEIGHT);
    }

    #[test]
    fn the_eye_looks_ahead_along_its_going_for_what_it_will_duck_under() {
        let room = low(1.75);
        let under = room.eye_height(feet(1.0), STEP);
        let ahead = |x: f64, going: f64| {
            room.eye_height_ahead(feet(x), Vec3::new(going, 0.0, 0.0), STEP, &as_laid)
        };
        // A metre off the edge, walking in at 5 m/s: it will be under within LOOK_AHEAD.
        assert_eq!(ahead(6.0, -5.0), under);
        // Standing there, walking away, or too far off yet: nothing to duck for.
        assert_eq!(ahead(6.0, 0.0), EYE_HEIGHT);
        assert_eq!(ahead(6.0, 5.0), EYE_HEIGHT);
        assert_eq!(ahead(7.0, -5.0), EYE_HEIGHT);
        // However fast, no farther than LOOKED; and never higher than where it is.
        assert_eq!(ahead(5.0 + LOOKED + 0.5, -100.0), EYE_HEIGHT);
        assert_eq!(ahead(5.0 + LOOKED, -100.0), under);
        assert_eq!(ahead(1.0, 5.0), under);
        assert_eq!(ahead(1.0, f64::NAN), under);
        // A deck at the chest, or a crawl space: what holds a body back, or has it crawl, is
        // not ducked for from afar, only once the feet are under its edge.
        for top in [1.0, 1.2, 1.5] {
            let room = low(top);
            let going = Vec3::new(-5.0, 0.0, 0.0);
            assert_eq!(
                room.eye_height_ahead(feet(6.0), going, STEP, &as_laid),
                EYE_HEIGHT,
                "{top}"
            );
            let at_its_edge = room.eye_height_ahead(feet(5.1), going, STEP, &as_laid);
            assert!(at_its_edge < STOOP, "{top}: {at_its_edge}");
            assert_eq!(at_its_edge, room.eye_height(feet(5.1), STEP), "{top}");
        }
    }

    #[test]
    fn each_pieces_solids_are_kept_until_its_layout_is_another() {
        let mut rooms = EyeRooms::new();
        let (a, b) = (Arc::new(layout()), Arc::new(layout()));
        let first = rooms.of(0, 0, &a) as *const EyeRoom;
        assert!(Arc::ptr_eq(rooms.of(0, 0, &a).layout(), &a));
        assert_eq!(rooms.of(0, 0, &a) as *const EyeRoom, first);
        assert!(Arc::ptr_eq(rooms.of(0, 0, &b).layout(), &b));
        assert!(Arc::ptr_eq(rooms.of(1, 0, &a).layout(), &a));
        assert!(Arc::ptr_eq(rooms.of(0, 0, &b).layout(), &b));
    }

    #[test]
    fn surfaces_are_named_by_their_numbers() {
        let l = layout();
        assert_eq!(surface_name(&l, 1), "platform 1 \"over\"");
        assert_eq!(surface_name(&l, 2), "ramp 0");
        assert_eq!(surface_name(&l, 3), "blocker 0 top");
        assert_eq!(surface_name(&l, 4), "crate lid 0");
    }
}
