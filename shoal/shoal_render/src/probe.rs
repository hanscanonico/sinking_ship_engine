//! One room reflection probe (Unity's EyeReflection): a cube map of the room the eye is in,
//! captured from inside it through the ordinary passes and box-projected onto the room, so a
//! mirror, a pane or a varnished leaf inside a ship mirrors the room at its own brightness
//! rather than black. It lights only what is on `LAYER_INSIDE`; elsewhere the sky does.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// Texels across a face of the probe's cube.
pub const PROBE_SIZE: u32 = 128;
/// Mips of the filtered cube, roughness 0 to 1.
pub const PROBE_MIPS: u32 = 6;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const FILTER_STRIDE: u64 = 256;

/// A room to mirror: where the probe sees from and the box its reflection is projected on.
#[derive(Clone, Copy, Debug)]
pub struct RoomProbe {
    /// Where the cube is captured from: an eye's height over the room's floor.
    pub capture: Vec3,
    /// The room's walls, deckhead and floor.
    pub box_min: Vec3,
    pub box_max: Vec3,
    /// How far in from the box the reflection fades out, metres.
    pub blend: f32,
}

impl RoomProbe {
    /// How far past the room's walls the projection box reaches, so its fade lies outside
    /// them (Unity: EyeReflection.Over).
    pub fn over(&self) -> f32 {
        self.blend + 0.05
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ProbeU {
    box_min: [f32; 4], // w = 1 when a probe is set
    box_max: [f32; 4], // w = mip count
    capture: [f32; 4], // w = blend (m)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FilterU {
    face: f32,
    rough: f32,
    src_size: f32,
    src_mips: f32,
}

/// Where each face of a capture looks and its up. With a right-handed view these make the
/// cube the world mirrored in Z, which `probe_reflection` undoes when it samples.
pub(crate) const FACES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::NEG_Z),
    (Vec3::NEG_Z, Vec3::Y),
    (Vec3::Z, Vec3::Y),
];

pub(crate) struct ProbeGpu {
    pub probe: Option<RoomProbe>,
    raw: wgpu::Texture,
    filtered: wgpu::Texture,
    /// `[mip][face]` render views of the raw capture.
    raw_faces: Vec<Vec<wgpu::TextureView>>,
    filtered_faces: Vec<Vec<wgpu::TextureView>>,
    raw_mip_groups: Vec<wgpu::BindGroup>,
    raw_all_group: wgpu::BindGroup,
    pub depth_view: wgpu::TextureView,
    pub mask_view: wgpu::TextureView,
    /// The prepass's normal target for a face (ADR 0036): written, never read.
    pub normal_view: wgpu::TextureView,
    /// The raw capture with its box-filtered mips, which its irradiance is projected from.
    pub raw_view: wgpu::TextureView,
    pub cube_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub uniform: wgpu::Buffer,
    filter_params: wgpu::Buffer,
    down: wgpu::RenderPipeline,
    ggx: wgpu::RenderPipeline,
}

