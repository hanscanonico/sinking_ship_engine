//! Anti-aliasing. TAA (taa.rs, ADR 0037) works on the HDR picture before the exposure meter,
//! bloom and the tonemap. FXAA, the fallback, runs after the tonemap and before any overlay, so a
//! UI drawn over the frame stays sharp: the tonemap draws into a target of the output's format,
//! and one fullscreen FXAA pass (`shaders/fxaa.wgsl`) reads it and writes the output. Either
//! runs wherever the frame goes: the window, a capture, a benchmark target.

/// Which anti-aliasing a frame gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Antialias {
    /// None: the tonemap writes the output itself.
    Off,
    /// FXAA 3.11, its quality preset 15: one fullscreen pass over the tonemapped frame.
    Fxaa,
    /// Temporal: the projection jittered frame to frame and the frames reprojected and blended,
    /// then sharpened; a still averages `taa::SHOT_SAMPLES` jittered frames of its instant.
    #[default]
    Taa,
}

pub(crate) struct Fxaa {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// The tonemapped frame, in the output's format, which FXAA reads.
    pub ldr_view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Fxaa {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, w: u32, h: u32) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fxaa"),
            entries: &[
                crate::texture_entry(0, wgpu::TextureViewDimension::D2),
                crate::sampler_entry(1, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fxaa"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/fxaa.wgsl").into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fxaa"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = crate::fullscreen_pipeline(device, "fxaa", &module, &pl, "fs", format, None);
        // Bilinear: the search reads between pixels, half a pixel across the edge.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fxaa"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (ldr_view, group) = Self::target(device, &layout, &sampler, format, w, h);
        Self {
            layout,
            pipeline,
            sampler,
            format,
            ldr_view,
            group,
        }
    }

    /// The tonemap's target at a new size.
    pub fn resize(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        (self.ldr_view, self.group) =
            Self::target(device, &self.layout, &self.sampler, self.format, w, h);
    }

    fn target(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        format: wgpu::TextureFormat,
        w: u32,
        h: u32,
    ) -> (wgpu::TextureView, wgpu::BindGroup) {
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("tonemapped"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fxaa"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        (view, group)
    }

    /// The FXAA pass from the tonemapped frame to `output`.
    pub fn encode(
        &self,
        enc: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        timer: &crate::timing::GpuTimer,
    ) {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fxaa"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: timer.render("fxaa"),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
