//! What water leaves on bodies: their wet clothes, drips, splashes and wet prints (ADR 0160).

use crate::crown::{Crown, Ring, Tear, RING_SECONDS};
use crate::gash_fx::System;
use crate::maths::{lerp, smoothstep, Draws, GRAVITY};
use crate::particles::{Curve, Drawn, Grain, Particle, ParticleSystem, Settings, Sheet};
use crate::splash_picture;
use crate::sprites::{self, Sprite, SpriteLook};
use glam::{Mat4, Vec3, Vec4};
use std::collections::VecDeque;

/// Past this many metres from the eye a body throws, drips and prints nothing.
const RANGE: f32 = 25.0;
const DROPS_MOST: usize = 1400;
/// Streaks outside and in: round drops read as beads of light.
const HELD: [System; 4] = [
    System::Stream,
    System::StreamInside,
    System::Water,
    System::WaterInside,
];
/// Where in `HELD` the ragged sheets of water begin.
const CLOTS: usize = 2;
/// sRGB, strength as alpha.
const THROWN: Vec4 = Vec4::new(0.93, 0.96, 0.98, 0.85);
/// Seconds of its flight a drop is drawn along at most, and the least share of that.
const STREAK: f32 = 0.009;
const STREAK_LEAST: f32 = 0.08;
/// As `STREAK` and `STREAK_LEAST`, a rag's: it is drawn out further than a drop.
const CLOT_STREAK: f32 = 0.07;
const CLOT_STREAK_LEAST: f32 = 0.2;
const PRINTS_MOST: usize = 260;
/// A splash's white body: its puffs at most, and their colour (linear, strength as alpha).
const SPRAY_MOST: usize = 480;
const SPRAY: Vec4 = Vec4::new(0.9, 0.94, 0.96, 0.22);

/// Metres walked between two steps, and a foot's place either side of the way.
const STRIDE: f32 = 0.72;
const FOOT_ASIDE: f32 = 0.1;
/// Metres between two frames past which a seat was put elsewhere, not walked.
const MOST_WALKED: f32 = 2.0;

/// Water over the feet (m) a step splashes in, and where a wader's thighs push it up instead.
const SPLASHES_FROM: f32 = 0.012;
const PUSHES_FROM: f32 = 0.35;
/// The walk and the run (m/s) a step's splash grows between.
const SOFT: f32 = 1.0;
const HARD: f32 = 5.0;
/// As hard, with water to the shins (m/s): no one runs faster in it.
const HARD_WADING: f32 = 2.8;
/// A fall into water this deep (m) this fast (m/s) throws a crown of it.
pub(crate) const CROWN_DEEP: f32 = 0.15;
pub(crate) const CROWN_FAST: f32 = 2.0;
/// The fall (m/s) that throws the hardest.
pub(crate) const CROWN_HARDEST: f32 = 8.0;
/// The share of a sheet's tears that shed a drop big enough to see, and the m/s it strays by.
const SHED_SHARE: f32 = 0.6;
const SHED_STRAYS: f32 = 0.7;
/// Litres in a tear of the common size: a larger one's drop is larger, by a third at most.
const SHED_COMMON: f32 = 1.0 / 600.0;
/// Fine drops the hardest fall throws low and far, and how fast along the water (m/s).
const SPRAY_FAR: f32 = 140.0;
const SPRAY_FAST: [f32; 2] = [3.5, 6.5];
/// Seconds till a fall throws its jet, and the least fall (m/s) that does.
const JET_AFTER: f32 = 0.2;
const JET_FAST: f32 = 3.5;
/// Metres swum between two strokes, seconds between them treading water, and the deepest feet seen.
const STROKE: f32 = 0.9;
/// Seconds between the rings a body standing in water sends out.
const STIRS: f32 = 0.9;
const RINGS_MOST: usize = 96;
/// Metres off the water's face a hand still ruffles it, and that it goes between two rings.
const HAND_REACHES: f32 = 0.16;
const HAND_SWEEP: f32 = 0.2;
const TREADS: f32 = 0.75;
const SWIMS_UNDER: f32 = 1.65;
/// Metres a swimmer's chest lies ahead of where its feet are counted.
const SWIMS_AHEAD: f32 = 1.0;
/// Metres further under that a swimmer still stirs the face over it.
const STIRS_UNDER: f32 = 0.6;
/// The fall (m/s) whose splash covers the eye, and the water (m) a pour is felt over.
const CROWN_WETS: f32 = 9.0;
const POURED_UNDER: f32 = 1.0;

/// Drops a second off a body soaked through, and the soak it stops dripping at.
const DRIPS: f32 = 26.0;
const DRIPS_FROM: f32 = 0.3;
const DRIP_SIZE: f32 = 0.014;

/// Metres walked on a dry floor till the soles leave nothing, and what wet clothes keep them at.
const SOLES_DRY: f32 = 9.0;
const SOLES_KEPT: f32 = 0.45;
const PRINT_LEAST: f32 = 0.08;
const PRINT_SECONDS: f32 = 26.0;
const PRINT_LENGTH: f32 = 0.34;
const PRINT_DARK: f32 = 0.62;
const PRINT_LIFT: f32 = 0.006;

/// Under this soak a body is dry, and the next water starts its mark afresh.
const DRY: f32 = 0.01;

/// How wet a body is drawn, and up to what share of its height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Damp {
    pub amount: f32,
    pub reach: f32,
}

