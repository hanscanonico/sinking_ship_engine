//! The sinking's particles as seen (Unity's `GashFx`, its particle half; the Godot game's
//! GashFx and FxAroundEye): sheets of white water burst up out of the gash and spurting up
//! after it, falling back; the sea jetting in through it in streaks; spray mist billowing up
//! her side and drifting off downwind; foam lying on the sea along it, thinning out, churning
//! white over it; steam off her vents and soot belched from her funnel; dust and splinters
//! where a body lands or a railing breaks, dust, soot and wreckage where something heavy
//! comes down; a splash and a patch of foam where a body or a piece of wreckage comes down on
//! the sea; and round a first-person eye the plunge's spray raining, the grit of a deck
//! giving way blowing past, and runnels of water streaming down the planks. Spray thrown inside
//! her (`FxCue::inside`) goes to copies of the water, stream, churn and mist with no glow, in
//! the sea's grey-green.
//!
//! Unity held fifteen `ParticleSystem`s and a pool of HDRP `WaterDecal`s. Here each system is
//! a `particles::ParticleSystem` set up as `GashFx.Make` set Unity's (`System`, `settings`),
//! and each patch of foam is data (`FoamPatch`). Its random numbers are its own seeded stream,
//! not .NET's `System.Random`; nothing here reaches the sim. It goes by the match's clock
//! (`advance`), never the wall's.
//!
//! Axes: the world in the drawing's axes (x her bow's way at rest, y up, z starboard; `axes`).
//! Where Unity crossed two vectors in its left-handed axes the cross here is taken the other
//! way round, so the way it names is the same (her right is `along × up`); where the sign
//! could only pick one side of a spread symmetrical about it, it is left as it falls.
//!
//! # The `Sprite` contract
//!
//! Each frame `sprites` yields one `Sprite` a grain; `foam` yields the patches lying. A sprite
//! is a card of `size` metres across at `at` (world): turned to the eye and by `rotation`
//! radians about the line of sight, or — `stretch` given — a card `size` wide along that world
//! vector (its full length, centred on `at`), turned about it to face the eye; or — `lying`
//! given — a square lying flat in the plane whose normal that is, turned by `rotation` about
//! it. `colour` is the system's material colour, linear, straight alpha (its alpha how strong
//! that kind shows: HDRP's lit material took no colour from a particle). `fade` is what the
//! system's colour-over-lifetime module asks of the grain's alpha now (1 where it has none):
//! Unity's material ignored it, so the look it was tuned to is `colour` alone; multiply `fade`
//! in to draw the fade the modules were written for. `frame` is the tile of the look's sheet it
//! shows, for a look that plays one. `inside` is spray thrown inside her: give it no glow.
//!
//! Every look was Unity's `HDRP/Lit` (`Assets/Art/Materials/Spray.mat`, `Drops.mat`,
//! `Puffs.mat`, copied per system): transparent, blend mode Alpha (shader premultiplied: source
//! One, destination OneMinusSrcAlpha), no depth write, lit by the sky, the sun and her lamps
//! (the rendering layers of both open air and inside: `LAYER_OPEN_AIR | LAYER_INSIDE`),
//! receiving shadows, casting none, fogged, matte (smoothness 0.1, no metal), no normal map,
//! single-sided, **no soft particles** (HDRP/Lit has none). On top of the light each glows
//! `SpriteLook::glow` — a share of white on the screen whatever the exposure (Unity's emissive
//! with exposure weight 0, not taken by the texture: add it before pre-exposure is undone, as
//! `seat_charge`'s sparks are) — and none inside her. The texture's alpha times `colour.w`
//! (times `fade`, if taken) is the card's coverage. Textures, under `assets/`:
//! - `Water`, `Stream`, `Rain`, `Splinter`: `textures/drop/base_color.png` (a soft round drop);
//! - `Mist`, `Churn`, `Steam`, `Soot`, `Breath`: `textures/smoke/trail.png`, a 4×4 sheet of the
//!   funnel smoke's puff ageing, each tile fainter (`frame`, read across then down);
//! - `Dust`, `Grit`, `Runnel`: `textures/smoke/base_color.png` (one puff).
//!
//! Unity sorted none of them; draw them back to front with the rest of the transparent pass.
//!
//! A `FoamPatch` is the sea's own foam (Unity's `WaterDecal`, a copy of her wash with no
//! amplitude): an oriented rectangle on the sea, riding its waves, where the ocean draws its
//! surface foam `surface` strong and its deep foam `deep` strong (each 0…1, Unity's dimmers).
//!
//! # Client glue
//!
//! At load, `GashFx::new(seed, sea_at)` with the match's seed and the drawn sea's face. Then,
//! each frame, by the match's clock:
//! - for each cue `SinkingFx` hands it for particles (every kind `sinking_fx` does not send
//!   elsewhere), `play(cue, ship, eye)` with the transform of the piece of her it plays on
//!   (ship space, the drawing's axes, to the world) and the eye's world point, if there is one;
//! - `rain(eye, looking, strength, RAIN_HOLD)` for a `Rain` cue an eye out on deck sees;
//!   `drift(from, eye)` as a collapse behind the eye throws its grit; `runnels(..)` down the run
//!   a slide returns, held by the deck's node (`Holder`), and `hold_runnels` with that node's
//!   transform every frame while it streams;
//! - `splash(at, strength, size)` for each piece of wreckage come down on the sea
//!   (`Flotsam::take_entries`);
//! - `wake(&wake)` for each patch of a swimmer's wake (`people_fx`): foam sharing the
//!   splashes' SPLASHES_LYING, at most WAKES_LYING of them, the nearest the eye kept;
//! - `advance(seconds)` with the match seconds gone by (zero while paused);
//! - `sprites(&mut out)` and `foam(&mut patches)`, and draw them.
//!
//! A replay sought `clear`s it.

use crate::axes;
use crate::figure_look::linear;
use crate::fx_cue::{FxCue, Kind};
use crate::gash_planner;
use crate::particles::{
    Amount, Curve, Drawn, Draws, Gradient, Grain, Limit, Particle, ParticleSystem, Settings, Sheet,
    Space,
};
use crate::people_fx::Wake;
use glam::{Affine3A, Quat, Vec2, Vec3, Vec4};
use sim::ticks::Ticks;

