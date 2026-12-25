//! After the HDR target: TAA, exposure, bloom, the upscale (ADR 0063), the tonemap and FXAA.

use crate::debug_view::{DebugGpu, DebugView, Sources};
use crate::frame::PostU;
use crate::lens::LensGpu;
use crate::local::LocalGpu;
use crate::shutter::{self, ShutterGpu};
use crate::targets::{BloomChain, Targets};
use crate::{
    fullscreen_pipeline, post, sampler_entry, storage_entry, taa, texture_entry, uniform_entry,
    Antialias, Renderer, HDR_FORMAT,
};

pub(crate) struct PostGpu {
    /// `PostU`.
    pub uniform: wgpu::Buffer,
    pub bloom: BloomChain,
    bloom_layout: wgpu::BindGroupLayout,
    bloom_down: wgpu::RenderPipeline,
    bloom_up: wgpu::RenderPipeline,
    /// ADR 0096.
    local: LocalGpu,
    pub grade_lut: post::GradeLut,
    tonemap_pipeline: wgpu::RenderPipeline,
    tonemap_layout: wgpu::BindGroupLayout,
    tonemap_group: wgpu::BindGroup,
}

impl PostGpu {
    /// The tonemap reads `upscaled` if any, else the HDR target; bloom always the HDR target.
    pub fn new(
        device: &wgpu::Device,
        output_format: wgpu::TextureFormat,
        targets: &Targets,
        upscaled: Option<&wgpu::TextureView>,
        linear_clamp: &wgpu::Sampler,
        exposure: &wgpu::Buffer,
        (width, height): (u32, u32),
    ) -> PostGpu {
        let tonemap_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tonemap"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                texture_entry(1, wgpu::TextureViewDimension::D2),
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
                uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
                texture_entry(4, wgpu::TextureViewDimension::D3),
                storage_entry(5, wgpu::ShaderStages::FRAGMENT),
                texture_entry(6, wgpu::TextureViewDimension::D2),
            ],
        });
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                sampler_entry(1, wgpu::SamplerBindingType::Filtering),
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let tonemap_module = crate::shader(device, "tonemap", "tonemap");
        let tonemap_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tonemap"),
            bind_group_layouts: &[Some(&tonemap_layout)],
            immediate_size: 0,
        });
        let tonemap_pipeline = fullscreen_pipeline(
            device,
            "tonemap",
            &tonemap_module,
            &tonemap_pl,
            "fs",
            output_format,
            None,
        );

        let bloom_module = crate::shader(device, "bloom", "bloom");
        let bloom_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[Some(&bloom_layout)],
            immediate_size: 0,
        });
        let bloom_down = fullscreen_pipeline(
            device,
            "bloom-down",
            &bloom_module,
            &bloom_pl,
            "down",
            HDR_FORMAT,
            None,
        );
        // Each level mixed with the wider one below it by the blend constant (`BLOOM_SCATTER`).
        let scatter = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::OneMinusConstant,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let bloom_up = fullscreen_pipeline(
            device,
            "bloom-up",
            &bloom_module,
            &bloom_pl,
            "up",
            HDR_FORMAT,
            Some(scatter),
        );
        let post = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post"),
            size: std::mem::size_of::<PostU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bloom = BloomChain::new(device, &bloom_layout, linear_clamp, targets, width, height);
        let scene = (width, height);
        let local = LocalGpu::new(
            device,
            &bloom_layout,
            linear_clamp,
            &targets.hdr_view,
            scene,
        );
        let grade_lut = post::GradeLut::new(device);
        let tonemap_group = make_tonemap_bind_group(
            device,
            &tonemap_layout,
            upscaled.unwrap_or(&targets.hdr_view),
            &bloom,
            local.view(),
            linear_clamp,
            &post,
            &grade_lut,
            exposure,
        );
        PostGpu {
            uniform: post,
            bloom,
            bloom_layout,
            bloom_down,
            bloom_up,
            local,
            grade_lut,
            tonemap_pipeline,
            tonemap_layout,
            tonemap_group,
        }
    }

    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        targets: &Targets,
        upscaled: Option<&wgpu::TextureView>,
        linear_clamp: &wgpu::Sampler,
        exposure: &wgpu::Buffer,
        (width, height): (u32, u32),
    ) {
        self.bloom = BloomChain::new(
            device,
            &self.bloom_layout,
            linear_clamp,
            targets,
            width,
            height,
        );
        self.local.resize(
            device,
            &self.bloom_layout,
            linear_clamp,
            &targets.hdr_view,
            (width, height),
        );
        self.tonemap_group = make_tonemap_bind_group(
            device,
            &self.tonemap_layout,
            upscaled.unwrap_or(&targets.hdr_view),
            &self.bloom,
            self.local.view(),
            linear_clamp,
            &self.uniform,
            &self.grade_lut,
            exposure,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "one argument a binding of the tonemap's group"
)]
fn make_tonemap_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    hdr: &wgpu::TextureView,
    bloom: &BloomChain,
    local: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    post: &wgpu::Buffer,
    grade: &post::GradeLut,
    exposure: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("tonemap"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(hdr),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&bloom.mip_views[0]),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: post.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&grade.view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: exposure.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(local),
            },
        ],
    })
}

