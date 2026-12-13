//! The modules of Unity's `ParticleSystem` that `GashFx` uses, seeded per system (`Draws`).

use crate::maths::Draws;
use glam::{Vec3, Vec4};

/// Seconds: a grain flies the same arc whatever the frame rate.
pub const STEP: f32 = 1.0 / 30.0;

/// Unity's `dampen` is the share of the excess speed taken off a thirtieth of a second.
pub(crate) const DAMPEN_RATE: f32 = 30.0;

/// Over a grain's age, 0..1 (Unity's `AnimationCurve`).
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// (time, value), in order of time.
    pub keys: Vec<(f32, f32)>,
    /// `AnimationCurve.Linear`, else eased with flat tangents.
    pub straight: bool,
}

impl Curve {
    /// As `new Keyframe(time, value)` makes them.
    pub(crate) fn eased(keys: &[(f32, f32)]) -> Curve {
        Curve {
            keys: keys.to_vec(),
            straight: false,
        }
    }

    pub fn linear(from: (f32, f32), to: (f32, f32)) -> Curve {
        Curve {
            keys: vec![from, to],
            straight: true,
        }
    }

    pub fn at(&self, time: f32) -> f32 {
        let keys = &self.keys;
        let Some(&(first_time, first)) = keys.first() else {
            return 0.0;
        };
        if time <= first_time {
            return first;
        }

        for pair in keys.windows(2) {
            let ((from, a), (to, b)) = (pair[0], pair[1]);
            if time <= to {
                let share = if to > from {
                    (time - from) / (to - from)
                } else {
                    1.0
                };
                let eased = if self.straight {
                    share
                } else {
                    share * share * (3.0 - (2.0 * share))
                };
                return a + ((b - a) * eased);
            }
        }

        keys[keys.len() - 1].1
    }
}

/// Unity's `MinMaxCurve`, in the modes `GashFx` uses.
#[derive(Clone, Debug, PartialEq)]
pub enum Amount {
    Constant(f32),
    Curve(Curve),
}

impl Amount {
    pub fn at(&self, age: f32) -> f32 {
        match self {
            Amount::Constant(value) => *value,
            Amount::Curve(curve) => curve.at(age),
        }
    }
}

/// Unity's `Gradient` in Blend mode, its colour keys white.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub alpha: Vec<(f32, f32)>,
}

impl Gradient {
    pub(crate) fn alpha_at(&self, age: f32) -> f32 {
        Curve {
            keys: self.alpha.clone(),
            straight: true,
        }
        .at(age)
    }
}

/// Limit velocity over lifetime.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    pub limit: Amount,
    pub dampen: f32,
}

/// Texture sheet animation: played once over a grain's life, whole sheet, linear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub across: u32,
    pub down: u32,
}

