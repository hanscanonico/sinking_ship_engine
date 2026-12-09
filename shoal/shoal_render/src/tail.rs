//! The frame's tail, once the HDR target is drawn: TAA, the exposure meter, bloom, the tonemap
//! with its grade, and FXAA.

use crate::frame::PostU;
use crate::targets::{BloomChain, Targets};
use crate::{
    fullscreen_pipeline, post, sampler_entry, storage_entry, taa, texture_entry, uniform_entry,
    Antialias, Renderer, HDR_FORMAT,
};

/// Bloom's chain and pipelines, the grade's table, and the tonemap over them.
pub(crate) struct PostGpu {
    /// `PostU`.
    pub uniform: wgpu::Buffer,
    pub bloom: BloomChain,
    bloom_layout: wgpu::BindGroupLayout,
    bloom_down_first: wgpu::RenderPipeline,
    bloom_down: wgpu::RenderPipeline,
    bloom_up: wgpu::RenderPipeline,
    pub grade_lut: post::GradeLut,
    tonemap_pipeline: wgpu::RenderPipeline,
    tonemap_layout: wgpu::BindGroupLayout,
    tonemap_group: wgpu::BindGroup,
}

impl PostGpu {
    pub fn new(
        device: &wgpu::Device,
        output_format: wgpu::TextureFormat,
        targets: &Targets,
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
        let tonemap_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tonemap"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/tonemap.wgsl").into()),
        });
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

        let bloom_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bloom.wgsl").into()),
        });
        let bloom_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[Some(&bloom_layout)],
            immediate_size: 0,
        });
        let bloom_down_first = fullscreen_pipeline(
            device,
            "bloom-down-first",
            &bloom_module,
            &bloom_pl,
            "down",
            HDR_FORMAT,
            None,
        );
        let bloom_down = bloom_down_first.clone();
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
        let grade_lut = post::GradeLut::new(device);
        let tonemap_group = make_tonemap_bind_group(
            device,
            &tonemap_layout,
            targets,
            &bloom,
            linear_clamp,
            &post,
            &grade_lut,
            exposure,
        );
        PostGpu {
            uniform: post,
            bloom,
            bloom_layout,
            bloom_down_first,
            bloom_down,
            bloom_up,
            grade_lut,
            tonemap_pipeline,
            tonemap_layout,
            tonemap_group,
        }
    }

    /// Bloom's chain and the tonemap's group made again over the screen's new targets.
    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        targets: &Targets,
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
        self.tonemap_group = make_tonemap_bind_group(
            device,
            &self.tonemap_layout,
            targets,
            &self.bloom,
            linear_clamp,
            &self.uniform,
            &self.grade_lut,
            exposure,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn make_tonemap_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    targets: &Targets,
    bloom: &BloomChain,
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
                resource: wgpu::BindingResource::TextureView(&targets.hdr_view),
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
        ],
    })
}

impl Renderer {
    /// TAA (its resolve and finishing pass, over the HDR target), exposure metering, bloom, the
    /// tonemap and FXAA to `output`, once the HDR target is drawn.
    pub(crate) fn encode_tail(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        dt: f32,
        taa_frame: &taa::TaaFrame,
    ) {
        if self.antialias == Antialias::Taa {
            self.taa.write(
                &self.ctx.queue,
                taa_frame,
                &self.post_fx,
                (self.width, self.height),
            );
            self.taa.encode(enc, &self.targets.hdr_view, &self.timer);
        }
        self.exposure_gpu
            .meter(&self.ctx.queue, enc, &self.exposure, dt, &self.timer);

        // Bloom: down the chain, then back up adding each level into the one above.
        let levels = self.post_gpu.bloom.mip_views.len();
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
            pass.set_pipeline(if i == 0 {
                &self.post_gpu.bloom_down_first
            } else {
                &self.post_gpu.bloom_down
            });
            pass.set_bind_group(0, &self.post_gpu.bloom.down_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
        for i in (0..levels - 1).rev() {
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

        // Tonemap to the output, or to FXAA's target and FXAA from there to the output.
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
