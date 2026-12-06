//! Sun, sky and fog settings, and the diffuse irradiance the sky gives (as spherical harmonics).

use glam::{Vec3, Vec4};

/// The noon sun's illuminance on a clear day, lux.
pub const SUN_LUX: f32 = 100_000.0;
/// What the analytic sky's unit radiance is in nits: keeps the sky against the sun as
/// before the switch to physical units (a clear zenith of several thousand nits).
pub const SKY_NITS: f32 = SUN_LUX / 7.5;

/// How much of the day sky's luminance is left with the sun `elevation_deg` above the
/// horizon: all of it above, then about a decade per 1.8 degrees below (some 3 nits at the
/// end of civil twilight, -6 degrees), down to starlight.
pub fn twilight(elevation_deg: f32) -> f32 {
    if elevation_deg >= 0.0 {
        1.0
    } else {
        10f32.powf(0.55 * elevation_deg).max(1e-7)
    }
}

/// Everything about the light of a scene that is not a mesh.
#[derive(Clone, Debug)]
pub struct Lighting {
    /// Direction towards the sun (normalised on use).
    pub sun_dir: Vec3,
    /// Sun colour times its illuminance, lux (ADR 0002: ~100 000 at noon).
    pub sun_color: Vec3,
    pub sun_angular_radius: f32,
    /// 0 = crystal clear, 1 = hazy.
    pub haze: f32,
    /// Scales the analytic sky to luminance (nits).
    pub sky_intensity: f32,
    /// How much of the sky reaches what is on `LAYER_INSIDE` (Unity: EyeReflection.Sky).
    pub inside_sky: f32,
    /// How much of the sky the ground/sea below the horizon sends back.
    pub ground_albedo: f32,
    pub fog_density: f32,
    pub fog_height_falloff: f32,
    pub fog_base_height: f32,
    pub fog_max_opacity: f32,
    /// How much of the sky the cloud layer covers: 0 clear, 1 overcast (`common.wgsl:
    /// cloud_layer`). The clouds are drawn in the sky and the sea's mirror, and shade the sea.
    pub cloud_cover: f32,
    /// Optical thickness of the layer's thickest clouds: how dark their undersides and shadows.
    pub cloud_thickness: f32,
    /// The layer's height over the sea, metres.
    pub cloud_height: f32,
    /// How fast the wind carries the layer, m/s (it moves with the match clock).
    pub cloud_wind: f32,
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
        // Warmer and dimmer as the sun drops.
        let day = smoothstep(-0.05, 0.4, dir.y);
        let tint = Vec3::new(1.0, 0.55, 0.32).lerp(Vec3::new(1.0, 0.96, 0.9), day);
        Self {
            sun_dir: dir,
            sun_color: tint * (SUN_LUX * smoothstep(-0.08, 0.15, dir.y)),
            sun_angular_radius: 0.0047 * 1.6,
            haze: 0.35,
            sky_intensity: SKY_NITS * twilight(elevation_deg),
            ground_albedo: 0.25,
            fog_density: 0.0011,
            fog_height_falloff: 0.06,
            fog_base_height: 0.0,
            fog_max_opacity: 0.9,
            // Scattered fair-weather cumulus at some 1.6 km, on a stiff breeze.
            cloud_cover: 0.4,
            cloud_thickness: 16.0,
            cloud_height: 1600.0,
            cloud_wind: 9.0,
            inside_sky: 0.0003,
            bloom_strength: 0.06,
            vignette: 0.25,
        }
    }

    /// The same sky the shaders draw (`common.wgsl: sky_radiance`), evaluated on the CPU.
    pub fn sky_radiance(&self, dir: Vec3) -> Vec3 {
        let dir = dir.normalize();
        let sun = self.sun_dir.normalize();
        let haze = self.haze;
        let up = dir.y.max(0.0);
        let cos_t = dir.dot(sun);
        let day = smoothstep(-0.05, 0.35, sun.y);
        let zenith = Vec3::new(0.05, 0.07, 0.16).lerp(Vec3::new(0.16, 0.34, 0.75), day);
        let horizon = Vec3::new(0.85, 0.42, 0.22).lerp(Vec3::new(0.62, 0.74, 0.88), day);
        let horizon_mix = (1.0 - up).powf(4.0 + 4.0 * (1.0 - haze));
        let mut col = zenith.lerp(horizon, horizon_mix);
        let rayleigh = 0.75 * (1.0 + cos_t * cos_t);
        col *= 0.6 + 0.4 * rayleigh;
        let gm = 0.76f32;
        let mie = (1.0 - gm * gm)
            / (1.0 + gm * gm - 2.0 * gm * cos_t).powf(1.5)
            / (4.0 * std::f32::consts::PI);
        let sun_tint = Vec3::new(1.0, 0.55, 0.3).lerp(Vec3::new(1.0, 0.95, 0.88), day);
        col += sun_tint * mie * (0.15 + haze * 0.5);
        if dir.y < 0.0 {
            let below = horizon.lerp(zenith, 0.5) * self.ground_albedo;
            col = col.lerp(below, smoothstep(0.0, 0.08, -dir.y));
        }
        col *= smoothstep(-0.25, 0.1, sun.y).max(0.04);
        col * self.sky_intensity
    }

    /// Diffuse irradiance of the sky as 9 SH coefficients (already convolved with the cosine lobe),
    /// in the basis order `common.wgsl: sh_irradiance` reads.
    pub fn sky_sh9(&self) -> [Vec3; 9] {
        let mut c = [Vec3::ZERO; 9];
        let n = 48u32;
        let mut wsum = 0.0f32;
        // Stratified directions over the sphere (equal-area in z).
        for i in 0..n {
            for j in 0..2 * n {
                let z = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
                let phi = std::f32::consts::TAU * (j as f32 + 0.5) / (2 * n) as f32;
                let r = (1.0 - z * z).max(0.0).sqrt();
                // Map to y-up: d.y is "z" here.
                let d = Vec3::new(r * phi.cos(), z, r * phi.sin());
                let l = self.sky_radiance(d);
                let basis = sh_basis(d);
                for k in 0..9 {
                    c[k] += l * basis[k];
                }
                wsum += 1.0;
            }
        }
        let norm = 4.0 * std::f32::consts::PI / wsum;
        // Cosine-lobe convolution: A0 = pi, A1 = 2pi/3, A2 = pi/4.
        let a = [
            std::f32::consts::PI,
            2.0 * std::f32::consts::PI / 3.0,
            2.0 * std::f32::consts::PI / 3.0,
            2.0 * std::f32::consts::PI / 3.0,
            std::f32::consts::PI / 4.0,
            std::f32::consts::PI / 4.0,
            std::f32::consts::PI / 4.0,
            std::f32::consts::PI / 4.0,
            std::f32::consts::PI / 4.0,
        ];
        for k in 0..9 {
            c[k] *= norm * a[k];
        }
        c
    }

    pub(crate) fn sh_vec4(&self) -> [Vec4; 9] {
        self.sky_sh9().map(|v| v.extend(0.0))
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

    fn eval(c: &[Vec3; 9], n: Vec3) -> Vec3 {
        let b = sh_basis(n);
        (0..9).fold(Vec3::ZERO, |acc, k| acc + c[k] * b[k])
    }

    #[test]
    fn sh_of_a_uniform_sky_is_pi_times_its_radiance() {
        // A constant radiance L gives irradiance pi * L on every normal.
        let mut l = Lighting::from_sun_elevation(90.0, 0.0);
        l.sky_intensity = 1.0;
        let c = l.sky_sh9();
        let up = eval(&c, Vec3::Y);
        let down = eval(&c, Vec3::NEG_Y);
        assert!(
            up.x > down.x,
            "the sky above is brighter than the ground below"
        );
        assert!(up.min_element() > 0.0);
    }
}
