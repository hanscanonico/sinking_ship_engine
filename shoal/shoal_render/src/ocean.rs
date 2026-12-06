//! The open sea: Gerstner wave set made from a wind, and the camera-centred grid it displaces.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

pub const MAX_WAVES: usize = 12;

/// The most foam patches drawn at once; more are left out.
pub const MAX_FOAM_PATCHES: usize = 32;

/// A patch of foam lying on the sea, riding its waves: an oriented rectangle round `middle`
/// (world x, z), `size.y` long along `along` (unit, world x, z) and `size.x` across it, where
/// the sea's surface foam shows `surface` strong and its deep foam, the pale water under it,
/// `deep` strong (each 0…1). Its edges fade, raggedly, over the outer fifth of its size.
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
const GRAVITY: f32 = 9.81;

/// How the sea looks. Purely visual: the match's water levels come from the sim.
#[derive(Clone, Debug)]
pub struct OceanSettings {
    pub sea_level: f32,
    /// Direction the wind blows towards, in XZ.
    pub wind_dir: Vec2,
    /// Height of the largest waves, metres (crest to mean level).
    pub swell_amplitude: f32,
    /// Longest wavelength, metres.
    pub swell_wavelength: f32,
    /// 0..1, how sharp the crests are.
    pub choppiness: f32,
    pub deep_color: Vec3,
    pub scatter_color: Vec3,
    pub foam: f32,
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
            swell_amplitude: 0.55,
            swell_wavelength: 48.0,
            choppiness: 0.55,
            deep_color: Vec3::new(0.008, 0.035, 0.05),
            scatter_color: Vec3::new(0.05, 0.32, 0.30),
            foam: 0.6,
            roughness: 0.08,
            fade_start: 400.0,
            fade_end: 2500.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct WaveU {
    dir_k: [f32; 4],
    amp_q_phase: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct OceanU {
    waves: [WaveU; MAX_WAVES],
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

/// One Gerstner wave, as the shader sums it.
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
    /// A fixed, deterministic spread of waves round the wind: wavelengths halve every two waves,
    /// amplitudes fall with wavelength, directions fan out up to about 45 degrees.
    pub fn waves(&self) -> Vec<Wave> {
        let wind = self.wind_dir.normalize_or(Vec2::X);
        // A fixed hash, so the same settings always give the same sea.
        let rand = |i: usize, salt: u32| -> f32 {
            let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
            x ^= x >> 16;
            x = x.wrapping_mul(0x7FEB_352D);
            x ^= x >> 15;
            x = x.wrapping_mul(0x846C_A68B);
            x ^= x >> 16;
            x as f32 / u32::MAX as f32
        };
        (0..MAX_WAVES)
            .map(|i| {
                // Wavelengths fall by an irrational-ish ratio with jitter, so no two waves line up.
                let jitter = 0.85 + 0.3 * rand(i, 1);
                let wavelength = self.swell_wavelength * 0.71f32.powf(i as f32) * jitter;
                let k = std::f32::consts::TAU / wavelength;
                let amplitude =
                    self.swell_amplitude * (wavelength / self.swell_wavelength).powf(1.15);
                // Long swell follows the wind; shorter waves spread wider round it.
                let spread = 0.25 + 0.9 * (i as f32 / MAX_WAVES as f32);
                let angle = (rand(i, 2) * 2.0 - 1.0) * spread;
                let dir = Vec2::from_angle(angle).rotate(wind);
                // Steepness kept so the sum of Q*k*A stays below 1 (no loops in the surface).
                let steepness = (self.choppiness / (k * amplitude * MAX_WAVES as f32)).min(1.0);
                Wave {
                    dir,
                    k,
                    omega: (GRAVITY * k).sqrt(),
                    amplitude,
                    steepness,
                    phase: rand(i, 3) * std::f32::consts::TAU,
                }
            })
            .collect()
    }

    /// Height of the visual sea at `xz` and time `t` (approximate: ignores the horizontal
    /// Gerstner shift), for floating cameras and spray.
    pub fn height_at(&self, xz: Vec2, t: f32) -> f32 {
        self.sea_level
            + self
                .waves()
                .iter()
                .map(|w| w.amplitude * (w.k * w.dir.dot(xz) - w.omega * t + w.phase).sin())
                .sum::<f32>()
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
        let mut waves = [WaveU::default(); MAX_WAVES];
        let list = self.waves();
        for (u, w) in waves.iter_mut().zip(&list) {
            u.dir_k = [w.dir.x, w.dir.y, w.k, w.omega];
            u.amp_q_phase = [w.amplitude, w.steepness, w.phase, 0.0];
        }
        OceanU {
            waves,
            deep: self.deep_color.extend(list.len() as f32).into(),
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

/// The sea's GPU side: pipeline, grid and uniform.
pub(crate) struct OceanGpu {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    /// The depth prepass's depth, copied before the lit pass draws the sea into it: what stands
    /// behind the sea, for the foam where it meets her (`copy_depth`).
    scene_depth: wgpu::Texture,
}

impl OceanGpu {
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        sea_mask: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) -> Self {
        use wgpu::util::DeviceExt;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocean"),
            entries: &[
                crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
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
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ocean"),
            size: std::mem::size_of::<OceanU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let scene_depth = Self::depth_copy(device, depth);
        let bind_group = Self::group(device, &layout, &uniform, sea_mask, &scene_depth);
        let module = crate::shader(device, "ocean", include_str!("shaders/ocean.wgsl"));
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
        let (verts, idx) = polar_grid(8000.0, 256);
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
            pipeline,
            vertices,
            indices,
            index_count: idx.len() as u32,
            uniform,
            layout,
            bind_group,
            scene_depth,
        }
    }

    /// A texture to copy `depth` into, as large.
    fn depth_copy(device: &wgpu::Device, depth: &wgpu::TextureView) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ocean scene depth"),
            size: depth.texture().size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: crate::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Copy a frame's prepass `depth` for the sea to read: in the lit pass it is the
    /// attachment the sea writes, which a pass cannot also read. Another size (not the
    /// screen's) is left alone.
    pub fn copy_depth(&self, enc: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView) {
        let source = depth.texture();
        if source.size() != self.scene_depth.size() {
            return;
        }
        enc.copy_texture_to_texture(
            source.as_image_copy(),
            self.scene_depth.as_image_copy(),
            source.size(),
        );
    }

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
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        sea_mask: &wgpu::TextureView,
        scene_depth: &wgpu::Texture,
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
                    resource: wgpu::BindingResource::TextureView(
                        &scene_depth.create_view(&Default::default()),
                    ),
                },
            ],
        })
    }

    /// Rebind the sea mask, and remake the depth's copy, after the screen targets were
    /// rebuilt.
    pub fn set_targets(
        &mut self,
        device: &wgpu::Device,
        sea_mask: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) {
        self.scene_depth = Self::depth_copy(device, depth);
        self.bind_group = Self::group(
            device,
            &self.layout,
            &self.uniform,
            sea_mask,
            &self.scene_depth,
        );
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
    fn waves_never_loop() {
        let o = OceanSettings {
            choppiness: 1.0,
            ..Default::default()
        };
        let sum: f32 = o
            .waves()
            .iter()
            .map(|w| w.steepness * w.k * w.amplitude)
            .sum();
        assert!(sum <= 1.0 + 1e-4, "sum of Q*k*A = {sum}");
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