/// The most sheets, mists and stretches of foam one strike has (GashPlanner).
pub const STRIKES: usize = 8;
pub const MISTS: usize = 6;
pub const FROTHS: usize = 3;

/// Grains of white water a sheet throws, and a spurt; billows of mist a stretch throws.
pub const SHEET_GRAINS: usize = 160;
pub const SPURT_GRAINS: usize = 50;
pub const MIST_GRAINS: usize = 28;

/// A drop of white water across, at least and at most, in metres.
pub const LEAST_DROP: f32 = 0.16;
pub const MOST_DROP: f32 = 0.42;

/// How big a burst's drop is drawn, as a share of the clump LEAST_DROP and MOST_DROP measure:
/// drawn whole, a burst hung in the air as grey balls and, far off, as specks (#232).
pub const DROP_DRAWN: f32 = 0.4;
/// How deep under the sea and across a sheet a drop starts.
pub const SHEET_DEPTH: f32 = 0.3;

/// A drop at its top is STRUCK_SLOWED of its size, at its end STRUCK_FALLEN: the Godot game's
/// struck curve, STRUCK_TOP of its life up.
pub const STRUCK_TOP: f32 = 0.45;
pub const STRUCK_SLOWED: f32 = 0.55;
pub const STRUCK_FALLEN: f32 = 0.3;

/// A billow of mist across, in metres; how long one lives, in seconds; how far over the sea and
/// across the gash it starts; how much of its life it climbs before it stops and drifts; and
/// how hard the wind and its own weight take it then, in m/s².
pub const MIST_PUFF: f32 = 1.9;
pub const MIST_LIFE: f32 = 3.6;
pub const MIST_FROM: f32 = 0.3;
pub const MIST_ACROSS: f32 = 0.4;
pub const MIST_STOPS: f32 = 0.5;
pub const MIST_DRIFT: f32 = 1.2;
pub const MIST_SINK: f32 = 0.2;

/// Foam lies on the sea along a stretch of the gash, FROTH_BREADTH across at full and
/// FROTH_REACH more at its ends, pushed FROTH_DRIFT a second off her side as it lies; over a
/// boil, its radius round. How white it is is how thick, thinning as its time runs down.
pub const FROTH_BREADTH: f32 = 3.0;
pub const FROTH_REACH: f32 = 1.0;
pub const FROTH_DRIFT: f32 = 0.25;

/// Over the foam the sea churns white: soft puffs CHURN_LIFT over the sea, CHURN_RATE a second
/// over a patch at its thickest, each CHURN_PUFF across, rising CHURN_RISE a second for
/// CHURN_LIFE seconds.
pub const CHURN_LIFT: f32 = 0.35;
pub const CHURN_RATE: f32 = 26.0;
pub const CHURN_PUFF: f32 = 0.9;
pub const CHURN_RISE: f32 = 0.25;
pub const CHURN_LIFE: f32 = 1.8;
pub const CHURN_OPACITY: f32 = 0.22;

/// The most patches of foam at once: the stretches and the boils of one strike, and decks
/// going under.
pub const PATCHES: usize = FROTHS + gash_planner::BOILS_ALONG as usize + 8;

/// Grains of the sea jetting in through a metre of the gash, a beat, at full.
pub const JET_GRAINS: f32 = 220.0;

/// A jet's drop drawn as a streak: so many seconds of its flight long, JET_WIDTH of a sheet's
/// drop across.
pub const JET_STREAK: f32 = 0.06;
pub const JET_WIDTH: f32 = 0.35;

/// How near the eyes no puff of the wash is thrown, in metres.
pub const WASH_CLEAR: f32 = 4.0;

/// Grains of spray where a waterline meets a deck's edge, and of a splash, at full.
pub const SPRAY_GRAINS: f32 = 70.0;
pub const SPLASH_GRAINS: f32 = 50.0;

/// A piece of wreckage coming down on the sea (`splash`) throws ENTRY_GRAINS at full, a crate's
/// size, ENTRY_RISE_LEAST to ENTRY_RISE_MOST metres up as it comes down harder.
pub const ENTRY_GRAINS: f32 = 26.0;
pub const ENTRY_RISE_LEAST: f32 = 0.35;
pub const ENTRY_RISE_MOST: f32 = 1.1;

/// Where a body or a piece comes down on the sea a patch of foam lies, SPLASH_FOAM_LEAST to
/// SPLASH_FOAM_MOST metres across at a body's size as it came down harder, for
/// SPLASH_FOAM_SECONDS_LEAST to SPLASH_FOAM_SECONDS_MOST, thinning; at most SPLASHES_LYING at
/// once, apart from the gash's own PATCHES. No churn over them: they are small.
pub const SPLASH_FOAM_LEAST: f32 = 1.2;
pub const SPLASH_FOAM_MOST: f32 = 2.6;
pub const SPLASH_FOAM_SECONDS_LEAST: f32 = 2.5;
pub const SPLASH_FOAM_SECONDS_MOST: f32 = 5.0;
pub const SPLASHES_LYING: usize = 8;

/// Of SPLASHES_LYING, at most WAKES_LYING are swimmers' wakes (`wake`); a splash coming down
/// with every place taken takes the furthest wake's.
pub const WAKES_LYING: usize = 5;

/// The wash along a waterline: puffs WASH_PUFF across, WASH_LIFT over the sea, WASH_RATE a
/// second for each metre of it at full, living WASH_LIFE seconds and drifting up the deck
/// WASH_DRIFT a second.
pub const WASH_PUFF: f32 = 1.3;
pub const WASH_LIFT: f32 = 0.25;
pub const WASH_RATE: f32 = 12.0;
pub const WASH_LIFE: f32 = 1.8;
pub const WASH_DRIFT: f32 = 0.4;

/// How strong each kind shows: its material's alpha.
pub const WATER_OPACITY: f32 = 0.95;
pub const MIST_OPACITY: f32 = 0.14;

/// Near the eye, white water is thrown as specks, never a blob in its face: a grain within
/// HUSHED metres is SPECK of its size, coming up to all of it over HUSH_EASE more.
pub const HUSHED: f32 = 8.0;
pub const HUSH_EASE: f32 = 2.0;
pub const SPECK: f32 = 0.3;

pub const GRAVITY: f32 = 9.8;

