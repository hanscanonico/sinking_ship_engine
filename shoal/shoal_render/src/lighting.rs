//! Sun, sky and fog settings. The sky is a physically based atmosphere (ADR 0035,
//! `atmosphere.rs`): the sun's light at the sea and the sky's radiance and SH irradiance are all
//! worked out from the same air.

use glam::Vec3;

use crate::atmosphere::Atmosphere;

/// The sun's illuminance outside the atmosphere, lux: HDRP's convention with its physically
/// based sky, and the Unity version's sun (`drawing::dusk::SUN_LUX`). Through a clear sky at
/// 38 degrees some 100 000 lux of it reach the sea (ADR 0002).
pub const SUN_LUX: f32 = 120_000.0;

/// The full moon's illuminance at the sea, lux, for `Lighting::moon_lux`.
pub const FULL_MOON_LUX: f32 = 0.25;

/// How much of the light falling on it the sea under the horizon sends back diffusely (its
/// mirror of the sky is the ocean's own): about the open sea's.
pub const SEA_ALBEDO: f32 = 0.08;

/// Everything about the light of a scene that is not a mesh.
#[derive(Clone, Debug)]
pub struct Lighting {
    /// Direction towards the sun (normalised on use).
    pub sun_dir: Vec3,
    /// The sun's light at the sea, lux (linear RGB): `sun_lux` through the atmosphere
    /// (`Atmosphere::sun_light`), ~100 000 at a clear afternoon's 38 degrees (ADR 0002).
    pub sun_color: Vec3,
    /// The sun's illuminance outside the atmosphere, lux.
    pub sun_lux: f32,
    pub sun_angular_radius: f32,
    /// How hazy the air: its aerosols as a share of `atmosphere::HAZE_EARTH`'s (Hillaire's Earth).
    pub haze: f32,
    /// Scales the sky's radiance (1: as the atmosphere gives it).
    pub sky_intensity: f32,
    /// How much of the sky reaches what is on `LAYER_INSIDE` (Unity: EyeReflection.Sky).
    pub inside_sky: f32,
    /// How much of the light falling on it the ground/sea below the horizon sends back.
    pub ground_albedo: f32,
    /// The height fog over the sea, the volumetric fog's medium (ADR 0035): its extinction per
    /// metre at `fog_base_height`, falling off by e every 1/`fog_height_falloff` metres above it,
    /// and the most of what is behind it it may hide.
    pub fog_density: f32,
    pub fog_height_falloff: f32,
    pub fog_base_height: f32,
    pub fog_max_opacity: f32,
    /// How much of the sky the clouds cover: 0 clear, 1 overcast. Stood up and walked through
    /// in the sky (`common.wgsl: cloud_volume`, ADR 0078), a flat layer in the sea's mirror and
    /// her panes (`cloud_layer`); they shade the sea.
    pub cloud_cover: f32,
    /// Optical thickness of the layer's thickest clouds: how dark their undersides and shadows.
    pub cloud_thickness: f32,
    /// The height of their bases over the sea, metres.
    pub cloud_height: f32,
    /// How fast the wind carries the layer, m/s (it moves with the match clock).
    pub cloud_wind: f32,
    /// Direction towards the moon, and its light when full (lux, FULL_MOON_LUX); its phase is
    /// where the sun stands. No light by default: the night she sank on had no moon.
    pub moon_dir: Vec3,
    pub moon_lux: f32,
    /// How bright the stars and the Milky Way are (1: as they are); they come out as the sun
    /// goes down.
    pub stars: f32,
    /// A long glow over the sea: a lit ship's lights as one line from `glow_from` to `glow_to`,
    /// `glow` lumens (linear rgb) all round, never nearer than `glow_radius` m, lighting fog, sea
    /// and clouds (ADR 0042). Black by default, costing nothing.
    pub glow_from: Vec3,
    pub glow_to: Vec3,
    pub glow: Vec3,
    pub glow_radius: f32,
    /// How far the eye's rods take over in the dark, 0 none to 1 fully: the Purkinje shift,
    /// toward blue and grey where the frame is dim (ADR 0042). None by default.
    pub purkinje: f32,
    /// Regions far off middle grey exposed part of the way back (ADR 0096): a room seen from
    /// the sunlit deck, the day seen from a room. None by default, costing nothing.
    pub local_exposure: Option<crate::LocalExposure>,
    pub bloom_strength: f32,
    pub vignette: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Self::from_sun_elevation(35.0, 140.0)
    }
}

