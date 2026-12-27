//! TAA (ADR 0037) before the tonemap; FXAA after it but before any overlay, so the UI stays sharp.

use crate::bind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Antialias {
    /// The tonemap writes the output itself.
    Off,
    /// FXAA 3.11, its quality preset 15.
    Fxaa,
    /// A still averages `taa::SHOT_SAMPLES` jittered frames of its instant.
    #[default]
    Taa,
}

pub(crate) struct Fxaa {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// The tonemapped frame, in the output's format.
    pub ldr_view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Fxaa {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, w: u32, h: u32) -> Self {
        let layout = bind::layout(
            device,
            "fxaa",
            &[
                bind::FRAGMENT.texture(0, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.sampler(1),
            ],
        );
        let module = crate::shader(device, "fxaa", "fxaa");
        let pl = bind::pipeline_layout(device, "fxaa", &[&layout]);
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
        let group = bind::group(
            device,
            "fxaa",
            layout,
            &[bind::view(0, &view), bind::sampler(1, sampler)],
        );
        (view, group)
    }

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