/// The plunge's spray raining before a first-person eye (the Godot game's FxAroundEye.rain):
/// thin streaks blown out of a box RAIN_AHEAD before the eye, RAIN_OVER over it and
/// RAIN_UPWIND up the wind, RAIN_BOX big (across, up, ahead), falling along the wind and
/// RAIN_FALL down it at RAIN_SPEED; RAIN_RATE a second at its worst, as many fewer as it is
/// weaker.
pub const RAIN_AHEAD: f32 = 13.0;
pub const RAIN_OVER: f32 = 4.0;
pub const RAIN_UPWIND: f32 = 4.0;
pub const RAIN_BOX: Vec3 = Vec3::new(9.0, 2.0, 4.0);
pub const RAIN_FALL: f32 = 0.7;
pub const RAIN_SPEED: f32 = 9.0;
pub const RAIN_RATE: f32 = 120.0;
pub const RAIN_DROP: f32 = 0.06;
pub const RAIN_STREAK: f32 = 0.1;

/// The grit of a deck giving way blowing past the eye from behind (the Godot game's
/// FxAroundEye.drift): DRIFT_RATE specks a second for DRIFT_SECONDS, out of a box DRIFT_BEHIND
/// behind the eye and DRIFT_OVER over it, DRIFT_BOX big (along the way from the collapse, up,
/// across), flung on along that way at DRIFT_SPEED, settling under gravity and the wind into
/// view ahead; GRIT_SPECK across, shrinking to nothing nearer the eye than GRIT_CLEAR.
pub const DRIFT_BEHIND: f32 = 1.0;
pub const DRIFT_OVER: f32 = 1.8;
pub const DRIFT_BOX: Vec3 = Vec3::new(1.0, 0.4, 3.0);
pub const DRIFT_SECONDS: f32 = 2.5;
pub const DRIFT_RATE: f32 = 30.0;
pub const DRIFT_LIFE: f32 = 2.6;
pub const DRIFT_SPEED: Vec2 = Vec2::new(2.5, 4.5);
pub const DRIFT_FALL: f32 = 1.2;
pub const GRIT_SPECK: f32 = 0.2;
pub const GRIT_CLEAR: f32 = 3.0;

/// The grit's colour: splintered wood and soot, darker than a landing's dust (Unity's, sRGB).
pub const GRIT_COLOUR: Vec4 = Vec4::new(0.32, 0.26, 0.2, 0.9);

/// Runnels of water streaming down the planks before the eye as she lurches and plunges
/// (FxAroundEye.runnel): RUNNEL_RATE streaks a second, each RUNNEL across and along, lying on
/// the planks, from the first RUNNEL_START of the run, RUNNEL_HALF either side of its line, down
/// the rest of it within a streak's RUNNEL_LIFE, for as long as told.
pub const RUNNEL: Vec2 = Vec2::new(0.18, 0.9);
pub const RUNNEL_RATE: f32 = 40.0;
pub const RUNNEL_LIFE: f32 = 1.4;
pub const RUNNEL_START: f32 = 0.25;
pub const RUNNEL_HALF: f32 = 0.25;
pub const RUNNEL_OPACITY: f32 = 0.45;

/// A runnel's colour: grey water sheeting over dark planks (Unity's, sRGB).
pub const RUNNEL_COLOUR: Vec4 = Vec4::new(0.6, 0.66, 0.7, RUNNEL_OPACITY);

/// Spray inside her: the sea's grey-green rather than lit white, the drops INSIDE_OPACITY strong
/// at most and the mist and churn INSIDE_MIST (Unity's, sRGB).
pub const INSIDE_COLOUR: Vec3 = Vec3::new(0.66, 0.74, 0.74);
pub const INSIDE_OPACITY: f32 = 0.55;
pub const INSIDE_MIST: f32 = 0.14;

/// A landing's dust (the Godot game's LandingDust): DUST_GRAINS puffs, DUST_PUFF across, flung
/// out over the deck at up to DUST_SPREAD metres a second and DUST_PER_STAGGER more for every
/// tick of stagger the drop cost, lasting DUST_LIFE. A railing's splinters fly the same, brown.
pub const DUST_GRAINS: usize = 14;
pub const DUST_PUFF: f32 = 0.16;
pub const DUST_SPREAD: f32 = 1.2;
pub const DUST_PER_STAGGER: f32 = 0.12;
pub const DUST_LIFE: f32 = 0.45;
pub const DUST_COLOUR: Vec4 = Vec4::new(0.78, 0.74, 0.66, 0.55);
pub const SPLINTER_COLOUR: Vec4 = Vec4::new(0.42, 0.28, 0.17, 0.95);
pub const SPLINTER_SIZE: f32 = 0.05;

/// Steam: STEAM_RATE puffs a second at full, STEAM_PUFF across, rising STEAM_RISE metres a
/// second, swelling to STEAM_GROWN times their size over STEAM_LIFE seconds — a quick white
/// burst, gone as it spreads (#276). A belch: SOOT_PUFFS puffs at once, SOOT_PUFF across,
/// thrown up SOOT_RISE a second, lasting SOOT_LIFE, swelling to SOOT_GROWN times; SOOT_COLOUR
/// their coal smoke's grey-brown.
pub const STEAM_RATE: f32 = 22.0;
pub const STEAM_PUFF: f32 = 1.3;
pub const STEAM_RISE: f32 = 3.5;
pub const STEAM_LIFE: f32 = 1.4;
pub const STEAM_GROWN: f32 = 4.5;
pub const STEAM_OPACITY: f32 = 0.6;
pub const SOOT_PUFFS: f32 = 18.0;
pub const SOOT_PUFF: f32 = 1.1;
pub const SOOT_RISE: f32 = 3.5;
pub const SOOT_LIFE: f32 = 5.0;
pub const SOOT_GROWN: f32 = 3.0;
pub const SOOT_OPACITY: f32 = 0.3;
pub const SOOT_COLOUR: Vec3 = Vec3::new(0.3, 0.27, 0.23);

/// How much of its own colour soot gives off whatever the light, as spray glows white (#276).
pub const SOOT_GLOW: f32 = 0.5;

/// Steam inside her, off a boiler front as its fire goes out, in puffs STEAM_INSIDE the size of
/// the open air's and rising as much slower: under 1.6 m, under a stokehold's height (#227).
pub const STEAM_INSIDE: f32 = 0.27;

