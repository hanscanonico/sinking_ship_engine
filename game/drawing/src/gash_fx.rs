//! The sinking's particles, on a seeded stream of their own and the match's clock (`advance`).

use crate::axes;
use crate::fx_cue::{FxCue, What};
use crate::gash_planner;
use crate::maths::{lerp, linear, Draws, GRAVITY};
use crate::particles::{
    Amount, Curve, Drawn, Gradient, Grain, Limit, ParticleSystem, Settings, Sheet, Space,
};
use crate::sea_stir::{Blows, Stir};
use crate::sprites::{spread, wind, FoamPatch, Sprite, SpriteLook, SMOKE_FRAMES, SOOT_COLOUR};
use glam::{Affine3A, Vec2, Vec3, Vec4};
use sim::ticks::Ticks;

pub const MISTS: usize = 6;
pub const FROTHS: usize = 3;

pub const SHEET_GRAINS: usize = 160;
pub(crate) const SPURT_GRAINS: usize = 50;
pub(crate) const MIST_GRAINS: usize = 28;

/// Metres.
pub(crate) const LEAST_DROP: f32 = 0.16;
pub const MOST_DROP: f32 = 0.42;

/// Drawn whole, a burst hangs in the air as grey balls and, far off, as specks.
pub const DROP_DRAWN: f32 = 0.4;
pub const SHEET_DEPTH: f32 = 0.3;

/// The Godot game's struck curve.
pub(crate) const STRUCK_TOP: f32 = 0.45;
pub(crate) const STRUCK_SLOWED: f32 = 0.55;
pub(crate) const STRUCK_FALLEN: f32 = 0.3;

/// Metres, seconds, shares of its life; the drift and sink in m/s².
pub(crate) const MIST_PUFF: f32 = 1.9;
pub(crate) const MIST_LIFE: f32 = 3.6;
pub(crate) const MIST_FROM: f32 = 0.3;
pub(crate) const MIST_ACROSS: f32 = 0.4;
pub(crate) const MIST_STOPS: f32 = 0.5;
pub(crate) const MIST_DRIFT: f32 = 1.2;
pub(crate) const MIST_SINK: f32 = 0.2;

pub(crate) const FROTH_BREADTH: f32 = 3.0;
pub(crate) const FROTH_REACH: f32 = 1.0;
pub(crate) const FROTH_DRIFT: f32 = 0.25;

pub(crate) const CHURN_LIFT: f32 = 0.35;
pub(crate) const CHURN_RATE: f32 = 26.0;
pub(crate) const CHURN_PUFF: f32 = 0.9;
pub(crate) const CHURN_RISE: f32 = 0.25;
pub(crate) const CHURN_LIFE: f32 = 1.8;
pub(crate) const CHURN_OPACITY: f32 = 0.22;

/// The stretches and boils of one strike, and decks going under.
pub(crate) const PATCHES: usize = FROTHS + gash_planner::BOILS_ALONG as usize + 8;

/// Per metre of the gash, a beat, at full.
pub(crate) const JET_GRAINS: f32 = 220.0;

/// Seconds of its flight long, and a share of a sheet's drop across.
pub(crate) const JET_STREAK: f32 = 0.06;
pub(crate) const JET_WIDTH: f32 = 0.35;

/// Metres.
pub(crate) const WASH_CLEAR: f32 = 4.0;

pub(crate) const SPRAY_GRAINS: f32 = 70.0;
pub(crate) const SPLASH_GRAINS: f32 = 50.0;

/// For a crate's size; rising metres, more as it comes down harder.
pub(crate) const ENTRY_GRAINS: f32 = 26.0;
pub(crate) const ENTRY_RISE_LEAST: f32 = 0.35;
pub(crate) const ENTRY_RISE_MOST: f32 = 1.1;

/// No churn over splash foam: it is small.
pub(crate) const SPLASH_FOAM_LEAST: f32 = 1.2;
pub(crate) const SPLASH_FOAM_MOST: f32 = 2.6;
pub(crate) const SPLASH_FOAM_SECONDS_LEAST: f32 = 2.5;
pub(crate) const SPLASH_FOAM_SECONDS_MOST: f32 = 5.0;
/// Apart from the gash's own PATCHES.
pub const SPLASHES_LYING: usize = 8;

/// A splash's crater: driven down this fast (m/s) at its hardest, and its foam a second.
pub(crate) const SPLASH_PLUNGE: f32 = 2.6;
pub(crate) const SPLASH_STIRS_FOAM: f32 = 7.0;
/// The sea boiling where it pours into her: its foam a second, its heave (m/s), turns a second.
pub(crate) const BOIL_FOAM: f32 = 2.2;
pub(crate) const BOIL_HEAVE: f32 = 0.7;
pub(crate) const BOIL_TURNS: f32 = 0.9;

pub(crate) const WASH_PUFF: f32 = 1.3;
pub(crate) const WASH_LIFT: f32 = 0.25;
pub(crate) const WASH_RATE: f32 = 12.0;
pub(crate) const WASH_LIFE: f32 = 1.8;
pub(crate) const WASH_DRIFT: f32 = 0.4;

pub(crate) const WATER_OPACITY: f32 = 0.95;
pub(crate) const MIST_OPACITY: f32 = 0.14;

/// Near the eye white water is drawn as specks, never a blob in its face (metres, share).
pub(crate) const HUSHED: f32 = 8.0;
pub(crate) const HUSH_EASE: f32 = 2.0;
pub(crate) const SPECK: f32 = 0.3;

/// The plunge's spray before a first-person eye; RAIN_BOX is (across, up, ahead).
pub(crate) const RAIN_AHEAD: f32 = 13.0;
pub(crate) const RAIN_OVER: f32 = 4.0;
pub(crate) const RAIN_UPWIND: f32 = 4.0;
pub(crate) const RAIN_BOX: Vec3 = Vec3::new(9.0, 2.0, 4.0);
pub(crate) const RAIN_FALL: f32 = 0.7;
pub(crate) const RAIN_SPEED: f32 = 9.0;
pub(crate) const RAIN_RATE: f32 = 120.0;
pub(crate) const RAIN_DROP: f32 = 0.06;
pub(crate) const RAIN_STREAK: f32 = 0.1;

/// A collapse's grit past the eye; DRIFT_BOX is (away from the collapse, up, across).
pub(crate) const DRIFT_BEHIND: f32 = 1.0;
pub(crate) const DRIFT_OVER: f32 = 1.8;
pub(crate) const DRIFT_BOX: Vec3 = Vec3::new(1.0, 0.4, 3.0);
pub const DRIFT_SECONDS: f32 = 2.5;
pub(crate) const DRIFT_RATE: f32 = 30.0;
pub const DRIFT_LIFE: f32 = 2.6;
pub(crate) const DRIFT_SPEED: Vec2 = Vec2::new(2.5, 4.5);
pub(crate) const DRIFT_FALL: f32 = 1.2;
pub const GRIT_SPECK: f32 = 0.2;
pub const GRIT_CLEAR: f32 = 3.0;

