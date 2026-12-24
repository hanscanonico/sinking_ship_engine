//! Her boiler fronts' glow and unshadowed lights, dimmed as the water reaches the grate.

use glam::{Mat4, Vec3 as GVec3};
use sim::vec3::Vec3;

/// What her coals give off at their hottest, orange still to an eye used to her lamps.
pub const COALS: GVec3 = GVec3::new(9.0, 1.8, 0.13);

/// Three furnaces' fire.
pub const LUMENS: f32 = 2400.0;
pub const COLOUR: GVec3 = GVec3::new(1.0, 0.549, 0.235);
pub const ANGLE: f32 = 130.0;
pub const RANGE: f32 = 9.0;

/// Out of an open firing door onto the plates; unshadowed, so it must not reach the deck over it.
pub const BEAM_LUMENS: f32 = 14_000.0;
pub const BEAM_ANGLE: f32 = 96.0;
pub const BEAM_RANGE: f32 = 6.0;
/// Metres down to each one out.
pub const BEAM_DOWN: f32 = 0.7;

/// The light a fire throws back onto its own front.
pub const WASH_LUMENS: f32 = 450.0;
pub(crate) const WASH_OUT: f64 = 1.2;
pub(crate) const WASH_DOWN: f64 = 0.3;
pub const WASH_ANGLE: f32 = 120.0;
pub const WASH_RANGE: f32 = 3.0;

pub const REACH: f32 = crate::ship_lamps::REACH;

/// Ship space; `out` is level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub grate: Vec3,
    pub mouth: Vec3,
    pub out: Vec3,
    /// Where its front stands, in the drawing's axes, and which of the kit's it is.
    pub front: Mat4,
    pub part: &'static str,
}

pub fn washes(fire: &Fire) -> Vec3 {
    fire.mouth + (fire.out * WASH_OUT) - Vec3::new(0.0, WASH_DOWN, 0.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub fire: usize,
    pub on: bool,
    pub level: f32,
}

pub struct FurnaceFires {
    fires: Vec<Fire>,
    burning: Vec<f64>,
    drawn: Vec<f32>,
}

impl FurnaceFires {
    pub fn new(fires: Vec<Fire>) -> FurnaceFires {
        let count = fires.len();
        FurnaceFires {
            fires,
            burning: vec![1.0; count],
            drawn: vec![-1.0; count],
        }
    }

    pub fn count(&self) -> usize {
        self.fires.len()
    }

    pub fn fires(&self) -> &[Fire] {
        &self.fires
    }

    /// `burning`: Furnaces.Burning of its grate.
    pub fn show(&mut self, mut burning: impl FnMut(&Fire) -> f64) {
        for (index, fire) in self.fires.iter().enumerate() {
            self.burning[index] = burning(fire);
        }
    }

    /// Fires past REACH are put out; `flame`: Furnaces.Flame. Returns the fires changed.
    pub fn waver(&mut self, seconds: f64, eye: Vec3, flame: impl Fn(f64) -> f64) -> Vec<Drawn> {
        let mut changed = Vec::new();
        for index in 0..self.fires.len() {
            let near = (self.fires[index].mouth - eye).length() < REACH as f64;
            let level = if near {
                (self.burning[index] * flame(seconds + (index as f64 * 0.61))) as f32
            } else {
                self.burning[index] as f32
            };
            if (level - self.drawn[index]).abs() < 0.005 {
                continue;
            }

            self.drawn[index] = level;
            changed.push(Drawn {
                fire: index,
                on: near && level > 0.0,
                level,
            });
        }

        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fire() -> Fire {
        Fire {
            grate: Vec3::new(10.0, 1.0, 0.0),
            mouth: Vec3::new(10.25, 1.5, 0.0),
            out: Vec3::new(1.0, 0.0, 0.0),
            front: Mat4::IDENTITY,
            part: crate::machinery_fittings::FRONT,
        }
    }

    #[test]
    fn a_front_stands_in_its_own_fires_light() {
        let fire = fire();
        let stands = washes(&fire);
        let front = fire.mouth - (fire.out * 0.25);
        assert!(
            (stands - front).length() < WASH_RANGE as f64 * 0.6,
            "the front well within its reach"
        );
        assert!(
            (stands - fire.mouth).dot(fire.out) > 0.0,
            "before its mouth"
        );
        assert!(stands.y < fire.mouth.y, "a little under it");
    }

    #[test]
    fn a_fire_wavers_near_the_eye_and_dims_with_its_water() {
        let mut fires = FurnaceFires::new(vec![fire()]);
        let drawn = fires.waver(1.0, Vec3::new(10.0, 1.5, 0.0), |_| 0.8);
        assert_eq!(
            drawn,
            vec![Drawn {
                fire: 0,
                on: true,
                level: 0.8
            }]
        );
        assert!(
            fires
                .waver(1.0, Vec3::new(10.0, 1.5, 0.0), |_| 0.8)
                .is_empty(),
            "unchanged"
        );
        fires.show(|_| 0.0);
        let drawn = fires.waver(2.0, Vec3::new(10.0, 1.5, 0.0), |_| 0.9);
        assert_eq!(
            drawn,
            vec![Drawn {
                fire: 0,
                on: false,
                level: 0.0
            }],
            "drowned, out"
        );
        fires.show(|_| 1.0);
        let drawn = fires.waver(3.0, Vec3::new(1e3, 0.0, 0.0), |_| 0.9);
        assert!(!drawn[0].on, "far off, out");
    }
}
