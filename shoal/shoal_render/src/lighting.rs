//! The sky is a physically based atmosphere (ADR 0035): sun, sky and SH from the same air.

use glam::Vec3;

use crate::atmosphere::Atmosphere;

/// Outside the atmosphere, lux (HDRP's, and Unity's `SUN_LUX`); ~100 000 reach the sea (ADR 0002).
pub const SUN_LUX: f32 = 120_000.0;

/// The sea's diffuse albedo under the horizon (its mirror of the sky is the ocean's own).
pub const SEA_ALBEDO: f32 = 0.08;

#[derive(Clone, Debug)]
pub struct Lighting {
    /// Towards the sun (normalised on use).
    pub sun_dir: Vec3,
    /// At the sea, lux (linear RGB): `sun_lux` through `Atmosphere::sun_light` (ADR 0002).
    pub sun_color: Vec3,
    /// Outside the atmosphere, lux.
    pub sun_lux: f32,
    pub sun_angular_radius: f32,
    /// Aerosols as a share of `atmosphere::HAZE_EARTH`'s (Hillaire's Earth).
    pub haze: f32,
    pub sky_intensity: f32,
    /// How much of the sky reaches `LAYER_INSIDE` (Unity: EyeReflection.Sky).
    pub inside_sky: f32,
    pub ground_albedo: f32,
    /// Extinction per metre at `fog_base_height`, falling by e every 1/`fog_height_falloff` m.
    pub fog_density: f32,
    pub fog_height_falloff: f32,
    pub fog_base_height: f32,
    pub fog_max_opacity: f32,
    /// 0 clear, 1 overcast: volumes in the sky (ADR 0078), a flat layer in mirrors and panes.
    pub cloud_cover: f32,
    /// Optical thickness of the thickest clouds.
    pub cloud_thickness: f32,
    /// Metres over the sea.
    pub cloud_height: f32,
    /// m/s, moving with the match clock.
    pub cloud_wind: f32,
    /// Its phase is where the sun stands.
    pub moon_dir: Vec3,
    /// Lux when full; none by default: the night she sank on had no moon.
    pub moon_lux: f32,
    pub stars: f32,
    /// 0 as an eye sees them, 1 as a film does: fine, white, the faint ones up (ADR 0368).
    pub stars_filmed: f32,
    /// A lit ship's lights as one line to `glow_to`, lighting fog, sea and clouds (ADR 0042).
    pub glow_from: Vec3,
    pub glow_to: Vec3,
    /// Lumens (linear rgb); black by default, costing nothing.
    pub glow: Vec3,
    /// Metres: never lit as nearer than this.
    pub glow_radius: f32,
    /// The Purkinje shift, 0 to 1: toward blue and grey where the frame is dim (ADR 0042).
    pub purkinje: f32,
    /// ADR 0096: a room seen from the sunlit deck, the day seen from a room.
    pub local_exposure: Option<crate::LocalExposure>,
    /// With an automatic exposure only; none by default.
    pub white_balance: Option<crate::WhiteBalance>,
    pub bloom_strength: f32,
    pub vignette: f32,
    /// A film's, in the sun's place on all but the sky (ADR 0368).
    pub key: Option<Key>,
    /// A film's, from all round over the sky's own: lux, linear RGB. None of it reaches a room.
    pub fill: Vec3,
    /// Of a film's lamps, the share that comes back from all about them; a room's probe has its own.
    pub bounce: f32,
    pub soft: Option<Soft>,
    pub aurora: Option<Aurora>,
}

/// A film's wide screen beside the eye: it lights people alone, in a room as out of doors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soft {
    /// To its middle.
    pub toward: Vec3,
    /// Lux on what faces it, linear RGB.
    pub color: Vec3,
    /// The share of it on what faces straight away from it.
    pub round: f32,
    /// Cd/m² of the screen itself, small in the wet of an eye.
    pub seen: f32,
}

/// The northern lights, low over the horizon: the sky and the sea's mirror show them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aurora {
    /// To the middle of their arc; how high it stands is their own.
    pub toward: Vec3,
    /// Times a fair night's.
    pub light: f32,
}

/// A light from one way over everything, casting the sun's shadows; the sky shows none of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub toward: Vec3,
    /// Lux, linear RGB.
    pub color: Vec3,
    /// Radians: how soft its shadows are.
    pub angular_radius: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Self::from_sun_elevation(35.0, 140.0)
    }
}

impl Lighting {
    /// A clear day; azimuth round from +X.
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
            stars_filmed: 0.0,
            glow_from: Vec3::ZERO,
            glow_to: Vec3::ZERO,
            glow: Vec3::ZERO,
            glow_radius: 1.0,
            purkinje: 0.0,
            local_exposure: None,
            white_balance: None,
            inside_sky: 0.0003,
            bloom_strength: 0.06,
            vignette: 0.25,
            key: None,
            fill: Vec3::ZERO,
            bounce: 0.0,
            soft: None,
            aurora: None,
        }
    }

    /// What lights her from one way: the film's key, else the sun as it reaches the sea.
    pub(crate) fn falling(&self) -> Key {
        self.key.unwrap_or(Key {
            toward: self.sun_dir,
            color: self.sun_color,
            angular_radius: self.sun_angular_radius,
        })
    }

    pub fn air(&self) -> Atmosphere {
        Atmosphere::EARTH.with_haze(self.haze)
    }

    /// `sun_color` again, for a light whose sun or air changed after it was made.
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
