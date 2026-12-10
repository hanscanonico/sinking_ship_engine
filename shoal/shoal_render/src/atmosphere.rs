//! The air (ADR 0035): Hillaire (2020), "A Scalable and Production Ready Sky and Atmosphere
//! Rendering Technique": transmittance, multiple-scattering, sky-view and aerial-perspective
//! tables, SH sky irradiance and froxel height fog, on the GPU before the lit pass.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::lighting::{smoothstep, Lighting};

/// What the air is made of: Hillaire's Earth by default (his paper's table 1). Lengths in km,
/// scattering and absorption per km.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    pub ground_radius_km: f32,
    pub top_radius_km: f32,
    /// Rayleigh scattering at the sea, per km, for the red, green and blue primaries.
    pub rayleigh_scattering: Vec3,
    pub rayleigh_height_km: f32,
    /// Mie (aerosol) scattering and absorption at the sea, per km, grey.
    pub mie_scattering: f32,
    pub mie_absorption: f32,
    pub mie_height_km: f32,
    /// The aerosols' phase asymmetry (Cornette-Shanks).
    pub mie_g: f32,
    /// Ozone absorption at its peak, per km, in a tent `ozone_half_width_km` either side of it.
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

    /// The same air with its aerosols scaled to `haze` (`Lighting::haze`): HAZE_EARTH is
    /// Hillaire's Earth, 0 none, twice it twice as many.
    pub fn with_haze(self, haze: f32) -> Atmosphere {
        let k = (haze / HAZE_EARTH).max(0.0);
        Atmosphere {
            mie_scattering: self.mie_scattering * k,
            mie_absorption: self.mie_absorption * k,
            ..self
        }
    }

    /// Extinction (per km) at `height_km` over the sea.
    pub fn extinction(&self, height_km: f64) -> [f64; 3] {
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

    /// The optical depth from `altitude_km` up to the top of the atmosphere along a ray at
    /// cosine `mu` to the zenith; None when the ray meets the ground.
    pub fn optical_depth(&self, altitude_km: f32, mu: f32) -> Option<Vec3> {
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

    /// The share of light that crosses the atmosphere from `altitude_km` along `mu` to space.
    pub fn transmittance(&self, altitude_km: f32, mu: f32) -> Vec3 {
        self.optical_depth(altitude_km, mu).map_or(Vec3::ZERO, |d| {
            Vec3::new((-d.x).exp(), (-d.y).exp(), (-d.z).exp())
        })
    }

    /// The sun's light (lux, linear RGB) at `altitude_m` over the sea, for a sun of `sun_lux`
    /// outside the air at `elevation_rad`: through the air, and as much of its disc (`disc_radius`
    /// rad) as stands over the sea's edge, lifted AIR_REFRACTION by refraction.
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
/// How far the air lifts the sun's disc at the horizon, radians (the astronomers' 34').
pub const AIR_REFRACTION: f32 = 0.0099;

/// The tables' and volumes' sizes.
pub const TRANSMITTANCE_SIZE: (u32, u32) = (256, 64);
pub const MULTI_SIZE: u32 = 32;
pub const SKY_VIEW_SIZE: (u32, u32) = (192, 108);
pub const AERIAL_SIZE: (u32, u32, u32) = (32, 32, 32);
pub const FOG_SIZE: (u32, u32, u32) = (160, 90, 64);
/// The clouds' view (ADR 0078): the screen at this size whatever its own, so their walk costs
/// the same on every screen; the sky reads it filtered.
pub const CLOUD_VIEW_SIZE: (u32, u32) = (800, 450);

/// The fog volume's slices run from FOG_NEAR to FOG_FAR (view depth, metres), each a fixed
/// share deeper than the last (the first from the eye to FOG_NEAR); past FOG_FAR the fog is as
/// thick as there. The aerial perspective's run from the eye to AERIAL_FAR, on the square.
pub const FOG_NEAR: f32 = 1.0;
pub const FOG_FAR: f32 = 20_000.0;
pub const AERIAL_FAR: f32 = 32_000.0;

/// The fog's light. Its droplets scatter forward (Henyey-Greenstein asymmetry) and absorb
/// nothing (albedo); the sun's shafts through it and the lamps' glow in it are scaled by these
/// gains (1: as the light is).
pub const FOG_PHASE_G: f32 = 0.6;
pub const FOG_ALBEDO: f32 = 1.0;
pub const FOG_SUN_GAIN: f32 = 1.0;
pub const FOG_LAMP_GAIN: f32 = 1.0;
/// The long glow's light in the fog (`Lighting::glow`, ADR 0042), as a share of what it is.
pub const FOG_GLOW_GAIN: f32 = 0.4;

/// The moon's angular radius, radians.
pub const MOON_RADIUS: f32 = 0.0045;

/// The sky-view table holds the sky's radiance over this (lux): the sun outside the atmosphere
/// times how far its twilight has dimmed the sky, so the table's half floats hold the noon sky
/// and the deep twilight's alike.
pub fn sky_scale(sun_lux: f32, elevation_deg: f32) -> f32 {
    let twilight = if elevation_deg >= 0.0 {
        1.0
    } else {
        10f32.powf(0.55 * elevation_deg).max(1e-8)
    };
    (sun_lux * twilight).max(1e-6)
}

/// The view depth (metres) at boundary `k` (0 to FOG_SIZE.2) of the fog's slices.
#[cfg(test)]
pub fn fog_slice_depth(k: f32) -> f32 {
    let n = FOG_SIZE.2 as f32;
    if k < 1.0 {
        return k.max(0.0) * FOG_NEAR;
    }
    FOG_NEAR * (FOG_FAR / FOG_NEAR).powf((k - 1.0) / (n - 1.0))
}

/// The boundary (0 to FOG_SIZE.2, continuous) at view depth `z`: `fog_slice_depth`'s inverse.
#[cfg(test)]
pub fn fog_slice_of(z: f32) -> f32 {
    let n = FOG_SIZE.2 as f32;
    if z < FOG_NEAR {
        return z.max(0.0) / FOG_NEAR;
    }
    1.0 + (n - 1.0) * (z / FOG_NEAR).ln() / (FOG_FAR / FOG_NEAR).ln()
}

/// The transmittance table's coordinates (0 to 1 each, before the half-texel inset) for a ray
/// from radius `r` at cosine `mu` (Bruneton's mapping, as `common.wgsl: air_transmittance_uv`).
#[cfg(test)]
pub fn transmittance_unit(a: &Atmosphere, r: f32, mu: f32) -> (f32, f32) {
    let (bottom, top) = (a.ground_radius_km, a.top_radius_km);
    let h = (top * top - bottom * bottom).max(0.0).sqrt();
    let rho = (r * r - bottom * bottom).max(0.0).sqrt();
    let d = (-r * mu + (r * r * (mu * mu - 1.0) + top * top).max(0.0).sqrt()).max(0.0);
    let (d_min, d_max) = (top - r, rho + h);
    ((d - d_min) / (d_max - d_min).max(1e-6), rho / h)
}

/// The ray (r, mu) at transmittance-table coordinates: `transmittance_unit`'s inverse, as
/// `atmosphere.wgsl: transmittance` works its texels out.
#[cfg(test)]
pub fn transmittance_ray(a: &Atmosphere, x_mu: f32, x_r: f32) -> (f32, f32) {
    let (bottom, top) = (a.ground_radius_km, a.top_radius_km);
    let h = (top * top - bottom * bottom).sqrt();
    let rho = h * x_r;
    let r = (rho * rho + bottom * bottom).sqrt();
    let (d_min, d_max) = (top - r, rho + h);
    let d = d_min + x_mu * (d_max - d_min);
    let mu = if d == 0.0 {
        1.0
    } else {
        ((h * h - rho * rho - d * d) / (2.0 * r * d)).clamp(-1.0, 1.0)
    };
    (r, mu)
}

/// What the shaders read of the air (`common.wgsl: Air`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct AirU {
    /// rgb Rayleigh scattering per km, w its scale height (km).
    pub rayleigh: [f32; 4],
    /// Mie scattering, absorption (per km), scale height (km), phase asymmetry.
    pub mie: [f32; 4],
    /// rgb ozone absorption at its peak per km, w the peak's height (km).
    pub ozone: [f32; 4],
    /// Ground radius, top radius, ozone half-width (km), the sea's albedo.
    pub planet: [f32; 4],
    /// rgb the sun outside the atmosphere (lux), w the sky tables' scale (`sky_scale`).
    pub sun: [f32; 4],
    /// xyz toward the sun, w its disc's angular radius.
    pub sun_dir: [f32; 4],
    /// The eye's height (km), the sky's intensity, the stars' (0 by day), -.
    pub eye: [f32; 4],
    /// xyz toward the moon, w its light when full (lux).
    pub moon: [f32; 4],
    /// The moon's angular radius, -, -, -.
    pub moon_look: [f32; 4],
    /// Fog near, fog far, aerial perspective far (metres), fog slices.
    pub volume: [f32; 4],
    /// The fog's phase asymmetry, albedo, the sun's gain in it, the lamps' gain in it.
    pub fog_light: [f32; 4],
    /// The long glow (`Lighting::glow`): xyz one end, w how near it lights (m).
    pub glow_from: [f32; 4],
    /// xyz its other end, w its gain in the fog (`FOG_GLOW_GAIN`).
    pub glow_to: [f32; 4],
    /// rgb its candela a metre of its length, w 1 when there is one.
    pub glow_light: [f32; 4],
}

/// The long glow's ends, how near it lights, and its candela a metre (rgb): its lumens all round
/// spread evenly along it. None (all zero) for a black glow.
fn glow_of(light: &Lighting) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let lumens = light.glow.max(Vec3::ZERO);
    if lumens.max_element() <= 0.0 {
        return ([0.0; 4], [0.0; 4], [0.0; 4]);
    }
    let length = light.glow_from.distance(light.glow_to).max(0.01);
    let per_metre = lumens / (4.0 * std::f32::consts::PI * length);
    (
        light.glow_from.extend(light.glow_radius.max(0.01)).into(),
        light.glow_to.extend(FOG_GLOW_GAIN).into(),
        per_metre.extend(1.0).into(),
    )
}

