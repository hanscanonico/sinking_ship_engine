//! What every grain is drawn as (`gash_fx`, `people_fx`, `seat_charge`, `brawl_marks`): a
//! `Sprite`, Unity's HDRP/Lit transparent card, alpha-blended, lit by sky, sun and lamps, casting
//! no shadow, unsorted (draw back to front); and a `FoamPatch` of the sea's own foam.

use crate::axes;
use crate::maths::Draws;
use crate::particles::{Drawn, Particle, Settings};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec4};

/// What `SpriteLook::Scuff`'s picture is known by: not a file, it is baked at load.
pub(crate) const SCUFF_PICTURE: &str = "baked:brawl_marks";

/// How white each look glows on the screen whatever the exposure (SceneAuthoring's SprayGlow
/// and DropGlow): mist a share of the spray's, a breath's vapour hardly at all, lit as it is.
pub(crate) const DROP_GLOW: f32 = 0.55;
pub(crate) const SPRAY_GLOW: f32 = 0.22;
pub(crate) const MIST_GLOW: f32 = 0.3;
pub(crate) const BREATH_GLOW: f32 = 0.02;

/// Soot's own colour (sRGB), and how much of it soot gives off whatever the light, as spray
/// glows white (#276).
pub const SOOT_COLOUR: Vec3 = Vec3::new(0.3, 0.27, 0.23);
pub const SOOT_GLOW: f32 = 0.5;

/// The wind the smoke and spray drift in, in the sim's axes, as an acceleration (Unity's
/// `StructureView.SmokeWind`, taken unit).
pub(crate) const SMOKE_WIND: Vec3 = Vec3::new(-0.45, 0.1, 0.12);

/// The tiles along a side of the puffs' sheet (Unity's `StructureView.SmokeFrames`).
pub(crate) const SMOKE_FRAMES: u32 = 4;

/// The wind, unit.
pub fn wind() -> Vec3 {
    SMOKE_WIND.normalize()
}

/// How a sprite is drawn: which picture and how it shines.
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
    /// Its picture, under `assets/`; the smoke's trail is a 4×4 sheet read across then down.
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

    /// How it glows on the screen whatever the exposure, linear, as a share of white, added
    /// before pre-exposure is undone; none inside her (her lamps light it, nothing else).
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

/// A grain as the renderer draws it: a card `size` metres across at `at`, turned to the eye and
/// by `rotation` about the line of sight, or stretched along `stretch`, or lying flat on the
/// plane of `lying`. Its coverage is the texture's alpha times `colour.w`, times `fade` if taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// World.
    pub at: Vec3,
    /// Metres across.
    pub size: f32,
    /// Radians about the line of sight (or the normal it lies on).
    pub rotation: f32,
    /// The system's material colour, linear, straight alpha (HDRP's lit material took no
    /// colour from a particle).
    pub colour: Vec4,
    /// What its colour-over-lifetime module asks of its alpha now (not in `colour`): Unity's
    /// material ignored it, so the look it was tuned to is `colour` alone.
    pub fade: f32,
    pub look: SpriteLook,
    /// World: drawn `size` wide along this, its whole length, centred on `at`, turned about it
    /// to face the eye.
    pub stretch: Option<Vec3>,
    /// World, unit: drawn as a square lying flat in the plane of this normal.
    pub lying: Option<Vec3>,
    /// The tile of its look's sheet.
    pub frame: Option<u32>,
    /// Thrown inside her: given no glow.
    pub inside: bool,
}

impl Sprite {
    /// A grain of a system as drawn in a look: in the world, or in the space of what holds it
    /// (`held`, to the world); stretched along its flight where its system says so.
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

/// A patch of foam lying on the sea (Unity's `WaterDecal`, a copy of her wash with no
/// amplitude): its middle on the sea's mean plane (world, y 0), riding its waves, its way along
/// and across (world, unit, level), and how strong its surface and deep foam are, 0…1.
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