/// A body on this frame; world space but for `ship`.
#[derive(Clone, Copy, Debug)]
pub struct Walker {
    pub seat: usize,
    /// From the eye, metres.
    pub distance: f32,
    /// The eye's own: no drips fall before it.
    pub own: bool,
    pub inside: bool,
    /// On its feet, on her first piece, on her decks.
    pub walks: bool,
    pub feet: Vec3,
    pub up: Vec3,
    /// Its feet and the way it faces in her space.
    pub ship: Vec3,
    pub ahead: Vec3,
    /// Water over its feet, metres; 0 or less on a dry floor.
    pub depth: f32,
    /// The sim's `soak`.
    pub soak: f32,
    pub velocity: Vec3,
}

#[derive(Clone, Copy, Debug, Default)]
struct Kept {
    damp: Damp,
    last: Option<Vec3>,
    depth: f32,
    falling: f32,
    walked: f32,
    left: bool,
    soles: f32,
    owed: f32,
    stirs: f32,
    jet: Option<Jet>,
}

#[derive(Clone, Copy, Debug)]
struct Jet {
    wait: f32,
    at: Vec3,
    hard: f32,
}

#[derive(Clone, Copy, Debug)]
struct Print {
    at: Vec3,
    ahead: Vec3,
    left: bool,
    wet: f32,
    inside: bool,
    age: f32,
}

pub struct WetBodies {
    kept: Vec<Kept>,
    /// As `HELD`.
    drops: [ParticleSystem; 4],
    /// White water thrown up fine, outside and in: a splash's body.
    spray: [ParticleSystem; 2],
    prints: VecDeque<Print>,
    crowns: Vec<Crown>,
    rings: VecDeque<Ring>,
    /// The eye's own hands as last seen, and how far each has gone through the water since its ring.
    hands: Option<[Vec3; 2]>,
    swept: [f32; 2],
    /// Where the water over the eye's own body stands.
    face: Option<Vec3>,
    random: Draws,
    /// How much water struck the eye's own body this step, 0 to 1.
    splashed: f32,
}

/// How hard a fall of `fell` m/s throws her water, 0.25 to 1.
pub(crate) fn hardness(fell: f32) -> f32 {
    (fell / CROWN_HARDEST).clamp(0.25, 1.0)
}

/// A drop or a rag drawn along its flight by its size and `seconds` of it.
fn streak(drop: &Particle, size: f32, seconds: f32) -> Option<Vec3> {
    let speed = drop.velocity.length();
    (speed > 0.0).then(|| drop.velocity * ((size + speed * seconds) / speed))
}

/// 0 to 1, a drop's own for as long as it flies.
fn own(drop: &Particle) -> f32 {
    drop.random_seed as f32 / u32::MAX as f32
}

/// Drops drawn along their flight, or torn sheets (`Water`, `WaterInside`).
pub(crate) fn settings(seed: u64, system: System) -> Settings {
    let mut made = system.settings(seed);
    made.max_particles = DROPS_MOST;
    let sheet = matches!(system, System::Water | System::WaterInside);
    made.drawn = Drawn::Stretch {
        velocity_scale: if sheet { CLOT_STREAK } else { STREAK },
        length_scale: 1.0,
    };
    if sheet {
        made.sheet = Some(Sheet {
            across: splash_picture::FRAMES,
            down: splash_picture::FRAMES,
        });
        made.size_over_lifetime = Some(Curve::eased(&[(0.0, 0.45), (0.35, 0.85), (1.0, 1.1)]));
    }
    made
}

impl Kept {
    /// The mark stands where the water reached till the body is dry.
    fn soaks(&mut self, soak: f32) -> Damp {
        let reach = if soak < DRY {
            0.0
        } else {
            self.damp.reach.max(soak)
        };
        let amount = if reach > 0.0 {
            (soak / reach).clamp(0.0, 1.0).sqrt()
        } else {
            0.0
        };
        self.damp = Damp { amount, reach };
        self.damp
    }
}

impl WetBodies {
    pub fn new(seed: u64) -> WetBodies {
        WetBodies {
            kept: Vec::new(),
            drops: HELD.map(|system| ParticleSystem::new(settings(seed ^ 0xD209, system))),
            spray: [System::Mist, System::MistInside].map(|system| {
                let mut made = system.settings(seed ^ 0x5B4A);
                made.max_particles = SPRAY_MOST;
                // It hangs where it was thrown: wind would carry a splash off down a corridor.
                made.force_over_lifetime = None;
                ParticleSystem::new(made)
            }),
            prints: VecDeque::new(),
            crowns: Vec::new(),
            rings: VecDeque::new(),
            hands: None,
            swept: [0.0; 2],
            face: None,
            random: Draws::new(seed ^ 0x3E7_B0D1),
            splashed: 0.0,
        }
    }

    /// A replay sought, a new match.
    pub fn clear(&mut self) {
        self.kept.clear();
        self.prints.clear();
        self.crowns.clear();
        self.rings.clear();
        for drops in self.drops.iter_mut().chain(&mut self.spray) {
            drops.clear();
        }
    }

    pub fn damp(&self, seat: usize) -> Damp {
        self.kept.get(seat).map_or(Damp::default(), |k| k.damp)
    }

    pub fn splashed(&self) -> f32 {
        self.splashed
    }

    pub fn crowns(&self) -> &[Crown] {
        &self.crowns
    }

    /// The height of the water over the eye's own body, where it stands in some.
    pub fn face(&self) -> Option<f32> {
        self.face.map(|face| face.y)
    }

    pub fn rings(&mut self) -> &[Ring] {
        self.rings.make_contiguous()
    }

    pub fn counts(&self) -> (usize, usize) {
        (
            self.drops.iter().map(ParticleSystem::count).sum(),
            self.prints.len(),
        )
    }

