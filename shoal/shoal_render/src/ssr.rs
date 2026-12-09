//! Screen-space reflections (ADR 0036): at half size, the view mirrored in the prepass's
//! shading normal and marched through the nearest-depth pyramid; what it meets read from the
//! history (the last frame's lit colour where that point stood then) at the mip of the cone the
//! face's roughness spreads the mirror over, then smoothed by roughness. The lit pass lays it
//! over the room probe, the sky or a window's view, by how far it believes it: faded at the
//! screen's edges, on misses and toward the roughest faces it reflects on.

use crate::screen::{run, target, Common, Kit};
use crate::timing::GpuTimer;

/// How much of the reflection shows, 0 to 1.
pub const SSR_STRENGTH: f32 = 1.0;
/// How far behind a surface a ray may pass and still be taken to meet it, metres...
pub const SSR_THICKNESS: f32 = 0.15;
/// ...and that much more for each metre the surface lies from the eye.
pub const SSR_THICKNESS_PER_M: f32 = 0.015;
/// The roughest face it reflects on; rougher ones keep the probe's or the sky's alone. One
/// mirror ray stands for the whole lobe, so a face this rough (her cabin floors' planks, 0.35
/// to 0.5) took a sharp, half-size image whose edges ran plank by plank where rays met and
/// missed: bright streaks down her passages. Gloss (glass, wet faces at 0.12, brass at 0.22)
/// keeps it.
pub const SSR_MAX_ROUGHNESS: f32 = 0.35;
/// The roughness it starts to fade from toward `SSR_MAX_ROUGHNESS`.
pub const SSR_FADE_FROM: f32 = 0.2;

/// The reflection premultiplied by its weight (rgb, pre-exposed) and the weight (a).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(crate) struct Pipes {
    trace: wgpu::RenderPipeline,
    filter: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, kit: &Kit) -> Pipes {
        let module = kit.module(device, "ssr", include_str!("shaders/ssr.wgsl"));
        Pipes {
            trace: kit.pipeline(device, &module, "fs_ssr", FORMAT),
            filter: kit.pipeline(device, &module, "fs_ssr_filter", FORMAT),
        }
    }
}

/// Its half-size targets: traced into `b`, filtered into `a`.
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