/// The air's uniform for `light`, seen from an eye at `eye_height` metres over the sea.
pub(crate) fn air_uniform(light: &Lighting, eye_height: f32) -> AirU {
    let a = light.air();
    let sun = light.sun_dir.normalize_or(Vec3::Y);
    let elevation = sun.y.clamp(-1.0, 1.0).asin().to_degrees();
    let moon = light.moon_dir.normalize_or(Vec3::Y);
    // The stars come out as the sun goes down; by day they are lost in the sky anyway.
    let stars = light.stars * smoothstep(2.0, -4.0, elevation);
    let (glow_from, glow_to, glow_light) = glow_of(light);
    AirU {
        rayleigh: a.rayleigh_scattering.extend(a.rayleigh_height_km).into(),
        mie: [a.mie_scattering, a.mie_absorption, a.mie_height_km, a.mie_g],
        ozone: a.ozone_absorption.extend(a.ozone_peak_km).into(),
        planet: [
            a.ground_radius_km,
            a.top_radius_km,
            a.ozone_half_width_km,
            light.ground_albedo,
        ],
        sun: Vec3::splat(light.sun_lux)
            .extend(sky_scale(light.sun_lux, elevation))
            .into(),
        sun_dir: sun.extend(light.sun_angular_radius).into(),
        eye: [
            eye_height.clamp(0.001, 2000.0) * 0.001,
            light.sky_intensity,
            stars,
            0.0,
        ],
        moon: moon.extend(light.moon_lux.max(0.0)).into(),
        moon_look: [MOON_RADIUS, 0.0, 0.0, 0.0],
        volume: [FOG_NEAR, FOG_FAR, AERIAL_FAR, FOG_SIZE.2 as f32],
        fog_light: [FOG_PHASE_G, FOG_ALBEDO, FOG_SUN_GAIN, FOG_LAMP_GAIN],
        glow_from,
        glow_to,
        glow_light,
    }
}