    pub fn step(&mut self, walkers: &[Walker], seconds: f32) {
        self.splashed = 0.0;
        for drops in self.drops.iter_mut().chain(&mut self.spray) {
            drops.advance(seconds);
        }
        for print in &mut self.prints {
            print.age += seconds;
        }
        self.prints.retain(|print| print.age < PRINT_SECONDS);
        let mut torn = Vec::new();
        for crown in &mut self.crowns {
            let over = |tear: &Tear| tear.at.y - crown.at.y;
            torn.extend(
                crown
                    .torn(seconds)
                    .into_iter()
                    .map(|tear| (crown.inside, over(&tear), tear)),
            );
            crown.age += seconds;
        }
        self.crowns.retain(|crown| crown.age < crown.lasts());
        for (inside, over, tear) in torn {
            self.shed(inside, over, tear);
        }
        for ring in &mut self.rings {
            ring.age += seconds;
        }
        self.rings.retain(|ring| ring.age < RING_SECONDS);
        for walker in walkers {
            if self.kept.len() <= walker.seat {
                self.kept.resize(walker.seat + 1, Kept::default());
            }
            self.go(walker, seconds);
        }
    }

    fn go(&mut self, walker: &Walker, seconds: f32) {
        if walker.own {
            let wades = walker.depth > SPLASHES_FROM;
            self.face = wades.then(|| walker.feet + (walker.up * walker.depth));
        }
        let mut kept = self.kept[walker.seat];
        let damp = kept.soaks(walker.soak);
        let walked = kept
            .last
            .map_or(0.0, |last| (walker.ship - last).with_y(0.0).length());
        let walked = if walked > MOST_WALKED { 0.0 } else { walked };
        let near = walker.distance <= RANGE;

        let fell = -kept.falling;
        let in_now = walker.depth > CROWN_DEEP && kept.depth <= CROWN_DEEP;
        if near && kept.last.is_some() && in_now && fell > CROWN_FAST {
            self.crown(walker, fell);
            kept.jet = (fell > JET_FAST).then(|| Jet {
                wait: JET_AFTER,
                at: walker.feet + (walker.up * walker.depth),
                hard: (fell / 8.0).min(1.0),
            });
            if walker.own {
                self.splashed = (fell / CROWN_WETS).min(1.0);
            }
        }
        // Soaked whole with its head out of the water: a pour came down on it.
        if walker.own && walker.soak > 0.99 && walker.depth < POURED_UNDER {
            self.splashed = self.splashed.max(0.8);
        }

        if walker.walks {
            kept.walked += walked;
            if walker.depth > SPLASHES_FROM {
                kept.soles = 1.0;
            } else {
                kept.soles *= (-walked * 3.0 / SOLES_DRY).exp();
                kept.soles = kept.soles.max(walker.soak * SOLES_KEPT);
            }
            if kept.walked >= STRIDE {
                kept.walked = (kept.walked - STRIDE).min(STRIDE);
                kept.left = !kept.left;
                if near && walker.depth > SPLASHES_FROM {
                    self.splash(walker, kept.left);
                } else if near && kept.soles > PRINT_LEAST {
                    self.print(walker, kept.left, kept.soles);
                }
            }
        } else if (PUSHES_FROM..SWIMS_UNDER + STIRS_UNDER).contains(&walker.depth) {
            kept.walked += walked.max(seconds * STROKE / TREADS);
            if kept.walked >= STROKE {
                kept.walked = 0.0;
                kept.left = !kept.left;
                if near {
                    let over = (walker.depth - SWIMS_UNDER).max(0.0) / STIRS_UNDER;
                    self.stroke(walker, kept.left, 1.0 - over);
                }
            }
        } else {
            kept.walked = 0.0;
        }

        if let Some(jet) = &mut kept.jet {
            jet.wait -= seconds;
            if jet.wait <= 0.0 {
                self.jet(walker, *jet);
                kept.jet = None;
            }
        }

        // Even standing, or treading water, a body in it is never quite still.
        if near && walker.depth > SPLASHES_FROM && walker.depth < SWIMS_UNDER + STIRS_UNDER {
            let speed = walker.velocity.with_y(0.0).length();
            kept.stirs += seconds * (1.0 + 2.0 * speed);
            if kept.stirs >= STIRS {
                kept.stirs = 0.0;
                // Pushing through it, a body leaves beaten water behind; standing, only rings.
                let pushed = smoothstep(0.4, 1.4, speed) * smoothstep(0.25, 0.6, walker.depth);
                let chest = if walker.walks { 0.0 } else { SWIMS_AHEAD };
                let way = walker.velocity.with_y(0.0).normalize_or_zero();
                let face = walker.feet + (walker.up * walker.depth) + (way * chest);
                self.ring(face, 0.22 + 0.25 * pushed);
            }
        }

        let drips = smoothstep(DRIPS_FROM, 1.0, walker.soak) * damp.reach;
        if near && !walker.own && drips > 0.0 && walker.depth < damp.reach {
            kept.owed += DRIPS * drips * seconds;
            while kept.owed >= 1.0 {
                kept.owed -= 1.0;
                self.drip(walker, damp.reach);
            }
        }
        kept.last = Some(walker.ship);
        kept.depth = walker.depth;
        kept.falling = walker.velocity.y;
        self.kept[walker.seat] = kept;
    }

