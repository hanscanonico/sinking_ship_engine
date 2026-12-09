//! Where a seat's eye stands over its feet, and whether her solids clip it (ADR 0054): the one
//! answer the client's eye, the layout's headroom test, the soak and the replay checker share.
//! The sim's own bodies meet her as its rules have her (a deck's underside at its height, a
//! stair a solid wedge); the eye meets her as she is drawn — a deck a slab `deck_thickness`
//! deep under its top, a stair its treads and its stringers `STAIR_DEPTH` deep under them, a
//! blocker from its bottom to its top — and the camera sees nothing nearer than `NEAR`. An eye
//! within `NEAR` of any of those is drawn from inside her: a floor seen through.
//!
//! Engine-free and in layout order: the same answer on every machine.

use crate::rect2::Rect2;
use crate::ship_blocker::BlockerShape;
use crate::ship_layout::ShipLayout;
use crate::ship_ramp::RampAxis;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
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

/// Where the eye of a body with its feet at a point stands, on its own upright, the world's up
/// (`up`, unit, in the same space as the feet) carrying it `EYE_HEIGHT`: as high over the feet
/// as that up rises along the body's. The camera leans the rest of the way off the upright,
/// toward her high side, only as far as no wall stands (the client's `eye_hold`).
pub fn eye_over(feet: Vec3, up: Vec3) -> Vec3 {
    Vec3::new(feet.x, feet.y + up.y * EYE_HEIGHT, feet.z)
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

/// Where a solid stands at a point, grown by a margin all round: its underside and its top
/// there, or `None` where its footprint, so grown, is not over the point. A stair grown is
/// as low and as high as it is within the margin along its run. A blocker stands to the top
/// `top_of` gives it (its index, its layout's top), never under its bottom.
fn span(
    layout: &ShipLayout,
    solid: Solid,
    x: f64,
    z: f64,
    grow: f64,
    top_of: &dyn Fn(usize, f64) -> f64,
) -> Option<(f64, f64)> {
    match solid {
        Solid::Platform(i) => {
            let deck = &layout.platforms[i];
            holds(deck.area.grow(grow), x, z).then_some({
                (
                    deck.height - layout.deck_thickness - grow,
                    deck.height + grow,
                )
            })
        }
        Solid::Ramp(i) => {
            let ramp = &layout.ramps[i];
            if !holds(ramp.area.grow(grow), x, z) {
                return None;
            }
            let (a, b) = match ramp.axis {
                RampAxis::X => (ramp.height_at(x - grow, z), ramp.height_at(x + grow, z)),
                RampAxis::Z => (ramp.height_at(x, z - grow), ramp.height_at(x, z + grow)),
            };
            Some((
                SimMath::min(a, b) - STAIR_DEPTH - grow,
                SimMath::max(a, b) + grow,
            ))
        }
        Solid::Blocker(i) => {
            let blocker = &layout.blockers[i];
            let over = match blocker.shape {
                BlockerShape::Box => holds(blocker.area.grow(grow), x, z),
                BlockerShape::Cylinder => {
                    Vec2::new(x, z).distance_to(blocker.centre) <= blocker.radius + grow
                }
            };
            let top = SimMath::max(top_of(i, blocker.top), blocker.bottom);
            over.then_some((blocker.bottom - grow, top + grow))
        }
    }
}

/// Her solids as the eye meets them, over a layout (hers, a piece's, or a frame's: Faces),
/// on a grid of square cells so a question looks only at those near its point. Built once a
/// layout; each cell's solids in layout order.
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
            let area = footprint(&layout, solid).grow(NEAR);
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
            let area = footprint(&layout, solid).grow(NEAR);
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

    /// The solids whose footprints, grown by NEAR, reach the cell of a point, in layout order:
    /// every one that may be over it, or round it within NEAR.
    pub fn near(&self, x: f64, z: f64) -> &[Solid] {
        if !x.is_finite() || !z.is_finite() {
            return &[];
        }
        let (column, row) = self.cell_of(x, z);
        &self.cells[row * self.columns + column]
    }

    /// The lowest of her solids over a point (in her layout's space, its frame's up its y):
    /// the lowest underside more than `underfoot` over it of any deck's slab, stair or blocker
    /// whose footprint is over it, and how far over the point that is; `None` with nothing over
    /// it. The eye over the point has its room where this is `NEEDED` or more. What stands
    /// round the feet, under them or within `underfoot` of them — the floor itself, a wall
    /// beside them, a stair's foot a step up — is not over them, as the sim's ceiling has it
    /// (`Surfaces::ceiling`, a body's `step_height`); nor is a deck's edge beside the eye,
    /// within `NEAR` of it: an eye in or by one of those is `clipped`'s.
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

    #[test]
    fn surfaces_are_named_by_their_numbers() {
        let l = layout();
        assert_eq!(surface_name(&l, 1), "platform 1 \"over\"");
        assert_eq!(surface_name(&l, 2), "ramp 0");
        assert_eq!(surface_name(&l, 3), "blocker 0 top");
        assert_eq!(surface_name(&l, 4), "crate lid 0");
    }
}
