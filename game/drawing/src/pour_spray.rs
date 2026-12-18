//! What a pour throws up where it lands inside her: drops and a low mist (ADR 0179).

use crate::gash_fx::System;
use crate::inner_pours::{Placed, Shape};
use crate::maths::{lerp, Draws, GRAVITY};
use crate::particles::{Drawn, Grain, ParticleSystem};
use crate::sprites::{self, Sprite, SpriteLook};
use crate::wet_bodies;
use glam::{Mat4, Vec3, Vec4};

/// Past this many metres from the eye a pour throws nothing.
const RANGE: f32 = 16.0;
const DROPS_MOST: usize = 3600;
const CLOTS_MOST: usize = 400;
const MISTS_MOST: usize = 520;
/// A second, off a metre's width of a pour falling a metre.
const DROPS: f32 = 1500.0;
const CLOTS: f32 = 26.0;
const MISTS: f32 = 70.0;
/// Of the speed it lands at, what a drop leaves with at most, and how far off upright (degrees).
const THROWN_BACK: f32 = 0.62;
const THROWN_WIDE: f32 = 52.0;
/// Metres: a lower step only laps.
const LAPS: f32 = 0.25;
/// Seconds of its way a drop is drawn out over: longer, and a spray is a heap of sticks.
const STREAK: f32 = 0.0035;
/// Linear, strength as alpha.
const DROP: Vec4 = Vec4::new(0.93, 0.96, 0.98, 0.85);
const MIST: Vec4 = Vec4::new(0.9, 0.94, 0.96, 0.08);

/// Where a pour lands, in whichever space `to` took it to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub at: Vec3,
    pub up: Vec3,
    /// Half its width, and half its way out, as vectors.
    pub across: Vec3,
    pub along: Vec3,
    pub tall: f32,
    pub strength: f32,
}

impl Foot {
    pub fn to(&self, world: Mat4) -> Foot {
        Foot {
            at: world.transform_point3(self.at),
            up: world.transform_vector3(self.up),
            across: world.transform_vector3(self.across),
            along: world.transform_vector3(self.along),
            ..*self
        }
    }
}