    fn splash(&mut self, walker: &Walker, left: bool) {
        let flat = walker.velocity.with_y(0.0);
        let speed = flat.length();
        let wading = smoothstep(0.02, 0.2, walker.depth);
        let hard = ((speed - SOFT) / (lerp(HARD, HARD_WADING, wading) - SOFT)).clamp(0.0, 1.0);
        let way = flat.normalize_or(Vec3::X);
        let aside = way.cross(walker.up).normalize_or_zero() * if left { -1.0 } else { 1.0 };
        let wades = smoothstep(PUSHES_FROM * 0.5, PUSHES_FROM, walker.depth);
        // A film gives little water to throw; past the ankles a stride throws all it can.
        let full = smoothstep(0.0, 0.12, walker.depth);
        let grains = (lerp(8.0, 40.0, hard) * lerp(0.4, 1.0, full)).round() as usize;
        let at = walker.feet
            + (walker.up * walker.depth)
            + (aside * FOOT_ASIDE * (1.0 + wades))
            + (way * 0.15);
        self.ring(at, lerp(0.3, 0.7, hard) * full);
        let up = lerp(1.2, 2.9, hard) * lerp(0.55, 1.0, full) * lerp(1.0, 0.7, wades);
        for _ in 0..grains {
            let out = sprites::spread(walker.up, lerp(58.0, 40.0, wades), &mut self.random);
            let velocity = (out * (up * lerp(0.45, 1.0, self.next())))
                + (flat * lerp(0.25, 0.6, self.next()))
                + (aside * (0.5 * self.next()));
            let off = (aside * (self.next() - 0.5) + way * (self.next() - 0.5)) * 0.2;
            let size = lerp(0.007, 0.026, self.next() * self.next()) * lerp(0.8, 1.25, hard);
            self.throw(walker.inside, at + off, velocity, size);
        }
        let clots = (13.0 * hard * full).round() as usize;
        for _ in 0..clots {
            let out = sprites::spread(walker.up, 44.0, &mut self.random);
            let velocity = (out * (up * lerp(0.45, 0.85, self.next())))
                + (flat * lerp(0.35, 0.7, self.next()))
                + (aside * (0.6 * self.next()));
            let size = lerp(0.18, 0.52, self.next()) * lerp(0.7, 1.2, hard);
            self.clot(walker.inside, at, velocity, size);
        }
    }

    /// `share`: 1 at the face, less the deeper under it the body swims.
    fn stroke(&mut self, walker: &Walker, left: bool, share: f32) {
        let flat = walker.velocity.with_y(0.0);
        let way = flat.try_normalize().unwrap_or(walker.ahead);
        let aside = way.cross(walker.up).normalize_or_zero() * if left { -0.35 } else { 0.35 };
        let hard = (flat.length() / 2.0).clamp(0.3, 1.0);
        let reach = way * (SWIMS_AHEAD + 0.5);
        let at = walker.feet + (walker.up * walker.depth) + reach + aside;
        self.ring(at, (0.62 + 0.25 * hard) * (0.6 + 0.4 * share));
        for _ in 0..(26.0 * hard * share * share) as usize {
            let out = sprites::spread(walker.up, 55.0, &mut self.random);
            let velocity = (out * lerp(0.5, 1.8, self.next()) * hard.sqrt()) + (flat * 0.4);
            // Along the arm's sweep: from one point it hangs there as a tuft.
            let swept = (way * (self.next() - 0.5) * 0.8) + (aside * (self.next() - 0.3));
            let size = lerp(0.006, 0.02, self.next() * self.next());
            self.throw(walker.inside, at + swept, velocity, size);
        }
    }

    fn jet(&mut self, walker: &Walker, jet: Jet) {
        for k in 0..(34.0 * jet.hard) as usize {
            let out = sprites::spread(walker.up, 11.0, &mut self.random);
            let velocity = out * lerp(1.4, 4.4, self.next()) * jet.hard.sqrt();
            if k % 4 == 0 {
                let size = lerp(0.18, 0.36, self.next());
                self.clot(walker.inside, jet.at, velocity * 0.8, size);
            } else {
                let size = lerp(0.008, 0.03, self.next() * self.next());
                self.throw(walker.inside, jet.at, velocity, size);
            }
        }
    }