/// Dust and soot billowing up where something heavy comes down (FailurePlanner): CLOUD_PUFFS of
/// dust thrown out low across a circle so wide and rising slowly, and as many of soot among them.
pub const CLOUD_PUFFS: usize = 36;
pub const CLOUD_RISE: f32 = 1.2;

/// Wreckage thrown up where something heavy lands (FailurePlanner): DEBRIS_PIECES splinters
/// flung up and out, falling back.
pub const DEBRIS_PIECES: usize = 40;

/// How much bigger a wisp of mist or churn is at its end than at its fullest.
pub const MIST_SPREAD: f32 = 1.3;

/// How brightly mist glows of the spray's own glow, and its cool grey (sRGB).
pub const MIST_GLOW: f32 = 0.3;
pub const MIST_COLOUR: Vec3 = Vec3::new(0.86, 0.9, 0.92);

/// The spray's and the drops' own colour (their materials', sRGB), and how white each glows on
/// the screen whatever the exposure (SceneAuthoring's SprayGlow and DropGlow).
pub const SPRAY_COLOUR: Vec3 = Vec3::new(0.93, 0.96, 0.98);
pub const SPRAY_GLOW: f32 = 0.22;

/// What `SpriteLook::Scuff`'s picture is known by: not a file, it is baked at load.
pub const SCUFF_PICTURE: &str = "baked:brawl_marks";
pub const DROP_GLOW: f32 = 0.55;

/// How white a breath's vapour glows whatever the exposure: hardly at all, lit as it is.
pub const BREATH_GLOW: f32 = 0.02;

/// The wind the smoke and spray drift in, in the sim's axes, as an acceleration (Unity's
/// `StructureView.SmokeWind`, taken unit).
pub const SMOKE_WIND: Vec3 = Vec3::new(-0.45, 0.1, 0.12);

/// The tiles along a side of the puffs' sheet (Unity's `StructureView.SmokeFrames`).
pub const SMOKE_FRAMES: u32 = 4;

/// The wind, unit.
pub fn wind() -> Vec3 {
    SMOKE_WIND.normalize()
}

/// How a sprite is drawn: which picture and how it shines (see the module header).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpriteLook {
    /// White water thrown up: a round drop.
    Water,
    /// The sea jetting in: a drop streaked along its flight.
    Stream,
    /// The plunge's spray raining before the eye: a thin streak.
    Rain,
    /// Spray mist and the churn over foam: a puff ageing through the sheet.
    Mist,
    Churn,
    /// Steam off a vent: a puff ageing through the sheet.
    Steam,
    /// Soot belched from her funnel: a puff ageing through the sheet.
    Soot,
    /// A landing's dust: a flat-coloured puff.
    Dust,
    /// Splinters: a flat-coloured drop.
    Splinter,
    /// The grit blowing past the eye: a flat-coloured puff.
    Grit,
    /// Water streaming down the planks: a puff lying flat on them.
    Runnel,
    /// A breath's vapour in the cold (`people_fx`): a puff ageing through the sheet.
    Breath,
    /// A charge's spark or speed line (`seat_charge`): a drop streaked along its flight,
    /// glowing in its own colour (its glow is the client's, from the grain's colour).
    Spark,
    /// A bracing body's scuffs on the deck (`brawl_marks`): lying on the planks, its picture
    /// baked at load (`brawl_marks::picture`) rather than read from a file.
    Scuff,
}

/// How a look blends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// Over what is behind it by its alpha (premultiplied in the shader).
    Alpha,
    /// Added to what is behind it.
    Additive,
}

impl SpriteLook {
    /// Its picture, under `assets/`.
    pub fn texture(self) -> &'static str {
        match self {
            SpriteLook::Water
            | SpriteLook::Stream
            | SpriteLook::Rain
            | SpriteLook::Splinter
            | SpriteLook::Spark => "textures/drop/base_color.png",
            SpriteLook::Scuff => SCUFF_PICTURE,
            SpriteLook::Mist
            | SpriteLook::Churn
            | SpriteLook::Steam
            | SpriteLook::Soot
            | SpriteLook::Breath => "textures/smoke/trail.png",
            SpriteLook::Dust | SpriteLook::Grit | SpriteLook::Runnel => {
                "textures/smoke/base_color.png"
            }
        }
    }

    /// Its picture's tiles across and down, for a look that ages through a sheet.
    pub fn sheet(self) -> Option<(u32, u32)> {
        matches!(
            self,
            SpriteLook::Mist
                | SpriteLook::Churn
                | SpriteLook::Steam
                | SpriteLook::Soot
                | SpriteLook::Breath
        )
        .then_some((SMOKE_FRAMES, SMOKE_FRAMES))
    }

    /// Every look was HDRP/Lit transparent, blend mode Alpha.
    pub fn blend(self) -> Blend {
        Blend::Alpha
    }

    /// Lit by the sky, the sun and her lamps: every look.
    pub fn lit(self) -> bool {
        true
    }

    /// Faded where it meets what is behind it: none was (HDRP/Lit has no soft particles).
    pub fn soft(self) -> bool {
        false
    }

    /// How it glows on the screen whatever the exposure, linear, as a share of white; none
    /// inside her (her lamps light it, nothing else).
    pub fn glow(self, inside: bool) -> Vec3 {
        if inside {
            return Vec3::ZERO;
        }

        match self {
            SpriteLook::Water | SpriteLook::Stream | SpriteLook::Rain => Vec3::splat(DROP_GLOW),
            SpriteLook::Mist | SpriteLook::Churn => Vec3::splat(SPRAY_GLOW * MIST_GLOW),
            SpriteLook::Steam => Vec3::splat(SPRAY_GLOW),
            SpriteLook::Soot => SOOT_COLOUR * SOOT_GLOW,
            SpriteLook::Breath => Vec3::splat(BREATH_GLOW),
            SpriteLook::Dust
            | SpriteLook::Splinter
            | SpriteLook::Grit
            | SpriteLook::Runnel
            | SpriteLook::Spark
            | SpriteLook::Scuff => Vec3::ZERO,
        }
    }
}