/// The air's tables and volumes on the GPU, the passes that work them out, and what the frame
/// group binds of them.
pub(crate) struct AirGpu {
    uniform: wgpu::Buffer,
    sh: wgpu::Buffer,
    sampler: wgpu::Sampler,
    transmittance: wgpu::TextureView,
    sky_view: wgpu::TextureView,
    aerial: wgpu::TextureView,
    fog: wgpu::TextureView,
    clouds: wgpu::TextureView,
    /// The layout of what the clouds' pass writes and tests by: its group is made again with
    /// the screen's depth (`set_depth`).
    clouds_out: wgpu::BindGroupLayout,
    /// Whether the frame's air step walks the clouds: there are some.
    cloudy: bool,
    passes: Passes,
    /// The make-up the transmittance and multiple-scattering tables were last worked out for.
    baked: Option<[f32; 16]>,
    /// Whether the frame's air step works them out again.
    bake: bool,
}

struct Pass {
    pipeline: wgpu::ComputePipeline,
    groups: [wgpu::BindGroup; 2],
}

struct Passes {
    transmittance: Pass,
    multi: Pass,
    sky_view: Pass,
    sky_sh: Pass,
    clouds: Pass,
    aerial: Pass,
    inject: Pass,
    integrate: Pass,
    /// The fog without its volume, in `inject` and `integrate`'s place.
    flat: Pass,
}