    fn crown(&mut self, walker: &Walker, fell: f32) {
        let hard = hardness(fell);
        let face = walker.feet + (walker.up * walker.depth);
        self.ring(face, 1.0);
        let seed = self.next() * 40.0;
        let velocity = walker.velocity - (walker.up * walker.velocity.dot(walker.up));
        self.crowns.push(Crown {
            at: face,
            hard,
            seed,
            age: 0.0,
            inside: walker.inside,
            velocity,
            deep: walker.depth,
        });
        // Struck out at once, at any speed; the rest is born where the sheets tear (`shed`).
        for _ in 0..lerp(220.0, 760.0, hard) as usize {
            let round = self.next() * std::f32::consts::TAU;
            let out = Vec3::new(round.cos(), 0.0, round.sin());
            let rise = lerp(1.0, 4.6, self.next()) * hard.sqrt();
            let level = (out * lerp(0.6, 2.6, self.next()) * (0.5 + hard)) + (velocity * 0.5);
            let size = self.bead();
            self.throw(
                walker.inside,
                face + (out * 0.3),
                level + (walker.up * rise),
                size,
            );
        }
        // Fine spray, low and far: in a corridor it reaches the walls (`Pool::spray` wets them).
        for _ in 0..(SPRAY_FAR * smoothstep(0.3, 0.9, hard)) as usize {
            let round = self.next() * std::f32::consts::TAU;
            let out = Vec3::new(round.cos(), 0.0, round.sin());
            let level = out * lerp(SPRAY_FAST[0], SPRAY_FAST[1], self.next()) + (velocity * 0.5);
            let rise = lerp(1.0, 2.4, self.next());
            let size = lerp(0.002, 0.005, self.next() * self.next());
            self.throw(
                walker.inside,
                face + (out * 0.3),
                level + (walker.up * rise),
                size,
            );
        }
        // Its white body: water beaten so fine it hangs a moment over where it was struck.
        for _ in 0..lerp(8.0, 24.0, hard) as usize {
            let round = self.next() * std::f32::consts::TAU;
            let out = Vec3::new(round.cos(), 0.0, round.sin());
            let far = lerp(0.18, 0.42, self.next());
            let velocity = (out * lerp(0.2, 1.1, self.next()) * (0.5 + hard))
                + (walker.up * lerp(0.6, 3.0, self.next()) * hard.sqrt());
            let grain = Grain {
                position: face + (out * far) + (walker.up * lerp(0.0, 0.25, self.next())),
                velocity,
                size: lerp(0.05, 0.14, self.next()) * lerp(0.7, 1.2, hard),
                life: lerp(0.25, 0.6, self.next()),
                rotation: Some(self.next() * 360.0),
                seed: None,
            };
            self.spray[usize::from(walker.inside)].emit_one(grain);
        }
        // Rags flying off the sheets' rims (`Crown`).
        let rags = lerp(5.0, 12.0, hard) as usize;
        for k in 0..rags {
            let round = (k as f32 + self.next()) / rags as f32 * std::f32::consts::TAU;
            let out = Vec3::new(round.cos(), 0.0, round.sin());
            let velocity = (out * lerp(0.9, 1.5, hard) * lerp(0.85, 1.15, self.next()))
                + (walker.up * lerp(2.1, 3.9, hard) * lerp(0.7, 1.1, self.next()));
            let size = lerp(0.1, 0.36, self.next()) * lerp(0.75, 1.2, hard);
            self.clot(walker.inside, face + (out * 0.32), velocity, size);
        }
    }

    /// A drop's size, m: many small, few large.
    fn bead(&mut self) -> f32 {
        lerp(0.003, 0.015, self.next().powi(3))
    }

    /// A torn sheet's water as a drop with its speed: many small, few large; `over` the water, m.
    fn shed(&mut self, inside: bool, over: f32, tear: Tear) {
        if self.next() > SHED_SHARE {
            return;
        }
        let aside = Vec3::new(self.next() - 0.5, self.next() - 0.5, self.next() - 0.5);
        let velocity = tear.velocity * lerp(0.85, 1.1, self.next()) + (aside * SHED_STRAYS);
        // No wider than the ball its tear's water makes.
        let most = (6e-3 * tear.litres / std::f32::consts::PI).cbrt();
        let size = (self.bead() * (tear.litres / SHED_COMMON).cbrt().min(1.3)).min(most);
        let rises = velocity.y.max(0.0);
        let falls = (rises + (rises * rises + 2.0 * GRAVITY * over.max(0.0)).sqrt()) / GRAVITY;
        self.throw_for(inside, tear.at + (aside * 0.02), velocity, size, falls);
    }

    /// The eye's own hands, in the world: they ruffle the water they go through.
    pub fn hands(&mut self, hands: Option<[Vec3; 2]>, seconds: f32) {
        let was = std::mem::replace(&mut self.hands, hands);
        let (Some(was), Some(now), Some(face)) = (was, hands, self.face) else {
            return;
        };
        for side in 0..2 {
            let gone = now[side].distance(was[side]);
            let off = (now[side].y - face.y).abs();
            if off > HAND_REACHES || gone > MOST_WALKED || seconds <= 0.0 {
                continue;
            }
            self.swept[side] += gone;
            if self.swept[side] >= HAND_SWEEP {
                self.swept[side] = 0.0;
                let hard = (gone / seconds / 2.0).clamp(0.25, 1.0) * (1.0 - off / HAND_REACHES);
                self.ring(now[side].with_y(face.y), 0.75 * hard);
            }
        }
    }

    fn drip(&mut self, walker: &Walker, reach: f32) {
        let round = self.next() * std::f32::consts::TAU;
        let out = Vec3::new(round.cos(), 0.0, round.sin());
        let height = walker.depth.max(0.0) + lerp(0.35, 1.5, self.next()) * reach;
        let at = walker.feet + (walker.up * height) + (out * lerp(0.1, 0.27, self.next()));
        let velocity = (walker.velocity * 0.8) + (out * 0.15);
        let size = DRIP_SIZE * lerp(0.7, 1.3, self.next());
        let floor = walker.depth.max(0.0);
        let life = (2.0 * (height - floor).max(0.02) / GRAVITY).sqrt();
        self.throw_for(walker.inside, at, velocity, size, life);
        if walker.depth > SPLASHES_FROM {
            self.ring(at - (walker.up * (height - floor)), 0.1);
        }
    }

    fn ring(&mut self, at: Vec3, strength: f32) {
        if self.rings.len() >= RINGS_MOST {
            self.rings.pop_front();
        }
        self.rings.push_back(Ring {
            at,
            age: 0.0,
            strength,
        });
    }

    fn throw(&mut self, inside: bool, at: Vec3, velocity: Vec3, size: f32) {
        let life = (2.0 * velocity.y.max(0.4) / GRAVITY) * lerp(0.9, 1.05, self.next());
        self.throw_for(inside, at, velocity, size, life);
    }

