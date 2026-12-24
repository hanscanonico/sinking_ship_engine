//! What a pour throws up where it lands inside her: drops and a low mist (ADR 0179).

use crate::axes::point;
use crate::gash_fx::System;
use crate::inner_pours::{Pours, Shape};
use crate::maths::{lerp, Draws, GRAVITY};
use crate::particles::{Drawn, Grain, ParticleSystem};
use crate::sprites::{self, Sprite, SpriteLook};
use crate::wet_bodies;
use glam::{Mat4, Vec3, Vec4};

/// Past this many metres from the eye a pour throws nothing.
const RANGE: f32 = 16.0;
const DROPS_MOST: usize = 4800;
const CLOTS_MOST: usize = 640;
const MISTS_MOST: usize = 620;
/// A second, off a metre's width of a pour falling a metre.
const DROPS: f32 = 1500.0;
const CLOTS: f32 = 26.0;
const MISTS: f32 = 70.0;
/// Of the speed it lands at, what a drop leaves with at most, and how far off upright (degrees).
const THROWN_BACK: f32 = 0.62;
const THROWN_WIDE: f32 = 52.0;
/// Metres either side of where a needle of water strikes.
const NEEDLE_WIDE: f32 = 0.08;

/// A second, off a square metre of water in the air: its outline is what it sheds.
const SHED_DROPS: f32 = 480.0;
const SHED_CLOTS: f32 = 46.0;
const SHED_MISTS: f32 = 13.0;
/// m/s a shed drop strays from the water it left, and past how many metres none is thrown.
const STRAYS: f32 = 1.1;
const SHED_RANGE: f32 = 30.0;

/// What a burst throws at its hardest, and past how many metres from the eye it throws none.
const BLAST_DROPS: f32 = 1100.0;
const BLAST_CLOTS: f32 = 190.0;
const BLAST_MISTS: f32 = 95.0;
const BLAST_RANGE: f32 = 45.0;
/// m/s, at the slowest and the fastest.
const BLAST_SPEEDS: [f32; 2] = [2.0, 15.0];
/// The share of its drops and of its mist, of its speed the mist has, and degrees off straight out.
const WATER: [f32; 4] = [1.0, 1.0, 0.3, 42.0];
const AIR: [f32; 4] = [0.12, 2.2, 0.6, 24.0];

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

/// Water in the air from a side stove in, in whichever space `to` took it to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stream {
    pub mouth: Vec3,
    /// m/s out of its mouth, and m/s² down.
    pub thrown: Vec3,
    pub falls: Vec3,
    /// Half its width, and half its depth, as vectors.
    pub across: Vec3,
    pub over: Vec3,
    /// Seconds till it lands.
    pub lands: f32,
}

impl Stream {
    pub fn to(&self, world: Mat4) -> Stream {
        Stream {
            mouth: world.transform_point3(self.mouth),
            thrown: world.transform_vector3(self.thrown),
            falls: world.transform_vector3(self.falls),
            across: world.transform_vector3(self.across),
            over: world.transform_vector3(self.over),
            ..*self
        }
    }
}

/// The bodies of water in the air, in her ship space.
pub fn streams(pours: &Pours) -> Vec<Stream> {
    let bodies = pours.bodies.iter();
    bodies
        .map(|body| {
            let [mouth, up, forward] = [body.mouth, body.up, body.forward].map(point);
            let whole = (2.0 * body.tall / f64::from(GRAVITY)).sqrt();
            Stream {
                mouth,
                thrown: forward * (body.thrown / whole) as f32,
                falls: up * -GRAVITY,
                across: up.cross(forward).normalize_or(Vec3::X) * (body.width * 0.5) as f32,
                over: up * (body.deep * 0.5) as f32,
                lands: (whole * body.lands) as f32,
            }
        })
        .collect()
}

impl Blast {
    pub fn to(&self, world: Mat4) -> Blast {
        Blast {
            at: world.transform_point3(self.at),
            toward: world.transform_vector3(self.toward),
            across: world.transform_vector3(self.across),
            over: world.transform_vector3(self.over),
            ..*self
        }
    }
}