/// Splintered wood and soot, darker than a landing's dust (Unity's, sRGB).
pub(crate) const GRIT_COLOUR: Vec4 = Vec4::new(0.32, 0.26, 0.2, 0.9);

/// RUNNEL is (across, along); START and HALF are shares of the run.
pub(crate) const RUNNEL: Vec2 = Vec2::new(0.18, 0.9);
pub(crate) const RUNNEL_RATE: f32 = 40.0;
pub const RUNNEL_LIFE: f32 = 1.4;
pub(crate) const RUNNEL_START: f32 = 0.25;
pub(crate) const RUNNEL_HALF: f32 = 0.25;
pub(crate) const RUNNEL_OPACITY: f32 = 0.45;

/// Grey water sheeting over dark planks (Unity's, sRGB).
pub(crate) const RUNNEL_COLOUR: Vec4 = Vec4::new(0.6, 0.66, 0.7, RUNNEL_OPACITY);

/// Spray inside her: the sea's grey-green rather than lit white (Unity's, sRGB).
pub(crate) const INSIDE_COLOUR: Vec3 = Vec3::new(0.66, 0.74, 0.74);
pub const INSIDE_OPACITY: f32 = 0.55;
pub(crate) const INSIDE_MIST: f32 = 0.14;

/// The Godot game's LandingDust; DUST_PER_STAGGER m/s more per tick of stagger the drop cost.
pub(crate) const DUST_GRAINS: usize = 14;
pub(crate) const DUST_PUFF: f32 = 0.16;
pub(crate) const DUST_SPREAD: f32 = 1.2;
pub(crate) const DUST_PER_STAGGER: f32 = 0.12;
pub(crate) const DUST_LIFE: f32 = 0.45;
pub(crate) const DUST_COLOUR: Vec4 = Vec4::new(0.78, 0.74, 0.66, 0.55);
pub(crate) const SPLINTER_COLOUR: Vec4 = Vec4::new(0.42, 0.28, 0.17, 0.95);
pub(crate) const SPLINTER_SIZE: f32 = 0.05;

/// Puffs a second, metres across, m/s, times swollen, seconds; a belch's puffs come at once.
pub(crate) const STEAM_RATE: f32 = 22.0;
pub(crate) const STEAM_PUFF: f32 = 1.3;
pub(crate) const STEAM_RISE: f32 = 3.5;
pub const STEAM_LIFE: f32 = 1.4;
pub const STEAM_GROWN: f32 = 4.5;
pub(crate) const STEAM_OPACITY: f32 = 0.6;
pub(crate) const SOOT_PUFFS: f32 = 18.0;
pub(crate) const SOOT_PUFF: f32 = 1.1;
pub(crate) const SOOT_RISE: f32 = 3.5;
pub(crate) const SOOT_LIFE: f32 = 5.0;
pub(crate) const SOOT_GROWN: f32 = 3.0;
pub(crate) const SOOT_OPACITY: f32 = 0.3;

/// Inside steam's size and rise against the open air's: it stays under a stokehold's height.
pub(crate) const STEAM_INSIDE: f32 = 0.27;

pub(crate) const CLOUD_PUFFS: usize = 36;
pub(crate) const CLOUD_RISE: f32 = 1.2;

pub(crate) const DEBRIS_PIECES: usize = 40;

pub(crate) const MIST_SPREAD: f32 = 1.3;

/// sRGB.
pub(crate) const MIST_COLOUR: Vec3 = Vec3::new(0.86, 0.9, 0.92);

/// sRGB.
pub(crate) const SPRAY_COLOUR: Vec3 = Vec3::new(0.93, 0.96, 0.98);

/// By the names Unity's had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum System {
    Water,
    Stream,
    Mist,
    Churn,
    Steam,
    Soot,
    Dust,
    Splinters,
    Rain,
    Drift,
    Runnels,
    WaterInside,
    StreamInside,
    ChurnInside,
    MistInside,
    DustInside,
}

impl System {
    pub const ALL: [System; 16] = [
        System::Water,
        System::Stream,
        System::Mist,
        System::Churn,
        System::Steam,
        System::Soot,
        System::Dust,
        System::Splinters,
        System::Rain,
        System::Drift,
        System::Runnels,
        System::WaterInside,
        System::StreamInside,
        System::ChurnInside,
        System::MistInside,
        System::DustInside,
    ];