/// The feet of the falls drawn indoors, in her ship space.
pub fn feet(placed: &[Placed]) -> Vec<Foot> {
    let glam = |v: sim::vec3::Vec3| Vec3::new(v.x as f32, v.y as f32, v.z as f32);
    let patches = placed
        .iter()
        .filter(|patch| patch.shape == Shape::Patch && patch.opening >= 0 && !patch.outdoor);
    patches
        .filter_map(|patch| {
            let falls = placed
                .iter()
                .filter(|fall| fall.shape == Shape::Fall && fall.opening == patch.opening);
            let tall = falls.map(|fall| fall.size.y).fold(0.0, f64::max) as f32;
            (tall > LAPS).then(|| Foot {
                at: glam(patch.at),
                up: glam(patch.up),
                across: glam(patch.right) * (patch.size.x * 0.5) as f32,
                along: glam(patch.forward) * (patch.size.z * 0.5) as f32,
                tall,
                strength: patch.strength,
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thrown {
    Drop,
    /// A ragged sheet: a drop is clear, and over dark water is not seen.
    Clot,
    Mist,
}

pub struct PourSpray {
    drops: ParticleSystem,
    clots: ParticleSystem,
    mist: ParticleSystem,
    random: Draws,
    /// Of each `Thrown`, what is due, a share of one.
    owed: [f32; 3],
}

impl PourSpray {
    pub fn new(seed: u64) -> PourSpray {
        let mut drops = wet_bodies::settings(seed, System::StreamInside);
        drops.max_particles = DROPS_MOST;
        drops.drawn = Drawn::Stretch {
            velocity_scale: STREAK,
            length_scale: 1.0,
        };
        let mut clots = wet_bodies::settings(seed ^ 0xC1, System::WaterInside);
        clots.max_particles = CLOTS_MOST;
        let mut mist = System::MistInside.settings(seed ^ 0x51);
        mist.max_particles = MISTS_MOST;
        // No wind blows in her rooms.
        mist.force_over_lifetime = None;
        PourSpray {
            drops: ParticleSystem::new(drops),
            clots: ParticleSystem::new(clots),
            mist: ParticleSystem::new(mist),
            random: Draws::new(seed ^ 0x9A11),
            owed: [0.0; 3],
        }
    }

    pub fn clear(&mut self) {
        for grains in [&mut self.drops, &mut self.clots, &mut self.mist] {
            grains.clear();
        }
    }

    pub fn count(&self) -> usize {
        self.drops.count() + self.clots.count() + self.mist.count()
    }

    /// `feet` in the world.
    pub fn step(&mut self, feet: &[Foot], eye: Vec3, seconds: f32) {
        for grains in [&mut self.drops, &mut self.clots, &mut self.mist] {
            grains.advance(seconds);
        }
        for foot in feet {
            let off = foot.at.distance(eye);
            if off > RANGE {
                continue;
            }
            let wide = (2.0 * foot.across.length()).min(4.0);
            let near = 1.0 - (off / RANGE).powi(2);
            let hard = foot.tall.sqrt().min(1.6) * foot.strength.clamp(0.2, 1.0) * wide * near;
            let rates = [
                (Thrown::Drop, DROPS),
                (Thrown::Clot, CLOTS),
                (Thrown::Mist, MISTS),
            ];
            for (kind, (thrown, rate)) in rates.into_iter().enumerate() {
                self.owed[kind] += hard * rate * seconds;
                let due = self.owed[kind].floor();
                self.owed[kind] -= due;
                for _ in 0..due as usize {
                    self.throw(foot, thrown);
                }
            }
        }
    }

    fn throw(&mut self, foot: &Foot, thrown: Thrown) {
        let mut share = || self.random.share();
        // Most where it strikes, at the patch's middle line.
        let along = (share() + share() - 1.0) * 0.45;
        let at = foot.at + foot.across * (share() * 1.7 - 0.85) + foot.along * along;
        let landed = (2.0 * GRAVITY * foot.tall).sqrt();
        if thrown == Thrown::Mist {
            let grain = Grain {
                position: at + foot.up * lerp(0.1, 0.5, share()),
                // It rolls out over the water it rose from: left where it rose, it is one puff.
                velocity: foot.up * lerp(0.2, 0.6, share())
                    + foot.along.normalize_or_zero() * lerp(-0.5, 1.4, share())
                    + foot.across.normalize_or_zero() * lerp(-0.9, 0.9, share()),
                size: lerp(0.45, 1.0, share()) * foot.tall.sqrt().min(1.3),
                life: lerp(0.9, 1.7, share()),
                rotation: Some(share() * 360.0),
                seed: None,
            };
            self.mist.emit_one(grain);
            return;
        }
        let quick = landed * THROWN_BACK * lerp(0.2, 1.0, share());
        let clot = thrown == Thrown::Clot;
        let size = if clot {
            lerp(0.09, 0.26, share()) * foot.tall.sqrt().min(1.3)
        } else {
            lerp(0.002, 0.014, share().powi(4))
        };
        let turned = share() * 360.0;
        let velocity = sprites::spread(foot.up, THROWN_WIDE, &mut self.random) * quick;
        let life = (2.0 * velocity.dot(foot.up) / GRAVITY).clamp(0.06, 1.2);
        let grains = if clot {
            &mut self.clots
        } else {
            &mut self.drops
        };
        grains.emit_one(Grain {
            position: at,
            velocity,
            size,
            life,
            rotation: Some(turned),
            seed: None,
        });
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        for (grains, look, colour) in [
            (&self.mist, SpriteLook::Mist, MIST),
            (&self.clots, SpriteLook::Splash, DROP),
            (&self.drops, SpriteLook::Stream, DROP),
        ] {
            out.extend(grains.particles().iter().map(|grain| {
                let settings = grains.settings();
                Sprite::of(grain, settings, None, None, colour, look, true)
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foot(tall: f32) -> Foot {
        Foot {
            at: Vec3::ZERO,
            up: Vec3::Y,
            across: Vec3::X * 0.5,
            along: Vec3::Z * 0.4,
            tall,
            strength: 1.0,
        }
    }

    fn thrown(tall: f32, eye: Vec3) -> PourSpray {
        let mut spray = PourSpray::new(7);
        for _ in 0..60 {
            spray.step(&[foot(tall)], eye, 1.0 / 60.0);
        }
        spray
    }

    #[test]
    fn a_taller_fall_throws_more_and_higher_and_a_far_one_nothing() {
        let top = |spray: &PourSpray| {
            let heights = spray.drops.particles().iter().map(|p| p.position.y);
            heights.fold(0.0, f32::max)
        };
        let (low, high) = (thrown(0.4, Vec3::ZERO), thrown(2.0, Vec3::ZERO));
        assert!(low.count() > 5 && high.count() > low.count());
        assert!(top(&high) > 2.0 * top(&low), "{} {}", top(&high), top(&low));
        assert!(top(&high) < 2.0, "never over the lip it fell from");
        assert_eq!(thrown(2.0, Vec3::X * 30.0).count(), 0);
    }
}