    fn clot(&mut self, inside: bool, at: Vec3, velocity: Vec3, size: f32) {
        let life = (2.0 * velocity.y.max(0.6) / GRAVITY) * lerp(0.95, 1.1, self.next());
        self.emit(CLOTS + usize::from(inside), at, velocity, size, life);
    }

    fn throw_for(&mut self, inside: bool, at: Vec3, velocity: Vec3, size: f32, life: f32) {
        self.emit(usize::from(inside), at, velocity, size, life);
    }

    fn emit(&mut self, held: usize, at: Vec3, velocity: Vec3, size: f32, life: f32) {
        let rotation = self.next() * 360.0;
        self.drops[held].emit_one(Grain {
            position: at,
            velocity,
            size,
            life: life.clamp(0.05, 1.4),
            rotation: Some(rotation),
            seed: None,
        });
    }

    fn print(&mut self, walker: &Walker, left: bool, wet: f32) {
        let ahead = walker.ahead.normalize_or(Vec3::X);
        let aside = ahead.cross(Vec3::Y) * if left { -FOOT_ASIDE } else { FOOT_ASIDE };
        if self.prints.len() >= PRINTS_MOST {
            self.prints.pop_front();
        }
        self.prints.push_back(Print {
            at: walker.ship + aside,
            ahead,
            left,
            wet: wet.min(1.0),
            inside: walker.inside,
            age: 0.0,
        });
    }

    /// `ship` takes her first piece to the world, `turn` a lying card's top to a way (`rotation`).
    pub fn sprites(&self, ship: Mat4, turn: impl Fn(Vec3, Vec3) -> f32, out: &mut Vec<Sprite>) {
        for (k, (drops, system)) in self.drops.iter().zip(HELD).enumerate() {
            let colour: Vec4 = crate::maths::linear(THROWN);
            let look = if k < CLOTS {
                system.look()
            } else {
                SpriteLook::Splash
            };
            for drop in drops.particles() {
                let inside = system.inside();
                let mut sprite =
                    Sprite::of(drop, drops.settings(), None, None, colour, look, inside);
                // Most drops are hardly drawn out; a rag by any share of its most.
                let seconds = if k < CLOTS {
                    STREAK * lerp(STREAK_LEAST, 1.0, own(drop).powi(3))
                } else {
                    CLOT_STREAK * lerp(CLOT_STREAK_LEAST, 1.0, own(drop))
                };
                sprite.stretch = streak(drop, sprite.size, seconds);
                out.push(sprite);
            }
        }
        for (spray, inside) in self.spray.iter().zip([false, true]) {
            let settings = spray.settings();
            out.extend(spray.particles().iter().map(|grain| {
                Sprite::of(grain, settings, None, None, SPRAY, SpriteLook::Mist, inside)
            }));
        }
        let up = ship.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
        for print in &self.prints {
            let top = ship.transform_vector3(print.ahead).normalize_or(Vec3::X);
            let dried = 1.0 - (print.age / PRINT_SECONDS);
            let look = if print.left {
                SpriteLook::PrintLeft
            } else {
                SpriteLook::PrintRight
            };
            out.push(Sprite {
                at: ship.transform_point3(print.at) + (up * PRINT_LIFT),
                size: PRINT_LENGTH,
                rotation: turn(up, top),
                colour: Vec4::new(1.0, 1.0, 1.0, PRINT_DARK * print.wet.sqrt()),
                fade: dried.sqrt(),
                look,
                stretch: None,
                lying: Some(up),
                frame: None,
                inside: print.inside,
            });
        }
    }

    fn next(&mut self) -> f32 {
        self.random.share()
    }
}

/// A wet shoe's sole, row 0 its toe, straight alpha; a left one leans its arch to the right.
pub fn sole(size: usize, left: bool) -> Vec<[u8; 4]> {
    let mut pixels = Vec::with_capacity(size * size);
    for row in 0..size {
        for column in 0..size {
            let x = 2.0 * (column as f32 + 0.5) / size as f32 - 1.0;
            let y = 1.0 - 2.0 * (row as f32 + 0.5) / size as f32;
            let x = if left { -x } else { x };
            pixels.push([10, 12, 14, (255.0 * pressed(x, y)) as u8]);
        }
    }
    pixels
}