impl Sheet {
    /// Read across then down.
    pub fn frame(&self, age: f32) -> u32 {
        let tiles = self.across * self.down;
        let frame = (age.clamp(0.0, 1.0) * tiles as f32).floor() as u32;
        frame.min(tiles.saturating_sub(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    World,
    /// Unity's `Custom` simulation space: the grains move with their holder.
    Held,
}

/// Unity's `ParticleSystemRenderMode`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    Billboard,
    /// `size * length_scale + speed * velocity_scale` long along its flight.
    Stretch {
        velocity_scale: f32,
        length_scale: f32,
    },
    /// Unity's `HorizontalBillboard`.
    Lying,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub max_particles: usize,
    pub space: Space,
    /// m/s² down (Unity's `gravityModifier` times its 9.81).
    pub gravity: f32,
    pub start_lifetime: f32,
    pub start_size: f32,
    /// Degrees.
    pub start_rotation: f32,
    pub start_colour: Vec4,
    pub size_over_lifetime: Option<Curve>,
    pub colour_over_lifetime: Option<Gradient>,
    /// Radians a second, between the two by each grain's seed.
    pub rotation_over_lifetime: Option<(f32, f32)>,
    /// m/s², world space.
    pub force_over_lifetime: Option<Vec3>,
    pub limit_velocity: Option<Limit>,
    pub sheet: Option<Sheet>,
    pub drawn: Drawn,
    pub seed: u64,
}

impl Settings {
    /// As Unity's `new GameObject(name, typeof(ParticleSystem))`, start speed 0.
    pub fn new(max_particles: usize, drawn: Drawn) -> Settings {
        Settings {
            max_particles,
            space: Space::World,
            gravity: 0.0,
            start_lifetime: 5.0,
            start_size: 1.0,
            start_rotation: 0.0,
            start_colour: Vec4::ONE,
            size_over_lifetime: None,
            colour_over_lifetime: None,
            rotation_over_lifetime: None,
            force_over_lifetime: None,
            limit_velocity: None,
            sheet: None,
            drawn,
            seed: 0,
        }
    }
}

/// Unity's `EmitParams`; what it leaves, the system's settings give.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grain {
    pub position: Vec3,
    pub velocity: Vec3,
    pub size: f32,
    pub life: f32,
    /// Degrees.
    pub rotation: Option<f32>,
    pub seed: Option<u32>,
}

impl Grain {
    /// As Unity's `Emit(count)` before the grains are written back.
    pub fn plain(settings: &Settings) -> Grain {
        Grain {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            size: settings.start_size,
            life: settings.start_lifetime,
            rotation: None,
            seed: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// In the system's space.
    pub position: Vec3,
    pub velocity: Vec3,
    pub start_size: f32,
    pub start_lifetime: f32,
    pub remaining_lifetime: f32,
    /// Degrees.
    pub rotation: f32,
    pub start_colour: Vec4,
    pub random_seed: u32,
}

impl Particle {
    /// 0 just born, 1 at its end.
    pub fn age(&self) -> f32 {
        if self.start_lifetime <= 0.0 {
            return 1.0;
        }

        (1.0 - (self.remaining_lifetime / self.start_lifetime)).clamp(0.0, 1.0)
    }

    /// Metres across.
    pub fn size(&self, settings: &Settings) -> f32 {
        self.start_size
            * settings
                .size_over_lifetime
                .as_ref()
                .map_or(1.0, |curve| curve.at(self.age()))
    }

    pub fn colour(&self, settings: &Settings) -> Vec4 {
        let alpha = settings
            .colour_over_lifetime
            .as_ref()
            .map_or(1.0, |gradient| gradient.alpha_at(self.age()));
        Vec4::new(
            self.start_colour.x,
            self.start_colour.y,
            self.start_colour.z,
            self.start_colour.w * alpha,
        )
    }

    pub fn frame(&self, settings: &Settings) -> Option<u32> {
        settings.sheet.map(|sheet| sheet.frame(self.age()))
    }

    /// Degrees a second.
    fn spin(&self, settings: &Settings) -> f32 {
        settings
            .rotation_over_lifetime
            .map_or(0.0, |(least, most)| {
                let share = (self.random_seed % 10_000) as f32 / 10_000.0;
                (least + ((most - least) * share)).to_degrees()
            })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSystem {
    settings: Settings,
    /// Oldest first.
    particles: Vec<Particle>,
    draws: Draws,
}

impl ParticleSystem {
    pub fn new(settings: Settings) -> ParticleSystem {
        let draws = Draws::new(settings.seed);
        ParticleSystem {
            particles: Vec::with_capacity(settings.max_particles.min(1024)),
            settings,
            draws,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub(crate) fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    /// Unity's `GetParticles` and `SetParticles`.
    pub(crate) fn particles_mut(&mut self) -> &mut [Particle] {
        &mut self.particles
    }

    pub fn count(&self) -> usize {
        self.particles.len()
    }

    pub fn room(&self) -> usize {
        self.settings
            .max_particles
            .saturating_sub(self.particles.len())
    }

    /// As many as it has room for: how many it took.
    pub fn emit(&mut self, grains: &[Grain]) -> usize {
        let taken = grains.len().min(self.room());
        for grain in &grains[..taken] {
            let drawn = self.draws.next_u64() as u32;
            self.particles.push(Particle {
                position: grain.position,
                velocity: grain.velocity,
                start_size: grain.size,
                start_lifetime: grain.life,
                remaining_lifetime: grain.life,
                rotation: grain.rotation.unwrap_or(self.settings.start_rotation),
                start_colour: self.settings.start_colour,
                random_seed: grain.seed.unwrap_or(drawn),
            });
        }

        taken
    }

    pub(crate) fn emit_one(&mut self, grain: Grain) -> bool {
        self.emit(std::slice::from_ref(&grain)) == 1
    }

    pub fn advance(&mut self, seconds: f32) {
        if seconds <= 0.0 || self.particles.is_empty() {
            return;
        }

        // A hair under a whole number of steps is that many steps, not one more.
        let steps = ((seconds / STEP) - 1e-3).ceil().max(1.0) as u32;
        let step = seconds / steps as f32;
        for _ in 0..steps {
            self.step(step);
            if self.particles.is_empty() {
                return;
            }
        }
    }

    fn step(&mut self, seconds: f32) {
        let settings = &self.settings;
        let pull =
            (Vec3::NEG_Y * settings.gravity) + settings.force_over_lifetime.unwrap_or(Vec3::ZERO);
        let keep = settings
            .limit_velocity
            .as_ref()
            .map(|limit| (1.0 - limit.dampen.clamp(0.0, 1.0)).powf(seconds * DAMPEN_RATE));
        self.particles.retain_mut(|particle| {
            particle.remaining_lifetime -= seconds;
            if particle.remaining_lifetime <= 0.0 {
                return false;
            }

            particle.velocity += pull * seconds;
            if let (Some(limit), Some(keep)) = (settings.limit_velocity.as_ref(), keep) {
                let most = limit.limit.at(particle.age()).max(0.0);
                let speed = particle.velocity.length();
                if speed > most {
                    let slowed = most + ((speed - most) * keep);
                    particle.velocity *= slowed / speed;
                }
            }

            particle.position += particle.velocity * seconds;
            particle.rotation += particle.spin(settings) * seconds;
            true
        });
    }

    pub fn clear(&mut self) {
        self.particles.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eased_curve_holds_its_keys_and_eases_between() {
        let curve = Curve::eased(&[(0.0, 0.6), (0.05, 1.0), (0.45, 0.55), (1.0, 0.3)]);
        assert_eq!(curve.at(-1.0), 0.6);
        assert_eq!(curve.at(0.05), 1.0);
        assert_eq!(curve.at(1.0), 0.3);
        assert_eq!(curve.at(2.0), 0.3);
        let middle = curve.at(0.25);
        assert!((middle - 0.775).abs() < 1e-6, "{middle}");
        let early = curve.at(0.1);
        assert!(early > 0.55 + (0.45 * 0.8), "flat at a key: {early}");
        let straight = Curve::linear((0.0, 0.0), (1.0, 1.0));
        assert_eq!(straight.at(0.3), 0.3);
    }

    #[test]
    fn a_system_takes_only_what_it_has_room_for() {
        let mut system = ParticleSystem::new(Settings::new(4, Drawn::Billboard));
        let grain = Grain {
            life: 1.0,
            size: 1.0,
            ..Grain::default()
        };
        assert_eq!(system.emit(&[grain; 3]), 3);
        assert_eq!(system.room(), 1);
        assert_eq!(system.emit(&[grain; 3]), 1);
        assert_eq!(system.count(), 4);
        assert!(!system.emit_one(grain));
        system.advance(1.0);
        assert_eq!(system.count(), 0, "its life run out");
    }

    #[test]
    fn a_grain_falls_as_gravity_has_it() {
        let mut settings = Settings::new(1, Drawn::Billboard);
        settings.gravity = 9.8;
        let mut system = ParticleSystem::new(settings);
        system.emit_one(Grain {
            velocity: Vec3::Y * 9.8,
            life: 5.0,
            size: 1.0,
            ..Grain::default()
        });
        system.advance(1.0);
        let grain = system.particles()[0];
        assert!(
            grain.velocity.y.abs() < 1e-4,
            "at its top: {}",
            grain.velocity.y
        );
        assert!(
            (grain.position.y - 4.9).abs() < 0.2,
            "about half of g: {}",
            grain.position.y
        );
    }

    #[test]
    fn a_limit_damps_the_speed_over_it() {
        let mut settings = Settings::new(1, Drawn::Billboard);
        settings.limit_velocity = Some(Limit {
            limit: Amount::Constant(1.0),
            dampen: 0.5,
        });
        let mut system = ParticleSystem::new(settings);
        system.emit_one(Grain {
            velocity: Vec3::X * 9.0,
            life: 5.0,
            size: 1.0,
            ..Grain::default()
        });
        system.advance(STEP);
        let speed = system.particles()[0].velocity.length();
        assert!((speed - 5.0).abs() < 1e-4, "half the excess: {speed}");
        system.advance(2.0);
        let speed = system.particles()[0].velocity.length();
        assert!((1.0 - 1e-6..1.0 + 1e-3).contains(&speed), "{speed}");
    }

    #[test]
    fn the_same_seed_draws_the_same() {
        let mut a = Draws::new(7);
        let mut b = Draws::new(7);
        let mut c = Draws::new(8);
        let drawn: Vec<f32> = (0..8).map(|_| a.share()).collect();
        assert_eq!(drawn, (0..8).map(|_| b.share()).collect::<Vec<_>>());
        assert_ne!(drawn, (0..8).map(|_| c.share()).collect::<Vec<_>>());
        assert!(drawn.iter().all(|share| (0.0..1.0).contains(share)));
    }

    #[test]
    fn a_sheet_plays_once_over_a_life() {
        let sheet = Sheet { across: 4, down: 4 };
        assert_eq!(sheet.frame(0.0), 0);
        assert_eq!(sheet.frame(0.5), 8);
        assert_eq!(sheet.frame(1.0), 15);
    }
}
