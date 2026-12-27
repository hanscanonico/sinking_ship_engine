//! The air her sun shines through (ADR 0035): Hillaire's Earth, and what of the light it lets by.

use glam::Vec3;

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Hillaire's Earth by default (his paper's table 1); scattering and absorption per km.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    pub ground_radius_km: f32,
    pub top_radius_km: f32,
    /// Per km at the sea, for the red, green and blue primaries.
    pub rayleigh_scattering: Vec3,
    pub rayleigh_height_km: f32,
    /// Aerosols, per km at the sea, grey.
    pub mie_scattering: f32,
    pub mie_absorption: f32,
    pub mie_height_km: f32,
    /// Cornette-Shanks phase asymmetry.
    pub mie_g: f32,
    /// Per km at its peak, in a tent `ozone_half_width_km` either side of it.
    pub ozone_absorption: Vec3,
    pub ozone_peak_km: f32,
    pub ozone_half_width_km: f32,
}

impl Atmosphere {
    pub const EARTH: Atmosphere = Atmosphere {
        ground_radius_km: 6360.0,
        top_radius_km: 6460.0,
        rayleigh_scattering: Vec3::new(5.802e-3, 13.558e-3, 33.1e-3),
        rayleigh_height_km: 8.0,
        mie_scattering: 3.996e-3,
        mie_absorption: 4.40e-3,
        mie_height_km: 1.2,
        mie_g: 0.8,
        ozone_absorption: Vec3::new(0.650e-3, 1.881e-3, 0.085e-3),
        ozone_peak_km: 25.0,
        ozone_half_width_km: 15.0,
    };

    /// Aerosols scaled to `haze` (`Lighting::haze`): HAZE_EARTH is Hillaire's Earth, 0 none.
    pub fn with_haze(self, haze: f32) -> Atmosphere {
        let k = (haze / HAZE_EARTH).max(0.0);
        Atmosphere {
            mie_scattering: self.mie_scattering * k,
            mie_absorption: self.mie_absorption * k,
            ..self
        }
    }

    /// Per km.
    fn extinction(&self, height_km: f64) -> [f64; 3] {
        let h = height_km.max(0.0);
        let rayleigh = (-h / self.rayleigh_height_km as f64).exp();
        let mie = (-h / self.mie_height_km as f64).exp()
            * (self.mie_scattering + self.mie_absorption) as f64;
        let ozone = (1.0 - (h - self.ozone_peak_km as f64).abs() / self.ozone_half_width_km as f64)
            .max(0.0);
        let r = self.rayleigh_scattering;
        let o = self.ozone_absorption;
        [
            r.x as f64 * rayleigh + mie + o.x as f64 * ozone,
            r.y as f64 * rayleigh + mie + o.y as f64 * ozone,
            r.z as f64 * rayleigh + mie + o.z as f64 * ozone,
        ]
    }

    /// Up to the air's top at cosine `mu` to the zenith; None when the ray meets the ground.
    fn optical_depth(&self, altitude_km: f32, mu: f32) -> Option<Vec3> {
        let ground = self.ground_radius_km as f64;
        let top = self.top_radius_km as f64;
        let r = ground + altitude_km.max(0.0) as f64;
        let mu = (mu as f64).clamp(-1.0, 1.0);
        let below = r * r * (mu * mu - 1.0) + ground * ground;
        if mu < 0.0 && below >= 0.0 {
            return None;
        }
        let far = -r * mu + (r * r * (mu * mu - 1.0) + top * top).max(0.0).sqrt();
        // Midpoints, crowded near the start, where the air is densest.
        const STEPS: usize = 512;
        let mut depth = [0.0f64; 3];
        for i in 0..STEPS {
            let (a, b) = (i as f64 / STEPS as f64, (i + 1) as f64 / STEPS as f64);
            let (ta, tb) = (a * a * far, b * b * far);
            let t = 0.5 * (ta + tb);
            let height = (r * r + t * t + 2.0 * r * mu * t).sqrt() - ground;
            let e = self.extinction(height);
            for c in 0..3 {
                depth[c] += e[c] * (tb - ta);
            }
        }
        Some(Vec3::new(depth[0] as f32, depth[1] as f32, depth[2] as f32))
    }

    fn transmittance(&self, altitude_km: f32, mu: f32) -> Vec3 {
        self.optical_depth(altitude_km, mu).map_or(Vec3::ZERO, |d| {
            Vec3::new((-d.x).exp(), (-d.y).exp(), (-d.z).exp())
        })
    }