impl Renderer {
    /// Without `bloom` (strength 0, none mixed in) its chain is left as it was (ADR 0063).
    pub(crate) fn encode_tail(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        dt: f32,
        taa_frame: &taa::TaaFrame,
        bloom: bool,
        local: bool,
    ) {
        // Before the averaging: cut after it by one frame's jittered depth, an edge boils.
        if let Some(lens) = &self.post_fx.lens {
            let (device, targets) = (&self.ctx.device, &self.targets);
            let gpu = self.lens_gpu.get_or_insert_with(|| {
                LensGpu::new(device, targets, &self.linear_clamp, self.scene)
            });
            let looks = (lens, taa_frame.near);
            gpu.encode(&self.ctx.queue, enc, targets, looks, &self.timer);
        }
        if self.antialias == Antialias::Taa {
            self.taa
                .write(&self.ctx.queue, taa_frame, &self.post_fx, self.scene);
            self.taa.encode(enc, &self.targets.hdr_view, &self.timer);
            if self.post_fx.motion_blur > 0.0 {
                let (device, targets) = (&self.ctx.device, &self.targets);
                let over = shutter::Over {
                    device,
                    taa: self.taa.params(),
                    inputs: Self::taa_inputs(targets, &self.linear_clamp, &self.exposure_gpu),
                    targets,
                    scene: self.scene,
                };
                self.shutter_gpu
                    .get_or_insert_with(|| ShutterGpu::new(device))
                    .encode(enc, &over, &self.timer);
            }
        }
        self.exposure_gpu
            .meter(&self.ctx.queue, enc, &self.exposure, dt, &self.timer);
        if local {
            self.post_gpu.local.encode(enc, &self.timer);
        }

        let levels = if bloom {
            self.post_gpu.bloom.mip_views.len()
        } else {
            0
        };
        for i in 0..levels {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom down"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_gpu.bloom.mip_views[i],
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.timer.render("bloom down"),
                ..Default::default()
            });
            pass.set_pipeline(&self.post_gpu.bloom_down);
            pass.set_bind_group(0, &self.post_gpu.bloom.down_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
        for i in (0..levels.saturating_sub(1)).rev() {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom up"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_gpu.bloom.mip_views[i],
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.timer.render("bloom up"),
                ..Default::default()
            });
            pass.set_pipeline(&self.post_gpu.bloom_up);
            pass.set_blend_constant(wgpu::Color {
                r: post::BLOOM_SCATTER,
                g: post::BLOOM_SCATTER,
                b: post::BLOOM_SCATTER,
                a: post::BLOOM_SCATTER,
            });
            pass.set_bind_group(0, &self.post_gpu.bloom.up_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }

        if let (Some(up), Some(pipe)) = (&self.upscale, &self.upscale_pipe) {
            up.encode(enc, pipe, &self.timer);
        }

        if self.debug_view != DebugView::Off {
            let device = &self.ctx.device;
            let format = self.output_format;
            let gpu = self
                .debug_gpu
                .get_or_insert_with(|| DebugGpu::new(device, format));
            let sources = Sources {
                hdr: &self.targets.hdr_view,
                hiz: self.screen_gpu.hiz_view(),
                normals: &self.targets.normal_view,
                gtao: self.screen_gpu.gtao_view(),
                ssr: self.screen_gpu.ssr_view(),
                ssgi: self.screen_gpu.ssgi_view(),
                contact: self.screen_gpu.contact_view(),
                velocity: &self.targets.velocity_view,
                reactive: &self.targets.reactive_view,
                sea_mask: &self.targets.sea_mask_view,
                local: self.post_gpu.local.view(),
                bloom: &self.post_gpu.bloom.mip_views[0],
                screen: &self.screen_gpu.uniform,
            };
            gpu.encode(
                device,
                &self.ctx.queue,
                enc,
                output,
                self.debug_view,
                &sources,
            );
            return;
        }
        let fxaa = self.antialias == Antialias::Fxaa;
        let tonemapped = if fxaa { &self.fxaa.ldr_view } else { output };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tonemap"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: tonemapped,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: self.timer.render("tonemap"),
            ..Default::default()
        });
        pass.set_pipeline(&self.post_gpu.tonemap_pipeline);
        pass.set_bind_group(0, &self.post_gpu.tonemap_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        if fxaa {
            self.fxaa.encode(enc, output, &self.timer);
        }
    }
}
