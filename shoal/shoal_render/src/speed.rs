//! How fast the GPU is, timed on a pass with work like a frame's (ADR 0560).

use std::time::{Duration, Instant};

use crate::{
    fullscreen_pipeline, sampler_entry, shader, texture_entry, GpuContext, HDR_FORMAT as FORMAT,
};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
/// Wider than the caches of any GPU.
const NOISE: u32 = 2048;
/// An idle GPU's clocks are low: it is kept at work this long, and its best round counts.
const WARM: Duration = Duration::from_millis(250);
/// Long enough that the submission and the wait are a small part of a round.
const ROUND_MS: f32 = 6.0;
const MOST_PASSES: u32 = 64;
/// Past this Windows resets a GPU that has not answered.
const PATIENCE: Duration = Duration::from_secs(2);

/// Milliseconds of one 1920x1080 pass, blocking about 0.3 s; None for a GPU too slow to wait for.
pub fn pass_ms(ctx: &GpuContext) -> Option<f32> {
    if ctx.adapter.get_info().device_type == wgpu::DeviceType::Cpu {
        return None;
    }
    let work = Work::new(&ctx.device);
    work.fill(ctx)?;
    let start = Instant::now();
    let mut passes = 1;
    let mut best = f32::INFINITY;
    loop {
        let each = work.round(ctx, passes)? / passes as f32;
        best = best.min(each);
        if start.elapsed() >= WARM {
            return Some(best);
        }
        passes = passes_for(each);
    }
}

fn passes_for(each_ms: f32) -> u32 {
    ((ROUND_MS / each_ms.max(1e-3)).ceil() as u32).clamp(1, MOST_PASSES)
}

struct Work {
    noise: wgpu::TextureView,
    target: wgpu::TextureView,
    filling: wgpu::RenderPipeline,
    timed: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
}

impl Work {
    fn new(device: &wgpu::Device) -> Work {
        let target = |width, height| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("speed"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        };
        let noise = target(NOISE, NOISE);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("speed"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("speed"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                sampler_entry(1, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("speed"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&noise),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let module = shader(device, "speed", "speed");
        let pipeline = |fs: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("speed"),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            fullscreen_pipeline(device, "speed", &module, &layout, fs, FORMAT, None)
        };
        Work {
            filling: pipeline("fs_fill", &[]),
            timed: pipeline("fs", &[Some(&layout)]),
            target: target(WIDTH, HEIGHT),
            noise,
            group,
        }
    }

    fn fill(&self, ctx: &GpuContext) -> Option<()> {
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let mut pass = begin(&mut enc, &self.noise);
        pass.set_pipeline(&self.filling);
        pass.draw(0..3, 0..1);
        drop(pass);
        finished(ctx, enc)
    }

    /// Milliseconds from its submission until the GPU is through it.
    fn round(&self, ctx: &GpuContext, passes: u32) -> Option<f32> {
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        for _ in 0..passes {
            let mut pass = begin(&mut enc, &self.target);
            pass.set_pipeline(&self.timed);
            pass.set_bind_group(0, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
        let start = Instant::now();
        finished(ctx, enc)?;
        Some(start.elapsed().as_secs_f32() * 1000.0)
    }
}

fn begin<'a>(enc: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("speed"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

fn finished(ctx: &GpuContext, enc: wgpu::CommandEncoder) -> Option<()> {
    let sent = ctx.queue.submit([enc.finish()]);
    let wait = wgpu::PollType::Wait {
        submission_index: sent,
        timeout: Some(PATIENCE),
    };
    ctx.device.poll(wait).ok().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_is_long_enough_to_time_and_never_too_long_to_wait_for() {
        assert_eq!(passes_for(0.0), MOST_PASSES);
        assert_eq!(passes_for(0.5), 12);
        assert_eq!(passes_for(6.0), 1);
        assert_eq!(passes_for(900.0), 1);
    }
}