    /// Lux, linear RGB: only the part of the disc (`disc_radius` rad) over the sea's edge shines.
    pub fn sun_light(
        &self,
        sun_lux: f32,
        elevation_rad: f32,
        altitude_m: f32,
        disc_radius: f32,
    ) -> Vec3 {
        let r = self.ground_radius_km + altitude_m.max(0.0) * 0.001;
        let horizon_mu = -(1.0 - (self.ground_radius_km / r).powi(2)).max(0.0).sqrt();
        let seen = smoothstep(
            -disc_radius,
            disc_radius,
            elevation_rad - horizon_mu.asin() + AIR_REFRACTION,
        );
        if seen <= 0.0 {
            return Vec3::ZERO;
        }
        let mu = elevation_rad.sin().max(horizon_mu + 1e-4);
        self.transmittance(altitude_m * 0.001, mu) * (sun_lux * seen)
    }
}

/// `Lighting::haze` at which the aerosols are Hillaire's Earth.
pub const HAZE_EARTH: f32 = 0.35;

/// Radians at the horizon (the astronomers' 34').
const AIR_REFRACTION: f32 = 0.0099;

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3, rel: f32) -> bool {
        (a - b).abs().cmple(b.abs() * rel).all()
    }

    /// Straight up, Hillaire's Earth passes 94 %, 86 % and 76 % of red, green and blue.
    #[test]
    fn the_air_straight_up_passes_what_its_layers_add_to() {
        let a = Atmosphere::EARTH;
        let tau = a.rayleigh_scattering * a.rayleigh_height_km
            + Vec3::splat((a.mie_scattering + a.mie_absorption) * a.mie_height_km)
            + a.ozone_absorption * a.ozone_half_width_km;
        let want = Vec3::new((-tau.x).exp(), (-tau.y).exp(), (-tau.z).exp());
        let got = a.transmittance(0.0, 1.0);
        assert!(close(got, want, 0.005), "{got} vs {want}");
        assert!(close(got, Vec3::new(0.936, 0.864, 0.758), 0.01), "{got}");
    }

    /// Kasten and Young fit the real air, within a few percent of a spherical one 8 km deep.
    #[test]
    fn a_low_sun_crosses_the_air_mass_kasten_and_young_give() {
        let a = Atmosphere {
            mie_scattering: 0.0,
            mie_absorption: 0.0,
            ozone_absorption: Vec3::ZERO,
            ..Atmosphere::EARTH
        };
        let tau = a.rayleigh_scattering * a.rayleigh_height_km;
        for elevation in [4.0f32, 10.0, 38.0] {
            let z = 90.0 - elevation;
            let mass = 1.0 / (z.to_radians().cos() + 0.50572 * (96.07995 - z).powf(-1.6364));
            let want = Vec3::new(
                (-tau.x * mass).exp(),
                (-tau.y * mass).exp(),
                (-tau.z * mass).exp(),
            );
            let got = a.transmittance(0.0, elevation.to_radians().sin());
            let depth = Vec3::new(-got.x.ln(), -got.y.ln(), -got.z.ln());
            let want_depth = tau * mass;
            assert!(
                close(depth, want_depth, 0.06),
                "{elevation} deg: {got} vs {want}"
            );
        }
    }

    /// Afternoon (38 deg) white, some 100 000 lux (ADR 0002); dusk (4 deg) orange, a fifth of it.
    #[test]
    fn the_sun_at_the_sea_is_white_at_noon_and_orange_at_dusk() {
        let a = Atmosphere::EARTH;
        let lux = 120_000.0;
        let r = 0.0075;
        let luma = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let noon = a.sun_light(lux, 38f32.to_radians(), 0.0, r);
        assert!(
            (88_000.0..110_000.0).contains(&luma(noon)),
            "{} lux",
            luma(noon)
        );
        assert!(noon.z / noon.x > 0.6, "white: {noon}");
        let dusk = a.sun_light(lux, 4f32.to_radians(), 0.0, r);
        assert!(
            (10_000.0..40_000.0).contains(&luma(dusk)),
            "{} lux",
            luma(dusk)
        );
        assert!(
            dusk.z < dusk.y * 0.5 && dusk.y < dusk.x * 0.6,
            "orange: {dusk}"
        );
        assert_eq!(a.sun_light(lux, (-1.5f32).to_radians(), 0.0, r), Vec3::ZERO);
        // At the horizon only the part over the sea's edge shines, refraction lifting it.
        let edge = a.sun_light(lux, -AIR_REFRACTION, 0.0, r);
        let up = a.sun_light(lux, -AIR_REFRACTION + r, 0.0, r);
        assert!(edge.x > 0.0 && edge.x < up.x, "{edge} {up}");
    }
}