impl Lighting {
    /// A clear day with the sun at `elevation_deg` above the horizon and `azimuth_deg` round from +X.
    pub fn from_sun_elevation(elevation_deg: f32, azimuth_deg: f32) -> Self {
        let (e, a) = (elevation_deg.to_radians(), azimuth_deg.to_radians());
        let dir = Vec3::new(e.cos() * a.cos(), e.sin(), e.cos() * a.sin());
        let haze = crate::atmosphere::HAZE_EARTH;
        let sun_angular_radius = 0.0047 * 1.6;
        Self {
            sun_dir: dir,
            sun_color: Atmosphere::EARTH.with_haze(haze).sun_light(
                SUN_LUX,
                e,
                0.0,
                sun_angular_radius,
            ),
            sun_lux: SUN_LUX,
            sun_angular_radius,
            haze,
            sky_intensity: 1.0,
            ground_albedo: SEA_ALBEDO,
            fog_density: 0.0011,
            fog_height_falloff: 0.06,
            fog_base_height: 0.0,
            fog_max_opacity: 0.9,
            // Scattered fair-weather cumulus at some 1.6 km, on a stiff breeze.
            cloud_cover: 0.4,
            cloud_thickness: 16.0,
            cloud_height: 1600.0,
            cloud_wind: 9.0,
            // Low over her starboard quarter, and dark.
            moon_dir: Vec3::new(-0.6, 0.25, 0.75),
            moon_lux: 0.0,
            stars: 1.0,
            glow_from: Vec3::ZERO,
            glow_to: Vec3::ZERO,
            glow: Vec3::ZERO,
            glow_radius: 1.0,
            purkinje: 0.0,
            local_exposure: None,
            inside_sky: 0.0003,
            bloom_strength: 0.06,
            vignette: 0.25,
        }
    }

    /// The air the sky is worked out from: Hillaire's Earth with its aerosols scaled by `haze`.
    pub fn air(&self) -> Atmosphere {
        Atmosphere::EARTH.with_haze(self.haze)
    }

    /// The sun's light at the sea for `sun_dir` and `sun_lux` through `air()`: what
    /// `from_sun_elevation` sets `sun_color` to, for a light whose sun or air is changed after.
    pub fn sun_at_sea(&self) -> Vec3 {
        let elevation = self.sun_dir.normalize_or(Vec3::Y).y.clamp(-1.0, 1.0).asin();
        self.air()
            .sun_light(self.sun_lux, elevation, 0.0, self.sun_angular_radius)
    }
}

/// Real SH basis, bands 0..2, in the order the shader evaluates.
pub fn sh_basis(n: Vec3) -> [f32; 9] {
    [
        0.282095,
        0.488603 * n.y,
        0.488603 * n.z,
        0.488603 * n.x,
        1.092548 * n.x * n.y,
        1.092548 * n.y * n.z,
        0.315392 * (3.0 * n.z * n.z - 1.0),
        1.092548 * n.x * n.z,
        0.546274 * (n.x * n.x - n.y * n.y),
    ]
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_warms_and_dims_as_it_goes_down() {
        let noon = Lighting::from_sun_elevation(38.0, 0.0);
        let low = Lighting::from_sun_elevation(4.0, 0.0);
        let set = Lighting::from_sun_elevation(-1.5, 0.0);
        // Facing the sun: about 108 klx at 38 degrees, a third of it at 4 (airmass 12).
        assert!(
            noon.sun_color.length() > 2.0 * low.sun_color.length(),
            "{} {}",
            noon.sun_color,
            low.sun_color
        );
        assert!(low.sun_color.z < low.sun_color.x * 0.3, "{}", low.sun_color);
        assert_eq!(set.sun_color, Vec3::ZERO);
        assert!((noon.sun_at_sea() - noon.sun_color).length() < 1.0);
    }

    #[test]
    fn sh_basis_is_the_real_basis_in_the_shaders_order() {
        let up = sh_basis(Vec3::Y);
        assert!((up[0] - 0.282095).abs() < 1e-6);
        assert!((up[1] - 0.488603).abs() < 1e-6, "band 1 starts with y");
        assert_eq!(up[2], 0.0);
        assert_eq!(up[3], 0.0);
    }
}