    pub fn name(self) -> &'static str {
        match self {
            System::Water => "Water",
            System::Stream => "Stream",
            System::Mist => "Mist",
            System::Churn => "Churn",
            System::Steam => "Steam",
            System::Soot => "Soot",
            System::Dust => "Dust",
            System::Splinters => "Splinters",
            System::Rain => "Rain",
            System::Drift => "Drift",
            System::Runnels => "Runnels",
            System::WaterInside => "Water inside",
            System::StreamInside => "Stream inside",
            System::ChurnInside => "Churn inside",
            System::MistInside => "Mist inside",
            System::DustInside => "Dust inside",
        }
    }

    pub fn look(self) -> SpriteLook {
        match self {
            System::Water | System::WaterInside => SpriteLook::Water,
            System::Stream | System::StreamInside => SpriteLook::Stream,
            System::Mist | System::MistInside => SpriteLook::Mist,
            System::Churn | System::ChurnInside => SpriteLook::Churn,
            System::Steam => SpriteLook::Steam,
            System::Soot => SpriteLook::Soot,
            System::Dust | System::DustInside => SpriteLook::Dust,
            System::Splinters => SpriteLook::Splinter,
            System::Rain => SpriteLook::Rain,
            System::Drift => SpriteLook::Grit,
            System::Runnels => SpriteLook::Runnel,
        }
    }

    /// Unity's `Unglowing` copies.
    pub fn inside(self) -> bool {
        matches!(
            self,
            System::WaterInside
                | System::StreamInside
                | System::ChurnInside
                | System::MistInside
                | System::DustInside
        )
    }

    /// sRGB, strength as alpha.
    pub fn tint(self) -> Vec4 {
        let spray = |alpha: f32| SPRAY_COLOUR.extend(alpha);
        match self {
            System::Water => spray(WATER_OPACITY),
            System::Stream => spray(WATER_OPACITY * 0.7),
            System::Rain => spray(WATER_OPACITY * 0.5),
            System::Mist => MIST_COLOUR.extend(MIST_OPACITY),
            System::Churn => MIST_COLOUR.extend(CHURN_OPACITY),
            System::Steam => spray(STEAM_OPACITY),
            System::Soot => SOOT_COLOUR.extend(SOOT_OPACITY),
            System::Dust | System::DustInside => DUST_COLOUR,
            System::Splinters => SPLINTER_COLOUR,
            System::Drift => GRIT_COLOUR,
            System::Runnels => RUNNEL_COLOUR,
            System::WaterInside | System::StreamInside => INSIDE_COLOUR.extend(INSIDE_OPACITY),
            System::ChurnInside | System::MistInside => INSIDE_COLOUR.extend(INSIDE_MIST),
        }
    }

    /// As Unity's `GashFx.Make` set them.
    pub fn settings(self, seed: u64) -> Settings {
        let made = match self {
            System::WaterInside => System::Water.settings(seed),
            System::StreamInside => System::Stream.settings(seed),
            System::ChurnInside => System::Churn.settings(seed),
            System::MistInside => System::Mist.settings(seed),
            System::DustInside => System::Dust.settings(seed),
            System::Water => {
                let mut water = Settings::new(6000, Drawn::Billboard);
                water.size_over_lifetime = Some(Curve::eased(&[
                    (0.0, 0.6),
                    (0.05, 1.0),
                    (STRUCK_TOP, STRUCK_SLOWED),
                    (1.0, STRUCK_FALLEN),
                ]));
                water.gravity = GRAVITY;
                water
            }
            System::Stream => {
                // Streaks: round drops hung in the air and never read as the sea jetting in.
                let mut stream = Settings::new(
                    8000,
                    Drawn::Stretch {
                        velocity_scale: JET_STREAK,
                        length_scale: 1.0,
                    },
                );
                stream.gravity = GRAVITY;
                stream.size_over_lifetime =
                    Some(Curve::eased(&[(0.0, 0.7), (0.2, 1.0), (1.0, 0.5)]));
                faded(&mut stream);
                stream
            }
            System::Mist => {
                let mut mist = Settings::new(MISTS * MIST_GRAINS * 2, Drawn::Billboard);
                mist.size_over_lifetime = Some(Curve::eased(&[
                    (0.0, 0.35),
                    (MIST_STOPS, 1.0),
                    (1.0, MIST_SPREAD),
                ]));
                misty(&mut mist);
                thinned(&mut mist);
                mist.force_over_lifetime = Some((wind() * MIST_DRIFT) + (Vec3::NEG_Y * MIST_SINK));
                mist.limit_velocity = Some(Limit {
                    limit: Amount::Curve(Curve::eased(&[
                        (0.0, 30.0),
                        (MIST_STOPS, 0.6),
                        (1.0, 0.8),
                    ])),
                    dampen: 0.25,
                });
                mist
            }
            System::Churn => {
                let mut churn = Settings::new(3000, Drawn::Billboard);
                churn.size_over_lifetime =
                    Some(Curve::eased(&[(0.0, 0.4), (0.3, 1.0), (1.0, MIST_SPREAD)]));
                misty(&mut churn);
                thinned(&mut churn);
                churn
            }
            System::Steam => {
                let mut steam = Settings::new(1500, Drawn::Billboard);
                steam.size_over_lifetime = Some(Curve::eased(&[
                    (0.0, 1.0 / STEAM_GROWN),
                    (0.6, 0.8),
                    (1.0, 1.0),
                ]));
                faded(&mut steam);
                thinned(&mut steam);
                drifting(&mut steam, 0.5);
                steam
            }
            System::Soot => {
                let mut soot = Settings::new(SOOT_PUFFS as usize * 6, Drawn::Billboard);
                soot.size_over_lifetime = Some(Curve::eased(&[
                    (0.0, 1.0 / SOOT_GROWN),
                    (0.5, 0.75),
                    (1.0, 1.0),
                ]));
                faded(&mut soot);
                thinned(&mut soot);
                drifting(&mut soot, 0.8);
                soot
            }
            System::Dust => tinted(600),
            System::Splinters => {
                let mut splinters = tinted(300);
                splinters.gravity = GRAVITY;
                splinters
            }
            System::Rain => Settings::new(
                600,
                Drawn::Stretch {
                    velocity_scale: RAIN_STREAK,
                    length_scale: 1.0,
                },
            ),
            System::Drift => {
                let mut drift = tinted(128);
                drift.force_over_lifetime = Some(wind() + (Vec3::NEG_Y * DRIFT_FALL));
                drift.limit_velocity = Some(Limit {
                    limit: Amount::Constant(1.5),
                    dampen: 0.05,
                });
                drift
            }
            System::Runnels => {
                // Never stretched: a stretched grain is drawn as a hard white dart.
                let mut runnels = Settings::new(256, Drawn::Lying);
                faded(&mut runnels);
                runnels
            }
        };
        Settings {
            seed: seed
                .wrapping_mul(0x100_0000_01B3)
                .wrapping_add(self as u64 + 1),
            ..made
        }
    }
}

/// Unity's `Faded`.
fn faded(settings: &mut Settings) {
    settings.colour_over_lifetime = Some(Gradient {
        alpha: vec![(0.0, 0.0), (0.08, 1.0), (0.5, 0.6), (1.0, 0.0)],
    });
}

/// Mist rather than cotton (Unity's `Misty`; its cool grey and glow are its look's).
fn misty(settings: &mut Settings) {
    settings.colour_over_lifetime = Some(Gradient {
        alpha: vec![(0.0, 0.0), (0.1, 1.0), (0.55, 0.45), (1.0, 0.0)],
    });
    settings.rotation_over_lifetime = Some((-0.4, 0.4));
}

/// Unity's `Thinned`: the puffs' sheet, each frame fainter than the last.
fn thinned(settings: &mut Settings) {
    settings.sheet = Some(Sheet {
        across: SMOKE_FRAMES,
        down: SMOKE_FRAMES,
    });
}

/// Downwind as her funnel's smoke is; `strength` in m/s².
fn drifting(settings: &mut Settings, strength: f32) {
    settings.force_over_lifetime = Some(wind() * strength);
    settings.limit_velocity = Some(Limit {
        limit: Amount::Constant(0.6),
        dampen: 0.08,
    });
}

/// Unity's `Tinted`.
fn tinted(most: usize) -> Settings {
    let mut settings = Settings::new(most, Drawn::Billboard);
    faded(&mut settings);
    settings.limit_velocity = Some(Limit {
        limit: Amount::Constant(0.2),
        dampen: 0.15,
    });
    settings
}

