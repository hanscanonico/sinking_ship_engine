//! Screen-space reflections at half size (ADR 0036), over the probe, sky or window view.

use crate::screen_pass::{run, target, Common, Kit};
use crate::timing::GpuTimer;

pub const SSR_STRENGTH: f32 = 1.0;
/// Metres behind a surface a ray may pass and still meet it.
pub const SSR_THICKNESS: f32 = 0.15;
pub const SSR_THICKNESS_PER_M: f32 = 0.015;
/// One mirror ray stands for the whole lobe: rougher faces (her plank floors) streaked.
pub const SSR_MAX_ROUGHNESS: f32 = 0.35;
pub const SSR_FADE_FROM: f32 = 0.2;

/// Premultiplied by its weight (rgb, pre-exposed), the weight in a.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(crate) struct Pipes {
    trace: wgpu::RenderPipeline,
    filter: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, kit: &Kit) -> Pipes {
        let module = crate::shader(device, "ssr", "ssr");
        Pipes {
            trace: kit.pipeline(device, &module, "fs_ssr", FORMAT),
            filter: kit.pipeline(device, &module, "fs_ssr_filter", FORMAT),
        }
    }
}

/// Traced into `b`, filtered into `a`.
pub(crate) struct Ssr {
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    trace: wgpu::BindGroup,
    filter: wgpu::BindGroup,
}

impl Ssr {
    pub fn new(
        device: &wgpu::Device,
        kit: &Kit,
        c: &Common,
        history: &wgpu::TextureView,
        half: (u32, u32),
    ) -> Ssr {
        let a = target(device, "ssr", half, FORMAT);
        let b = target(device, "ssr trace", half, FORMAT);
        Ssr {
            trace: kit.group(device, c, history, [0.0; 4]),
            filter: kit.group(device, c, &b, [0.0; 4]),
            a,
            b,
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.a
    }

    pub fn encode(&self, enc: &mut wgpu::CommandEncoder, timer: &GpuTimer, p: &Pipes, on: bool) {
        let none = wgpu::Color::TRANSPARENT;
        if !on {
            run(enc, timer, "ssr", &self.a, None, none);
            return;
        }
        run(
            enc,
            timer,
            "ssr",
            &self.b,
            Some((&p.trace, &self.trace)),
            none,
        );
        run(
            enc,
            timer,
            "ssr filter",
            &self.a,
            Some((&p.filter, &self.filter)),
            none,
        );
    }
}
