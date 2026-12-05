//! Screen-space ambient occlusion: half-resolution estimate from the depth prepass, then a
//! depth-aware blur. The result is bound to the frame group for the PBR pass.

use bytemuck::{Pod, Zeroable};

/// Tunables; `enabled = false` leaves the occlusion at 1 everywhere.
#[derive(Clone, Copy, Debug)]
pub struct SsaoSettings {
    pub enabled: bool,
    /// World-space sampling radius, metres.
    pub radius: f32,
    pub intensity: f32,
    /// Depth-proportional bias against self-occlusion on flat surfaces.
    pub bias: f32,
}

impl Default for SsaoSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            radius: 0.7,
            intensity: 0.9,
            bias: 0.002,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SsaoU {
    a: [f32; 4],
    b: [f32; 4],
}

pub(crate) const AO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

struct Targets {
    raw: wgpu::TextureView,
    tmp: wgpu::TextureView,
    ao: wgpu::TextureView,
    ao_group: wgpu::BindGroup,
    blur_h_group: wgpu::BindGroup,
    blur_v_group: wgpu::BindGroup,
    half: (u32, u32),
}

pub(crate) struct Ssao {
    layout: wgpu::BindGroupLayout,
    ao_pipeline: wgpu::RenderPipeline,
    blur_h: wgpu::RenderPipeline,
    blur_v: wgpu::RenderPipeline,
    params: wgpu::Buffer,
    raw_view: wgpu::TextureView,
    tmp_view: wgpu::TextureView,
    pub ao_view: wgpu::TextureView,
    ao_group: wgpu::BindGroup,
    blur_h_group: wgpu::BindGroup,
    blur_v_group: wgpu::BindGroup,
    half: (u32, u32),
    full: (u32, u32),
}

fn half_target(device: &wgpu::Device, label: &str, w: u32, h: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: AO_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

impl Ssao {
    pub fn new(
        device: &wgpu::Device,
        globals: &wgpu::Buffer,
        depth_view: &wgpu::TextureView,
        w: u32,
        h: u32,
    ) -> Self {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ssao"),
            entries: &[
                crate::uniform_entry(0, frag),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                crate::uniform_entry(2, frag),
                crate::texture_entry(3, wgpu::TextureViewDimension::D2),
            ],
        });
        let module = crate::shader(device, "ssao", include_str!("shaders/ssao.wgsl"));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ssao"),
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
                    targets: &[Some(AO_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let ao_pipeline = pipe("fs_ao");
        let blur_h = pipe("fs_blur_h");
        let blur_v = pipe("fs_blur_v");
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ssao params"),
            size: std::mem::size_of::<SsaoU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let t = Self::targets(device, &layout, globals, &params, depth_view, w, h);
        Self {
            layout,
            ao_pipeline,
            blur_h,
            blur_v,
            params,
            raw_view: t.raw,
            tmp_view: t.tmp,
            ao_view: t.ao,
            ao_group: t.ao_group,
            blur_h_group: t.blur_h_group,
            blur_v_group: t.blur_v_group,
            half: t.half,
            full: (w, h),
        }
    }

    fn targets(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        globals: &wgpu::Buffer,
        params: &wgpu::Buffer,
        depth_view: &wgpu::TextureView,
        w: u32,
        h: u32,
    ) -> Targets {
        let half = (w.div_ceil(2).max(1), h.div_ceil(2).max(1));
        let raw = half_target(device, "ssao raw", half.0, half.1);
        let tmp = half_target(device, "ssao blur", half.0, half.1);
        let ao = half_target(device, "ssao", half.0, half.1);
        let group = |input: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ssao"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: globals.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(input),
                    },
                ],
            })
        };
        // The AO pass never reads binding 3; give it the final target so no view is both
        // read and written in one pass.
        Targets {
            ao_group: group(&ao),
            blur_h_group: group(&raw),
            blur_v_group: group(&tmp),
            raw,
            tmp,
            ao,
            half,
        }
    }

    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        globals: &wgpu::Buffer,
        depth_view: &wgpu::TextureView,
        w: u32,
        h: u32,
    ) {
        let t = Self::targets(
            device,
            &self.layout,
            globals,
            &self.params,
            depth_view,
            w,
            h,
        );
        self.raw_view = t.raw;
        self.tmp_view = t.tmp;
        self.ao_view = t.ao;
        self.ao_group = t.ao_group;
        self.blur_h_group = t.blur_h_group;
        self.blur_v_group = t.blur_v_group;
        self.half = t.half;
        self.full = (w, h);
    }

    /// Record the AO and blur passes (or clear to 1 when disabled).
    pub fn encode(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        s: &SsaoSettings,
        fov_y: f32,
    ) {
        let px_per_m = self.full.1 as f32 / (2.0 * (fov_y * 0.5).tan());
        let u = SsaoU {
            a: [px_per_m, s.radius, s.intensity, s.bias],
            b: [
                self.half.0 as f32,
                self.half.1 as f32,
                self.full.0 as f32,
                self.full.1 as f32,
            ],
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&u));
        let pass = |enc: &mut wgpu::CommandEncoder,
                    view: &wgpu::TextureView,
                    draw: Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)>| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ssao"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some((pipe, group)) = draw {
                p.set_pipeline(pipe);
                p.set_bind_group(0, group, &[]);
                p.draw(0..3, 0..1);
            }
        };
        if !s.enabled {
            pass(enc, &self.ao_view, None);
            return;
        }
        pass(
            enc,
            &self.raw_view,
            Some((&self.ao_pipeline, &self.ao_group)),
        );
        pass(
            enc,
            &self.tmp_view,
            Some((&self.blur_h, &self.blur_h_group)),
        );
        pass(enc, &self.ao_view, Some((&self.blur_v, &self.blur_v_group)));
    }
}