/// What a compute pass binds, by binding number.
enum Bind<'a> {
    Uniform(&'a wgpu::Buffer),
    Storage(&'a wgpu::Buffer, bool),
    Texture(&'a wgpu::TextureView, wgpu::TextureViewDimension),
    Depth(&'a wgpu::TextureView, wgpu::TextureViewDimension),
    Store(&'a wgpu::TextureView, wgpu::TextureViewDimension),
    Sampler(&'a wgpu::Sampler),
    Compare(&'a wgpu::Sampler),
}

/// A compute bind group and its layout from `binds`.
fn compute_group(
    device: &wgpu::Device,
    label: &str,
    binds: &[(u32, Bind)],
) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    let entries: Vec<wgpu::BindGroupLayoutEntry> = binds
        .iter()
        .map(|(binding, b)| wgpu::BindGroupLayoutEntry {
            binding: *binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: match b {
                Bind::Uniform(_) => wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                Bind::Storage(_, write) => wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: !*write },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                Bind::Texture(_, dim) => wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: *dim,
                    multisampled: false,
                },
                Bind::Depth(_, dim) => wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: *dim,
                    multisampled: false,
                },
                Bind::Store(_, dim) => wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: AIR_FORMAT,
                    view_dimension: *dim,
                },
                Bind::Sampler(_) => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                Bind::Compare(_) => {
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)
                }
            },
            count: None,
        })
        .collect();
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    });
    let resources: Vec<wgpu::BindGroupEntry> = binds
        .iter()
        .map(|(binding, b)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: match b {
                Bind::Uniform(buf) | Bind::Storage(buf, _) => buf.as_entire_binding(),
                Bind::Texture(v, _) | Bind::Depth(v, _) | Bind::Store(v, _) => {
                    wgpu::BindingResource::TextureView(v)
                }
                Bind::Sampler(s) | Bind::Compare(s) => wgpu::BindingResource::Sampler(s),
            },
        })
        .collect();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: &layout,
        entries: &resources,
    });
    (layout, group)
}

/// A compute pass: `entry` of `module` over the groups `group0` and `group1`.
fn compute_pass(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    entry: &str,
    group0: &[(u32, Bind)],
    group1: &[(u32, Bind)],
) -> Pass {
    let (l0, g0) = compute_group(device, entry, group0);
    let (l1, g1) = compute_group(device, entry, group1);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &[Some(&l0), Some(&l1)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });
    Pass {
        pipeline,
        groups: [g0, g1],
    }
}

/// The tables' and volumes' texel format.
const AIR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The frame group's bindings of the air (`common.wgsl`; 15 to 21 are the screen's, ADR 0036):
/// its uniform, its tables and volumes, their sampler, the sky's SH; apart at 37, the clouds'
/// view. The multiple-scattering table is bound in the air step only.
const B_AIR: u32 = 22;
const B_TRANSMITTANCE: u32 = 23;
const B_SKY_VIEW: u32 = 24;
const B_AERIAL: u32 = 25;
const B_FOG: u32 = 26;
const B_SAMPLER: u32 = 27;
const B_SH: u32 = 28;
const B_MULTI: u32 = 29;
const B_CLOUDS: u32 = 37;
pub(crate) const FRAME_BINDINGS: [u32; 8] = [
    B_AIR,
    B_TRANSMITTANCE,
    B_SKY_VIEW,
    B_AERIAL,
    B_FOG,
    B_SAMPLER,
    B_SH,
    B_CLOUDS,
];

