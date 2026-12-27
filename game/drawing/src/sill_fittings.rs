//! A bulkhead's top standing a little over a deck, drawn as the sill her water is held by.

use crate::fittings::{Coats, Fittings};
use crate::paint::Finish;
use crate::stands::stand_scaled;
use glam::Vec3 as GVec3;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::OpeningKind;

/// Metres over a floor: lower is no step to draw, higher is one no body could walk through.
pub const LOWEST: f64 = 0.04;
pub const HIGHEST: f64 = 0.2;
const STEP: f64 = 0.25;
/// Metres either side of the bulkhead a floor is looked for.
const ASIDE: f64 = 0.2;
const MODEL_HIGH: f32 = 0.014;

/// A stretch of sill: where it starts in her plan, how long, its floor and its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sill {
    /// 0 across her (a bulkhead at one x), 2 along her.
    pub axis: usize,
    pub at: f64,
    pub from: f64,
    pub long: f64,
    pub floor: f64,
    pub top: f64,
}

pub fn dress(fittings: &mut Fittings) {
    for sill in sills(fittings.layout()) {
        let (start, across, outward) = if sill.axis == 0 {
            (
                GVec3::new(sill.at as f32, sill.floor as f32, sill.from as f32),
                GVec3::Z,
                GVec3::X,
            )
        } else {
            (
                GVec3::new(sill.from as f32, sill.floor as f32, sill.at as f32),
                GVec3::X,
                GVec3::Z,
            )
        };
        let scale = GVec3::new(
            sill.long as f32,
            1.0,
            (sill.top - sill.floor) as f32 / MODEL_HIGH,
        );
        let inside = fittings.inside(start + across * (sill.long as f32 * 0.5) + GVec3::Y * 0.5);
        // Painted as her bulkheads are: bare, it read as the dark face of a slab of water.
        let painted = Coats {
            recoated: vec![(Finish::Iron, Finish::White)],
            ..Coats::default()
        };
        fittings.add_coated(
            "steel_sill",
            stand_scaled(start, across, outward, GVec3::Y, scale),
            inside,
            painted,
        );
    }
}

pub fn sills(layout: &ShipLayout) -> Vec<Sill> {
    let Some(structure) = &layout.structure else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for opening in &structure.openings {
        let axis = opening.facing();
        if opening.kind != OpeningKind::OverWall || (axis != 0 && axis != 2) {
            continue;
        }
        let axis = axis as usize;
        let across = 2 - axis;
        let top = opening.centre.y - opening.size.y * 0.5;
        let low = opening.centre[across] - opening.size[across] * 0.5;
        let steps = (opening.size[across] / STEP).floor() as usize;
        let mut run: Option<Sill> = None;
        for step in 0..=steps {
            let along = low + (step as f64 + 0.5) * STEP;
            let floor = (step < steps)
                .then(|| floor_under(layout, axis, opening.centre[axis], along, top))
                .flatten();
            match (&mut run, floor) {
                (Some(sill), Some(floor)) if sill.floor == floor => sill.long += STEP,
                _ => {
                    found.extend(run.take());
                    run = floor.map(|floor| Sill {
                        axis,
                        at: opening.centre[axis],
                        from: along - STEP * 0.5,
                        long: STEP,
                        floor,
                        top,
                    });
                }
            }
        }
    }
    found
}

/// The floor both sides of the bulkhead share there, if its top stands a sill's height over it.
fn floor_under(layout: &ShipLayout, axis: usize, at: f64, along: f64, top: f64) -> Option<f64> {
    let point = |off: f64| {
        if axis == 0 {
            (at + off, along)
        } else {
            (along, at + off)
        }
    };
    let floor_at = |(x, z): (f64, f64)| {
        layout
            .platforms
            .iter()
            .filter(|p| (LOWEST..=HIGHEST).contains(&(top - p.height)) && p.contains(x, z))
            .map(|p| p.height)
            .next()
    };
    let floor = floor_at(point(-ASIDE))?;
    if floor_at(point(ASIDE)) != Some(floor) {
        return None;
    }
    let (x, z) = point(0.0);
    // A wall along the bulkhead hides it though it stands a little off its line.
    let aside = if axis == 0 {
        (STEP * 0.5, 0.0)
    } else {
        (0.0, STEP * 0.5)
    };
    let stands = |blocker: &ShipBlocker| {
        blocker.bottom < top
            && blocker.top > floor + 0.02
            && match blocker.shape {
                BlockerShape::Box => {
                    let end = blocker.area.end();
                    let (from, to) = (blocker.area.position, end);
                    x >= from.x - aside.0
                        && x <= to.x + aside.0
                        && z >= from.y - aside.1
                        && z <= to.y + aside.1
                }
                _ => {
                    (x - blocker.centre.x).hypot(z - blocker.centre.y) < blocker.radius + STEP * 0.5
                }
            }
    };
    (!layout.blockers.iter().any(stands)).then_some(floor)
}
