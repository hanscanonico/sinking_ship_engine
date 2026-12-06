//! An engine-free particle system: the modules of Unity's `ParticleSystem` that `GashFx`
//! configures, and no others, stepped by the match's clock. Unity's ran in its engine; here a
//! system is data — its settings and its grains — and the client draws what `GashFx` makes of
//! them (`gash_fx::Sprite`).
//!
//! What it copies of Unity's modules, as `GashFx` set them up:
//! - **Main**: simulation space (world, or a holder's own space: Unity's `Custom`), the most
//!   grains it holds, start lifetime, size, rotation and colour (Unity's defaults: 5 s, 1 m,
//!   0°, white), start speed 0, and gravity (`gravityModifier` times Unity's 9.81 m/s², given
//!   here as metres a second a second straight down). Emission and shape are off: every grain is
//!   emitted by hand, where and how it is asked (`emit`, `emit_one`).
//! - **Size over lifetime**: the start size times a curve of the grain's age (0…1).
//! - **Colour over lifetime**: a gradient of alpha over age (its colour keys white).
//! - **Rotation over lifetime**: a turn a second, in radians, random between two constants by
//!   the grain's own seed.
//! - **Force over lifetime**: a constant acceleration, world space.
//! - **Limit velocity over lifetime**: a speed limit (constant or a curve of age) and how hard
//!   the speed over it is damped: the excess keeps `(1 - dampen)` of itself each thirtieth of a
//!   second, so the damping does not hang on the frame rate.
//! - **Texture sheet animation**: a whole sheet of tiles played once over the grain's life.
//! - **Renderer**: billboard, stretched along the velocity (`velocity_scale`, `length_scale`),
//!   or lying flat (Unity's horizontal billboard).
//!
//! Curves are Unity's `AnimationCurve` as `new Keyframe(time, value)` makes them, with flat
//! tangents (a smooth ease between each two keys), or `AnimationCurve.Linear`; past either end
//! they hold their end's value.
//!
//! Deterministic: no wall clock, no global random numbers. A system draws its grains' seeds
//! from its own xorshift64* stream (`Draws`), as `Flotsam` and `DeckDebris` draw theirs, and
//! `advance` steps every grain in order in steps of at most `STEP` seconds.

use glam::{Vec3, Vec4};

/// The longest step `advance` takes at once, in seconds: a longer time is cut into steps no
/// longer than this, so a grain flies the same arc whatever the frame rate.
pub const STEP: f32 = 1.0 / 30.0;

/// The rate the limit's damping is given at: Unity's `dampen` is the share of the excess speed
/// taken off a thirtieth of a second.
pub const DAMPEN_RATE: f32 = 30.0;

/// A seeded stream of numbers (xorshift64*), presentation only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draws(u64);

impl Draws {
    /// A stream from a seed; any seed, zero too, gives a stream of its own.
    pub fn new(seed: u64) -> Draws {
        // splitmix64 of the seed: never zero, and near seeds far apart.
        let mut mixed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        Draws(if mixed == 0 {
            0x2545_F491_4F6C_DD1D
        } else {
            mixed
        })
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// The next share, 0 to under 1 (.NET's `NextDouble` as a float).
    pub fn share(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A curve over a grain's age, 0…1 (Unity's `AnimationCurve`).
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// Its keys, (time, value), in order of time.
    pub keys: Vec<(f32, f32)>,
    /// Straight between its keys (`AnimationCurve.Linear`) rather than eased (flat tangents).
    pub straight: bool,
}

impl Curve {
    /// Keys made as `new Keyframe(time, value)` makes them: flat tangents, eased between.
    pub fn eased(keys: &[(f32, f32)]) -> Curve {
        Curve {
            keys: keys.to_vec(),
            straight: false,
        }
    }

    /// `AnimationCurve.Linear(from, a, to, b)`.
    pub fn linear(from: (f32, f32), to: (f32, f32)) -> Curve {
        Curve {
            keys: vec![from, to],
            straight: true,
        }
    }

    /// Its value at a time.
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

/// A number a module takes: a constant, or a curve of the grain's age (Unity's `MinMaxCurve`,
/// the modes `GashFx` uses).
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

/// A gradient of alpha over a grain's age, its colour keys white (Unity's `Gradient`, blend
/// mode Blend): straight between keys, holding its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    /// (time, alpha), in order of time.
    pub alpha: Vec<(f32, f32)>,
}

impl Gradient {
    pub fn alpha_at(&self, age: f32) -> f32 {
        Curve {
            keys: self.alpha.clone(),
            straight: true,
        }
        .at(age)
    }
}

/// Limit velocity over lifetime: a speed limit, and the share of the speed over it damped a
/// thirtieth of a second.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    pub limit: Amount,
    pub dampen: f32,
}

/// Texture sheet animation: a grid of tiles, across and down, played once over a grain's life
/// from the first tile to the last (whole sheet, frame over time linear 0…1, one cycle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub across: u32,
    pub down: u32,
}

