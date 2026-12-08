//! The open sea (ADR 0033): a JONSWAP spectrum made from a wind, a fetch and a swell, summed on
//! the GPU each frame in three FFT cascades (`ocean_sim`), and the camera-centred grid it
//! displaces. The first cascade's waves are summed on the CPU too (`OceanSettings::waves`), for
//! what floats on the sea drawn.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::ocean_sim::{OceanSim, Strengths};
use crate::ocean_spectrum::{
    self as spec, SeaState, Spectrum, CASCADES, PATCHES, SIZE, SLOPE_BINS,
};

/// The waves the CPU sums: the whole of the first cascade (`ocean_spectrum::SHARED_WAVES`).
pub const MAX_WAVES: usize = spec::SHARED_WAVES;

/// Wind speed ten metres up, m/s: the wind sea's height grows as its square. 6 m/s is the top
/// of Beaufort 3 (a gentle breeze, scattered whitecaps).
pub const WIND_SPEED: f32 = 6.0;
/// How far the wind has blown over open water, metres: a short fetch makes a younger, shorter,
/// lower sea; past about 80 km at 6 m/s the sea is fully developed.
pub const FETCH: f32 = 50_000.0;
/// The long swell from far off: its significant height (m), wavelength (m) and way off the
/// wind's (radians).
pub const SWELL_HEIGHT: f32 = 0.4;
pub const SWELL_WAVELENGTH: f32 = 120.0;
pub const SWELL_ANGLE: f32 = 0.45;
/// The choppy sideways shift (a Gerstner wave's steepness): sharper crests, flatter troughs.
pub const CHOPPINESS: f32 = 0.8;
/// How much foam shows where the surface folds (0…1).
pub const FOAM: f32 = 0.7;
/// The surface foams where its Jacobian (how much the choppy shift squeezes it) falls under
/// `FOAM_BELOW`, whole `FOAM_WIDTH` under that; foam left behind fades to about a third in
/// `FOAM_FADE` seconds of the sea's clock.
pub const FOAM_BELOW: f32 = 0.82;
pub const FOAM_WIDTH: f32 = 0.25;
pub const FOAM_FADE: f32 = 3.0;
/// How strongly a thin crest glows with the light through it (HDRP's scattering colour).
pub const SCATTERING: f32 = 1.0;
/// The seed the waves are drawn from.
pub const SEED: u32 = 1912;

/// The most foam patches drawn at once; more are left out.
pub const MAX_FOAM_PATCHES: usize = 32;

/// A patch of foam lying on the sea, riding its waves: an oriented rectangle round `middle`
/// (world x, z), `size.y` long along `along` (unit, world x, z) and `size.x` across it, where
/// the sea's surface foam shows `surface` strong and its deep foam, the pale water under it,
/// `deep` strong (each 0…1). It lies as a box with its corners rounded off, its rim
/// wandering with the water, fading in over the outer part of its reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoamPatch {
    pub middle: Vec2,
    pub along: Vec2,
    pub size: Vec2,
    pub surface: f32,
    pub deep: f32,
}

/// The most boxes the sea is held off in at once; more are left out.
pub const MAX_DRY_HOLDS: usize = 16;

