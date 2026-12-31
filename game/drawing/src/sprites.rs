//! What every grain is drawn as: Unity's HDRP/Lit transparent card, unsorted, and sea foam.

use crate::axes;
use crate::maths::Draws;
use crate::particles::{Drawn, Particle, Settings};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec4};

/// Not a file: baked at load (`brawl_marks::picture`).
pub(crate) const SCUFF_PICTURE: &str = "baked:brawl_marks";
/// Baked too (`wet_bodies::sole`).
const PRINT_PICTURES: [&str; 2] = ["baked:left_sole", "baked:right_sole"];

/// Glow on the screen whatever the exposure (SceneAuthoring's SprayGlow and DropGlow).
pub(crate) const DROP_GLOW: f32 = 0.55;
pub(crate) const SPRAY_GLOW: f32 = 0.22;
pub(crate) const MIST_GLOW: f32 = 0.3;
pub(crate) const BREATH_GLOW: f32 = 0.02;

/// sRGB.
pub const SOOT_COLOUR: Vec3 = Vec3::new(0.3, 0.27, 0.23);
pub const SOOT_GLOW: f32 = 0.5;

/// Baked too (`plumes::picture`), `plumes::BILLOWS` to a side.
pub(crate) const SMOKE_PICTURE: &str = "baked:billows";
/// Baked as well (`splash_picture`).
pub(crate) const SPLASH_PICTURE: &str = "baked:splash";
const FROTH_PICTURE: &str = "baked:froth";
const GLOW_PICTURE: &str = "baked:glow";
/// Pixels along a side of `glow_picture`.
pub const GLOW_SIZE: usize = 64;

/// An acceleration, sim axes (Unity's `StructureView.SmokeWind`, taken unit).
pub(crate) const SMOKE_WIND: Vec3 = Vec3::new(-0.45, 0.1, 0.12);

/// Tiles along a side of the puffs' sheet (Unity's `StructureView.SmokeFrames`).
pub(crate) const SMOKE_FRAMES: u32 = 4;

pub fn wind() -> Vec3 {
    SMOKE_WIND.normalize()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpriteLook {
    Water,
    Stream,
    Rain,
    Mist,
    Churn,
    Steam,
    Soot,
    /// A funnel's, lit by the day alone.
    Smoke,
    Dust,
    Splinter,
    Grit,
    Runnel,
    Breath,
    /// Glows in its own colour (the client's, from the grain's colour).
    Spark,
    Scuff,
    PrintLeft,
    PrintRight,
    /// A sheet of thrown water, torn apart over its life.
    Splash,
    /// A white lump of broken water.
    Froth,
    /// Light itself, its colour as bright as it is told, softly to nothing at its edge.
    Glow,
    /// Water thrown as a ship throws it: a grainy white clot that opens into mist.
    Clot,
    /// The sea thrown up her side near the eye: a sheet that tears into threads and drops.
    Burst,
}

/// Throws in a clot's picture or a burst's, the ages of each, and frames along its sides.
const CLOT_THROWS: u32 = 4;
const CLOT_AGES: u32 = 16;
const CLOT_SHEET: u32 = 8;

/// The frame of one of a clot's throws, `share` of its life gone.
pub fn clot_frame(throw: usize, share: f32) -> u32 {
    let age = (share.clamp(0.0, 1.0) * CLOT_AGES as f32) as u32;
    throw as u32 % CLOT_THROWS * CLOT_AGES + age.min(CLOT_AGES - 1)
}

impl SpriteLook {
    /// Under `assets/`; the smoke's trail is a 4×4 sheet read across then down.
    pub fn texture(self) -> &'static str {
        match self {
            SpriteLook::Water
            | SpriteLook::Stream
            | SpriteLook::Rain
            | SpriteLook::Splinter
            | SpriteLook::Spark => "textures/drop/base_color.png",
            SpriteLook::Scuff => SCUFF_PICTURE,
            SpriteLook::Smoke => SMOKE_PICTURE,
            SpriteLook::PrintLeft => PRINT_PICTURES[0],
            SpriteLook::PrintRight => PRINT_PICTURES[1],
            SpriteLook::Splash => SPLASH_PICTURE,
            SpriteLook::Froth => FROTH_PICTURE,
            SpriteLook::Glow => GLOW_PICTURE,
            SpriteLook::Clot => "textures/spray/clots.png",
            SpriteLook::Burst => "textures/spray/sheets.png",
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

    pub fn sheet(self) -> Option<(u32, u32)> {
        match self {
            SpriteLook::Smoke => Some((crate::billows::BILLOWS, crate::billows::BILLOWS)),
            SpriteLook::Mist
            | SpriteLook::Churn
            | SpriteLook::Steam
            | SpriteLook::Soot
            | SpriteLook::Breath => Some((SMOKE_FRAMES, SMOKE_FRAMES)),
            SpriteLook::Splash => {
                Some((crate::splash_picture::FRAMES, crate::splash_picture::FRAMES))
            }
            SpriteLook::Froth => Some((crate::froth_picture::FRAMES, crate::froth_picture::FRAMES)),
            SpriteLook::Clot | SpriteLook::Burst => Some((CLOT_SHEET, CLOT_SHEET)),
            _ => None,
        }
    }

    /// What `GashFx` throws of the sea and of what pours into her.
    pub fn is_water(self) -> bool {
        matches!(
            self,
            SpriteLook::Water
                | SpriteLook::Stream
                | SpriteLook::Rain
                | SpriteLook::Mist
                | SpriteLook::Churn
        )
    }

    /// Linear share of white, added before pre-exposure is undone; none inside her.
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
            SpriteLook::Smoke
            | SpriteLook::Dust
            | SpriteLook::Splinter
            | SpriteLook::Grit
            | SpriteLook::Runnel
            | SpriteLook::Spark
            | SpriteLook::Scuff
            | SpriteLook::PrintLeft
            | SpriteLook::PrintRight
            | SpriteLook::Splash
            | SpriteLook::Froth
            | SpriteLook::Glow
            | SpriteLook::Clot
            | SpriteLook::Burst => Vec3::ZERO,
        }
    }
}