impl ProbeGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let cube = |label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: PROBE_SIZE,
                    height: PROBE_SIZE,
                    depth_or_array_layers: 6,
                },
                mip_level_count: PROBE_MIPS,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::Cube),
            })
        };
        let raw = cube("probe raw");
        let filtered = cube("probe");
        let faces = |t: &wgpu::Texture| -> Vec<Vec<wgpu::TextureView>> {
            (0..PROBE_MIPS)
                .map(|m| {
                    (0..6)
                        .map(|f| {
                            t.create_view(&wgpu::TextureViewDescriptor {
                                dimension: Some(wgpu::TextureViewDimension::D2),
                                base_mip_level: m,
                                mip_level_count: Some(1),
                                base_array_layer: f,
                                array_layer_count: Some(1),
                                ..Default::default()
                            })
                        })
                        .collect()
                })
                .collect()
        };
        let cube_view = |t: &wgpu::Texture, base: u32, count: u32| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::Cube),
                base_mip_level: base,
                mip_level_count: Some(count),
                ..Default::default()
            })
        };
        let depth_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("probe depth"),
                size: wgpu::Extent3d {
                    width: PROBE_SIZE,
                    height: PROBE_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let mask_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("probe sea mask"),
                size: wgpu::Extent3d {
                    width: PROBE_SIZE,
                    height: PROBE_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::SEA_MASK_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let normal_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("probe normals"),
                size: wgpu::Extent3d {
                    width: PROBE_SIZE,
                    height: PROBE_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::screen::NORMAL_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("probe"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("probe"),
            size: std::mem::size_of::<ProbeU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let filter_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("probe filter"),
            size: FILTER_STRIDE * 6 * PROBE_MIPS as u64 * 2,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frag = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("probe filter"),
            entries: &[
                crate::texture_entry(0, wgpu::TextureViewDimension::Cube),
                crate::sampler_entry(1, wgpu::SamplerBindingType::Filtering),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: frag,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<FilterU>() as u64
                        ),
                    },
                    count: None,
                },
            ],
        });
        let group = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("probe filter"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &filter_params,
                            offset: 0,
                            size: wgpu::BufferSize::new(std::mem::size_of::<FilterU>() as u64),
                        }),
                    },
                ],
            })
        };
        let raw_mip_groups = (0..PROBE_MIPS)
            .map(|m| group(&cube_view(&raw, m, 1)))
            .collect();
        let raw_all_group = group(&cube_view(&raw, 0, PROBE_MIPS));
        // Self-contained: not prefixed with common.wgsl, whose bindings it does not use.
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("probe filter"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/probe_filter.wgsl").into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("probe filter"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let down = pipe("fs_down");
        let ggx = pipe("fs_ggx");
        Self {
            probe: None,
            raw_faces: faces(&raw),
            filtered_faces: faces(&filtered),
            cube_view: cube_view(&filtered, 0, PROBE_MIPS),
            raw_view: cube_view(&raw, 0, PROBE_MIPS),
            normal_view,
            raw,
            filtered,
            raw_mip_groups,
            raw_all_group,
            depth_view,
            mask_view,
            sampler,
            uniform,
            filter_params,
            down,
            ggx,
        }
    }

    /// The render target of one face of the capture.
    pub fn face_view(&self, face: usize) -> &wgpu::TextureView {
        &self.raw_faces[0][face]
    }

    /// Write the probe's uniform: on when a probe is set and has been captured.
    pub fn write(&self, queue: &wgpu::Queue, on: bool) {
        let u = match (self.probe, on) {
            (Some(p), true) => {
                let o = Vec3::splat(p.over());
                ProbeU {
                    box_min: (p.box_min - o).extend(1.0).into(),
                    box_max: (p.box_max + o).extend(PROBE_MIPS as f32).into(),
                    capture: p.capture.extend(p.blend.max(1e-3)).into(),
                }
            }
            _ => ProbeU::zeroed(),
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// After the six faces are captured: mips of the raw capture, then the filtered cube.
    pub fn filter(&self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder) {
        let mut params = vec![0u8; (FILTER_STRIDE * 6 * PROBE_MIPS as u64 * 2) as usize];
        let mut slot = 0usize;
        let mut put = |u: FilterU| {
            let at = slot * FILTER_STRIDE as usize;
            params[at..at + std::mem::size_of::<FilterU>()].copy_from_slice(bytemuck::bytes_of(&u));
            slot += 1;
            (slot - 1) as u32 * FILTER_STRIDE as u32
        };
        let mut jobs = Vec::new();
        for m in 1..PROBE_MIPS {
            for f in 0..6 {
                let off = put(FilterU {
                    face: f as f32,
                    rough: 0.0,
                    src_size: PROBE_SIZE as f32,
                    src_mips: PROBE_MIPS as f32,
                });
                jobs.push((false, m, f, off));
            }
        }
        for m in 1..PROBE_MIPS {
            for f in 0..6 {
                let off = put(FilterU {
                    face: f as f32,
                    rough: m as f32 / (PROBE_MIPS - 1) as f32,
                    src_size: PROBE_SIZE as f32,
                    src_mips: PROBE_MIPS as f32,
                });
                jobs.push((true, m, f, off));
            }
        }
        queue.write_buffer(&self.filter_params, 0, &params);
        for (ggx, m, f, off) in jobs {
            if ggx && m == 1 && f == 0 {
                // Roughness 0 is the capture itself.
                enc.copy_texture_to_texture(
                    self.raw.as_image_copy(),
                    self.filtered.as_image_copy(),
                    wgpu::Extent3d {
                        width: PROBE_SIZE,
                        height: PROBE_SIZE,
                        depth_or_array_layers: 6,
                    },
                );
            }
            let (target, pipe, group) = if ggx {
                (
                    &self.filtered_faces[m as usize][f],
                    &self.ggx,
                    &self.raw_all_group,
                )
            } else {
                (
                    &self.raw_faces[m as usize][f],
                    &self.down,
                    &self.raw_mip_groups[m as usize - 1],
                )
            };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("probe filter"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, group, &[off]);
            pass.draw(0..3, 0..1);
        }
    }
}
