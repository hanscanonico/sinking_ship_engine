//! The scene drawn at a share of the window's size, brought up to it (ADR 0063): one fullscreen
//! pass from the HDR target to one of the window's size, after bloom and before the tonemap,
//! which reads it in the HDR target's place. At a scale of 1 there is no such pass.

use crate::{fullscreen_pipeline, sampler_entry, texture_entry, HDR_FORMAT};

/// The least render scale a renderer takes: under it the scene is too few pixels to read.
pub const LEAST_RENDER_SCALE: f32 = 0.25;

/// The scene's size for a window of `output` at `scale` (held to `LEAST_RENDER_SCALE` ..= 1):
/// the window's own at 1.
pub(crate) fn scene_size(output: (u32, u32), scale: f32) -> (u32, u32) {
    let scale = held(scale);
    if scale >= 1.0 {
        return output;
    }
    let shrink = |n: u32| ((n as f32 * scale).round() as u32).max(1);
    (shrink(output.0), shrink(output.1))
}

/// A render scale held to what a renderer takes; 1 for one not a number.
pub(crate) fn held(scale: f32) -> f32 {
    if scale.is_nan() {
        1.0
    } else {
        scale.clamp(LEAST_RENDER_SCALE, 1.0)
    }
}

/// The pass's pipeline, made the first time the scene is drawn smaller.
pub(crate) struct UpscalePipe {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl UpscalePipe {
    pub fn new(device: &wgpu::Device) -> UpscalePipe {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("upscale"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                sampler_entry(1, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let module = crate::shader(device, "upscale", "upscale");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("upscale"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = fullscreen_pipeline(device, "upscale", &module, &pl, "fs", HDR_FORMAT, None);
        UpscalePipe { layout, pipeline }
    }
}

/// The window-sized HDR picture the scene is brought up into, and what reads the scene.
pub(crate) struct Upscale {
    pub view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Upscale {
    pub fn new(
        device: &wgpu::Device,
        pipe: &UpscalePipe,
        scene: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        (width, height): (u32, u32),
    ) -> Upscale {
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("upscaled"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("upscale"),
            layout: &pipe.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(scene),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        Upscale { view, group }
    }

    /// The scene brought up into `view`.
    pub fn encode(
        &self,
        enc: &mut wgpu::CommandEncoder,
        pipe: &UpscalePipe,
        timer: &crate::timing::GpuTimer,
    ) {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("upscale"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: timer.render("upscale"),
            ..Default::default()
        });
        pass.set_pipeline(&pipe.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_is_the_windows_size_at_one_and_a_share_of_it_below() {
        assert_eq!(scene_size((1920, 1080), 1.0), (1920, 1080));
        assert_eq!(scene_size((1921, 1081), 1.0), (1921, 1081));
        assert_eq!(scene_size((1920, 1080), 2.0), (1920, 1080));
        assert_eq!(scene_size((1920, 1080), f32::NAN), (1920, 1080));
        assert_eq!(scene_size((1920, 1080), 0.5), (960, 540));
        assert_eq!(scene_size((1920, 1080), 0.75), (1440, 810));
        assert_eq!(scene_size((1920, 1080), 0.0), (480, 270));
        assert_eq!(scene_size((3, 1), 0.25), (1, 1));
    }
}