impl AirGpu {
    /// The air's tables and passes. The fog's passes read the frame's `globals`, the sun's
    /// shadow cascades, the exposure and the lamps' clusters; the clouds' the prepass's `depth`.
    #[allow(
        clippy::too_many_arguments,
        reason = "what its passes read, each a view or a buffer of the renderer's"
    )]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        globals: &wgpu::Buffer,
        depth: &wgpu::TextureView,
        shadow_view: &wgpu::TextureView,
        shadow_sampler: &wgpu::Sampler,
        exposure_state: &wgpu::Buffer,
        lights: &crate::lights::LightsGpu,
    ) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("air"),
            size: std::mem::size_of::<AirU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Until the first frame: the afternoon's air, so a room probe captured first has one.
        queue.write_buffer(
            &uniform,
            0,
            bytemuck::bytes_of(&air_uniform(&Lighting::default(), 10.0)),
        );
        let sh = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky sh"),
            size: 9 * 16,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("air"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let texture = |label: &str, (w, h, d): (u32, u32, u32)| {
            let dimension = if d > 1 {
                wgpu::TextureDimension::D3
            } else {
                wgpu::TextureDimension::D2
            };
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: d,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension,
                    format: AIR_FORMAT,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let transmittance = texture(
            "air transmittance",
            (TRANSMITTANCE_SIZE.0, TRANSMITTANCE_SIZE.1, 1),
        );
        let multi = texture("air multiple scattering", (MULTI_SIZE, MULTI_SIZE, 1));
        let sky_view = texture("air sky view", (SKY_VIEW_SIZE.0, SKY_VIEW_SIZE.1, 1));
        let aerial = texture("air aerial perspective", AERIAL_SIZE);
        let scatter = texture("fog scattering", FOG_SIZE);
        let fog = texture("fog", FOG_SIZE);
        let clouds = texture("clouds", (CLOUD_VIEW_SIZE.0, CLOUD_VIEW_SIZE.1, 1));

        let air_module = crate::shader(device, "atmosphere", "atmosphere");
        let fog_module = crate::shader(device, "fog volume", "fog_volume");
        use wgpu::TextureViewDimension::{D2Array, D2, D3};
        let mut cloud_pass = compute_pass(
            device,
            &air_module,
            "clouds",
            &[
                (0, Bind::Uniform(globals)),
                (B_AIR, Bind::Uniform(&uniform)),
                (B_TRANSMITTANCE, Bind::Texture(&transmittance, D2)),
                (B_SAMPLER, Bind::Sampler(&sampler)),
                (B_SH, Bind::Storage(&sh, false)),
            ],
            &Self::clouds_out(&clouds, depth),
        );
        let clouds_out = cloud_pass.pipeline.get_bind_group_layout(1);
        cloud_pass.groups[1] = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clouds"),
            layout: &clouds_out,
            entries: &Self::clouds_out_entries(&clouds, depth),
        });
        let passes = Passes {
            transmittance: compute_pass(
                device,
                &air_module,
                "transmittance",
                &[(B_AIR, Bind::Uniform(&uniform))],
                &[(0, Bind::Store(&transmittance, D2))],
            ),
            multi: compute_pass(
                device,
                &air_module,
                "multi_scattering",
                &[
                    (B_AIR, Bind::Uniform(&uniform)),
                    (B_TRANSMITTANCE, Bind::Texture(&transmittance, D2)),
                    (B_SAMPLER, Bind::Sampler(&sampler)),
                ],
                &[(0, Bind::Store(&multi, D2))],
            ),
            sky_view: compute_pass(
                device,
                &air_module,
                "sky_view",
                &[
                    (B_AIR, Bind::Uniform(&uniform)),
                    (B_TRANSMITTANCE, Bind::Texture(&transmittance, D2)),
                    (B_SAMPLER, Bind::Sampler(&sampler)),
                    (B_MULTI, Bind::Texture(&multi, D2)),
                ],
                &[(0, Bind::Store(&sky_view, D2))],
            ),
            sky_sh: compute_pass(
                device,
                &air_module,
                "sky_sh",
                &[
                    (0, Bind::Uniform(globals)),
                    (B_AIR, Bind::Uniform(&uniform)),
                    (B_TRANSMITTANCE, Bind::Texture(&transmittance, D2)),
                    (B_SKY_VIEW, Bind::Texture(&sky_view, D2)),
                    (B_SAMPLER, Bind::Sampler(&sampler)),
                ],
                &[(2, Bind::Storage(&sh, true))],
            ),
            clouds: cloud_pass,
            aerial: compute_pass(
                device,
                &air_module,
                "aerial",
                &[
                    (0, Bind::Uniform(globals)),
                    (B_AIR, Bind::Uniform(&uniform)),
                    (B_TRANSMITTANCE, Bind::Texture(&transmittance, D2)),
                    (B_SAMPLER, Bind::Sampler(&sampler)),
                    (B_MULTI, Bind::Texture(&multi, D2)),
                ],
                &[(1, Bind::Store(&aerial, D3))],
            ),
            inject: compute_pass(
                device,
                &fog_module,
                "inject",
                &[
                    (0, Bind::Uniform(globals)),
                    (2, Bind::Depth(shadow_view, D2Array)),
                    (3, Bind::Compare(shadow_sampler)),
                    (6, Bind::Storage(exposure_state, false)),
                    (7, Bind::Storage(&lights.lights_buf, false)),
                    (8, Bind::Storage(&lights.clusters_buf, false)),
                    (9, Bind::Storage(&lights.slots_buf, false)),
                    (10, Bind::Uniform(&lights.grid_buf)),
                    (11, Bind::Depth(&lights.atlas_view, D2)),
                    (B_AIR, Bind::Uniform(&uniform)),
                    (B_SH, Bind::Storage(&sh, false)),
                ],
                &[(0, Bind::Store(&scatter, D3))],
            ),
            integrate: compute_pass(
                device,
                &fog_module,
                "integrate",
                &[
                    (0, Bind::Uniform(globals)),
                    (B_AIR, Bind::Uniform(&uniform)),
                ],
                &[(1, Bind::Texture(&scatter, D3)), (2, Bind::Store(&fog, D3))],
            ),
            flat: compute_pass(
                device,
                &fog_module,
                "flat",
                &[
                    (0, Bind::Uniform(globals)),
                    (6, Bind::Storage(exposure_state, false)),
                    (B_AIR, Bind::Uniform(&uniform)),
                    (B_SH, Bind::Storage(&sh, false)),
                ],
                &[(2, Bind::Store(&fog, D3))],
            ),
        };
        Self {
            uniform,
            sh,
            sampler,
            transmittance,
            sky_view,
            aerial,
            fog,
            clouds,
            clouds_out,
            cloudy: false,
            passes,
            baked: None,
            bake: true,
        }
    }

    /// What the clouds' pass writes (0) and tests by (3, the prepass's depth).
    fn clouds_out<'a>(
        clouds: &'a wgpu::TextureView,
        depth: &'a wgpu::TextureView,
    ) -> [(u32, Bind<'a>); 2] {
        use wgpu::TextureViewDimension::D2;
        [(0, Bind::Store(clouds, D2)), (3, Bind::Depth(depth, D2))]
    }

    fn clouds_out_entries<'a>(
        clouds: &'a wgpu::TextureView,
        depth: &'a wgpu::TextureView,
    ) -> [wgpu::BindGroupEntry<'a>; 2] {
        let view = |binding, v| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(v),
        };
        [view(0, clouds), view(3, depth)]
    }

    /// The prepass's depth made again (the screen's size changed): the clouds' pass tests by it.
    pub fn set_depth(&mut self, device: &wgpu::Device, depth: &wgpu::TextureView) {
        self.passes.clouds.groups[1] = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clouds"),
            layout: &self.clouds_out,
            entries: &Self::clouds_out_entries(&self.clouds, depth),
        });
    }

    /// The frame group's layout entries for the air, at FRAME_BINDINGS.
    pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 8] {
        let stages = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let texture = |binding, dim| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: stages,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: dim,
                multisampled: false,
            },
            count: None,
        };
        let [u, t, s, a, f, smp, sh, c] = FRAME_BINDINGS;
        [
            wgpu::BindGroupLayoutEntry {
                binding: u,
                visibility: stages,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            texture(t, wgpu::TextureViewDimension::D2),
            texture(s, wgpu::TextureViewDimension::D2),
            texture(a, wgpu::TextureViewDimension::D3),
            texture(f, wgpu::TextureViewDimension::D3),
            wgpu::BindGroupLayoutEntry {
                binding: smp,
                visibility: stages,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: sh,
                visibility: stages,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            texture(c, wgpu::TextureViewDimension::D2),
        ]
    }

    /// The frame group's entries for the air, at FRAME_BINDINGS.
    pub fn group_entries(&self) -> [wgpu::BindGroupEntry<'_>; 8] {
        let [u, t, s, a, f, smp, sh, c] = FRAME_BINDINGS;
        let view = |binding, v| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(v),
        };
        [
            wgpu::BindGroupEntry {
                binding: u,
                resource: self.uniform.as_entire_binding(),
            },
            view(t, &self.transmittance),
            view(s, &self.sky_view),
            view(a, &self.aerial),
            view(f, &self.fog),
            wgpu::BindGroupEntry {
                binding: smp,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
            wgpu::BindGroupEntry {
                binding: sh,
                resource: self.sh.as_entire_binding(),
            },
            view(c, &self.clouds),
        ]
    }

    /// Before a frame: the air under `light` from an eye at `eye`; the transmittance and
    /// multiple-scattering tables are worked out again in its air step when the air's make-up
    /// has changed.
    pub fn prepare(&mut self, queue: &wgpu::Queue, light: &Lighting, eye: Vec3) {
        let u = air_uniform(light, eye.y);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let mut key = [0.0f32; 16];
        key[..4].copy_from_slice(&u.rayleigh);
        key[4..8].copy_from_slice(&u.mie);
        key[8..12].copy_from_slice(&u.ozone);
        key[12..16].copy_from_slice(&u.planet);
        self.bake = self.baked != Some(key);
        self.baked = Some(key);
        self.cloudy = light.cloud_cover > 0.0;
    }

    /// The frame's air step: the tables when due, the sky view, its SH, the clouds' view when
    /// there are clouds, the aerial perspective and the fog. After the prepass, the cascades
    /// and the clusters, before the lit pass. Without `volumetrics` the fog is summed in one pass.
    pub fn record(
        &self,
        enc: &mut wgpu::CommandEncoder,
        timer: &crate::timing::GpuTimer,
        volumetrics: bool,
    ) {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("air"),
            timestamp_writes: timer.compute("air"),
        });
        // Each dispatch a part of the air's time (ADR 0050).
        let mut laps = timer.laps(&mut pass);
        let mut run = |p: &Pass, groups: (u32, u32, u32), label: &'static str| {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, &p.groups[0], &[]);
            pass.set_bind_group(1, &p.groups[1], &[]);
            pass.dispatch_workgroups(groups.0, groups.1, groups.2);
            laps.lap(&mut pass, label);
        };
        let p = &self.passes;
        if self.bake {
            run(
                &p.transmittance,
                (
                    TRANSMITTANCE_SIZE.0.div_ceil(8),
                    TRANSMITTANCE_SIZE.1.div_ceil(8),
                    1,
                ),
                "air: transmittance",
            );
            // A workgroup a texel, a thread a direction.
            run(
                &p.multi,
                (MULTI_SIZE, MULTI_SIZE, 1),
                "air: multiple scattering",
            );
        }
        run(
            &p.sky_view,
            (SKY_VIEW_SIZE.0.div_ceil(8), SKY_VIEW_SIZE.1.div_ceil(8), 1),
            "air: sky view",
        );
        run(&p.sky_sh, (1, 1, 1), "air: sky sh");
        if self.cloudy {
            let texels = (
                CLOUD_VIEW_SIZE.0.div_ceil(8),
                CLOUD_VIEW_SIZE.1.div_ceil(8),
                1,
            );
            run(&p.clouds, texels, "air: clouds");
        }
        run(
            &p.aerial,
            (AERIAL_SIZE.0.div_ceil(8), AERIAL_SIZE.1.div_ceil(8), 1),
            "air: aerial perspective",
        );
        if !volumetrics {
            let columns = (FOG_SIZE.0.div_ceil(8), FOG_SIZE.1.div_ceil(8), 1);
            run(&p.flat, columns, "air: fog flat");
            return;
        }
        run(
            &p.inject,
            (
                FOG_SIZE.0.div_ceil(4),
                FOG_SIZE.1.div_ceil(4),
                FOG_SIZE.2.div_ceil(4),
            ),
            "air: fog inject",
        );
        run(
            &p.integrate,
            (FOG_SIZE.0.div_ceil(8), FOG_SIZE.1.div_ceil(8), 1),
            "air: fog integrate",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3, rel: f32) -> bool {
        (a - b).abs().cmple(b.abs() * rel).all()
    }

    /// Straight up, the optical depths are each scale height times its coefficient (and the
    /// ozone's tent its area): Hillaire's Earth passes 94 %, 86 % and 76 % of red, green, blue.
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

    /// Low, a pure Rayleigh sky dims the sun by Kasten and Young's air mass (their fit to the
    /// real atmosphere, within a few percent of a spherical one 8 km deep).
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

    /// The afternoon's sun (38 degrees) is white and some 100 000 lux (ADR 0002); the dusk's (4
    /// degrees) orange and a fifth of it; set (-1.5) it gives nothing.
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

    #[test]
    fn the_transmittance_tables_mapping_turns_back() {
        let a = Atmosphere::EARTH;
        for &(x_mu, x_r) in &[(0.0, 0.0), (0.3, 0.1), (0.7, 0.5), (1.0, 0.9), (0.5, 1.0)] {
            let (r, mu) = transmittance_ray(&a, x_mu, x_r);
            let (u, v) = transmittance_unit(&a, r, mu);
            assert!(
                (u - x_mu).abs() < 2e-3 && (v - x_r).abs() < 1e-4,
                "{x_mu} {x_r} -> {r} {mu} -> {u} {v}"
            );
        }
        // Straight up from the sea is its first column; along the horizon its last.
        let (u, v) = transmittance_unit(&a, a.ground_radius_km, 1.0);
        assert!(u.abs() < 1e-4 && v.abs() < 1e-4);
        let (u, _) = transmittance_unit(&a, a.ground_radius_km, 0.0);
        assert!((u - 1.0).abs() < 1e-4);
    }

    #[test]
    fn the_fogs_slices_run_from_the_eye_to_its_far_end() {
        let n = FOG_SIZE.2 as f32;
        assert_eq!(fog_slice_depth(0.0), 0.0);
        assert_eq!(fog_slice_depth(1.0), FOG_NEAR);
        assert!((fog_slice_depth(n) - FOG_FAR).abs() < 1.0);
        for k in [0.25f32, 1.0, 2.5, 10.0, 33.3, 63.9] {
            let z = fog_slice_depth(k);
            assert!((fog_slice_of(z) - k).abs() < 1e-3, "{k} -> {z}");
        }
        // God rays need the near slices thin: under two metres deep at ten metres.
        let at_ten = fog_slice_of(10.0);
        assert!(fog_slice_depth(at_ten + 1.0) - 10.0 < 2.0);
    }

    #[test]
    fn the_air_uniform_packs_the_air_and_the_sun() {
        let light = Lighting::from_sun_elevation(38.0, 215.0);
        let u = air_uniform(&light, 12.0);
        assert_eq!(u.planet[0], 6360.0);
        assert_eq!(u.planet[1], 6460.0);
        assert_eq!(u.sun[0], light.sun_lux);
        assert_eq!(
            u.sun[3], light.sun_lux,
            "by day the tables hold the sky over the sun"
        );
        assert!((u.eye[0] - 0.012).abs() < 1e-6, "the eye's height in km");
        assert_eq!(u.eye[2], 0.0, "no stars by day");
        assert!((Vec3::from_slice(&u.sun_dir[..3]) - light.sun_dir.normalize()).length() < 1e-6);
        assert_eq!(u.volume, [FOG_NEAR, FOG_FAR, AERIAL_FAR, FOG_SIZE.2 as f32]);
        let night = air_uniform(&Lighting::from_sun_elevation(-14.0, 215.0), 12.0);
        assert!(
            night.sun[3] < 1e-2 && night.sun[3] > 0.0,
            "{}",
            night.sun[3]
        );
        assert_eq!(night.eye[2], 1.0, "the stars out");
        // Haze scales the aerosols only.
        let mut hazy = light;
        hazy.haze = HAZE_EARTH * 2.0;
        let h = air_uniform(&hazy, 12.0);
        assert!((h.mie[0] - 2.0 * Atmosphere::EARTH.mie_scattering).abs() < 1e-9);
        assert_eq!(h.rayleigh, u.rayleigh);
    }

    #[test]
    fn the_air_is_the_same_for_the_same_frame() {
        for elevation in [60.0, 38.0, 4.0, -1.5, -14.0] {
            let a = Lighting::from_sun_elevation(elevation, 140.0);
            let b = Lighting::from_sun_elevation(elevation, 140.0);
            assert_eq!(a.sun_color.to_array(), b.sun_color.to_array());
            assert_eq!(
                bytemuck::bytes_of(&air_uniform(&a, 9.0)),
                bytemuck::bytes_of(&air_uniform(&b, 9.0))
            );
        }
    }

    /// A black glow is none; a lit one spreads its lumens evenly along its line, all round.
    #[test]
    fn the_long_glow_is_its_lumens_along_its_line() {
        let mut light = Lighting::from_sun_elevation(-28.0, 134.0);
        let dark = air_uniform(&light, 10.0);
        assert_eq!(dark.glow_light, [0.0; 4]);
        light.glow_from = Vec3::new(-50.0, 6.0, 0.0);
        light.glow_to = Vec3::new(50.0, 6.0, 0.0);
        light.glow = Vec3::new(1.0, 0.8, 0.5) * 60_000.0;
        light.glow_radius = 8.0;
        let lit = air_uniform(&light, 10.0);
        let per_metre = 60_000.0 / (4.0 * std::f32::consts::PI * 100.0);
        assert!(
            (lit.glow_light[0] - per_metre).abs() < 1e-3,
            "{:?}",
            lit.glow_light
        );
        assert_eq!(lit.glow_light[3], 1.0);
        assert_eq!(lit.glow_from, [-50.0, 6.0, 0.0, 8.0]);
        assert_eq!(lit.glow_to[3], FOG_GLOW_GAIN);
    }

    /// The air's uniform as common.wgsl lays out its `Air` (naga's layout), field by field.
    #[test]
    fn the_air_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = include_str!("shaders/common.wgsl");
        let module = naga::front::wgsl::parse_str(src).expect("common.wgsl parses");
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Air"))
            .expect("struct Air");
        let naga::TypeInner::Struct { members, span } = &ty.inner else {
            panic!("Air is a struct");
        };
        assert_eq!(*span as usize, std::mem::size_of::<AirU>());
        let ours = [
            ("rayleigh", offset_of!(AirU, rayleigh)),
            ("mie", offset_of!(AirU, mie)),
            ("ozone", offset_of!(AirU, ozone)),
            ("planet", offset_of!(AirU, planet)),
            ("sun", offset_of!(AirU, sun)),
            ("sun_dir", offset_of!(AirU, sun_dir)),
            ("eye", offset_of!(AirU, eye)),
            ("moon", offset_of!(AirU, moon)),
            ("moon_look", offset_of!(AirU, moon_look)),
            ("volume", offset_of!(AirU, volume)),
            ("fog_light", offset_of!(AirU, fog_light)),
            ("glow_from", offset_of!(AirU, glow_from)),
            ("glow_to", offset_of!(AirU, glow_to)),
            ("glow_light", offset_of!(AirU, glow_light)),
        ];
        assert_eq!(members.len(), ours.len());
        for (m, (name, offset)) in members.iter().zip(ours) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
    }
}