/// World space.
#[derive(Clone, Copy, Debug)]
struct Thrown {
    at: Vec3,
    to: Vec3,
    toward: Vec3,
    /// 0…1.
    strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holder {
    /// The client's own number for it.
    pub id: u64,
    pub to_world: Affine3A,
}

#[derive(Clone, Copy, Debug)]
struct Plume {
    at: Vec3,
    strength: f32,
    seconds: f32,
    left: f32,
    owed: f32,
    inside: bool,
}

#[derive(Clone, Copy, Debug)]
struct Laying {
    patch: FoamPatch,
    off: Vec3,
    strength: f32,
    seconds: f32,
    left: f32,
    owed: f32,
    /// Counted apart, and never churning.
    splash: bool,
}

type SeaAt = Box<dyn Fn(Vec3) -> f32 + Send + Sync>;

pub struct GashFx {
    systems: Vec<ParticleSystem>,
    laying: Vec<Laying>,
    blows: Blows,
    random: Draws,
    /// The drawn sea's face under a world point; none for its mean plane.
    sea_at: Option<SeaAt>,
    wash_owed: f32,
    eye: Option<Vec3>,
    inside: bool,
    plumes: Vec<Plume>,
    rain_eye: Vec3,
    rain_ahead: Vec3,
    rain_strength: f32,
    rain_left: f32,
    rain_owed: f32,
    drift_eye: Vec3,
    drift_away: Vec3,
    drift_left: f32,
    drift_owed: f32,
    runnel_start: Vec3,
    runnel_down: Vec3,
    runnel_up: Vec3,
    runnel_length: f32,
    runnel_left: f32,
    runnel_owed: f32,
    runnel_on: Option<u64>,
    runnel_to_world: Affine3A,
    /// The planks' up, in the runnels' space.
    runnel_lie: Vec3,
    grains: Vec<Grain>,
    grains_too: Vec<Grain>,
    asked: usize,
}

impl GashFx {
    pub fn new(seed: u64, sea_at: Option<SeaAt>) -> GashFx {
        GashFx {
            systems: System::ALL
                .iter()
                .map(|system| ParticleSystem::new(system.settings(seed)))
                .collect(),
            laying: Vec::new(),
            blows: Blows::default(),
            random: Draws::new(seed),
            sea_at,
            wash_owed: 0.0,
            eye: None,
            inside: false,
            plumes: Vec::new(),
            rain_eye: Vec3::ZERO,
            rain_ahead: axes::BOW,
            rain_strength: 0.0,
            rain_left: 0.0,
            rain_owed: 0.0,
            drift_eye: Vec3::ZERO,
            drift_away: axes::BOW,
            drift_left: 0.0,
            drift_owed: 0.0,
            runnel_start: Vec3::ZERO,
            runnel_down: axes::BOW,
            runnel_up: Vec3::Y,
            runnel_length: 0.0,
            runnel_left: 0.0,
            runnel_owed: 0.0,
            runnel_on: None,
            runnel_to_world: Affine3A::IDENTITY,
            runnel_lie: Vec3::Y,
            grains: Vec::new(),
            grains_too: Vec::new(),
            asked: 0,
        }
    }

    pub fn system(&self, which: System) -> &ParticleSystem {
        &self.systems[which as usize]
    }

    pub fn system_mut(&mut self, which: System) -> &mut ParticleSystem {
        &mut self.systems[which as usize]
    }

    /// A jet asks no more than its system has room for (Unity's `Asked`).
    pub fn asked(&self) -> usize {
        self.asked
    }

    pub fn grains(&self) -> usize {
        self.systems.iter().map(ParticleSystem::count).sum()
    }

    pub fn lying(&self) -> usize {
        self.laying.len()
    }

    pub fn streams(&self) -> bool {
        self.runnel_left > 0.0
    }

    /// `ship` is her piece's transform, ship space in the drawing's axes to the world.
    pub fn play(&mut self, cue: &FxCue, ship: &Affine3A, eye: Option<Vec3>) {
        self.eye = eye;
        self.inside = cue.inside;
        let mut at = world(cue.position, cue.on_sea, ship);
        let mut to = world(cue.end, cue.on_sea, ship);

        if cue.on_sea {
            at.y = self.sea(at);
            to.y = self.sea(to);
        }

        let toward = ship
            .transform_vector3(axes::point(cue.toward))
            .normalize_or_zero();
        let strength = cue.strength as f32;
        let thrown = Thrown {
            at,
            to,
            toward,
            strength,
        };
        match cue.what {
            What::Strike { rise } => {
                self.burst(thrown, rise as f32, SHEET_GRAINS, 22.0);
            }
            What::Spurt { rise } => {
                self.burst(thrown, rise as f32, SPURT_GRAINS, 22.0);
            }
            What::Spray { rise } => {
                let sprayed = round_to_int(
                    SPRAY_GRAINS * lerp(0.5, 1.0, strength) * (1.0 + (at.distance(to) / 3.0)),
                );
                self.burst(thrown, rise as f32, sprayed, 22.0);
            }
            What::Splash { rise, .. } => {
                let grains = round_to_int(SPLASH_GRAINS * lerp(0.5, 1.0, strength));
                self.burst(
                    Thrown {
                        at,
                        to: at,
                        toward: Vec3::Y,
                        strength,
                    },
                    rise as f32,
                    grains,
                    30.0,
                );
                if cue.on_sea && !cue.inside {
                    self.ring(at, strength, 1.0);
                }
            }
            What::Wash => self.wash(at, to, level(toward), strength),
            What::Jet { rise, drop, .. } => {
                self.jet(thrown, rise as f32, drop as f32, cue.radius as f32);
            }
            What::Boil { .. } => self.seethe(at, to, strength),
            What::Mist { rise } => self.billow(at, to, toward, strength, rise as f32),
            What::Froth { seconds } => {
                let breadth = FROTH_BREADTH * strength;
                self.lay(
                    ((at + to) * 0.5) + (level(toward) * (breadth * 0.5)),
                    level(to - at),
                    Vec2::new(breadth, at.distance(to) + FROTH_REACH),
                    level(toward),
                    (strength, seconds),
                );
            }
            What::Steam { seconds } => self.plumes.push(Plume {
                at,
                strength,
                seconds: seconds as f32,
                left: seconds as f32,
                owed: 0.0,
                inside: cue.inside,
            }),
            What::Dust { .. } => {
                let dust = if cue.inside {
                    System::DustInside
                } else {
                    System::Dust
                };
                self.kicked(dust, at, strength, DUST_PUFF);
            }
            What::Splinters => self.kicked(System::Splinters, at, strength, SPLINTER_SIZE),
            What::Belch => self.belch(at, strength),
            What::Cloud => self.cloud(at, cue.radius as f32),
            What::Debris => self.rained(at, cue.radius as f32),
            What::Bubbles { seconds } => {
                let round = 2.0 * cue.radius as f32;
                self.lay(
                    at,
                    axes::BOW,
                    Vec2::splat(round),
                    Vec3::ZERO,
                    (strength, seconds),
                );
            }
            _ => {}
        }
    }

    /// For a replay sought.
    pub fn clear(&mut self) {
        self.laying.clear();
        self.blows.clear();
        for system in &mut self.systems {
            system.clear();
        }

        self.plumes.clear();
        self.rain_left = 0.0;
        self.rain_owed = 0.0;
        self.drift_left = 0.0;
        self.drift_owed = 0.0;
        self.runnel_left = 0.0;
        self.runnel_owed = 0.0;
    }

