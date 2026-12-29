//! How fast the GPU is, timed on a pass with work like a frame's (ADR 0560).

use crate::bind;
use crate::raster;
use crate::texture::{self, flat, DRAWN_AND_READ};
use shoal_os::time::{Duration, Instant};

use crate::{fullscreen_pipeline, shader, GpuContext, HDR_FORMAT as FORMAT};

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
    #[cfg(target_family = "wasm")]
    if let Some(timed) = TIMED.get() {
        return Some(*timed);
    }
    let work = Work::new(&ctx.device);
    finished(ctx, work.filled(ctx))?;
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

#[cfg(target_family = "wasm")]
static TIMED: std::sync::OnceLock<f32> = std::sync::OnceLock::new();

/// For [`pass_ms`] in a browser, which answers only a worker that is let go: once, at the start.
#[cfg(target_family = "wasm")]
pub async fn time_passes(ctx: &GpuContext) {
    let work = Work::new(&ctx.device);
    through(ctx, work.filled(ctx)).await;
    let start = Instant::now();
    let (mut passes, mut best) = (1, f32::MAX);
    while start.elapsed() < WARM {
        let round = Instant::now();
        through(ctx, work.passed(ctx, passes)).await;
        let each = round.elapsed().as_secs_f32() * 1000.0 / passes as f32;
        best = best.min(each);
        passes = passes_for(each);
    }
    let _ = TIMED.set(best);
}

/// Submitted, and awaited until the GPU is through it.
#[cfg(target_family = "wasm")]
async fn through(ctx: &GpuContext, enc: wgpu::CommandEncoder) {
    use std::sync::{Arc, Mutex, PoisonError};
    use std::task::{Poll, Waker};

    #[derive(Default)]
    struct Done(bool, Option<Waker>);

    ctx.queue.submit([enc.finish()]);
    let done = Arc::new(Mutex::new(Done::default()));
    let tell = Arc::clone(&done);
    ctx.queue.on_submitted_work_done(move || {
        let mut done = tell.lock().unwrap_or_else(PoisonError::into_inner);
        let waiting = std::mem::replace(&mut *done, Done(true, None)).1;
        drop(done);
        waiting.into_iter().for_each(Waker::wake);
    });
    std::future::poll_fn(|cx| {
        let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
        done.1 = Some(cx.waker().clone());
        if done.0 {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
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
            let size = flat(width, height);
            texture::target(device, "speed", size, FORMAT, DRAWN_AND_READ)
        };
        let noise = target(NOISE, NOISE);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..texture::linear("speed")
        });
        let layout = bind::layout(
            device,
            "speed",
            &[
                bind::FRAGMENT.texture(0, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.sampler(1),
            ],
        );
        let group = bind::group(
            device,
            "speed",
            &layout,
            &[bind::view(0, &noise), bind::sampler(1, &sampler)],
        );
        let module = shader(device, "speed", "speed");
        let pipeline = |fs: &str, groups: &[&wgpu::BindGroupLayout]| {
            let layout = bind::pipeline_layout(device, "speed", groups);
            fullscreen_pipeline(device, "speed", &module, &layout, fs, FORMAT, None)
        };
        Work {
            filling: pipeline("fs_fill", &[]),
            timed: pipeline("fs", &[&layout]),
            target: target(WIDTH, HEIGHT),
            noise,
            group,
        }
    }

    fn filled(&self, ctx: &GpuContext) -> wgpu::CommandEncoder {
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let mut pass = begin(&mut enc, &self.noise);
        pass.set_pipeline(&self.filling);
        pass.draw(0..3, 0..1);
        drop(pass);
        enc
    }

    fn passed(&self, ctx: &GpuContext, passes: u32) -> wgpu::CommandEncoder {
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        for _ in 0..passes {
            let mut pass = begin(&mut enc, &self.target);
            raster::cover(&mut pass, &self.timed, &self.group);
        }
        enc
    }

    /// Milliseconds from its submission until the GPU is through it.
    fn round(&self, ctx: &GpuContext, passes: u32) -> Option<f32> {
        let enc = self.passed(ctx, passes);
        let start = Instant::now();
        finished(ctx, enc)?;
        Some(start.elapsed().as_secs_f32() * 1000.0)
    }
}

fn begin<'a>(enc: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    raster::begin(enc, "speed", view, raster::CLEARED, None)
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