/// A box of a hull kept dry: where the nearest surface is one drawn on `LAYER_NO_SEA` (her
/// inside), the sea is held off only if its surface there lies within one of these. Outside
/// them, the sea in front of her inside is real sea (a deckhouse gone under), and drawn. The
/// box is `to_local` (world to the box's frame, its middle at the origin) and `half` its
/// half-extents there. With none given, her inside holds the sea off wherever it is nearest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DryHold {
    pub to_local: Mat4,
    pub half: Vec3,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct HoldU {
    to_local: [[f32; 4]; 4],
    half: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct PatchU {
    middle_along: [f32; 4],
    size_strength: [f32; 4],
}

/// How the sea looks. Purely visual: the match's water levels come from the sim.
#[derive(Clone, Debug)]
pub struct OceanSettings {
    pub sea_level: f32,
    /// Direction the wind blows towards, in XZ.
    pub wind_dir: Vec2,
    /// Wind speed ten metres up, m/s.
    pub wind_speed: f32,
    /// How far the wind has blown over open water, metres.
    pub fetch: f32,
    /// The long swell's significant height (m), wavelength (m) and way off the wind's (rad).
    pub swell_height: f32,
    pub swell_wavelength: f32,
    pub swell_angle: f32,
    /// The choppy sideways shift: 0 none, 1 the first cascade's crests about to fold.
    pub choppiness: f32,
    /// The seed the waves are drawn from: the same seed, the same sea.
    pub seed: u32,
    pub deep_color: Vec3,
    pub scatter_color: Vec3,
    /// How strongly thin crests glow with the light through them.
    pub scattering: f32,
    /// How much foam shows where the surface folds (0…1).
    pub foam: f32,
    /// Roughness of the ripples finer than the finest cascade (a few centimetres).
    pub roughness: f32,
    /// Wave height fades out between these distances from the camera (anti-aliasing).
    pub fade_start: f32,
    pub fade_end: f32,
}

impl Default for OceanSettings {
    fn default() -> Self {
        Self {
            sea_level: 0.0,
            wind_dir: Vec2::new(1.0, 0.35).normalize(),
            wind_speed: WIND_SPEED,
            fetch: FETCH,
            swell_height: SWELL_HEIGHT,
            swell_wavelength: SWELL_WAVELENGTH,
            swell_angle: SWELL_ANGLE,
            choppiness: CHOPPINESS,
            seed: SEED,
            deep_color: Vec3::new(0.008, 0.035, 0.05),
            scatter_color: Vec3::new(0.05, 0.32, 0.30),
            scattering: SCATTERING,
            foam: FOAM,
            roughness: 0.05,
            fade_start: 400.0,
            fade_end: 2500.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct OceanU {
    /// Per cascade: its patch (m), its texel (m), 1 / its patch, 0.
    cascades: [[f32; 4]; CASCADES],
    /// The slope variance of every wave shorter than `SLOPE_LONGEST / √2^j`, four a vec4.
    slopes: [[f32; 4]; SLOPE_BINS / 4],
    /// xy the way the wind blows, z the sea's significant height, w the scattering's strength.
    wind: [f32; 4],
    deep: [f32; 4],
    shallow: [f32; 4],
    params: [f32; 4],
    patches: [PatchU; MAX_FOAM_PATCHES],
    /// x: how many patches.
    patch_count: [f32; 4],
    holds: [HoldU; MAX_DRY_HOLDS],
    /// x: how many dry holds.
    hold_count: [f32; 4],
}

/// One wave of the first cascade, as the CPU sums it: height `amplitude · sin(k dir·x − omega
/// t + phase)`, shifted sideways `steepness · amplitude · dir · cos(…)` (a Gerstner wave).
#[derive(Clone, Copy, Debug)]
pub struct Wave {
    pub dir: Vec2,
    pub k: f32,
    pub omega: f32,
    pub amplitude: f32,
    pub steepness: f32,
    pub phase: f32,
}

impl OceanSettings {
    /// What makes the waves.
    pub fn sea_state(&self) -> SeaState {
        SeaState {
            wind_dir: self.wind_dir,
            wind_speed: self.wind_speed,
            fetch: self.fetch,
            swell_height: self.swell_height,
            swell_wavelength: self.swell_wavelength,
            swell_angle: self.swell_angle,
            seed: self.seed,
        }
    }

    /// The sea's spectrum, made once for these settings and kept.
    pub fn spectrum(&self) -> Arc<Spectrum> {
        spec::spectrum(&self.sea_state())
    }

    /// The first cascade's waves, largest first: every wave the GPU draws longer than about
    /// 6 m, exactly. What they leave out (the two shorter cascades) stands
    /// `Spectrum::unshared_rms` high, about 4.7 cm by default.
    pub fn waves(&self) -> Vec<Wave> {
        self.spectrum()
            .shared
            .iter()
            .map(|c| Wave {
                dir: c.dir,
                k: c.k,
                omega: c.omega,
                amplitude: c.amplitude,
                steepness: self.choppiness,
                phase: c.phase,
            })
            .collect()
    }

    /// Height of the visual sea at `xz` and time `t` (approximate: the first cascade alone,
    /// without its sideways shift), for floating cameras and spray.
    pub fn height_at(&self, xz: Vec2, t: f32) -> f32 {
        self.sea_level
            + self
                .spectrum()
                .shared
                .iter()
                .map(|w| w.amplitude * (w.k * w.dir.dot(xz) - w.omega * t + w.phase).sin())
                .sum::<f32>()
    }

    fn strengths(&self) -> Strengths {
        Strengths {
            choppiness: self.choppiness,
            foam_below: FOAM_BELOW,
            foam_width: FOAM_WIDTH,
            foam_fade: FOAM_FADE,
        }
    }

    pub(crate) fn uniform_with(&self, foam: &[FoamPatch], dry: &[DryHold]) -> OceanU {
        let mut holds = [HoldU::default(); MAX_DRY_HOLDS];
        let held = dry.len().min(MAX_DRY_HOLDS);
        for (u, d) in holds.iter_mut().zip(dry) {
            u.to_local = d.to_local.to_cols_array_2d();
            u.half = d.half.max(Vec3::ZERO).extend(0.0).into();
        }
        let mut patches = [PatchU::default(); MAX_FOAM_PATCHES];
        let shown = foam.len().min(MAX_FOAM_PATCHES);
        for (u, f) in patches.iter_mut().zip(foam) {
            let along = f.along.normalize_or(Vec2::X);
            u.middle_along = [f.middle.x, f.middle.y, along.x, along.y];
            u.size_strength = [
                f.size.x.max(0.0),
                f.size.y.max(0.0),
                f.surface.clamp(0.0, 1.0),
                f.deep.clamp(0.0, 1.0),
            ];
        }
        let spectrum = self.spectrum();
        let mut slopes = [[0.0f32; 4]; SLOPE_BINS / 4];
        for (j, v) in spectrum.slope_table.iter().enumerate() {
            slopes[j / 4][j % 4] = *v;
        }
        let wind = self.wind_dir.normalize_or(Vec2::X);
        OceanU {
            cascades: PATCHES.map(|p| [p, p / SIZE as f32, 1.0 / p, 0.0]),
            slopes,
            wind: [wind.x, wind.y, spectrum.significant_height, self.scattering],
            deep: self.deep_color.extend(0.0).into(),
            shallow: self.scatter_color.extend(self.foam).into(),
            params: [
                self.sea_level,
                self.fade_start,
                self.fade_end,
                self.roughness,
            ],
            patches,
            patch_count: [shown as f32, 0.0, 0.0, 0.0],
            holds,
            hold_count: [held as f32, 0.0, 0.0, 0.0],
        }
    }
}

/// A polar grid round the origin: dense near the centre, rings growing geometrically to `radius`.
pub(crate) fn polar_grid(radius: f32, segments: u32) -> (Vec<[f32; 2]>, Vec<u32>) {
    let mut radii = vec![0.0f32];
    let mut r = 0.25f32;
    while r < radius {
        radii.push(r);
        r *= 1.035;
        r += 0.02;
    }
    radii.push(radius);
    let mut verts = vec![[0.0, 0.0]];
    for &ri in &radii[1..] {
        for s in 0..segments {
            let a = s as f32 / segments as f32 * std::f32::consts::TAU;
            verts.push([ri * a.cos(), ri * a.sin()]);
        }
    }
    let mut idx = Vec::new();
    // Centre fan.
    for s in 0..segments {
        let a = 1 + s;
        let b = 1 + (s + 1) % segments;
        idx.extend_from_slice(&[0, b, a]);
    }
    for ring in 0..(radii.len() as u32 - 2) {
        let base = 1 + ring * segments;
        let next = base + segments;
        for s in 0..segments {
            let s1 = (s + 1) % segments;
            let (a, b, c, d) = (base + s, base + s1, next + s, next + s1);
            idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    (verts, idx)
}

/// The sea's shader after `common.wgsl`: where it meets her (ADR 0048), then the sea.
pub(crate) fn ocean_source() -> String {
    format!(
        "{}\n{}",
        include_str!("shaders/sea_contact.wgsl"),
        include_str!("shaders/ocean.wgsl")
    )
}

/// How far the sea's grid reaches, metres: far enough that the sky shows under its rim for
/// less than a pixel from any height the eye goes to (the horizon is blended into the sky in
/// the shader, `HORIZON_BLEND`).
const GRID_RADIUS: f32 = 100_000.0;

/// The sea's GPU side: its sum (`OceanSim`), pipeline, grid and uniform.
pub(crate) struct OceanGpu {
    sim: OceanSim,
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
}

impl OceanGpu {
    /// `scene_depth` is the prepass depth's copy (`Targets::scene_depth_view`): what stands
    /// behind the sea, for the foam where it meets her.
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        sea_mask: &wgpu::TextureView,
        scene_depth: &wgpu::TextureView,
    ) -> Self {
        use wgpu::util::DeviceExt;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let cascades = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vf,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocean"),
            entries: &[
                crate::uniform_entry(0, vf),
                crate::texture_entry(1, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                cascades(3),
                cascades(4),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: vf,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ocean"),
            size: std::mem::size_of::<OceanU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The cascades tile: repeat. Their mips are chosen in the shader, by the pixel's (or
        // the grid cell's) reach on the water.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ocean cascades"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let sim = OceanSim::new(device);
        let bind_group = Self::group(
            device,
            &layout,
            &uniform,
            sea_mask,
            scene_depth,
            &sim,
            &sampler,
        );
        let module = crate::shader(device, "ocean", &ocean_source());
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ocean"),
            bind_group_layouts: &[Some(frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ocean"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 8,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(crate::HDR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let (verts, idx) = polar_grid(GRID_RADIUS, 256);
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocean grid"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocean grid"),
            contents: bytemuck::cast_slice(&idx),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            sim,
            pipeline,
            vertices,
            indices,
            index_count: idx.len() as u32,
            uniform,
            sampler,
            layout,
            bind_group,
        }
    }

    /// The sea's settings and what lies on it, for the frame (and its spectrum, uploaded when
    /// the waves' settings changed).
    pub fn write(
        &self,
        queue: &wgpu::Queue,
        settings: &OceanSettings,
        foam: &[FoamPatch],
        dry: &[DryHold],
    ) {
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&settings.uniform_with(foam, dry)),
        );
        self.sim
            .prepare(queue, settings.spectrum(), settings.strengths());
    }

    /// Records the waves' sum at `time` of the sea's clock: once a frame, before the sea is
    /// drawn.
    pub fn simulate(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        time: f32,
        timer: &crate::timing::GpuTimer,
    ) {
        self.sim.simulate(queue, enc, time, timer);
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        sea_mask: &wgpu::TextureView,
        scene_depth: &wgpu::TextureView,
        sim: &OceanSim,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocean"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(sea_mask),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(scene_depth),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&sim.disp_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&sim.deriv_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// Rebind the sea mask and the prepass depth's copy after the screen targets were rebuilt.
    pub fn set_targets(
        &mut self,
        device: &wgpu::Device,
        sea_mask: &wgpu::TextureView,
        scene_depth: &wgpu::TextureView,
    ) {
        self.bind_group = Self::group(
            device,
            &self.layout,
            &self.uniform,
            sea_mask,
            scene_depth,
            &self.sim,
            &self.sampler,
        );
    }

    /// The cascades' displacement, every mip (the frame's binding 35, ADR 0048).
    pub fn disp_view(&self) -> &wgpu::TextureView {
        &self.sim.disp_view
    }

    /// Linear and repeating, as the cascades tile (the frame's binding 36).
    pub fn sampler(&self) -> &wgpu::Sampler {
        &self.sampler
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, frame: &wgpu::BindGroup) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_waves_never_loop() {
        // The first cascade alone never folds over: the sum of its steepnesses stays under 1.
        let o = OceanSettings::default();
        let sum: f32 = o
            .waves()
            .iter()
            .map(|w| w.steepness * w.k * w.amplitude)
            .sum();
        assert!(sum <= 1.0, "sum of Q*k*A = {sum}");
        assert_eq!(o.waves().len(), MAX_WAVES);
    }

    #[test]
    fn the_cpus_height_is_the_shared_waves() {
        let o = OceanSettings {
            sea_level: 0.3,
            ..Default::default()
        };
        let waves = o.waves();
        let at = Vec2::new(31.0, -7.5);
        let sum: f32 = waves
            .iter()
            .map(|w| w.amplitude * (w.k * w.dir.dot(at) - w.omega * 9.0 + w.phase).sin())
            .sum();
        assert!((o.height_at(at, 9.0) - 0.3 - sum).abs() < 1e-5);
        // A calm-to-moderate sea: its waves a few tens of centimetres high.
        assert!(waves[0].amplitude > 0.03 && waves[0].amplitude < 0.5);
    }

    #[test]
    fn the_uniform_carries_the_spectrum() {
        let o = OceanSettings::default();
        let u = o.uniform_with(&[], &[]);
        let s = o.spectrum();
        assert_eq!(u.cascades[0][0], PATCHES[0]);
        assert_eq!(u.cascades[2][1], PATCHES[2] / SIZE as f32);
        assert_eq!(u.slopes[0][0], s.slope_table[0]);
        assert_eq!(u.slopes[7][3], s.slope_table[SLOPE_BINS - 1]);
        assert_eq!(u.wind[2], s.significant_height);
    }

    /// The sea's uniform as ocean.wgsl lays out its `Ocean` (naga's layout, the module put
    /// together as the renderer does) and as the renderer writes it.
    #[test]
    fn the_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = format!(
            "{}\n{}",
            include_str!("shaders/common.wgsl"),
            ocean_source()
        );
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("ocean: {}", e.emit_to_string(&src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Ocean"))
            .expect("struct Ocean");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<OceanU>()
        );
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("Ocean is a struct");
        };
        let rust = [
            ("cascades", offset_of!(OceanU, cascades)),
            ("slopes", offset_of!(OceanU, slopes)),
            ("wind", offset_of!(OceanU, wind)),
            ("deep", offset_of!(OceanU, deep)),
            ("shallow", offset_of!(OceanU, shallow)),
            ("params", offset_of!(OceanU, params)),
            ("patches", offset_of!(OceanU, patches)),
            ("patch_count", offset_of!(OceanU, patch_count)),
            ("holds", offset_of!(OceanU, holds)),
            ("hold_count", offset_of!(OceanU, hold_count)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
        // The shader's sizes are the spectrum's.
        assert!(src.contains(&format!("const CASCADE_SIZE: f32 = {}.0;", SIZE)));
        assert!(src.contains(&format!(
            "const SLOPE_LONGEST: f32 = {:.1};",
            spec::SLOPE_LONGEST
        )));
    }

    #[test]
    fn grid_faces_up() {
        let (v, idx) = polar_grid(100.0, 32);
        for t in idx.chunks(3) {
            let p: Vec<Vec3> = t
                .iter()
                .map(|&i| Vec3::new(v[i as usize][0], 0.0, v[i as usize][1]))
                .collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            assert!(n.y >= 0.0, "a sea triangle faces down");
        }
    }

    #[test]
    fn foam_patches_are_packed_and_capped() {
        let patch = FoamPatch {
            middle: Vec2::new(3.0, 4.0),
            along: Vec2::new(0.0, 2.0),
            size: Vec2::new(5.0, 8.0),
            surface: 1.5,
            deep: 0.25,
        };
        let u = OceanSettings::default().uniform_with(&[patch; MAX_FOAM_PATCHES + 4], &[]);
        assert_eq!(u.patch_count[0], MAX_FOAM_PATCHES as f32);
        assert_eq!(
            u.patches[0].middle_along,
            [3.0, 4.0, 0.0, 1.0],
            "along made unit"
        );
        assert_eq!(
            u.patches[0].size_strength,
            [5.0, 8.0, 1.0, 0.25],
            "strength 0..1"
        );
        assert_eq!(
            OceanSettings::default().uniform_with(&[], &[]).patch_count[0],
            0.0
        );
    }

    #[test]
    fn dry_holds_are_packed_and_capped() {
        let hold = DryHold {
            to_local: Mat4::from_translation(Vec3::new(-5.0, 0.0, 0.0)),
            half: Vec3::new(10.0, 4.0, -1.0),
        };
        let u = OceanSettings::default().uniform_with(&[], &[hold; MAX_DRY_HOLDS + 3]);
        assert_eq!(u.hold_count[0], MAX_DRY_HOLDS as f32);
        assert_eq!(u.holds[0].to_local[3][0], -5.0);
        assert_eq!(u.holds[0].half, [10.0, 4.0, 0.0, 0.0]);
        assert_eq!(
            OceanSettings::default().uniform_with(&[], &[]).hold_count[0],
            0.0
        );
    }
}
