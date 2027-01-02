//! The open sea (ADR 0033): GPU FFT cascades (`ocean_sim`) displacing a camera-centred grid.

use crate::raster::{self, Raster};
use crate::targets::SceneViews;
use crate::wgsl::Sources;
use crate::{bind, texture};
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::ocean_sim::{OceanSim, Strengths};
use crate::ocean_spectrum::{
    self as spec, SeaState, Spectrum, CASCADES, PATCHES, SIZE, SLOPE_BINS,
};
use crate::wakes::{SeaRead, SeaStir, Wakes};

pub const MAX_WAVES: usize = spec::SHARED_WAVES;

/// Ten metres up, m/s; 7.5 is Beaufort 4 (a moderate breeze, whitecaps fairly often).
const WIND_SPEED: f32 = 7.5;
/// Metres; past about 125 km at 7.5 m/s the sea is fully developed.
const FETCH: f32 = 45_000.0;
/// Metres, metres, radians off the wind's.
const SWELL_HEIGHT: f32 = 0.5;
const SWELL_WAVELENGTH: f32 = 90.0;
const SWELL_ANGLE: f32 = 0.45;
/// A Gerstner wave's steepness: sharper crests, flatter troughs.
const CHOPPINESS: f32 = 0.8;
/// By a real sea's the swell lay smooth, with one fine ripple on it.
const CHOP: f32 = 6.0;
const FOAM: f32 = 0.7;
/// Foam where the Jacobian falls under `FOAM_BELOW`; it fades to a third in `FOAM_FADE` s.
const FOAM_BELOW: f32 = 0.71;
const FOAM_WIDTH: f32 = 0.08;
const FOAM_FADE: f32 = 7.0;
/// As `CAP_FRONT` in `ocean.wgsl`: what is drawn breaking is what leaves foam.
const CAP_FRONT: f32 = 0.9;
/// Of a sea with no `chop_waves`.
const SWELL_FOAM_BELOW: f32 = 0.88;
const SWELL_FOAM_WIDTH: f32 = 0.08;
const SWELL_FOAM_FADE: f32 = 3.5;
/// HDRP's scattering colour's strength: thin crests glow with the light through them.
const SCATTERING: f32 = 1.0;
pub const SEED: u32 = 1912;

pub const MAX_FOAM_PATCHES: usize = 64;

/// `size.y` long along unit `along`, `size.x` across, round `middle` (world x, z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoamPatch {
    pub middle: Vec2,
    pub along: Vec2,
    pub size: Vec2,
    pub surface: f32,
    pub deep: f32,
}

pub const MAX_SEA_RINGS: usize = 8;

/// Waves of a few centimetres going out from where something small met the sea.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaRing {
    /// World x and z.
    pub at: Vec2,
    /// Seconds.
    pub since: f32,
    /// Metres, as they set out.
    pub high: f32,
}

/// With none given, `LAYER_NO_SEA` alone holds the sea off wherever it is the nearest surface.
pub const MAX_DRY_BOXES: usize = 40;

