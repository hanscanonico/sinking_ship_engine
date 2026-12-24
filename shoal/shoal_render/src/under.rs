//! The view with the eye in water (ADR 0161): a pass over the HDR target, `under.wgsl`.

use crate::ocean_spectrum::PATCHES;
use crate::targets::Targets;
use crate::{sampler_entry, texture_entry, uniform_entry, HDR_FORMAT};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

/// Metres over the face from which the near plane's corners are clear of it.
pub const CLEAR_OF_FACE: f32 = 0.25;

/// The water the eye is in, or just over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Immersion {
    /// The world height of its face over the eye; the open sea's mean level.
    pub face: f32,
    /// How its face leans along x and z; none for the sea, whose waves drawn are read at the eye.
    pub lean: Option<Vec2>,
    /// Lost a metre, and sent back, linear.
    pub absorb: Vec3,
    pub scatter: Vec3,
    /// 0 to 1, her water inside only: how full of silt it hangs, and how little it stirs the view.
    pub silt: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UnderU {
    inv_view_proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    absorb: [f32; 4],
    scatter: [f32; 4],
    waves: [f32; 4],
}

pub(crate) struct UnderGpu {
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    sea: Sea,
}

/// The sea's cascades and the sampler they tile by.
#[derive(Clone)]
pub(crate) struct Sea {
    pub cascades: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl UnderGpu {
    pub fn new(
        device: &wgpu::Device,
        targets: &Targets,
        sampler: &wgpu::Sampler,
        sea: Sea,
    ) -> UnderGpu {
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let seen = |entry: wgpu::BindGroupLayoutEntry| wgpu::BindGroupLayoutEntry {
            visibility: both,
            ..entry
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("under"),
            entries: &[
                seen(uniform_entry(0, both)),
                seen(texture_entry(1, wgpu::TextureViewDimension::D2)),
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
                seen(sampler_entry(3, wgpu::SamplerBindingType::Filtering)),
                seen(texture_entry(4, wgpu::TextureViewDimension::D2Array)),
                seen(sampler_entry(5, wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let module = crate::shader(device, "under", "under");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("under"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("under"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(HDR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("under"),
            size: std::mem::size_of::<UnderU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = group(device, &layout, &uniform, targets, sampler, &sea);
        UnderGpu {
            uniform,
            layout,
            pipeline,
            group,
            sea,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, targets: &Targets, sampler: &wgpu::Sampler) {
        self.group = group(
            device,
            &self.layout,
            &self.uniform,
            targets,
            sampler,
            &self.sea,
        );
    }

    pub fn write(
        &self,
        queue: &wgpu::Queue,
        water: &Immersion,
        (eye, near): (Vec3, f32),
        vp: Mat4,
        seconds: f32,
    ) {
        let u = UnderU {
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            view_proj: vp.to_cols_array_2d(),
            eye: eye.extend(near).into(),
            absorb: water.absorb.extend(water.face).into(),
            scatter: water.scatter.extend(seconds).into(),
            waves: match water.lean {
                Some(lean) => [lean.x, lean.y, water.silt.clamp(0.0, 1.0), 0.0],
                None => Vec3::from(PATCHES.map(|patch| 1.0 / patch))
                    .extend(1.0)
                    .into(),
            },
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// Reads the frame copied, writes over it; with `sea` the depth before it was is kept.
    pub fn encode(
        &self,
        enc: &mut wgpu::CommandEncoder,
        targets: &Targets,
        sea: bool,
        timer: &crate::timing::GpuTimer,
    ) {
        targets.copy_color(enc);
        if !sea {
            targets.copy_depth(enc);
        }
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("under"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.hdr_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: timer.render("under"),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    targets: &Targets,
    sampler: &wgpu::Sampler,
    sea: &Sea,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("under"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&targets.scene_color_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&targets.scene_depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&sea.cascades),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(&sea.sampler),
            },
        ],
    })
}