/// A grain as the renderer draws it (see the module header).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// World.
    pub at: Vec3,
    /// Metres across.
    pub size: f32,
    /// Radians about the line of sight (or the normal it lies on).
    pub rotation: f32,
    /// Linear, straight alpha.
    pub colour: Vec4,
    /// What its colour-over-lifetime module asks of its alpha now (not in `colour`).
    pub fade: f32,
    pub look: SpriteLook,
    /// World: drawn stretched along this, its whole length.
    pub stretch: Option<Vec3>,
    /// World, unit: drawn lying flat in the plane of this normal.
    pub lying: Option<Vec3>,
    /// The tile of its look's sheet.
    pub frame: Option<u32>,
    pub inside: bool,
}

/// A patch of foam lying on the sea (Unity's `WaterDecal`): its middle on the sea's mean plane
/// (world, y 0), its way along and across (world, unit, level), how big across and along, and
/// how strong its surface and deep foam are, 0…1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoamPatch {
    pub middle: Vec3,
    pub along: Vec3,
    pub across: Vec3,
    /// Across (x) and along (y), in metres.
    pub size: Vec2,
    pub surface: f32,
    pub deep: f32,
}

/// Its particle systems, by the names Unity's had.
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
}

impl System {
    pub const ALL: [System; 15] = [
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
    ];