/// ADR 0017, 0066: under `LAYER_NO_SEA` the sea is left out only within one of these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DryBox {
    pub to_local: Mat4,
    pub half: Vec3,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct DryBoxU {
    to_local: [[f32; 4]; 4],
    half: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct PatchU {
    middle_along: [f32; 4],
    size_strength: [f32; 4],
}

/// Purely visual: the match's water levels come from the sim.
#[derive(Clone, Debug)]
pub struct OceanSettings {
    pub sea_level: f32,
    /// Toward which the wind blows, in XZ.
    pub wind_dir: Vec2,
    /// Ten metres up, m/s.
    pub wind_speed: f32,
    /// Metres.
    pub fetch: f32,
    /// Metres, metres, radians off the wind's.
    pub swell_height: f32,
    pub swell_wavelength: f32,
    pub swell_angle: f32,
    /// 0 none, 1 the first cascade's crests about to fold.
    pub choppiness: f32,
    /// How many waves of 6 to 16 m or so it is given: a sea without is a swell with ripples on it.
    pub chop_waves: u32,
    /// What waves of a metre to six have over the wind's, in shares of it; 0 is a real sea's.
    pub chop: f32,
    pub seed: u32,
    pub deep_color: Vec3,
    pub scatter_color: Vec3,
    pub scattering: f32,
    /// 0…1.
    pub foam: f32,
    /// Of the ripples finer than the finest cascade (a few centimetres).
    pub roughness: f32,
    /// Metres from the camera wave height fades out over (anti-aliasing).
    pub fade_start: f32,
    pub fade_end: f32,
    /// How far its water has gone by in XZ (m), and how fast it goes (m/s): a ship held still sails.
    pub gone: Vec2,
    pub going: Vec2,
    /// Metres aft of a hull's stem that another water has its foam: the sea lays none there.
    pub told: f32,
    /// Of a hull's full way: how strong a wash and wake the sea draws of its going.
    pub wash: f32,
    /// The first `MAX_SEA_RINGS` are drawn.
    pub rings: Vec<SeaRing>,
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
            chop_waves: spec::CHOP_WAVES as u32,
            chop: CHOP,
            seed: SEED,
            deep_color: Vec3::new(0.008, 0.035, 0.05),
            scatter_color: Vec3::new(0.05, 0.32, 0.30),
            scattering: SCATTERING,
            foam: FOAM,
            roughness: 0.05,
            fade_start: 400.0,
            fade_end: 2500.0,
            gone: Vec2::ZERO,
            going: Vec2::ZERO,
            told: 0.0,
            wash: 0.0,
            rings: Vec::new(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct OceanU {
    /// Per cascade: its patch (m), its texel (m), 1 / its patch, 0.
    cascades: [[f32; 4]; CASCADES],
    /// `Spectrum::slope_table`, four a vec4.
    slopes: [[f32; 4]; SLOPE_BINS / 4],
    /// xy the way the wind blows, z the sea's significant height, w the scattering's strength.
    wind: [f32; 4],
    deep: [f32; 4],
    shallow: [f32; 4],
    params: [f32; 4],
    patches: [PatchU; MAX_FOAM_PATCHES],
    /// And how many rings.
    patch_count: [f32; 4],
    dry_boxes: [DryBoxU; MAX_DRY_BOXES],
    dry_box_count: [f32; 4],
    /// Where, how long ago, how high.
    rings: [[f32; 4]; MAX_SEA_RINGS],
}

/// Gerstner: shifted sideways `steepness · amplitude · dir · cos(…)` beside its height.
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
    pub fn sea_state(&self) -> SeaState {
        SeaState {
            wind_dir: self.wind_dir,
            wind_speed: self.wind_speed,
            fetch: self.fetch,
            swell_height: self.swell_height,
            swell_wavelength: self.swell_wavelength,
            swell_angle: self.swell_angle,
            chop_waves: self.chop_waves,
            chop: self.chop,
            seed: self.seed,
        }
    }

    pub fn spectrum(&self) -> Arc<Spectrum> {
        spec::spectrum(&self.sea_state())
    }

    /// Every wave the GPU draws over ~6 m, exactly; the rest is `Spectrum::unshared_rms`.
    pub fn waves(&self) -> Vec<Wave> {
        self.choppy(&self.spectrum().shared)
    }

    /// The highest of its waves under ~6 m, for what floats close to the eye.
    pub fn fine_waves(&self) -> Vec<Wave> {
        self.choppy(&self.spectrum().fine)
    }

    fn choppy(&self, waves: &[spec::Component]) -> Vec<Wave> {
        let choppy = |c: &spec::Component| Wave {
            dir: c.dir,
            k: c.k,
            omega: c.omega,
            amplitude: c.amplitude,
            steepness: self.choppiness,
            phase: c.phase - c.k * c.dir.dot(self.gone),
        };
        waves.iter().map(choppy).collect()
    }

    /// Approximate: the first cascade alone, without its sideways shift.
    pub fn height_at(&self, xz: Vec2, t: f32) -> f32 {
        let xz = xz - self.gone;
        self.sea_level
            + self
                .spectrum()
                .shared
                .iter()
                .map(|w| w.amplitude * (w.k * w.dir.dot(xz) - w.omega * t + w.phase).sin())
                .sum::<f32>()
    }

    fn strengths(&self) -> Strengths {
        // Given its chop a sea folds further: a tenth of it lay white by a swell's.
        let (foam_below, foam_width, foam_fade, front) = if self.chop_waves == 0 {
            (SWELL_FOAM_BELOW, SWELL_FOAM_WIDTH, SWELL_FOAM_FADE, 0.0)
        } else {
            (FOAM_BELOW, FOAM_WIDTH, FOAM_FADE, CAP_FRONT)
        };
        Strengths {
            choppiness: self.choppiness,
            foam_below,
            foam_width,
            foam_front: (self.wind_dir.normalize_or(Vec2::X) * front).to_array(),
            foam_fade,
        }
    }

    pub(crate) fn uniform_with(&self, foam: &[FoamPatch], dry: &[DryBox]) -> OceanU {
        let mut dry_boxes = [DryBoxU::default(); MAX_DRY_BOXES];
        let held = dry.len().min(MAX_DRY_BOXES);
        for (u, d) in dry_boxes.iter_mut().zip(dry) {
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
        let mut rings = [[0.0; 4]; MAX_SEA_RINGS];
        for (u, ring) in rings.iter_mut().zip(&self.rings) {
            *u = [ring.at.x, ring.at.y, ring.since.max(0.0), ring.high];
        }
        let ringed = self.rings.len().min(MAX_SEA_RINGS);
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
            patch_count: [shown as f32, ringed as f32, 0.0, 0.0],
            dry_boxes,
            dry_box_count: [held as f32, 0.0, 0.0, 0.0],
            rings,
        }
    }
}

/// Dense near the centre, rings growing geometrically to `radius`.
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

/// Metres: the sky shows under its rim for under a pixel from any height the eye goes to.
const GRID_RADIUS: f32 = 100_000.0;

pub(crate) struct OceanGpu {
    sim: OceanSim,
    wakes: Wakes,
    /// Her water's inside; the open sea's is `lace`.
    pub foam: wgpu::TextureView,
    lace: wgpu::TextureView,
    /// `foam_veil.rs`'s, for her water inside.
    pub veil: wgpu::TextureView,
    froth: wgpu::TextureView,
    /// Water thrown up her plates, and near the eye; the frame's binding 42.
    pub splash: wgpu::TextureView,
    pub pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// The same, but by the shape of a pixel that lies long; the frame's binding 43.
    pub foam_sampler: wgpu::Sampler,
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
}

impl OceanGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame_layout: &wgpu::BindGroupLayout,
        contact: (&wgpu::Buffer, u64),
        scene: &SceneViews,
        sources: &Sources,
    ) -> Self {
        use wgpu::util::DeviceExt;
        let cascades = |binding| bind::BOTH.texture(binding, wgpu::TextureViewDimension::D2Array);
        let filtering = |binding| bind::BOTH.sampler(binding);
        let layout = bind::layout(
            device,
            "ocean",
            &[
                bind::BOTH.uniform(0),
                bind::FRAGMENT.texture(1, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.depth(2, wgpu::TextureViewDimension::D2),
                cascades(3),
                cascades(4),
                filtering(5),
                bind::FRAGMENT.texture(6, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.sampler(7),
                bind::FRAGMENT.texture(10, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.texture(11, wgpu::TextureViewDimension::D2),
                bind::VERTEX.texture(12, wgpu::TextureViewDimension::D2Array),
            ],
        );
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ocean"),
            size: std::mem::size_of::<OceanU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The cascades tile; the shader picks their mips by the pixel's reach on the water.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..texture::linear("ocean cascades")
        });
        let foam_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..texture::linear("sea foam")
        });
        let sim = OceanSim::new(device);
        let wakes = Wakes::new(
            device,
            &SeaRead {
                contact,
                cascades: &sim.disp_view,
                sampler: &sampler,
            },
        );
        let foam = crate::sea_foam::texture(device, queue, "sea foam", crate::sea_foam::picture());
        let lace = crate::sea_foam::texture(device, queue, "sea lace", crate::sea_foam::lace());
        let veil =
            crate::sea_foam::texture(device, queue, "foam veil", crate::foam_veil::picture());
        let froth = crate::sea_foam::texture(device, queue, "froth", crate::sea_foam::froth());
        let thrown = vec![crate::sea_foam::splash(), crate::sea_foam::drops()];
        let splash = crate::sea_foam::layered(device, queue, "splash", thrown);
        let parts = Parts {
            uniform: &uniform,
            sim: &sim,
            sampler: &sampler,
            lace: &lace,
            froth: &froth,
        };
        let bind_group = group(device, &layout, &parts, scene);
        let pipeline = pipeline(device, frame_layout, &layout, sources);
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
            wakes,
            foam,
            lace,
            veil,
            froth,
            splash,
            pipeline,
            vertices,
            indices,
            index_count: idx.len() as u32,
            uniform,
            sampler,
            foam_sampler,
            layout,
            bind_group,
        }
    }

    pub fn pipeline_from(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        sources: &Sources,
    ) -> wgpu::RenderPipeline {
        pipeline(device, frame_layout, &self.layout, sources)
    }

    pub fn write(
        &self,
        queue: &wgpu::Queue,
        settings: &OceanSettings,
        foam: &[FoamPatch],
        dry: &[DryBox],
    ) {
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&settings.uniform_with(foam, dry)),
        );
        self.sim
            .prepare(queue, settings.spectrum(), settings.strengths());
    }

    /// What the wakes are stepped by; the bodies in the sea are [`OceanGpu::stir`]'s.
    pub fn see(&mut self, settings: &OceanSettings, eye: Vec3, hull: bool) {
        self.wakes.eye = eye;
        self.wakes.wind = settings.wind_dir;
        self.wakes.level = settings.sea_level;
        self.wakes.gone = settings.gone;
        self.wakes.going = settings.going;
        self.wakes.hull = hull;
    }

    pub fn stir(&mut self, stirs: &[SeaStir]) {
        self.wakes.stirs.clear();
        self.wakes.stirs.extend_from_slice(stirs);
    }

    /// Its foam and wakes: from rest at the next frame.
    pub fn forget(&self) {
        self.sim.forget();
        self.wakes.forget();
    }

    /// Once a frame, before the sea is drawn.
    pub fn simulate(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        time: f32,
        timer: &crate::timing::GpuTimer,
    ) {
        self.sim.simulate(queue, enc, time, timer);
        self.wakes.simulate(queue, enc, time, timer);
    }

    pub fn set_targets(&mut self, device: &wgpu::Device, scene: &SceneViews) {
        let parts = Parts {
            uniform: &self.uniform,
            sim: &self.sim,
            sampler: &self.sampler,
            lace: &self.lace,
            froth: &self.froth,
        };
        self.bind_group = group(device, &self.layout, &parts, scene);
    }

    /// Every mip; the frame's binding 35 (ADR 0048).
    pub fn disp_view(&self) -> &wgpu::TextureView {
        &self.sim.disp_view
    }

    pub fn face(&self) -> crate::under::SeaFace {
        crate::under::SeaFace {
            leans: self.sim.deriv_view.clone(),
            was: self.sim.was_view.clone(),
            lace: self.lace.clone(),
            froth: self.froth.clone(),
        }
    }

    /// What she heaps the sea up by, every mip; the frame's binding 41.
    pub fn wakes_face(&self) -> &wgpu::TextureView {
        self.wakes.face()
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

fn pipeline(
    device: &wgpu::Device,
    frame_layout: &wgpu::BindGroupLayout,
    layout: &wgpu::BindGroupLayout,
    sources: &Sources,
) -> wgpu::RenderPipeline {
    let module = crate::shader_module::shader_of(device, "ocean", "ocean", sources);
    let pl = bind::pipeline_layout(device, "ocean", &[frame_layout, layout]);
    Raster {
        label: "ocean",
        layout: Some(&pl),
        module: &module,
        vertex: "vs",
        corners: &[Some(wgpu::VertexBufferLayout {
            array_stride: 8,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2],
        })],
        cull: None,
        depth: Some(raster::depth(
            crate::DEPTH_FORMAT,
            true,
            wgpu::CompareFunction::Greater,
        )),
        fragment: Some((
            "fs",
            &[
                Some(crate::HDR_FORMAT.into()),
                Some(crate::targets::VELOCITY_FORMAT.into()),
            ],
        )),
    }
    .made(device)
}