    /// Match seconds: still while the match stands still, faster as a replay runs faster.
    pub fn advance(&mut self, seconds: f32) {
        if seconds <= 0.0 {
            return;
        }

        for system in &mut self.systems {
            system.advance(seconds);
        }

        self.blows.advance(seconds);
        self.raining(seconds);
        self.drifting(seconds);
        self.streaming(seconds);
        for index in (0..self.plumes.len()).rev() {
            let spent = seconds.min(self.plumes[index].left);
            let plume = &mut self.plumes[index];
            plume.left -= seconds;
            plume.owed += spent * STEAM_RATE * plume.strength;
            while self.plumes[index].owed >= 1.0 {
                let plume = self.plumes[index];
                self.steamed(&plume);
                self.plumes[index].owed -= 1.0;
            }

            if self.plumes[index].left <= 0.0 {
                self.plumes.remove(index);
            }
        }

        for index in (0..self.laying.len()).rev() {
            let lay = &mut self.laying[index];
            lay.left -= seconds;
            if lay.left <= 0.0 {
                self.laying.remove(index);
                continue;
            }

            thin(lay);
            lay.patch.middle += lay.off * (FROTH_DRIFT * seconds);
            if lay.splash {
                continue;
            }

            lay.owed += seconds * CHURN_RATE * lay.patch.surface;
            while self.laying[index].owed >= 1.0 {
                let lay = self.laying[index];
                self.churn(&lay);
                self.laying[index].owed -= 1.0;
            }
        }
    }

    /// World space; `strength` 0…1.
    pub fn rain(&mut self, eye: Vec3, looking: Vec3, strength: f32, seconds: f32) {
        self.rain_eye = eye;
        let level = Vec3::new(looking.x, 0.0, looking.z);
        self.rain_ahead = if level.length_squared() > 1e-6 {
            level.normalize()
        } else {
            axes::BOW
        };
        self.rain_strength = strength.clamp(0.0, 1.0);
        self.rain_left = self.rain_left.max(seconds);
    }

    pub fn drift(&mut self, from: Vec3, eye: Vec3) {
        self.drift_eye = eye;
        self.drift_away = level(eye - from);
        self.drift_left = DRIFT_SECONDS;
    }

    /// Held by the deck's node (`on`) so the runnels stay on the planks however she moves.
    pub fn runnels(
        &mut self,
        start: Vec3,
        downhill: Vec3,
        planks: Vec3,
        length: f32,
        seconds: f32,
        on: Option<Holder>,
    ) {
        let id = on.map(|holder| holder.id);
        if id != self.runnel_on {
            let runnels = self.system_mut(System::Runnels);
            runnels.clear();
            runnels.settings_mut().space = if on.is_some() {
                Space::Held
            } else {
                Space::World
            };
            self.runnel_on = id;
        }

        if let Some(holder) = on {
            self.runnel_to_world = holder.to_world;
        }

        self.runnel_start = start;
        self.runnel_up = planks.normalize();
        self.runnel_down = (downhill - (self.runnel_up * downhill.dot(self.runnel_up))).normalize();
        self.runnel_lie = if on.is_some() {
            self.runnel_to_world
                .inverse()
                .transform_vector3(self.runnel_up)
                .normalize()
        } else {
            self.runnel_up
        };
        self.runnel_length = length;
        self.runnel_left = self.runnel_left.max(seconds);
    }

    pub fn hold_runnels(&mut self, to_world: Affine3A) {
        self.runnel_to_world = to_world;
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        for &which in &System::ALL {
            let system = self.system(which);
            let settings = system.settings();
            let held = settings.space == Space::Held;
            let colour = linear(which.tint());
            let lying = (settings.drawn == Drawn::Lying).then(|| {
                if held {
                    self.runnel_to_world
                        .transform_vector3(self.runnel_lie)
                        .normalize_or_zero()
                } else {
                    self.runnel_lie
                }
            });
            for particle in system.particles() {
                out.push(Sprite::of(
                    particle,
                    settings,
                    held.then_some(&self.runnel_to_world),
                    lying,
                    colour,
                    which.look(),
                    which.inside(),
                ));
            }
        }
    }

    pub fn foam(&self, out: &mut Vec<FoamPatch>) {
        out.extend(self.laying.iter().filter(|l| !l.splash).map(|l| l.patch));
        out.extend(self.laying.iter().filter(|l| l.splash).map(|l| l.patch));
    }

    /// `strength` 0…1; `size` 1 for a crate.
    pub fn splash(&mut self, at: Vec3, strength: f32, size: f32) {
        self.inside = false;
        let grains = round_to_int(ENTRY_GRAINS * lerp(0.4, 1.0, strength) * size);
        let rise = lerp(ENTRY_RISE_LEAST, ENTRY_RISE_MOST, strength) * lerp(0.6, 1.0, size);
        self.burst(
            Thrown {
                at,
                to: at,
                toward: Vec3::Y,
                strength,
            },
            rise,
            grains,
            30.0,
        );
        self.ring(at, strength, size * 0.6);
    }

    /// A system full emits fewer, as it would one at a time.
    fn emitted(&mut self, into: System, too: bool) {
        let grains = if too {
            std::mem::take(&mut self.grains_too)
        } else {
            std::mem::take(&mut self.grains)
        };
        self.asked += grains.len();
        self.systems[into as usize].emit(&grains);
        let mut grains = grains;
        grains.clear();
        if too {
            self.grains_too = grains;
        } else {
            self.grains = grains;
        }
    }

    /// `size` is (across, along); `lies` is (strength, seconds).
    fn lay(&mut self, middle: Vec3, along: Vec3, size: Vec2, off: Vec3, lies: (f32, f64)) {
        let (strength, seconds) = lies;
        let lying = self.laying.iter().filter(|lay| !lay.splash).count();
        if lying >= PATCHES || seconds <= 0.0 {
            return;
        }

        let along = along.normalize_or(axes::BOW);
        let mut lay = Laying {
            patch: FoamPatch {
                middle: Vec3::new(middle.x, 0.0, middle.z),
                along,
                across: along.cross(Vec3::Y).normalize_or(axes::STARBOARD),
                size,
                surface: 0.0,
                deep: 0.0,
            },
            off,
            strength,
            seconds: seconds as f32,
            left: seconds as f32,
            owed: 0.0,
            splash: false,
        };
        thin(&mut lay);
        self.laying.push(lay);
    }

    /// What stirs the sea now: things come down in it, and the boils where it pours into her.
    pub fn stirs(&self, out: &mut Vec<Stir>) {
        out.extend(self.blows.stirs());
        for (index, lay) in self.laying.iter().filter(|lay| !lay.splash).enumerate() {
            let patch = &lay.patch;
            let radius = patch.size.min_element().max(0.6) * 0.5;
            let along = (patch.size.y * 0.5 - radius).max(0.0);
            for end in [-1.0, 1.0] {
                let turn = (lay.left * BOIL_TURNS + index as f32 * 0.37 + end * 0.2).fract();
                out.push(Stir {
                    at: patch.middle + patch.along * (along * 0.6 * end),
                    radius,
                    going: lay.off * FROTH_DRIFT,
                    plunge: (turn * std::f32::consts::TAU).sin() * BOIL_HEAVE * patch.surface,
                    foam: patch.surface * BOIL_FOAM,
                });
            }
        }
    }