impl Sheet {
    /// The tile a grain shows at an age, 0 to the last, read across then down.
    pub fn frame(&self, age: f32) -> u32 {
        let tiles = self.across * self.down;
        let frame = (age.clamp(0.0, 1.0) * tiles as f32).floor() as u32;
        frame.min(tiles.saturating_sub(1))
    }
}

/// Where a system's grains are: the world, or the space of a holder it is drawn under (Unity's
/// `Custom` simulation space), so they move with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    World,
    Held,
}

/// How a grain is drawn (Unity's `ParticleSystemRenderMode`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    /// A square card turned to the eye.
    Billboard,
    /// A card stretched along the grain's flight: `size * length_scale + speed * velocity_scale`
    /// long, its size across.
    Stretch {
        velocity_scale: f32,
        length_scale: f32,
    },
    /// A square card lying flat (Unity's `HorizontalBillboard`).
    Lying,
}

/// A system's settings: its main module and every other module `GashFx` uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub max_particles: usize,
    pub space: Space,
    /// Metres a second a second straight down (Unity's `gravityModifier` times its 9.81).
    pub gravity: f32,
    pub start_lifetime: f32,
    pub start_size: f32,
    /// Degrees.
    pub start_rotation: f32,
    pub start_colour: Vec4,
    pub size_over_lifetime: Option<Curve>,
    pub colour_over_lifetime: Option<Gradient>,
    /// Radians a second, random between two constants by each grain's seed.
    pub rotation_over_lifetime: Option<(f32, f32)>,
    /// Metres a second a second, world space.
    pub force_over_lifetime: Option<Vec3>,
    pub limit_velocity: Option<Limit>,
    pub sheet: Option<Sheet>,
    pub drawn: Drawn,
    /// The seed of its own stream, which gives each grain its seed.
    pub seed: u64,
}

impl Settings {
    /// A system as Unity's `new GameObject(name, typeof(ParticleSystem))` has one, its start
    /// speed 0, holding so many grains in the world, drawn so: every other module off.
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

/// A grain asked of a system: what Unity's `EmitParams` (or a particle written back after
/// `Emit`) sets of it — where, how fast, how big and how long —, its turn and seed where it is
/// given them; what it leaves, the system's settings give it.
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
    /// A grain asked with no settings of its own: the system's start values (Unity's
    /// `Emit(count)` before the grains are written back).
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

/// A grain in flight (Unity's `ParticleSystem.Particle`).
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
    /// How far through its life it is, 0 just born to 1 at its end.
    pub fn age(&self) -> f32 {
        if self.start_lifetime <= 0.0 {
            return 1.0;
        }

        (1.0 - (self.remaining_lifetime / self.start_lifetime)).clamp(0.0, 1.0)
    }

    /// How big it is drawn now, in metres across: its start size by the size curve.
    pub fn size(&self, settings: &Settings) -> f32 {
        self.start_size
            * settings
                .size_over_lifetime
                .as_ref()
                .map_or(1.0, |curve| curve.at(self.age()))
    }

    /// Its colour now: its start colour by the colour over its lifetime.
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

    /// The tile of its sheet it shows now, if its system plays one.
    pub fn frame(&self, settings: &Settings) -> Option<u32> {
        settings.sheet.map(|sheet| sheet.frame(self.age()))
    }

    /// Its turn a second, in degrees: between the system's two constants by its own seed.
    fn spin(&self, settings: &Settings) -> f32 {
        settings
            .rotation_over_lifetime
            .map_or(0.0, |(least, most)| {
                let share = (self.random_seed % 10_000) as f32 / 10_000.0;
                (least + ((most - least) * share)).to_degrees()
            })
    }
}

/// A particle system: its settings and its grains, oldest first.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSystem {
    settings: Settings,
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

    /// Its settings to change (a holder's space taken or given up, say).
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    /// Its grains in flight, oldest first, in its space.
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    /// Its grains, to be written back (Unity's `GetParticles` and `SetParticles`).
    pub fn particles_mut(&mut self) -> &mut [Particle] {
        &mut self.particles
    }

    /// How many grains are up (Unity's `particleCount`).
    pub fn count(&self) -> usize {
        self.particles.len()
    }

    /// How many more it has room for (Unity's `maxParticles - particleCount`).
    pub fn room(&self) -> usize {
        self.settings
            .max_particles
            .saturating_sub(self.particles.len())
    }

    /// Emits grains as asked, in order, as many as it has room for, and says how many it took:
    /// a full system takes fewer, as it would one at a time. Each is just born, its life all
    /// left; a grain given no turn takes the start rotation, and one given no seed a seed of
    /// the system's own stream.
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

    /// Emits one grain (Unity's `Emit(EmitParams, 1)`); whether there was room for it.
    pub fn emit_one(&mut self, grain: Grain) -> bool {
        self.emit(std::slice::from_ref(&grain)) == 1
    }

    /// Lets so many seconds go by: each grain ages, falls, is pushed and slowed as its modules
    /// say, flies on and turns; a grain whose life runs out is gone.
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

    /// Every grain gone (Unity's `Clear`).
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
