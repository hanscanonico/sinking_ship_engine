//! A seat's eye ducked under what is low (ADR 0079) and clipped by her solids (ADR 0054).

use crate::rect2::Rect2;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_layout::ShipLayout;
use crate::ship_ramp::RampAxis;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Metres (Unity's `MatchView.EyeHeight`).
pub const EYE_HEIGHT: f64 = 1.6;

/// Metres: what is nearer the camera is not drawn, and what is behind it shows through.
pub const NEAR: f64 = 0.05;

/// Its stringers' depth.
pub const STAIR_DEPTH: f64 = 0.25;

pub const NEEDED: f64 = EYE_HEIGHT + NEAR;

/// Past the near plane (ADR 0079).
pub const DUCK_CLEAR: f64 = 0.05;

/// The near plane and a tick's walk, so the way drawn between two ticks is ducked too.
pub const DUCK_FULL: f64 = 0.22;

/// Under a body's radius: a body a solid holds back never ducks for it.
pub const DUCK_REACH: f64 = 0.38;

/// Clear in the lowest space the sim lets a body into, 0.8 m under a deck drawn 0.2 m deep.
pub const CRAWL_EYE: f64 = 0.5;

/// The floor of every duck: under a floor's edge by a stair's low side a crawler has less room.
pub const SQUEEZED_EYE: f64 = 0.25;

/// What an eye would stand lower under, it does not duck for before it is under it.
pub const STOOP: f64 = 1.3;

/// Seconds.
pub const LOOK_AHEAD: f64 = 0.25;

/// Metres, however fast it goes.
pub const LOOKED: f64 = 1.76;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Solid {
    Platform(usize),
    Ramp(usize),
    Blocker(usize),
}

impl Solid {
    /// `platform 46 "cabin floor"`, `ramp 20`, `blocker 3`.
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
                layout.stands(i).map_or("", |b| b.name.as_str()),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overhead {
    pub solid: Solid,
    pub headroom: f64,
}

/// `over_underside` is positive where the eye is through the underside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub solid: Solid,
    pub over_underside: f64,
    pub under_top: f64,
}

/// Surfaces numbers platforms, then ramps, then blocker tops, then crates' lids.
pub fn surface_name(layout: &ShipLayout, surface: i32) -> String {
    let platforms = layout.platforms.len() as i32;
    let ramps = layout.ramps.len() as i32;
    let blockers = layout.standing().count() as i32;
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

/// On its own upright; the client leans the rest off it (`eye_hold`).
pub fn eye_over(feet: Vec3, up: Vec3, height: f64) -> Vec3 {
    Vec3::new(feet.x, feet.y + rise(up.y, height), feet.z)
}

pub fn rise(up_y: f64, height: f64) -> f64 {
    SimMath::min(up_y * EYE_HEIGHT, height)
}

/// Along the world's up, for that rise.
pub fn reach(up_y: f64, height: f64) -> f64 {
    if up_y * EYE_HEIGHT <= height {
        EYE_HEIGHT
    } else {
        height / up_y
    }
}

pub fn settled(room: f64, crawling: bool) -> f64 {
    if crawling {
        SimMath::min(room, CRAWL_EYE)
    } else {
        room
    }
}

pub fn solids(layout: &ShipLayout) -> impl Iterator<Item = Solid> + use<'_> {
    (0..layout.platforms.len())
        .map(Solid::Platform)
        .chain((0..layout.ramps.len()).map(Solid::Ramp))
        .chain(
            layout
                .standing()
                .enumerate()
                .filter(|(_, blocker)| blocker.is_solid())
                .map(|(i, _)| Solid::Blocker(i)),
        )
}

fn standing(layout: &ShipLayout, index: usize) -> &ShipBlocker {
    layout.stands(index).expect("one that stands in her")
}

/// A round blocker's is its square.
pub fn footprint(layout: &ShipLayout, solid: Solid) -> Rect2 {
    match solid {
        Solid::Platform(i) => layout.platforms[i].area,
        Solid::Ramp(i) => layout.ramps[i].area,
        Solid::Blocker(i) => {
            let b = standing(layout, i);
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

fn as_laid(_: usize, top: f64) -> f64 {
    top
}

fn holds(area: Rect2, x: f64, z: f64) -> bool {
    let end = area.end();
    x >= area.position.x && x <= end.x && z >= area.position.y && z <= end.y
}

fn over(layout: &ShipLayout, solid: Solid, x: f64, z: f64, grow: f64) -> bool {
    match solid {
        Solid::Platform(i) => holds(layout.platforms[i].area.grow(grow), x, z),
        Solid::Ramp(i) => holds(layout.ramps[i].area.grow(grow), x, z),
        Solid::Blocker(i) => {
            let blocker = standing(layout, i);
            match blocker.shape {
                BlockerShape::Box => holds(blocker.area.grow(grow), x, z),
                BlockerShape::Cylinder => {
                    Vec2::new(x, z).distance_to(blocker.centre) <= blocker.radius + grow
                }
            }
        }
    }
}

fn away(layout: &ShipLayout, solid: Solid, x: f64, z: f64) -> f64 {
    if let Solid::Blocker(i) = solid {
        let blocker = standing(layout, i);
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

/// Underside and top as drawn; a stair's lowest and highest within `grow` along its run.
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
            let blocker = standing(layout, i);
            let top = SimMath::max(top_of(i, blocker.top), blocker.bottom);
            (blocker.bottom, top)
        }
    }
}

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

/// Smoothstep.
fn eased(t: f64) -> f64 {
    let t = SimMath::clamp(t, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A layout's solids (hers, a piece's or a frame's: Faces) on a grid, so a question looks near.
#[derive(Debug)]
pub struct EyeRoom {
    layout: Arc<ShipLayout>,
    origin: Vec2,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<Solid>>,
}

impl EyeRoom {
    /// Metres.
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

    fn cell_of(&self, x: f64, z: f64) -> (usize, usize) {
        let at = |v: f64, from: f64, count: usize| {
            (SimMath::max(((v - from) / Self::CELL).floor(), 0.0) as usize).min(count - 1)
        };
        (
            at(x, self.origin.x, self.columns),
            at(z, self.origin.y, self.rows),
        )
    }

    /// Footprints grown by `DUCK_REACH`: all that may be over a point or near enough to duck for.
    pub fn near(&self, x: f64, z: f64) -> &[Solid] {
        if !x.is_finite() || !z.is_finite() {
            return &[];
        }
        let (column, row) = self.cell_of(x, z);
        &self.cells[row * self.columns + column]
    }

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

    /// The first solid, in layout order, the eye is in or within `NEAR` of.
    pub fn clipped(&self, eye: Vec3) -> Option<Clip> {
        self.clipped_with(eye, &as_laid)
    }

    /// A fallen funnel's blocker stands only to where it broke off (`FallenFunnels::top_of`).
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

    /// ADR 0079: `NEAR` and `DUCK_CLEAR` under what is low, eased in from `DUCK_REACH` off its edge.
    pub fn eye_height(&self, feet: Vec3, underfoot: f64) -> f64 {
        self.eye_height_with(feet, underfoot, &as_laid)
    }

    pub fn eye_height_with(
        &self,
        feet: Vec3,
        underfoot: f64,
        top_of: &dyn Fn(usize, f64) -> f64,
    ) -> f64 {
        self.under(feet, underfoot, top_of, f64::NEG_INFINITY)
    }

    /// Solids the eye would stand lower than `least` under are left out.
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
        SimMath::max(height, SQUEEZED_EYE)
    }

    /// `going` in m/s; ahead it ducks only for what it stoops under, sampled `DUCK_FULL` apart.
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

/// Kept until a piece's layout changes: the eye check and the client's eye ask every tick.
#[derive(Debug, Default)]
pub struct EyeRooms {
    rooms: BTreeMap<(i32, i32), EyeRoom>,
}

impl EyeRooms {
    pub fn new() -> Self {
        EyeRooms::default()
    }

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
        // The soak's freighter and small Titanic, 2026-12-08: an eye where a funnel stood.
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

    const STEP: f64 = 0.35;

    /// A deck over x 0 to 5 with its top `top` up; a stair over x 12 to 16 from 1.5 to 3.5.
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
        assert_eq!(low(1.75).eye_height(feet(10.0), STEP), EYE_HEIGHT);
        assert_eq!(low(2.0).eye_height(feet(1.0), STEP), EYE_HEIGHT);
        let needed = NEEDED + DUCK_CLEAR + 0.2;
        assert_eq!(low(needed + 1e-9).eye_height(feet(1.0), STEP), EYE_HEIGHT);
        assert!(low(needed - 0.01).eye_height(feet(1.0), STEP) < EYE_HEIGHT);
    }

    #[test]
    fn under_a_low_deck_the_eye_ducks_clear_of_its_underside() {
        // Its underside 1.55 over the feet.
        let room = low(1.75);
        let height = room.eye_height(feet(1.0), STEP);
        assert!(
            (height - (1.55 - NEAR - DUCK_CLEAR)).abs() < 1e-9,
            "{height}"
        );
        let eye = eye_over(feet(1.0), Vec3::UP, height);
        assert!(room.clipped(eye).is_none());
        let upright = eye_over(feet(1.0), Vec3::UP, EYE_HEIGHT);
        assert_eq!(
            room.clipped(upright).map(|c| c.solid),
            Some(Solid::Platform(1))
        );
    }

    #[test]
    fn in_a_crawl_space_the_eye_follows_the_body_down() {
        // A metre deep, 0.8 as drawn.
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
    fn under_less_than_a_crawlers_room_the_eye_ducks_on_and_is_clear() {
        // Lower than a crawl space, as by a stair's low side under a floor's edge (ADR 0308).
        for top in [0.7, 0.6, 0.56] {
            let room = low(top);
            let height = room.eye_height(feet(1.0), STEP);
            assert!(
                (SQUEEZED_EYE..CRAWL_EYE).contains(&height),
                "{top}: {height}"
            );
            let clipped = room.clipped(eye_over(feet(1.0), Vec3::UP, height));
            assert!(clipped.is_none(), "{top}: {height}");
        }
        // What is a step up or less is stood on, not ducked under: no duck goes under its floor.
        const { assert!(SQUEEZED_EYE <= STEP - NEAR - DUCK_CLEAR + 1e-9) };
        for top in [0.4, 0.6, 0.9, 1.2, 1.6, 1.9, 2.5] {
            for x in [0.0, 2.0, 4.9, 5.1, 5.3, 6.0] {
                let height = low(top).eye_height(feet(x), STEP);
                assert!((SQUEEZED_EYE..=EYE_HEIGHT).contains(&height), "{top} {x}");
            }
        }
    }

    #[test]
    fn the_eye_ducks_evenly_as_its_feet_come_under_a_decks_edge() {
        for top in [1.75, 1.0] {
            let room = low(top);
            let under = room.eye_height(feet(4.0), STEP);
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
                let eye = eye_over(feet(x), Vec3::UP, height);
                assert!(room.clipped(eye).is_none(), "{top} at {x}");
                last = height;
            }
        }
    }

    #[test]
    fn what_the_feet_stand_on_or_step_onto_is_not_ducked_for() {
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
        assert_eq!(room.eye_height(Vec3::new(14.0, 0.0, 0.5), STEP), EYE_HEIGHT);
        assert_eq!(room.eye_height(Vec3::new(14.0, 2.5, 0.5), STEP), EYE_HEIGHT);
    }

    #[test]
    fn a_blocker_cut_down_is_ducked_under_only_to_its_bottom() {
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
        assert_eq!(rise(1.0, EYE_HEIGHT), EYE_HEIGHT);
        assert_eq!(rise(1.0, 1.45), 1.45);
        assert!((rise(0.8, 1.45) - 1.28).abs() < 1e-12);
        assert_eq!(rise(0.95, 1.45), 1.45);
        let eye = eye_over(feet(1.0), Vec3::new(0.6, 0.8, 0.0), 1.45);
        assert!((eye - Vec3::new(1.0, 1.28, 5.0)).length() < 1e-12);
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
        assert_eq!(ahead(6.0, 0.0), EYE_HEIGHT);
        assert_eq!(ahead(6.0, 5.0), EYE_HEIGHT);
        assert_eq!(ahead(7.0, -5.0), EYE_HEIGHT);
        // However fast, no farther than LOOKED; and never higher than where it is.
        assert_eq!(ahead(5.0 + LOOKED + 0.5, -100.0), EYE_HEIGHT);
        assert_eq!(ahead(5.0 + LOOKED, -100.0), under);
        assert_eq!(ahead(1.0, 5.0), under);
        assert_eq!(ahead(1.0, f64::NAN), under);
        // What holds a body back or has it crawl is ducked for only once the feet are under it.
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