/// How wet a right sole leaves (`x` aside, `y` toward the toe), both -1…1.
fn pressed(x: f32, y: f32) -> f32 {
    let blob = |at: f32, aside: f32, long: f32, wide: f32| {
        let (u, v) = ((x - aside) / wide, (y - at) / long);
        1.0 - smoothstep(0.75, 1.1, (u * u + v * v).sqrt())
    };
    let ball = blob(0.36, 0.0, 0.52, 0.3);
    let heel = blob(-0.62, 0.02, 0.27, 0.22);
    let arch = 0.7 * blob(-0.2, 0.1, 0.4, 0.13);
    ball.max(heel).max(arch)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn walker(x: f32, depth: f32, soak: f32) -> Walker {
        Walker {
            seat: 0,
            distance: 3.0,
            own: false,
            inside: true,
            walks: true,
            feet: Vec3::new(x, 0.0, 0.0),
            up: Vec3::Y,
            ship: Vec3::new(x, 0.0, 0.0),
            ahead: Vec3::X,
            depth,
            soak,
            velocity: Vec3::X * 3.0,
        }
    }

    #[test]
    fn the_mark_stays_where_the_water_reached_as_it_dries() {
        let mut wet = WetBodies::new(1);
        wet.step(&[walker(0.0, 0.9, 0.5)], STEP);
        assert_eq!(
            wet.damp(0),
            Damp {
                amount: 1.0,
                reach: 0.5
            }
        );
        wet.step(&[walker(0.0, 0.0, 0.2)], STEP);
        let damp = wet.damp(0);
        assert!(damp.reach == 0.5 && damp.amount < 0.7, "{damp:?}");
        wet.step(&[walker(0.0, 0.0, 0.0)], STEP);
        assert_eq!(wet.damp(0), Damp::default());
    }

    #[test]
    fn steps_splash_in_water_and_print_after_it_till_the_soles_are_dry() {
        let mut wet = WetBodies::new(1);
        let mut most = 0;
        for frame in 0..60 {
            wet.step(&[walker(frame as f32 * 0.05, 0.1, 0.06)], STEP);
            most = most.max(wet.counts().0);
        }
        assert!(most > 20 && wet.counts().1 == 0, "{most}");
        for frame in 60..600 {
            wet.step(&[walker(frame as f32 * 0.05, 0.0, 0.0)], STEP);
        }
        let prints = wet.counts().1;
        // 27 m walked dry would be 37 steps: only the first of them leave any water.
        assert!((6..16).contains(&prints), "{prints}");
        for _ in 0..(PRINT_SECONDS / STEP) as usize + 2 {
            wet.step(&[], STEP);
        }
        assert_eq!(wet.counts(), (0, 0));
    }

    #[test]
    fn a_dry_body_leaves_nothing_and_a_soaked_one_drips() {
        let mut wet = WetBodies::new(1);
        for frame in 0..120 {
            wet.step(&[walker(frame as f32 * 0.05, 0.0, 0.0)], STEP);
        }
        assert_eq!(wet.counts(), (0, 0));
        for _ in 0..60 {
            wet.step(&[walker(6.0, 0.0, 1.0)], STEP);
        }
        assert!(wet.counts().0 > 3, "{:?}", wet.counts());
    }

    #[test]
    fn a_fall_into_water_throws_a_crown_and_a_seat_put_there_does_not() {
        let mut fall = walker(0.0, 0.0, 0.0);
        fall.walks = false;
        fall.velocity = Vec3::Y * -6.0;
        let mut wet = WetBodies::new(1);
        wet.step(&[fall], STEP);
        fall.depth = 0.6;
        fall.velocity = Vec3::ZERO;
        wet.step(&[fall], STEP);
        assert!(wet.counts().0 > 30, "{:?}", wet.counts());
        let mut put = WetBodies::new(1);
        put.step(&[fall], STEP);
        assert_eq!(put.counts().0, 0);
    }

    #[test]
    fn a_falls_sheets_shed_drops_where_they_tear() {
        let mut fall = walker(0.0, 0.0, 0.0);
        fall.walks = false;
        fall.velocity = Vec3::Y * -3.0;
        let mut wet = WetBodies::new(1);
        wet.step(&[fall], STEP);
        fall.depth = 0.25;
        fall.velocity = Vec3::ZERO;
        wet.step(&[fall], STEP);
        let struck = wet.counts().0;
        let high = |wet: &WetBodies| {
            let mut sprites = Vec::new();
            wet.sprites(Mat4::IDENTITY, |_, _| 0.0, &mut sprites);
            sprites.iter().filter(|s| s.at.y > 0.25 + 0.3).count()
        };
        assert_eq!(wet.crowns().len(), 1);
        let mut most = (struck, 0);
        for _ in 0..24 {
            wet.step(&[fall], STEP);
            most = (most.0.max(wet.counts().0), most.1.max(high(&wet)));
        }
        assert!(most.0 > struck + 100, "{most:?} after {struck}");
        assert!(most.1 > 30, "born up where the sheets tear: {most:?}");
        for _ in 0..90 {
            wet.step(&[fall], STEP);
        }
        assert!(wet.crowns().is_empty());
    }

    #[test]
    fn a_swimmer_throws_water_at_each_stroke_and_none_with_its_head_under() {
        let mut swimmer = walker(0.0, 1.5, 1.0);
        swimmer.walks = false;
        swimmer.own = true;
        let thrown = |swimmer: Walker| {
            let mut wet = WetBodies::new(1);
            let mut most = 0;
            for frame in 0..90 {
                let x = frame as f32 * 0.02;
                let ship = Vec3::new(x, 0.0, 0.0);
                wet.step(&[Walker { ship, ..swimmer }], STEP);
                most = most.max(wet.counts().0);
            }
            most
        };
        assert!(thrown(swimmer) > 8, "{}", thrown(swimmer));
        swimmer.depth = 3.0;
        assert_eq!(thrown(swimmer), 0);
    }

    #[test]
    fn a_hard_fall_throws_a_jet_after_its_crown() {
        let after = |fell: f32| {
            let mut fall = walker(0.0, 0.0, 0.0);
            fall.walks = false;
            fall.velocity = Vec3::Y * -fell;
            let mut wet = WetBodies::new(1);
            wet.step(&[fall], STEP);
            fall.depth = 0.3;
            fall.velocity = Vec3::ZERO;
            wet.step(&[fall], STEP);
            let rags = |wet: &WetBodies| {
                let mut sprites = Vec::new();
                wet.sprites(Mat4::IDENTITY, |_, _| 0.0, &mut sprites);
                let rag = |s: &&Sprite| s.look == SpriteLook::Splash;
                sprites.iter().filter(rag).count()
            };
            let mut before = rags(&wet);
            let mut more = false;
            for _ in 0..20 {
                wet.step(&[fall], STEP);
                more |= rags(&wet) > before;
                before = rags(&wet);
            }
            more
        };
        assert!(after(6.0) && !after(2.5));
    }

    /// A fall of `fell` m/s into water 0.3 m deep, and its drops after `frames` more.
    fn fallen(fell: f32, frames: usize) -> (WetBodies, Vec<Sprite>) {
        let mut fall = walker(0.0, 0.0, 0.0);
        fall.walks = false;
        fall.velocity = Vec3::Y * -fell;
        let mut wet = WetBodies::new(1);
        wet.step(&[fall], STEP);
        fall.depth = 0.3;
        fall.velocity = Vec3::ZERO;
        for _ in 0..=frames {
            wet.step(&[fall], STEP);
        }
        let mut sprites = Vec::new();
        wet.sprites(Mat4::IDENTITY, |_, _| 0.0, &mut sprites);
        sprites.retain(|sprite| sprite.look == SpriteLook::Stream);
        (wet, sprites)
    }

    #[test]
    fn a_falls_rags_are_drawn_out_no_two_alike() {
        let mut fall = walker(0.0, 0.0, 0.0);
        fall.walks = false;
        fall.velocity = Vec3::Y * -7.0;
        let mut wet = WetBodies::new(1);
        wet.step(&[fall], STEP);
        fall.depth = 0.3;
        wet.step(&[fall], STEP);
        let mut rags = Vec::new();
        wet.sprites(Mat4::IDENTITY, |_, _| 0.0, &mut rags);
        rags.retain(|sprite| sprite.look == SpriteLook::Splash);
        assert!((8..=12).contains(&rags.len()), "{}", rags.len());
        let speeds: Vec<f32> = (wet.drops[CLOTS + 1].particles().iter())
            .map(|rag| rag.velocity.length())
            .collect();
        let mut drawn: Vec<f32> = (rags.iter().zip(&speeds))
            .map(|(rag, speed)| (rag.stretch.unwrap().length() - rag.size) / speed)
            .collect();
        drawn.sort_by(f32::total_cmp);
        let (least, most) = (drawn[0], drawn[drawn.len() - 1]);
        assert!(least >= 0.2 * CLOT_STREAK - 1e-6 && most <= CLOT_STREAK * 1.001);
        assert!(most > 2.0 * least, "{drawn:?}");
    }

    #[test]
    fn drops_are_drawn_along_their_flight_most_of_them_short_and_no_two_alike() {
        let (wet, drops) = fallen(6.0, 3);
        assert!(drops.len() > 200, "{}", drops.len());
        let speeds: Vec<Vec3> = wet.drops[1]
            .particles()
            .iter()
            .map(|p| p.velocity)
            .collect();
        assert_eq!(speeds.len(), drops.len());
        // Seconds of its flight each is drawn along, past its own size.
        let mut drawn: Vec<f32> = drops
            .iter()
            .zip(&speeds)
            .map(|(drop, speed)| (drop.stretch.unwrap().length() - drop.size) / speed.length())
            .collect();
        drawn.sort_by(f32::total_cmp);
        let (least, middle, most) = (drawn[0], drawn[drawn.len() / 2], drawn[drawn.len() - 1]);
        assert!(least > 0.0 && most <= STREAK * 1.001, "{least} to {most}");
        assert!(middle < 0.35 * STREAK, "most are short: {middle}");
        assert!(most > 5.0 * least, "{least} to {most}");
        for (drop, speed) in drops.iter().zip(&speeds) {
            assert!(drop.stretch.unwrap().dot(*speed) > 0.0, "along its flight");
        }
    }

    #[test]
    fn a_hard_fall_throws_fine_spray_as_far_as_a_corridors_walls() {
        // Past a metre from the middle a fifth of a second on, no higher than a body's waist.
        let reaching = |fell: f32| {
            let (_, drops) = fallen(fell, 12);
            let far = |s: &&Sprite| s.at.with_y(0.0).length() > 1.0 && s.at.y < 0.3 + 0.9;
            let reaching: Vec<&Sprite> = drops.iter().filter(far).collect();
            let size = reaching.iter().map(|s| s.size).sum::<f32>() / reaching.len().max(1) as f32;
            (reaching.len(), size)
        };
        let (hard, size) = reaching(7.0);
        assert!(hard > 40, "{hard}");
        assert!(size < 0.006, "fine: {size}");
        let (soft, _) = reaching(2.5);
        assert!(soft < 5, "{soft}");
    }

    #[test]
    fn a_drop_holds_no_more_water_than_its_tear_gave() {
        let mut wet = WetBodies::new(7);
        for litres in [1e-6, 2e-5, 4e-4, 3e-3] {
            wet.drops[1].clear();
            let tear = Tear {
                at: Vec3::Y,
                velocity: Vec3::Y * 2.0,
                litres,
            };
            for _ in 0..400 {
                wet.shed(true, 0.5, tear);
            }
            let widest = wet.drops[1]
                .particles()
                .iter()
                .map(|drop| drop.start_size)
                .fold(0.0, f32::max);
            let held = std::f32::consts::PI / 6.0 * widest.powi(3) * 1000.0;
            assert!(held <= litres * 1.001, "{held} of {litres}");
            assert!(widest > 0.0);
        }
    }

    #[test]
    fn a_sole_is_wet_in_its_middle_and_clear_at_its_edge() {
        let size = 64;
        let left = sole(size, true);
        let alpha = |row: usize, column: usize| left[row * size + column][3];
        assert!(alpha(20, 32) > 250 && alpha(51, 32) > 250);
        assert!((0..size).all(|k| alpha(0, k) == 0 && alpha(k, 0) == 0 && alpha(k, 63) == 0));
        assert_ne!(left, sole(size, false));
    }
}