    /// `size` 1 for a body.
    fn ring(&mut self, at: Vec3, strength: f32, size: f32) {
        self.blows.strike(Stir {
            at,
            radius: lerp(0.35, 0.8, strength) * size.max(0.3),
            going: Vec3::ZERO,
            plunge: lerp(0.3, 1.0, strength) * SPLASH_PLUNGE,
            foam: strength.max(0.3) * SPLASH_STIRS_FOAM,
        });
        if self.splashes_lying() >= SPLASHES_LYING {
            return;
        }

        let across = lerp(SPLASH_FOAM_LEAST, SPLASH_FOAM_MOST, strength) * size;
        let seconds = lerp(
            SPLASH_FOAM_SECONDS_LEAST,
            SPLASH_FOAM_SECONDS_MOST,
            strength,
        );
        let mut lay = Laying {
            patch: FoamPatch {
                middle: Vec3::new(at.x, 0.0, at.z),
                along: axes::BOW,
                across: axes::STARBOARD,
                size: Vec2::splat(across),
                surface: 0.0,
                deep: 0.0,
            },
            off: Vec3::ZERO,
            strength: lerp(0.45, 0.85, strength),
            seconds,
            left: seconds,
            owed: 0.0,
            splash: true,
        };
        thin(&mut lay);
        self.laying.push(lay);
    }

    pub fn splashes_lying(&self) -> usize {
        self.laying.iter().filter(|lay| lay.splash).count()
    }

    fn churn(&mut self, lay: &Laying) {
        let patch = &lay.patch;
        let right = patch.across * (((self.next() * 2.0) - 1.0) * patch.size.x * 0.5);
        let forward = patch.along * (((self.next() * 2.0) - 1.0) * patch.size.y * 0.5);
        let at = patch.middle + right + forward;
        let y = self.sea(at) + (CHURN_LIFT * lerp(0.6, 1.2, self.next()));
        let velocity = (lay.off * FROTH_DRIFT) + (Vec3::Y * (CHURN_RISE * self.next()));
        let size = CHURN_PUFF * lerp(0.6, 1.0, self.next());
        let life = CHURN_LIFE * lerp(0.7, 1.0, self.next());
        let rotation = self.next() * 360.0;
        self.systems[System::Churn as usize].emit_one(Grain {
            position: Vec3::new(at.x, y, at.z),
            velocity,
            size,
            life,
            rotation: Some(rotation),
            seed: None,
        });
    }

    fn wash(&mut self, at: Vec3, to: Vec3, uphill: Vec3, strength: f32) {
        self.wash_owed += at.distance(to) * WASH_RATE * strength / Ticks::RATE as f32;
        while self.wash_owed >= 1.0 {
            self.wash_owed -= 1.0;
            let on = at.lerp(to, self.next());

            // A thing seen off: none in the eyes' face.
            if self.eye.is_some_and(|eye| on.distance(eye) < WASH_CLEAR) {
                continue;
            }

            let y = self.sea(on) + (WASH_LIFT * lerp(0.5, 1.2, self.next()));
            let velocity = (uphill * (WASH_DRIFT * self.next()))
                + (Vec3::Y * (CHURN_RISE * 0.5 * self.next()));
            let size = WASH_PUFF * lerp(0.6, 1.0, self.next());
            let life = WASH_LIFE * lerp(0.7, 1.0, self.next());
            let rotation = self.next() * 360.0;
            self.systems[System::Churn as usize].emit_one(Grain {
                position: Vec3::new(on.x, y, on.z),
                velocity,
                size,
                life,
                rotation: Some(rotation),
                seed: None,
            });
        }
    }

    /// For a beat: thrown level, to land `reach` across the room having fallen `fall`.
    fn jet(&mut self, thrown: Thrown, reach: f32, fall: f32, thick: f32) {
        let Thrown {
            at,
            to,
            toward,
            strength,
        } = thrown;
        let drop = fall.max(0.1);
        let flight = (2.0 * drop / GRAVITY).sqrt();
        let speed = reach / flight;
        let grains = round_to_int(JET_GRAINS * lerp(0.4, 1.0, strength) * (1.0 + at.distance(to)));
        let into = if self.inside {
            System::StreamInside
        } else {
            System::Stream
        };

        // A stream of its own, so what is drawn after is the same however many grains fit.
        let mut own = Draws::new(self.random.next_u64());
        let room = grains.min(self.system(into).room());
        let size = lerp(LEAST_DROP, MOST_DROP, strength) * JET_WIDTH;
        let life = (flight * 1.3).clamp(0.3, 1.6);
        for _ in 0..room {
            let from =
                at.lerp(to, own.share()) + (Vec3::Y * (((own.share() * 2.0) - 1.0) * thick * 0.5));
            let way = spread(toward, 8.0, &mut own);
            let velocity =
                (way * (speed * lerp(0.6, 1.0, own.share()))) + (Vec3::Y * (own.share() * 0.4));
            let drawn = size * lerp(0.25, 0.45, own.share()) * self.shown(from);
            let rotation = own.share() * 360.0;
            self.grains.push(Grain {
                position: from,
                velocity,
                size: drawn,
                life,
                rotation: Some(rotation),
                seed: None,
            });
        }

        self.emitted(into, false);
        let landed = at.lerp(to, 0.5) + (toward * reach) + (Vec3::NEG_Y * drop);
        let across = toward.cross(Vec3::Y).normalize_or_zero();
        for _ in 0..2 {
            let off = across * (((self.next() * 2.0) - 1.0) * at.distance(to) * 0.5);
            self.churned(landed + off, Vec3::Y * 0.3, WASH_PUFF * 0.5);
        }
    }

    fn seethe(&mut self, at: Vec3, to: Vec3, strength: f32) {
        let puffs = 1 + round_to_int(3.0 * strength);
        for _ in 0..puffs {
            let on = at.lerp(to, self.next()) + (Vec3::Y * 0.1);
            let velocity = Vec3::Y * (0.1 + (0.2 * self.next()));
            self.churned(on, velocity, WASH_PUFF * 0.5);
        }
    }

    fn belch(&mut self, top: Vec3, strength: f32) {
        let puffs = round_to_int(SOOT_PUFFS * lerp(0.5, 1.0, strength));
        for _ in 0..puffs {
            let position = top + (self.random3() * 0.4);
            let velocity = self.spread(Vec3::Y, 50.0) * (SOOT_RISE * lerp(0.5, 1.2, self.next()));
            let size = SOOT_PUFF * SOOT_GROWN * lerp(0.6, 1.0, self.next());
            let life = SOOT_LIFE * lerp(0.7, 1.0, self.next());
            let rotation = self.next() * 360.0;
            self.grains.push(Grain {
                position,
                velocity,
                size,
                life,
                rotation: Some(rotation),
                seed: None,
            });
        }

        self.emitted(System::Soot, false);
    }