/// A room bursting, in whichever space `to` took it to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub at: Vec3,
    /// Unit, out of what gave way.
    pub toward: Vec3,
    /// Half as wide as it opened, both ways, as vectors.
    pub across: Vec3,
    pub over: Vec3,
    /// 0 to 1, by the head on it.
    pub hard: f32,
    /// Air, not water: mist and few drops.
    pub air: bool,
}

/// Metres: what lands harder throws no more.
const HARDEST: f64 = 3.0;

/// The feet of the falls and the bodies of water drawn indoors, in her ship space.
pub fn feet(pours: &Pours) -> Vec<Foot> {
    let placed = &pours.placed;
    let glam = point;
    let patches = placed
        .iter()
        .filter(|patch| patch.shape == Shape::Patch && patch.opening >= 0 && !patch.outdoor);
    // A needle leaves no patch: it strikes where it lands.
    let needles = pours.bodies.iter().filter(|body| body.opening < 0);
    let half = |across: f64| (across as f32 * 0.5).max(NEEDLE_WIDE);
    let struck = needles.map(|body| Foot {
        at: glam(body.foot()),
        up: glam(body.up),
        across: glam(body.up).cross(glam(body.forward)) * half(body.width),
        along: glam(body.forward) * half(body.deep),
        tall: body.as_tall().min(HARDEST) as f32,
        strength: 1.0,
    });
    patches
        .filter_map(|patch| {
            let falls = placed
                .iter()
                .filter(|fall| fall.shape == Shape::Fall && fall.opening == patch.opening);
            let bodies = pours.bodies.iter();
            let bodies = bodies.filter(|body| body.opening == patch.opening);
            let tall = falls
                .map(|fall| fall.size.y)
                .chain(bodies.map(|body| body.as_tall().min(HARDEST)))
                .fold(0.0, f64::max) as f32;
            (tall > LAPS).then(|| Foot {
                at: glam(patch.at),
                up: glam(patch.up),
                across: glam(patch.right) * (patch.size.x * 0.5) as f32,
                along: glam(patch.forward) * (patch.size.z * 0.5) as f32,
                tall,
                strength: patch.strength,
            })
        })
        .chain(struck)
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

    /// What the streams shed as they fly, after `step`; in the world.
    pub fn shed(&mut self, streams: &[Stream], eye: Vec3, seconds: f32) {
        for stream in streams {
            let middle = stream.mouth + stream.thrown * (stream.lands * 0.5);
            if middle.distance(eye) > SHED_RANGE {
                continue;
            }
            let long = stream.thrown.length() * stream.lands;
            let face = 4.0 * (stream.across.length() + stream.over.length()) * long;
            for (kind, rate) in [
                (Thrown::Drop, SHED_DROPS),
                (Thrown::Clot, SHED_CLOTS),
                (Thrown::Mist, SHED_MISTS),
            ] {
                let due = face * rate * seconds;
                let odd = f32::from(self.random.share() < due.fract());
                for _ in 0..(due.floor() + odd) as usize {
                    self.shed_one(stream, kind);
                }
            }
        }
    }

    fn shed_one(&mut self, stream: &Stream, kind: Thrown) {
        let mut share = || self.random.share();
        let since = stream.lands * share().sqrt() * 0.95;
        let turn = share() * std::f32::consts::TAU;
        // It has spread by where it lands, as its body has.
        let spread = 0.85 + 0.35 * since / stream.lands.max(1e-3);
        let off = (stream.across * turn.cos() + stream.over * turn.sin()) * spread;
        let at = stream.mouth + stream.thrown * since + stream.falls * (0.5 * since * since) + off;
        let going = stream.thrown + stream.falls * since;
        let strays = Vec3::new(share() - 0.5, share() - 0.5, share() - 0.5) * (2.0 * STRAYS)
            + off.normalize_or_zero() * (STRAYS * share());
        let left = (stream.lands - since).max(0.05);
        let (position, velocity) = (at, going * lerp(0.8, 1.02, share()) + strays);
        let (size, life) = match kind {
            Thrown::Drop => (lerp(0.003, 0.02, share().powi(3)), left * 1.15),
            Thrown::Clot => (lerp(0.08, 0.3, share()), left * 1.05),
            Thrown::Mist => (lerp(0.3, 0.8, share()), left + lerp(0.3, 0.8, share())),
        };
        let slowed = if kind == Thrown::Mist { 0.45 } else { 1.0 };
        let rotation = Some(share() * 360.0);
        self.grains(kind).emit_one(Grain {
            position,
            velocity: velocity * slowed,
            size,
            life,
            rotation,
            seed: None,
        });
    }

    /// Thrown once, as a room bursts; in the world.
    pub fn blast(&mut self, blast: &Blast, eye: Vec3) {
        if blast.at.distance(eye) > BLAST_RANGE {
            return;
        }
        let hard = lerp(0.45, 1.0, blast.hard.clamp(0.0, 1.0));
        let [wet, misty, drifts, wide] = if blast.air { AIR } else { WATER };
        for (kind, most) in [
            (Thrown::Mist, BLAST_MISTS * misty),
            (Thrown::Clot, BLAST_CLOTS * wet),
            (Thrown::Drop, BLAST_DROPS * wet),
        ] {
            for _ in 0..(most * hard) as usize {
                let mut share = || self.random.share();
                let at = blast.at
                    + blast.across * (share() * 1.8 - 0.9)
                    + blast.over * (share() * 1.8 - 0.9);
                let quick = lerp(BLAST_SPEEDS[0], BLAST_SPEEDS[1] * hard, share().powf(1.4));
                let (size, life, slowed) = match kind {
                    Thrown::Drop => (
                        lerp(0.004, 0.03, share().powi(3)),
                        lerp(0.4, 1.3, share()),
                        1.0,
                    ),
                    Thrown::Clot => (lerp(0.14, 0.55, share()), lerp(0.35, 0.95, share()), 0.9),
                    Thrown::Mist => (lerp(0.5, 1.5, share()), lerp(1.0, 2.8, share()), drifts),
                };
                let rotation = Some(share() * 360.0);
                let way = sprites::spread(blast.toward, wide, &mut self.random);
                self.grains(kind).emit_one(Grain {
                    position: at,
                    velocity: way * (quick * slowed),
                    size,
                    life,
                    rotation,
                    seed: None,
                });
            }
        }
    }

    fn grains(&mut self, kind: Thrown) -> &mut ParticleSystem {
        match kind {
            Thrown::Drop => &mut self.drops,
            Thrown::Clot => &mut self.clots,
            Thrown::Mist => &mut self.mist,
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

    fn stream() -> Stream {
        Stream {
            mouth: Vec3::Y,
            thrown: Vec3::Z * 9.0,
            falls: Vec3::NEG_Y * GRAVITY,
            across: Vec3::X * 0.9,
            over: Vec3::Y * 0.35,
            lands: 0.45,
        }
    }

    #[test]
    fn a_stream_sheds_about_itself_along_its_whole_way_and_the_same_way() {
        let mut spray = PourSpray::new(7);
        for _ in 0..6 {
            spray.shed(&[stream()], Vec3::ZERO, 1.0 / 60.0);
        }
        let shed: Vec<_> = spray.drops.particles().iter().collect();
        assert!(shed.len() > 200, "{}", shed.len());
        for grain in &shed {
            let since = grain.position.z / 9.0;
            let middle = 1.0 - 0.5 * GRAVITY * since * since;
            assert!((-0.01..0.46).contains(&since));
            assert!((grain.position.y - middle).abs() < 0.5 && grain.position.x.abs() < 1.2);
            assert!(grain.velocity.z > 5.0, "with the water it left");
        }
        let mut far = PourSpray::new(7);
        far.shed(&[stream()], Vec3::X * 60.0, 1.0);
        assert_eq!(far.count(), 0);
    }

    #[test]
    fn a_burst_throws_out_of_the_wall_once_and_air_throws_mostly_mist() {
        let blast = |air: bool| {
            let mut spray = PourSpray::new(7);
            let blast = Blast {
                at: Vec3::Y,
                toward: Vec3::Z,
                across: Vec3::X * 0.9,
                over: Vec3::Y * 0.35,
                hard: 1.0,
                air,
            };
            spray.blast(&blast, Vec3::Z * 5.0);
            spray
        };
        let (water, air) = (blast(false), blast(true));
        let grains = water
            .drops
            .particles()
            .iter()
            .chain(water.clots.particles());
        assert!(grains.clone().all(|grain| grain.velocity.z > 1.0));
        assert!(water.drops.count() > 900 && water.clots.count() > 150);
        assert!(air.drops.count() < 200 && air.mist.count() > water.mist.count());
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