/// The sea's own share of its bind group.
struct Parts<'a> {
    uniform: &'a wgpu::Buffer,
    sim: &'a OceanSim,
    sampler: &'a wgpu::Sampler,
    lace: &'a wgpu::TextureView,
    froth: &'a wgpu::TextureView,
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    parts: &Parts,
    scene: &SceneViews,
) -> wgpu::BindGroup {
    bind::group(
        device,
        "ocean",
        layout,
        &[
            bind::whole(0, parts.uniform),
            bind::view(1, scene.mask),
            bind::view(2, scene.depth),
            bind::view(3, &parts.sim.disp_view),
            bind::view(4, &parts.sim.deriv_view),
            bind::sampler(5, parts.sampler),
            bind::view(6, scene.color),
            bind::sampler(7, scene.sampler),
            bind::view(10, parts.lace),
            bind::view(11, parts.froth),
            bind::view(12, &parts.sim.was_view),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_waves_never_loop() {
        // It folds over where its stretch reaches 1: six standard deviations off.
        let o = OceanSettings::default();
        let var: f32 = o
            .waves()
            .iter()
            .map(|w| (w.steepness * w.k * w.amplitude).powi(2) * 0.5)
            .sum();
        assert!(6.0 * var.sqrt() < 1.0, "stretched by {} rms", var.sqrt());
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
        assert!(waves[0].amplitude > 0.03 && waves[0].amplitude < 0.5);
    }

    #[test]
    fn a_sea_gone_by_has_its_waves_as_far_on() {
        let still = OceanSettings::default();
        let gone = OceanSettings {
            gone: Vec2::new(-40.0, 6.0),
            ..still.clone()
        };
        let at = Vec2::new(12.0, 3.0);
        let then = still.height_at(at - gone.gone, 5.0);
        assert!((gone.height_at(at, 5.0) - then).abs() < 1e-5);
        let sum: f32 = gone
            .waves()
            .iter()
            .map(|w| w.amplitude * (w.k * w.dir.dot(at) - w.omega * 5.0 + w.phase).sin())
            .sum();
        assert!((sum - then).abs() < 1e-3, "{sum}, {then}");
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

    #[test]
    fn the_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = crate::wgsl::source("ocean");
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
            ("dry_boxes", offset_of!(OceanU, dry_boxes)),
            ("dry_box_count", offset_of!(OceanU, dry_box_count)),
            ("rings", offset_of!(OceanU, rings)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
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
    fn rings_are_packed_and_capped_and_a_sea_has_none_of_its_own() {
        let ring = SeaRing {
            at: Vec2::new(3.0, 4.0),
            since: 0.5,
            high: 0.001,
        };
        let sea = OceanSettings {
            rings: vec![ring; MAX_SEA_RINGS + 2],
            ..Default::default()
        };
        let u = sea.uniform_with(&[], &[]);
        assert_eq!(u.patch_count[1], MAX_SEA_RINGS as f32);
        assert_eq!(u.rings[MAX_SEA_RINGS - 1], [3.0, 4.0, 0.5, 0.001]);
        let calm = OceanSettings::default().uniform_with(&[], &[]);
        assert_eq!(calm.patch_count[1], 0.0);
    }

    #[test]
    fn dry_boxes_are_packed_and_capped() {
        let hold = DryBox {
            to_local: Mat4::from_translation(Vec3::new(-5.0, 0.0, 0.0)),
            half: Vec3::new(10.0, 4.0, -1.0),
        };
        let u = OceanSettings::default().uniform_with(&[], &[hold; MAX_DRY_BOXES + 3]);
        assert_eq!(u.dry_box_count[0], MAX_DRY_BOXES as f32);
        assert_eq!(u.dry_boxes[0].to_local[3][0], -5.0);
        assert_eq!(u.dry_boxes[0].half, [10.0, 4.0, 0.0, 0.0]);
        assert_eq!(
            OceanSettings::default()
                .uniform_with(&[], &[])
                .dry_box_count[0],
            0.0
        );
    }
}
