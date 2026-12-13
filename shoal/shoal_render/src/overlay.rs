//! A hook for drawing over the finished frame (after tonemapping), e.g. a 2D UI.

use crate::Renderer;

impl Renderer {
    /// An sRGB format: write linear values.
    pub fn output_format(&self) -> wgpu::TextureFormat {
        self.output_format
    }

    pub(crate) fn overlay_commands(
        &self,
        view: &wgpu::TextureView,
        overlay: impl FnOnce(&mut OverlayTarget),
    ) -> wgpu::CommandBuffer {
        let mut encoder = self
            .ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("overlay"),
            });
        let step = self.timer.begin_step(&mut encoder, "overlay");
        overlay(&mut OverlayTarget {
            device: &self.ctx.device,
            queue: &self.ctx.queue,
            encoder: &mut encoder,
            view,
            format: self.output_format,
            size: (self.width, self.height),
        });
        self.timer.end_step(&mut encoder, step);
        encoder.finish()
    }
}

/// Its encoder is submitted right after the frame's.
pub struct OverlayTarget<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub view: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    /// Physical pixels.
    pub size: (u32, u32),
}