    fn cloud(&mut self, at: Vec3, radius: f32) {
        for _ in 0..CLOUD_PUFFS {
            let mut spot = Vec2::new((self.next() * 2.0) - 1.0, (self.next() * 2.0) - 1.0);
            if spot.length_squared() > 1.0 {
                spot = spot.normalize();
            }

            // Unity's spot (x, y) laid as (x, 0, y): its right and its forward.
            let outward = (axes::STARBOARD * spot.x) + (axes::BOW * spot.y);
            let position = at + (outward * radius * 0.5) + (Vec3::Y * 0.2);
            let velocity =
                (outward * (radius * 0.6)) + (Vec3::Y * (CLOUD_RISE * lerp(0.4, 1.2, self.next())));
            let size = DUST_PUFF * 10.0 * lerp(0.7, 1.4, self.next()) * self.shown(position);
            let life = DUST_LIFE * 6.0 * lerp(0.8, 1.3, self.next());
            let rotation = self.next() * 360.0;
            let mut grain = Grain {
                position,
                velocity,
                size,
                life,
                rotation: Some(rotation),
                seed: None,
            };
            self.grains.push(grain);

            grain.velocity = (outward * (radius * 0.35))
                + (Vec3::Y * (CLOUD_RISE * lerp(0.8, 1.8, self.next())));
            grain.size = SOOT_PUFF * 1.4 * lerp(0.6, 1.1, self.next()) * self.shown(position);
            grain.life = SOOT_LIFE * 0.7 * lerp(0.7, 1.0, self.next());
            self.grains_too.push(grain);
        }

        self.emitted(System::Dust, false);
        self.emitted(System::Soot, true);
    }

    fn rained(&mut self, at: Vec3, radius: f32) {
        for _ in 0..DEBRIS_PIECES {
            let way = self.spread(Vec3::Y, 60.0);
            let flight = lerp(0.8, 1.4, self.next());
            let up = lerp(3.0, 6.0, self.next());
            let velocity = Vec3::new(way.x * radius / flight, up, way.z * radius / flight);
            let size = SPLINTER_SIZE * lerp(0.8, 2.0, self.next()) * self.shown(at);
            let rotation = self.next() * 360.0;
            self.grains.push(Grain {
                position: at + (Vec3::Y * 0.3),
                velocity,
                size,
                life: flight * 1.5,
                rotation: Some(rotation),
                seed: None,
            });
        }

        self.emitted(System::Splinters, false);
    }

    fn raining(&mut self, seconds: f32) {
        if self.rain_left <= 0.0 {
            return;
        }

        let spent = seconds.min(self.rain_left);
        self.rain_left -= seconds;
        self.rain_owed += spent * RAIN_RATE * self.rain_strength;
        let wind = wind();
        let across = self.rain_ahead.cross(Vec3::Y).normalize_or_zero();
        let middle = self.rain_eye + (self.rain_ahead * RAIN_AHEAD) + (Vec3::Y * RAIN_OVER)
            - (wind * RAIN_UPWIND);
        let falling = (wind + (Vec3::NEG_Y * RAIN_FALL)).normalize() * RAIN_SPEED;
        while self.rain_owed >= 1.0 {
            self.rain_owed -= 1.0;
            let position = middle
                + (across * (((self.next() * 2.0) - 1.0) * RAIN_BOX.x * 0.5))
                + (Vec3::Y * (((self.next() * 2.0) - 1.0) * RAIN_BOX.y * 0.5))
                + (self.rain_ahead * (((self.next() * 2.0) - 1.0) * RAIN_BOX.z * 0.5));
            let velocity = falling * lerp(0.85, 1.15, self.next());
            let size = RAIN_DROP * self.shown(position);
            self.grains.push(Grain {
                position,
                velocity,
                size,
                life: 1.2,
                rotation: None,
                seed: None,
            });
        }

        self.emitted(System::Rain, false);
    }

    fn drifting(&mut self, seconds: f32) {
        if self.drift_left > 0.0 {
            let spent = seconds.min(self.drift_left);
            self.drift_left -= seconds;
            self.drift_owed += spent * DRIFT_RATE;
            let away = self.drift_away;
            let across = away.cross(Vec3::Y).normalize_or_zero();
            let middle = self.drift_eye - (away * DRIFT_BEHIND) + (Vec3::Y * DRIFT_OVER);
            while self.drift_owed >= 1.0 {
                self.drift_owed -= 1.0;
                let position = middle
                    + (away * (((self.next() * 2.0) - 1.0) * DRIFT_BOX.x * 0.5))
                    + (Vec3::Y * (((self.next() * 2.0) - 1.0) * DRIFT_BOX.y * 0.5))
                    + (across * (((self.next() * 2.0) - 1.0) * DRIFT_BOX.z * 0.5));
                let velocity =
                    self.spread(away, 18.0) * lerp(DRIFT_SPEED.x, DRIFT_SPEED.y, self.next());
                let rotation = self.next() * 360.0;
                let seed = (self.next() * 1e6) as u32;
                self.grains.push(Grain {
                    position,
                    velocity,
                    size: 0.0,
                    life: DRIFT_LIFE,
                    rotation: Some(rotation),
                    seed: Some(seed),
                });
            }

            self.emitted(System::Drift, false);
        }

        // Shrunk near the eye: a speck passes the eye, never a blot over it.
        let eye = self.drift_eye;
        for speck in self.systems[System::Drift as usize].particles_mut() {
            speck.start_size =
                GRIT_SPECK * speck_share(speck.position.distance(eye), speck.random_seed);
        }
    }

    fn streaming(&mut self, seconds: f32) {
        if self.runnel_left <= 0.0 {
            return;
        }

        let spent = seconds.min(self.runnel_left);
        self.runnel_left -= seconds;
        self.runnel_owed += spent * RUNNEL_RATE;
        let spring = self.runnel_length * RUNNEL_START;

        let speed = (self.runnel_length - spring) / RUNNEL_LIFE;
        let (up, down) = (self.runnel_up, self.runnel_down);
        let across = down.cross(up).normalize_or_zero();
        let from_world = self.runnel_on.map(|_| self.runnel_to_world.inverse());
        while self.runnel_owed >= 1.0 {
            self.runnel_owed -= 1.0;
            let at = self.runnel_start
                + (down * (spring * self.next()))
                + (across * (((self.next() * 2.0) - 1.0) * RUNNEL_HALF));
            let way = self.spread(down, 6.0);
            let way =
                (way - (up * way.dot(up))).normalize() * (speed * lerp(0.6, 1.0, self.next()));
            let size = RUNNEL.y * 0.5 * lerp(0.6, 1.0, self.next());
            let rotation = self.next() * 360.0;
            let (position, velocity) = match from_world {
                Some(inverse) => (inverse.transform_point3(at), inverse.transform_vector3(way)),
                None => (at, way),
            };
            self.grains.push(Grain {
                position,
                velocity,
                size,
                life: RUNNEL_LIFE,
                rotation: Some(rotation),
                seed: None,
            });
        }

        self.emitted(System::Runnels, false);
    }

