//! A shot's sea: it goes by her as she steams (ADR 0369), and rings go out on it.

use crate::wake::TOLD_TO;
use glam::{Mat4, Vec2, Vec3};
use serde::Deserialize;
use shoal_render::{OceanSettings, SeaRing, MAX_SEA_RINGS};

/// Metres a second at which she leaves all the wake there is.
pub const FULL_AHEAD: f32 = 11.5;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
