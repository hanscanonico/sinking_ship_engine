//! Her way through the sea (ADR 0369): it goes by her, and she leaves a wake in it.

use glam::{Mat4, Vec2, Vec3};
use serde::Deserialize;
use shoal_render::{FoamPatch, HullAfloat, OceanSettings, SeaRing, HULL_STATIONS, MAX_SEA_RINGS};

/// Patches of foam down each side of her, and astern of her.
const ASIDE: usize = 10;
const ASTERN: usize = 8;
/// How far a patch lies out from her side for its way aft.
const SPREADS: f32 = 0.09;
/// Metres aft of her stem `tools/film_water`'s `stem` ends.
const TOLD_TO: f32 = 52.0;
/// Metres a second at which she leaves all the wake there is.
const FULL_AHEAD: f32 = 11.5;
/// Seconds till nothing is left of a ring.
const RINGS_FOR: f64 = 7.0;

/// Something small meets the sea, and rings go out from there.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ring {
    pub from: f64,
    /// Along x and z, in the world.
    pub at: [f32; 2],
    /// Metres: a flower's are one thousandth.
    pub high: f32,
}

/// Those there are at a second, the latest where there are too many.
pub fn rings(told: &[Ring], seconds: f64) -> Vec<SeaRing> {
    let gone = |ring: &Ring| seconds - ring.from;
    let alive = |ring: &&Ring| (0.0..RINGS_FOR).contains(&gone(ring));
    let mut alive: Vec<&Ring> = told.iter().filter(alive).collect();
    alive.sort_by(|a, b| gone(a).total_cmp(&gone(b)));
    let shown = alive.into_iter().take(MAX_SEA_RINGS);
    let shown = shown.map(|ring| SeaRing {
        at: ring.at.into(),
        since: gone(ring) as f32,
        high: ring.high,
    });
    shown.collect()
}

/// The sea goes by her as fast as she steams; `told` where a simulated water has her stem's foam.
pub fn stream(ocean: &mut OceanSettings, her: Mat4, (steams, seconds): (f32, f64), told: bool) {
    let bow = her.transform_vector3(Vec3::X);
    let bow = Vec2::new(bow.x, bow.z).normalize_or(Vec2::X);
    ocean.going = -bow * steams;
    ocean.gone = ocean.going * seconds as f32;
    ocean.told = if told { TOLD_TO } else { 0.0 };
}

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

/// `told` as in `stream`: from where that water ends, then.
pub fn foam(hull: &HullAfloat, her: Mat4, steams: f32, told: bool) -> Vec<FoamPatch> {
    let full = (steams / FULL_AHEAD).clamp(0.0, 1.0);
    if full <= 0.0 {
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
            moved: Mat4::IDENTITY,
            span: 0.1,
            past: Vec::new(),
            lights: None,
        }
    }

    #[test]
    fn the_sea_goes_by_her_from_bow_to_stern() {
        let mut ocean = OceanSettings::default();
        stream(&mut ocean, Mat4::from_rotation_y(0.0), (10.0, 3.0), true);
        assert_eq!(ocean.going, Vec2::new(-10.0, 0.0));
        assert_eq!(ocean.gone, Vec2::new(-30.0, 0.0));
        assert_eq!(ocean.told, TOLD_TO);
    }

    #[test]
    fn a_ring_begins_as_it_is_told_and_the_latest_are_the_ones_shown() {
        let told: Vec<Ring> = (0..12u8)
            .map(|index| Ring {
                from: f64::from(index) * 0.1,
                at: [f32::from(index), 0.0],
                high: 0.001,
            })
            .collect();
        assert!(rings(&told, -0.1).is_empty());
        assert_eq!(rings(&told, 0.05).len(), 1);
        let all = rings(&told, 2.0);
        assert_eq!((all.len(), all[0].at.x), (MAX_SEA_RINGS, 11.0));
        assert!(rings(&told, 60.0).is_empty());
    }

    #[test]
    fn her_wake_lies_outside_her_and_there_is_none_when_she_lies_still() {
        let hull = hull();
        let laid = |steams: f32, told: bool| foam(&hull, Mat4::IDENTITY, steams, told);
        assert!(laid(0.0, false).is_empty());
        let foremost = |told: bool| {
            let along = laid(11.0, told).into_iter().map(|patch| patch.middle.x);
            hull.fore - along.fold(0.0, f32::max)
        };
        assert!(foremost(false) < 4.0 && foremost(true) > TOLD_TO * 0.8);
        let foam = laid(11.0, false);
        assert!(foam.len() <= shoal_render::MAX_FOAM_PATCHES);
        for patch in &foam {
            let along = patch.middle.x;
            let inside = along > hull.aft && patch.middle.y.abs() < half_breadth(&hull, along);
            assert!(!inside, "{patch:?}");
        }
    }
}
