//! Her furnaces' fires drawn (Unity's `FurnaceFires`; `Furnaces`, C2's, says where each is and
//! how it burns): each boiler front's glowing slots and ashpits — its model's Fire finish — and
//! one warm light thrown out of the front into its stokehold, the light of all three furnaces of
//! it together: a spot so it never lights through the boiler behind it, with no shadow, lit only
//! near the eye; and a second, smaller, thrown back onto the front from before it, so the front
//! stands in its own fire's light (#231). All three waver as a fire does, and dim and go out as
//! the water in its cell comes up to the grate, as the pose has it. Presentation only.
//!
//! **Client glue.** At load, `FurnaceFires::new` of C2's `Furnaces.Of` fires (each its grate,
//! mouth and way out, ship space). Per fire two Shoal spots on `LAYER_INSIDE`, no shadow, coloured
//! COLOUR: the fire's at `mouth` along `out` (outer half-angle ANGLE/2, inner a fifth of that),
//! range RANGE; the wash at `washes(fire)` along −`out` (WASH_ANGLE, WASH_RANGE). The front's Fire
//! finish is a mesh of its own (off the shadows, `LAYER_INSIDE` + `LAYER_NO_SEA`). Each tick
//! `show(|fire| Furnaces::burning(pose, grate))`; each frame `waver(seconds, eye, Furnaces::flame)`
//! and, for each fire it hands back, set the lights on as `on` at `lumens_to_candela(LUMENS ×
//! level)` and `WASH_LUMENS × level`, and the glow's emission `GLOW × NITS × level`.

use glam::Vec3 as GVec3;
use sim::vec3::Vec3;

/// A front's light: three furnaces' fire, in lumens, at a coal fire's colour; how wide its cone
/// is, and how far it reaches.
pub const LUMENS: f32 = 2400.0;
pub const COLOUR: GVec3 = GVec3::new(1.0, 0.549, 0.235);
pub const ANGLE: f32 = 130.0;
pub const RANGE: f32 = 9.0;

/// How bright the slots and ashpits glow at full fire, in nits, and in what colour (Unity's
/// `Glow`, sRGB: the client takes it to linear).
pub const NITS: f32 = 8.0;
pub const GLOW: GVec3 = GVec3::new(1.0, 0.3, 0.04);

/// The light a front's fire throws back onto it: in lumens, how far before its mouth and under it
/// it stands, how wide its cone and how far it reaches.
pub const WASH_LUMENS: f32 = 450.0;
pub(crate) const WASH_OUT: f64 = 1.2;
pub(crate) const WASH_DOWN: f64 = 0.3;
pub const WASH_ANGLE: f32 = 120.0;
pub const WASH_RANGE: f32 = 3.0;

/// How far from the eye a fire still wavers and is lit at all: as far as her lamps.
pub const REACH: f32 = crate::ship_lamps::REACH;

/// A boiler front's fire, as C2's `Furnaces` finds it: the middle of its grate and of its mouth,
/// ship space, and the way out of it, level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub grate: Vec3,
    pub mouth: Vec3,
    pub out: Vec3,
}

/// Where the light a fire throws back onto its front stands: before its mouth and a little under it.
pub fn washes(fire: &Fire) -> Vec3 {
    fire.mouth + (fire.out * WASH_OUT) - Vec3::new(0.0, WASH_DOWN, 0.0)
}

/// A fire as drawn this frame: whether its lights are on, and how much of its full light it gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub fire: usize,
    pub on: bool,
    pub level: f32,
}

/// Her fires.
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

    /// How much of its light a fire gives as last shown.
    pub fn burning(&self, fire: usize) -> f64 {
        self.burning[fire]
    }

    /// Each fire as the pose has its cell's water (`burning`: Furnaces.Burning of its grate).
    pub fn show(&mut self, mut burning: impl FnMut(&Fire) -> f64) {
        for (index, fire) in self.fires.iter().enumerate() {
            self.burning[index] = burning(fire);
        }
    }

    /// Each fire within REACH of the eye (her ship space) drawn as it burns at a moment of the
    /// match, in seconds (`flame`: Furnaces.Flame); one further off put out. The fires changed.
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