/// White, its cover falling from its middle to nothing at its edge.
pub fn glow_picture() -> Vec<[u8; 4]> {
    let across = |at: usize| (at as f32 + 0.5) / GLOW_SIZE as f32 * 2.0 - 1.0;
    let pixel = |at: usize| {
        let from = Vec2::new(across(at % GLOW_SIZE), across(at / GLOW_SIZE));
        let covers = (1.0 - from.length_squared()).max(0.0).powi(3);
        [255, 255, 255, (covers * 255.0).round() as u8]
    };
    (0..GLOW_SIZE * GLOW_SIZE).map(pixel).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub at: Vec3,
    /// Metres.
    pub size: f32,
    /// Radians about the line of sight (or the normal it lies on).
    pub rotation: f32,
    /// Linear, straight alpha (HDRP's lit material took no colour from a particle).
    pub colour: Vec4,
    /// Colour-over-lifetime alpha; Unity's material ignored it, so the look is `colour` alone.
    pub fade: f32,
    pub look: SpriteLook,
    /// Drawn `size` wide along this whole vector, centred on `at`, turned to face the eye.
    pub stretch: Option<Vec3>,
    /// Unit normal of the plane it lies flat in.
    pub lying: Option<Vec3>,
    pub frame: Option<u32>,
    pub inside: bool,
}

impl Sprite {
    /// `held` takes its system's space to the world.
    pub fn of(
        particle: &Particle,
        settings: &Settings,
        held: Option<&Affine3A>,
        lying: Option<Vec3>,
        colour: Vec4,
        look: SpriteLook,
        inside: bool,
    ) -> Sprite {
        let (at, velocity) = match held {
            Some(to_world) => (
                to_world.transform_point3(particle.position),
                to_world.transform_vector3(particle.velocity),
            ),
            None => (particle.position, particle.velocity),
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
            look,
            stretch,
            lying,
            frame: particle.frame(settings),
            inside,
        }
    }
}

/// Unity's `WaterDecal`, a copy of her wash with no amplitude; strengths 0…1.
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

/// Turned off `way` by up to `degrees`, then round it by any amount.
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