    /// Unity's name for it.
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
        }
    }

    /// How its grains are drawn.
    pub fn look(self) -> SpriteLook {
        match self {
            System::Water | System::WaterInside => SpriteLook::Water,
            System::Stream | System::StreamInside => SpriteLook::Stream,
            System::Mist | System::MistInside => SpriteLook::Mist,
            System::Churn | System::ChurnInside => SpriteLook::Churn,
            System::Steam => SpriteLook::Steam,
            System::Soot => SpriteLook::Soot,
            System::Dust => SpriteLook::Dust,
            System::Splinters => SpriteLook::Splinter,
            System::Rain => SpriteLook::Rain,
            System::Drift => SpriteLook::Grit,
            System::Runnels => SpriteLook::Runnel,
        }
    }

    /// Whether it is one of the copies thrown inside her (`Unglowing`).
    pub fn inside(self) -> bool {
        matches!(
            self,
            System::WaterInside | System::StreamInside | System::ChurnInside | System::MistInside
        )
    }

    /// Its material's colour (sRGB) with its strength as alpha.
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
            System::Dust => DUST_COLOUR,
            System::Splinters => SPLINTER_COLOUR,
            System::Drift => GRIT_COLOUR,
            System::Runnels => RUNNEL_COLOUR,
            System::WaterInside | System::StreamInside => INSIDE_COLOUR.extend(INSIDE_OPACITY),
            System::ChurnInside | System::MistInside => INSIDE_COLOUR.extend(INSIDE_MIST),
        }
    }

    /// Its settings as `GashFx.Make` set Unity's, its own stream seeded from a seed.
    pub fn settings(self, seed: u64) -> Settings {
        let made = match self {
            System::WaterInside => System::Water.settings(seed),
            System::StreamInside => System::Stream.settings(seed),
            System::ChurnInside => System::Churn.settings(seed),
            System::MistInside => System::Mist.settings(seed),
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
                // Thin streaks along their flight, not round drops: a cloud of round drops hung
                // in the air and never read as the sea jetting in (#227).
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
                // Spray mist, not cotton: each wisp swells as it spreads and thins away.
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
                // Wet patches of the spray's picture lying flat on the planks, sliding down the
                // way they run. Never stretched: a stretched grain is drawn as a hard white dart.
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

/// Thinning away over its life, as smoke and steam do (Unity's `Faded`).
fn faded(settings: &mut Settings) {
    settings.colour_over_lifetime = Some(Gradient {
        alpha: vec![(0.0, 0.0), (0.08, 1.0), (0.5, 0.6), (1.0, 0.0)],
    });
}

/// Mist rather than cotton: each wisp fades in fast and thins out over the rest of its life,
/// turning slowly as it goes (Unity's `Misty`; its cool grey and glow are its look's).
fn misty(settings: &mut Settings) {
    settings.colour_over_lifetime = Some(Gradient {
        alpha: vec![(0.0, 0.0), (0.1, 1.0), (0.55, 0.45), (1.0, 0.0)],
    });
    settings.rotation_over_lifetime = Some((-0.4, 0.4));
}

/// A puff that thins away as it ages, drawn as the frames of the puffs' sheet, each fainter than
/// the last (Unity's `Thinned`, with the puffs' material given, as the game always gave it).
fn thinned(settings: &mut Settings) {
    settings.sheet = Some(Sheet {
        across: SMOKE_FRAMES,
        down: SMOKE_FRAMES,
    });
}

/// Carried downwind, as her funnel's smoke is, at so many metres a second a second.
fn drifting(settings: &mut Settings, strength: f32) {
    settings.force_over_lifetime = Some(wind() * strength);
    settings.limit_velocity = Some(Limit {
        limit: Amount::Constant(0.6),
        dampen: 0.08,
    });
}

/// A system of small things in one flat colour, not glowing, thinning away and slowing as they
/// spread (Unity's `Tinted`).
fn tinted(most: usize) -> Settings {
    let mut settings = Settings::new(most, Drawn::Billboard);
    faded(&mut settings);
    settings.limit_velocity = Some(Limit {
        limit: Amount::Constant(0.2),
        dampen: 0.15,
    });
    settings
}

/// A node runnels are held by (a deck's), by the client's own number for it, and where it
/// stands now (its space to the world).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holder {
    pub id: u64,
    pub to_world: Affine3A,
}

/// Steam coming up out of a vent, or off the sea where her funnel went under, for a while.
#[derive(Clone, Copy, Debug)]
struct Plume {
    at: Vec3,
    strength: f32,
    seconds: f32,
    left: f32,
    owed: f32,
    inside: bool,
}

/// The foam lying: each patch, the way it drifts, how thick, and its seconds in all and left.
#[derive(Clone, Copy, Debug)]
struct Laying {
    patch: FoamPatch,
    off: Vec3,
    strength: f32,
    seconds: f32,
    left: f32,
    owed: f32,
    /// Left where something came down on the sea: counted apart, and never churning.
    splash: bool,
    /// A swimmer's wake (a splash too), and how far from the eye it was laid.
    wake: Option<f32>,
}

type SeaAt = Box<dyn Fn(Vec3) -> f32 + Send + Sync>;

pub struct GashFx {
    systems: Vec<ParticleSystem>,
    laying: Vec<Laying>,
    random: Draws,
    /// The height of the drawn sea's face under a point of the world, or none for its mean plane.
    sea_at: Option<SeaAt>,
    /// The wash's puffs owed and not yet thrown, a share of one.
    wash_owed: f32,
    /// Where the eye is as a cue is played, or none.
    eye: Option<Vec3>,
    /// Whether the cue playing is thrown inside her.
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
    /// The planks' up in the runnels' space.
    runnel_lie: Vec3,
    grains: Vec<Grain>,
    grains_too: Vec<Grain>,
    asked: usize,
}

impl GashFx {
    /// Its particle systems, its stream seeded from a seed, riding the sea's face as `sea_at`
    /// has it, or its mean plane.
    pub fn new(seed: u64, sea_at: Option<SeaAt>) -> GashFx {
        GashFx {
            systems: System::ALL
                .iter()
                .map(|system| ParticleSystem::new(system.settings(seed)))
                .collect(),
            laying: Vec::new(),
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

    /// One of its systems.
    pub fn system(&self, which: System) -> &ParticleSystem {
        &self.systems[which as usize]
    }

    /// One of its systems, to change (its tests fill one).
    pub fn system_mut(&mut self, which: System) -> &mut ParticleSystem {
        &mut self.systems[which as usize]
    }

    /// How many grains have been worked out and asked of the systems together: a jet asks no
    /// more than its system has room for (Unity's `Asked`).
    pub fn asked(&self) -> usize {
        self.asked
    }

    /// How many grains are up, of every kind.
    pub fn grains(&self) -> usize {
        self.systems.iter().map(ParticleSystem::count).sum()
    }

    /// How many patches of foam lie on the sea.
    pub fn lying(&self) -> usize {
        self.laying.len()
    }

    /// Whether runnels are streaming.
    pub fn streams(&self) -> bool {
        self.runnel_left > 0.0
    }

    /// Plays a cue on a piece of her drawn at a transform (ship space, the drawing's axes, to
    /// the world), seen from an eye (world) where there is one.
    pub fn play(&mut self, cue: &FxCue, ship: &Affine3A, eye: Option<Vec3>) {
        self.eye = eye;
        self.inside = cue.inside;
        let mut at = world(cue.position, cue.on_sea, ship);
        let mut to = world(cue.end, cue.on_sea, ship);

        // What happens on the sea happens on its face as drawn, on the wave there.
        if cue.on_sea {
            at.y = self.sea(at);
            to.y = self.sea(to);
        }

        let toward = ship
            .transform_vector3(axes::point(cue.toward))
            .normalize_or_zero();
        let strength = cue.strength as f32;
        let rise = cue.rise as f32;
        match cue.what {
            Kind::Strike | Kind::Spurt => {
                let grains = if cue.what == Kind::Strike {
                    SHEET_GRAINS
                } else {
                    SPURT_GRAINS
                };
                self.burst(at, to, toward, strength, rise, grains, 22.0);
            }
            Kind::Spray => {
                // A burst at a point, or a sheet along a line: as many more grains as it is long.
                let sprayed = round_to_int(
                    SPRAY_GRAINS * lerp(0.5, 1.0, strength) * (1.0 + (at.distance(to) / 3.0)),
                );
                self.burst(at, to, toward, strength, rise, sprayed, 22.0);
            }
            Kind::Splash => {
                let grains = round_to_int(SPLASH_GRAINS * lerp(0.5, 1.0, strength));
                self.burst(at, at, Vec3::Y, strength, rise, grains, 30.0);
                if cue.on_sea && !cue.inside {
                    self.ring(at, strength, 1.0);
                }
            }
            Kind::Wash => self.wash(at, to, level(toward), strength),
            Kind::Jet => self.jet(
                at,
                to,
                toward,
                strength,
                rise,
                cue.drop as f32,
                cue.radius as f32,
            ),
            Kind::Boil => self.seethe(at, to, strength),
            Kind::Mist => self.billow(at, to, toward, strength, rise),
            Kind::Froth => {
                let breadth = FROTH_BREADTH * strength;
                self.lay(
                    ((at + to) * 0.5) + (level(toward) * (breadth * 0.5)),
                    level(to - at),
                    Vec2::new(breadth, at.distance(to) + FROTH_REACH),
                    level(toward),
                    cue,
                );
            }
            Kind::Steam => self.plumes.push(Plume {
                at,
                strength,
                seconds: cue.seconds as f32,
                left: cue.seconds as f32,
                owed: 0.0,
                inside: cue.inside,
            }),
            Kind::Dust => self.kicked(System::Dust, at, strength, DUST_PUFF),
            Kind::Splinters => self.kicked(System::Splinters, at, strength, SPLINTER_SIZE),
            Kind::Belch => self.belch(at, strength),
            Kind::Cloud => self.cloud(at, cue.radius as f32),
            Kind::Debris => self.rained(at, cue.radius as f32),
            Kind::Bubbles => {
                let round = 2.0 * cue.radius as f32;
                self.lay(at, axes::BOW, Vec2::splat(round), Vec3::ZERO, cue);
            }
            _ => {}
        }
    }

    /// Nothing going and nothing asked for: a replay sought.
    pub fn clear(&mut self) {
        self.laying.clear();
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

    /// Lets so many seconds of the match go by: its grains fly that long and the foam owed for
    /// it is laid. They go by the match's clock: still while it stands still, faster as a
    /// replay runs faster.
    pub fn advance(&mut self, seconds: f32) {
        if seconds <= 0.0 {
            return;
        }

        for system in &mut self.systems {
            system.advance(seconds);
        }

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

    /// The plunge's spray raining before an eye at a point, looking along a way (world), so
    /// strong (0…1), for so many seconds more.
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

    /// The grit of a deck giving way at a point of the world blowing on past an eye at another,
    /// the way from it to the eye, for DRIFT_SECONDS.
    pub fn drift(&mut self, from: Vec3, eye: Vec3) {
        self.drift_eye = eye;
        self.drift_away = level(eye - from);
        self.drift_left = DRIFT_SECONDS;
    }

    /// Water streaming down a deck from a point of the world so many metres along a way down it
    /// (world, unit, in the deck's plane), whose up is the planks', for so many seconds more —
    /// streaming in the space of what the deck hangs under, given one, so they run on the planks
    /// however she moves as they go.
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

    /// Where the node the runnels are held by stands now (its space to the world).
    pub fn hold_runnels(&mut self, to_world: Affine3A) {
        self.runnel_to_world = to_world;
    }

    /// What to draw now: a sprite a grain, every system in turn, oldest grain first.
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
                out.push(self.sprite(which, settings, particle, colour, lying, held));
            }
        }
    }

    fn sprite(
        &self,
        which: System,
        settings: &Settings,
        particle: &Particle,
        colour: Vec4,
        lying: Option<Vec3>,
        held: bool,
    ) -> Sprite {
        let (at, velocity) = if held {
            (
                self.runnel_to_world.transform_point3(particle.position),
                self.runnel_to_world.transform_vector3(particle.velocity),
            )
        } else {
            (particle.position, particle.velocity)
        };
        let size = particle.size(settings);
        let stretch = match settings.drawn {
            Drawn::Stretch {
                velocity_scale,
                length_scale,
            } => {
                let speed = velocity.length();
                (speed > 0.0).then(|| {
                    velocity * (((size * length_scale) + (speed * velocity_scale)) / speed)
                })
            }
            _ => None,
        };
        Sprite {
            at,
            size,
            rotation: particle.rotation.to_radians(),
            colour,
            fade: particle.colour(settings).w,
            look: which.look(),
            stretch,
            lying,
            frame: particle.frame(settings),
            inside: which.inside(),
        }
    }

    /// The patches of foam lying on the sea now: the gash's and her decks', then the splashes'.
    pub fn foam(&self, out: &mut Vec<FoamPatch>) {
        out.extend(self.laying.iter().filter(|l| !l.splash).map(|l| l.patch));
        out.extend(self.laying.iter().filter(|l| l.splash).map(|l| l.patch));
    }

    /// Something come down on the sea at a world point on its face, so hard (0…1) and so big
    /// (a crate's 1): a splash of its size thrown up there, and a patch of foam left lying.
    pub fn splash(&mut self, at: Vec3, strength: f32, size: f32) {
        self.inside = false;
        let grains = round_to_int(ENTRY_GRAINS * lerp(0.4, 1.0, strength) * size);
        let rise = lerp(ENTRY_RISE_LEAST, ENTRY_RISE_MOST, strength) * lerp(0.6, 1.0, size);
        self.burst(at, at, Vec3::Y, strength, rise, grains, 30.0);
        self.ring(at, strength, size * 0.6);
    }

    /// The grains asked of a system emitted together, each given what it was asked with; a
    /// system full emits fewer, as it would one at a time.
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

    /// A patch of foam laid on the sea for a cue: its middle, the way along it, how big across
    /// and along, and the way it drifts off; none when every patch lies.
    fn lay(&mut self, middle: Vec3, along: Vec3, size: Vec2, off: Vec3, cue: &FxCue) {
        let lying = self.laying.iter().filter(|lay| !lay.splash).count();
        if lying >= PATCHES || cue.seconds <= 0.0 {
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
            strength: cue.strength as f32,
            seconds: cue.seconds as f32,
            left: cue.seconds as f32,
            owed: 0.0,
            splash: false,
            wake: None,
        };
        thin(&mut lay);
        self.laying.push(lay);
    }

    /// The foam left where something came down on the sea, so hard (0…1), so big (a body's
    /// 1): round it, still, thinning away; none when SPLASHES_LYING lie.
    fn ring(&mut self, at: Vec3, strength: f32, size: f32) {
        if self.splashes_lying() >= SPLASHES_LYING {
            match self.furthest_wake() {
                Some(index) => {
                    self.laying.remove(index);
                }
                None => return,
            }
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
            wake: None,
        };
        thin(&mut lay);
        self.laying.push(lay);
    }

    /// A patch of a swimmer's wake laid on the sea (`people_fx::Wake`): still, thinning away,
    /// never churning. It takes a place of SPLASHES_LYING, at most WAKES_LYING of them; with
    /// none left it takes the furthest wake's from the eye if it lies nearer, else none.
    pub fn wake(&mut self, wake: &Wake) {
        if self.wakes_lying() >= WAKES_LYING || self.splashes_lying() >= SPLASHES_LYING {
            let Some(index) = self.furthest_wake() else {
                return;
            };
            if self.laying[index].wake.unwrap_or(0.0) <= wake.distance {
                return;
            }
            self.laying.remove(index);
        }

        let along = level(wake.along);
        let seconds = wake.seconds.max(0.05);
        let mut lay = Laying {
            patch: FoamPatch {
                middle: Vec3::new(wake.at.x, 0.0, wake.at.z),
                along,
                across: along.cross(Vec3::Y).normalize_or(axes::STARBOARD),
                size: wake.size,
                surface: 0.0,
                deep: 0.0,
            },
            off: Vec3::ZERO,
            strength: wake.strength.clamp(0.0, 1.0),
            seconds,
            left: seconds,
            owed: 0.0,
            splash: true,
            wake: Some(wake.distance),
        };
        thin(&mut lay);
        self.laying.push(lay);
    }

    /// How many of the patches lying are swimmers' wakes.
    pub fn wakes_lying(&self) -> usize {
        self.laying.iter().filter(|lay| lay.wake.is_some()).count()
    }

    /// How many of the patches lying were left where something came down, the wakes with them.
    pub fn splashes_lying(&self) -> usize {
        self.laying.iter().filter(|lay| lay.splash).count()
    }

    /// The wake lying furthest from the eye; the first laid of those as far.
    fn furthest_wake(&self) -> Option<usize> {
        let mut furthest: Option<(usize, f32)> = None;
        for (index, lay) in self.laying.iter().enumerate() {
            if let Some(distance) = lay.wake {
                if furthest.is_none_or(|(_, most)| distance > most) {
                    furthest = Some((index, distance));
                }
            }
        }
        furthest.map(|(index, _)| index)
    }

    /// A puff of churned white somewhere over a patch, rising a little and drifting off with it.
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

    /// The white water along a line where the sea crosses a deck, for a step: puffs of churned
    /// white on the sea along it, WASH_RATE a second for each metre at full, drifting up the
    /// deck as the sea climbs it.
    fn wash(&mut self, at: Vec3, to: Vec3, uphill: Vec3, strength: f32) {
        self.wash_owed += at.distance(to) * WASH_RATE * strength / Ticks::RATE as f32;
        while self.wash_owed >= 1.0 {
            self.wash_owed -= 1.0;
            let on = at.lerp(to, self.next());

            // A puff of white water is a thing seen off: none in the eyes' face.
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

    /// The sea jetting in through a stretch of the gash for a beat: a sheet of drops along it,
    /// so thick, thrown level across the room as far as its speed carries it falling so far,
    /// and a veil of spray over where it lands.
    #[allow(clippy::too_many_arguments)]
    fn jet(
        &mut self,
        at: Vec3,
        to: Vec3,
        toward: Vec3,
        strength: f32,
        reach: f32,
        fall: f32,
        thick: f32,
    ) {
        let drop = fall.max(0.1);
        let flight = (2.0 * drop / GRAVITY).sqrt();
        let speed = reach / flight;
        let grains = round_to_int(JET_GRAINS * lerp(0.4, 1.0, strength) * (1.0 + at.distance(to)));
        let into = if self.inside {
            System::StreamInside
        } else {
            System::Stream
        };

        // Only as many grains as its system has room for (#312), drawn from a stream of its own
        // seeded with one draw of the effects': what they draw after it is the same however
        // many of its grains the system takes.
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

    /// The sea boiling up on a room's water along a stretch of the gash, for a beat.
    fn seethe(&mut self, at: Vec3, to: Vec3, strength: f32) {
        let puffs = 1 + round_to_int(3.0 * strength);
        for _ in 0..puffs {
            let on = at.lerp(to, self.next()) + (Vec3::Y * 0.1);
            let velocity = Vec3::Y * (0.1 + (0.2 * self.next()));
            self.churned(on, velocity, WASH_PUFF * 0.5);
        }
    }

    /// A cough of soot out of her funnel's top.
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

    /// Dust and soot billowing up where something heavy comes down.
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

            // The soot shaken out of the funnel and off her decks: what reads in full sun.
            grain.velocity = (outward * (radius * 0.35))
                + (Vec3::Y * (CLOUD_RISE * lerp(0.8, 1.8, self.next())));
            grain.size = SOOT_PUFF * 1.4 * lerp(0.6, 1.1, self.next()) * self.shown(position);
            grain.life = SOOT_LIFE * 0.7 * lerp(0.7, 1.0, self.next());
            self.grains_too.push(grain);
        }

        self.emitted(System::Dust, false);
        self.emitted(System::Soot, true);
    }

    /// Wreckage thrown up where something heavy lands, raining down round it across a circle so
    /// wide: DEBRIS_PIECES splinters flung up and out, falling back.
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

        // The grit drawn GRIT_SPECK across, smaller nearer the eye than GRIT_CLEAR and nothing
        // at half of it: a speck passes the eye, never a blot over it.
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

        // Down the rest of the run within a streak's life, and no further.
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

    /// A puff of steam off a plume.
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

    /// A puff of churned white at a point of the world, so big, moving so.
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

    #[allow(clippy::too_many_arguments)]
    fn burst(
        &mut self,
        at: Vec3,
        to: Vec3,
        toward: Vec3,
        strength: f32,
        rise: f32,
        grains: usize,
        spread: f32,
    ) {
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

        // Its billows' middles slow to a stop a billow short of its top: a climb of so much
        // over MIST_STOPS of its life, slowing evenly.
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

    /// A burst of dust, or of splinters, flung out low over the deck from a point: as hard as a
    /// drop costing so many ticks of stagger.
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

    /// How much of its size a grain at a point is drawn at: SPECK of it near the eye, all of it
    /// past HUSHED and HUSH_EASE.
    fn shown(&self, at: Vec3) -> f32 {
        match self.eye {
            None => 1.0,
            Some(eye) => lerp(SPECK, 1.0, (at.distance(eye) - HUSHED) / HUSH_EASE),
        }
    }

    /// The drawn sea's face under a point of the world.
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

/// A patch as white as it is thick: its strength, thinning as the root of its time left.
fn thin(lay: &mut Laying) {
    let thick = lay.strength * (lay.left / lay.seconds).clamp(0.0, 1.0).sqrt();
    lay.patch.surface = thick;
    lay.patch.deep = thick * 0.8;
}

/// The share of GRIT_SPECK a speck so far from the eye is drawn at, by its own seed.
pub fn speck_share(distance: f32, seed: u32) -> f32 {
    let near = ((distance - (GRIT_CLEAR * 0.5)) / (GRIT_CLEAR * 0.5)).clamp(0.0, 1.0);
    let own = lerp(0.6, 1.0, (seed % 1000) as f32 / 1000.0);
    own * near * near * (3.0 - (2.0 * near))
}

/// A ship point in the world; one on the sea, on the sea's plane under it.
pub fn world(local: sim::vec3::Vec3, on_sea: bool, ship: &Affine3A) -> Vec3 {
    let mut world = ship.transform_point3(axes::point(local));
    if on_sea {
        world.y = 0.0;
    }

    world
}

/// A way laid level, unit; along her bow's way when it has no level part.
pub fn level(way: Vec3) -> Vec3 {
    let level = Vec3::new(way.x, 0.0, way.z);
    if level.length_squared() > 1e-6 {
        level.normalize()
    } else {
        axes::BOW
    }
}

/// A way within so many degrees of another, unit, drawn from a stream: turned off it by up to
/// that much, then round it by any amount.
pub fn spread(way: Vec3, degrees: f32, draws: &mut Draws) -> Vec3 {
    let around = draws.share() * 360.0;
    let off = draws.share() * degrees;
    let side = way.cross(axes::STARBOARD);
    let side = if side.length_squared() > 1e-4 {
        side.normalize()
    } else {
        axes::BOW
    };
    let axis = way.normalize_or(axes::BOW);
    let turn = Quat::from_axis_angle(axis, around.to_radians())
        * Quat::from_axis_angle(side, off.to_radians());
    (turn * way).normalize_or_zero()
}

/// Unity's `Mathf.Lerp`: the share clamped.
fn lerp(from: f32, to: f32, share: f32) -> f32 {
    from + ((to - from) * share.clamp(0.0, 1.0))
}

/// Unity's `Mathf.RoundToInt`: halves to even; never below none.
fn round_to_int(value: f32) -> usize {
    value.round_ties_even().max(0.0) as usize
}
