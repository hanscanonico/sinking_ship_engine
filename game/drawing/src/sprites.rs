//! What every grain is drawn as: Unity's HDRP/Lit transparent card, unsorted, and sea foam.

use crate::axes;
use crate::maths::Draws;
use crate::particles::{Drawn, Particle, Settings};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec4};

/// Not a file: baked at load (`brawl_marks::picture`).
pub(crate) const SCUFF_PICTURE: &str = "baked:brawl_marks";

/// Glow on the screen whatever the exposure (SceneAuthoring's SprayGlow and DropGlow).
pub(crate) const DROP_GLOW: f32 = 0.55;
pub(crate) const SPRAY_GLOW: f32 = 0.22;
pub(crate) const MIST_GLOW: f32 = 0.3;
pub(crate) const BREATH_GLOW: f32 = 0.02;

/// sRGB.
pub const SOOT_COLOUR: Vec3 = Vec3::new(0.3, 0.27, 0.23);
pub const SOOT_GLOW: f32 = 0.5;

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
    Dust,
    Splinter,
    Grit,
    Runnel,
    Breath,
    /// Glows in its own colour (the client's, from the grain's colour).
    Spark,
    Scuff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// Premultiplied in the shader.
    Alpha,
    Additive,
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

    pub fn lit(self) -> bool {
        true
    }

    /// HDRP/Lit has no soft particles.
    pub fn soft(self) -> bool {
        false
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
            SpriteLook::Dust
            | SpriteLook::Splinter
            | SpriteLook::Grit
            | SpriteLook::Runnel
            | SpriteLook::Spark
            | SpriteLook::Scuff => Vec3::ZERO,
        }
    }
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