    fn steamed(&mut self, plume: &Plume) {
        let full = (plume.left / plume.seconds.max(0.01))
            .clamp(0.0, 1.0)
            .sqrt();
        let scale = if plume.inside { STEAM_INSIDE } else { 1.0 };
        let off = Vec3::new(
            ((self.next() * 2.0) - 1.0) * 0.4,
            0.0,
            ((self.next() * 2.0) - 1.0) * 0.4,
        );
        let position = plume.at + (off * scale);
        let velocity = self.spread(Vec3::Y, 15.0)
            * (STEAM_RISE
                * scale
                * lerp(0.6, 1.1, self.next())
                * lerp(0.5, 1.0, plume.strength * full));
        let size = STEAM_PUFF
            * STEAM_GROWN
            * scale
            * lerp(0.6, 1.0, self.next())
            * lerp(0.6, 1.0, plume.strength);
        let life = STEAM_LIFE * lerp(0.7, 1.0, self.next());
        let rotation = self.next() * 360.0;
        self.systems[System::Steam as usize].emit_one(Grain {
            position,
            velocity,
            size,
            life,
            rotation: Some(rotation),
            seed: None,
        });
    }

    fn churned(&mut self, at: Vec3, velocity: Vec3, size: f32) {
        let size = size * lerp(0.6, 1.0, self.next());
        let life = WASH_LIFE * lerp(0.7, 1.0, self.next());
        let rotation = self.next() * 360.0;
        let into = if self.inside {
            System::ChurnInside
        } else {
            System::Churn
        };
        self.systems[into as usize].emit_one(Grain {
            position: at,
            velocity,
            size,
            life,
            rotation: Some(rotation),
            seed: None,
        });
    }

    /// `spread` in degrees.
    fn burst(&mut self, thrown: Thrown, rise: f32, grains: usize, spread: f32) {
        let Thrown {
            at,
            to,
            toward,
            strength,
        } = thrown;
        let top = rise.max(0.3);
        let drop = lerp(LEAST_DROP, MOST_DROP, strength);
        let speed = (2.0 * GRAVITY * (top - (SHEET_DEPTH + (drop * 0.5))).max(0.1)).sqrt();
        let life = (2.0 * speed / GRAVITY).clamp(0.6, 2.4);
        let along = to - at;
        for _ in 0..grains {
            let from = at + (along * self.next()) + (self.random3() * SHEET_DEPTH);
            let way = self.spread(toward, spread);
            let velocity = way * (speed * lerp(0.45, 1.0, self.next()));
            let size = drop * DROP_DRAWN * lerp(0.6, 1.0, self.next()) * self.shown(from);
            let lived = life * lerp(0.8, 1.0, self.next());
            let rotation = self.next() * 360.0;
            self.grains.push(Grain {
                position: from,
                velocity,
                size,
                life: lived,
                rotation: Some(rotation),
                seed: None,
            });
        }

        let into = if self.inside {
            System::WaterInside
        } else {
            System::Water
        };
        self.emitted(into, false);
    }

    fn billow(&mut self, at: Vec3, to: Vec3, toward: Vec3, strength: f32, rise: f32) {
        let puff = MIST_PUFF * lerp(0.75, 1.05, strength);

        // Slowing evenly to a stop a billow short of its top, MIST_STOPS of its life in.
        let climb = (rise - MIST_FROM - puff).max(0.5);
        let speed = 2.0 * climb / (MIST_STOPS * MIST_LIFE);
        let along = to - at;
        let across = along.normalize_or_zero().cross(Vec3::Y);
        for _ in 0..MIST_GRAINS {
            let on = along * self.next();
            let off = across * ((self.next() * 2.0) - 1.0) * MIST_ACROSS;
            let position = at + on + (Vec3::Y * MIST_FROM) + off;
            let velocity = self.spread(toward, 14.0) * (speed * lerp(0.55, 1.0, self.next()));
            let size = puff * lerp(0.45, 1.0, self.next());
            let life = MIST_LIFE * lerp(0.7, 1.0, self.next());
            let rotation = self.next() * 360.0;
            self.grains.push(Grain {
                position,
                velocity,
                size,
                life,
                rotation: Some(rotation),
                seed: None,
            });
        }

        let into = if self.inside {
            System::MistInside
        } else {
            System::Mist
        };
        self.emitted(into, false);
    }

    /// As hard as a drop costing `stagger` ticks of stagger.
    fn kicked(&mut self, into: System, at: Vec3, stagger: f32, size: f32) {
        let fastest = DUST_SPREAD + (DUST_PER_STAGGER * stagger);
        for _ in 0..DUST_GRAINS {
            let way = self.spread(Vec3::Y, 80.0);
            let way = Vec3::new(way.x, way.y * 0.4, way.z).normalize();
            let velocity = way * lerp(DUST_SPREAD * 0.5, fastest, self.next());
            let drawn = size * lerp(0.6, 1.2, self.next()) * self.shown(at);
            let life = DUST_LIFE * lerp(0.8, 1.4, self.next());
            let rotation = self.next() * 360.0;
            self.grains.push(Grain {
                position: at + (Vec3::Y * 0.05),
                velocity,
                size: drawn,
                life,
                rotation: Some(rotation),
                seed: None,
            });
        }

        self.emitted(into, false);
    }

    fn shown(&self, at: Vec3) -> f32 {
        match self.eye {
            None => 1.0,
            Some(eye) => lerp(SPECK, 1.0, (at.distance(eye) - HUSHED) / HUSH_EASE),
        }
    }

    fn sea(&self, at: Vec3) -> f32 {
        self.sea_at.as_ref().map_or(0.0, |sea| sea(at))
    }

    fn spread(&mut self, way: Vec3, degrees: f32) -> Vec3 {
        spread(way, degrees, &mut self.random)
    }

    fn random3(&mut self) -> Vec3 {
        let x = (self.next() * 2.0) - 1.0;
        let y = (self.next() * 2.0) - 1.0;
        let z = (self.next() * 2.0) - 1.0;
        Vec3::new(x, y, z)
    }

    fn next(&mut self) -> f32 {
        self.random.share()
    }
}

fn thin(lay: &mut Laying) {
    let thick = lay.strength * (lay.left / lay.seconds).clamp(0.0, 1.0).sqrt();
    lay.patch.surface = thick;
    lay.patch.deep = thick * 0.8;
}

/// Of GRIT_SPECK: nothing at half GRIT_CLEAR from the eye, whole past it.
pub fn speck_share(distance: f32, seed: u32) -> f32 {
    let near = ((distance - (GRIT_CLEAR * 0.5)) / (GRIT_CLEAR * 0.5)).clamp(0.0, 1.0);
    let own = lerp(0.6, 1.0, (seed % 1000) as f32 / 1000.0);
    own * near * near * (3.0 - (2.0 * near))
}

/// One on the sea goes on the sea's plane under it.
pub fn world(local: sim::vec3::Vec3, on_sea: bool, ship: &Affine3A) -> Vec3 {
    let mut world = ship.transform_point3(axes::point(local));
    if on_sea {
        world.y = 0.0;
    }

    world
}

/// Unit; her bow's way when it has no level part.
pub fn level(way: Vec3) -> Vec3 {
    let level = Vec3::new(way.x, 0.0, way.z);
    if level.length_squared() > 1e-6 {
        level.normalize()
    } else {
        axes::BOW
    }
}

/// Unity's `Mathf.RoundToInt`: halves to even.
fn round_to_int(value: f32) -> usize {
    value.round_ties_even().max(0.0) as usize
}
