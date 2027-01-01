//! The wake she leaves in the sea, in a film (ADR 0369) as in a match (ADR 0611).

use glam::{Mat4, Vec2, Vec3};
use shoal_render::{FoamPatch, HullAfloat, HULL_STATIONS};

/// Patches of foam down each side of her, and astern of her.
const ASIDE: usize = 10;
const ASTERN: usize = 8;
/// How far a patch lies out from her side for its way aft.
const SPREADS: f32 = 0.09;
/// Of her full way: a wake fainter than this costs the sea its patches and shows nothing.
const LEAST_SEEN: f32 = 0.02;
/// Metres aft of her stem `tools/film_water`'s `stem` ends.
pub const TOLD_TO: f32 = 52.0;

/// Half her breadth at the waterline, `x` metres along her.
fn half_breadth(hull: &HullAfloat, x: f32) -> f32 {
    let along = ((x - hull.aft) / (hull.fore - hull.aft).max(1e-3)).clamp(0.0, 1.0);
    let at = along * (HULL_STATIONS - 1) as f32;
    let (low, share) = (at.floor() as usize, at.fract());
    let next = (low + 1).min(HULL_STATIONS - 1);
    hull.half_breadth[low] * (1.0 - share) + hull.half_breadth[next] * share
}

/// Along her at the sea's face, `aside` metres to starboard of her middle.
fn at(her: Mat4, x: f32, aside: f32) -> Vec2 {
    let point = her.transform_point3(Vec3::new(x, 0.0, aside));
    Vec2::new(point.x, point.z)
}

/// `way`: of her full way; `told` where a simulated water has her stem's foam, to where it ends.
pub fn foam(hull: &HullAfloat, her: Mat4, way: f32, told: bool) -> Vec<FoamPatch> {
    let full = way.clamp(0.0, 1.0);
    if full < LEAST_SEEN {
        return Vec::new();
    }
    let mut out = Vec::new();
    // Short ones at her stem, longer as the foam goes aft: none lies ahead of it.
    let begins = |index: usize| {
        let k = index as f32;
        0.6 + 3.0 * k + 1.15 * k * k
    };
    let first = (0..ASIDE).find(|&index| !told || begins(index + 1) > TOLD_TO);
    for side in [-1.0, 1.0] {
        let line = |gone: f32| {
            let x = hull.fore - gone;
            let out = half_breadth(hull, x) + 0.3 + gone * SPREADS;
            at(her, x, out * side)
        };
        for index in first.unwrap_or(ASIDE)..ASIDE {
            let (near, far) = (begins(index), begins(index + 1));
            let (from, to) = (line(near), line(far));
            let share = far / begins(ASIDE);
            out.push(FoamPatch {
                middle: line((near + far) * 0.5),
                along: (to - from).normalize_or(Vec2::X),
                size: Vec2::new(1.4 + far * 0.075, from.distance(to) * 1.25),
                surface: full * 0.7 * (1.0 - share * 0.8),
                deep: full * (1.0 - share) * 0.8,
            });
        }
    }
    let beam = half_breadth(hull, (hull.fore + hull.aft) * 0.5);
    for index in 0..ASTERN {
        let gone = 6.0 + index as f32 * 24.0;
        let far = index as f32 / ASTERN as f32;
        out.push(FoamPatch {
            middle: at(her, hull.aft - gone, 0.0),
            along: at(her, 1.0, 0.0) - at(her, 0.0, 0.0),
            size: Vec2::new(beam * (1.1 + far * 1.2), 38.0),
            surface: full * (0.8 - far * 0.65),
            deep: full * (0.9 - far * 0.6),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hull() -> HullAfloat {
        let mut half_breadth = [14.0; HULL_STATIONS];
        half_breadth[HULL_STATIONS - 1] = 0.0;
        HullAfloat {
            to_hull: Mat4::IDENTITY,
            aft: -130.0,
            fore: 130.0,
            half_breadth,
            sheer: [10.0; HULL_STATIONS],
            keel: [-10.0; HULL_STATIONS],
            sides: [half_breadth; shoal_render::HULL_HEIGHTS],
            moved: Mat4::IDENTITY,
            span: 0.1,
            past: Vec::new(),
            lights: None,
        }
    }

    #[test]
    fn her_wake_lies_outside_her_and_there_is_none_when_she_lies_still() {
        let hull = hull();
        let laid = |way: f32, told: bool| foam(&hull, Mat4::IDENTITY, way, told);
        assert!(laid(0.0, false).is_empty() && laid(0.01, false).is_empty());
        let foremost = |told: bool| {
            let along = laid(0.96, told).into_iter().map(|patch| patch.middle.x);
            hull.fore - along.fold(0.0, f32::max)
        };
        assert!(foremost(false) < 4.0 && foremost(true) > TOLD_TO * 0.8);
        let foam = laid(0.96, false);
        // With all a match lays in the sea beside it.
        assert!(foam.len() + 22 <= shoal_render::MAX_FOAM_PATCHES);
        for patch in &foam {
            let along = patch.middle.x;
            let inside = along > hull.aft && patch.middle.y.abs() < half_breadth(&hull, along);
            assert!(!inside, "{patch:?}");
        }
    }
}
