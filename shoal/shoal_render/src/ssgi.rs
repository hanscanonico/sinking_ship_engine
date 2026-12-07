//! Screen-space global illumination (ADR 0036): one bounce of diffuse light at half size. A few
//! cosine-distributed rays a pixel marched a few metres through the nearest-depth pyramid; what
//! they meet read from the history at the mip of the cone each stands for; four edge-aware
//! blurs (two at Low). The lit pass takes the bounce where the rays met something and the sky's
//! or the room probe's irradiance (`probe_sh.rs`) for the share that met nothing. The history
//! carries the last frame's bounce, so light bounces again frame after frame.

use crate::screen::{run, target, Common, Kit};
use crate::timing::GpuTimer;

/// How much of the bounce shows, 0 to 1.
pub const GI_STRENGTH: f32 = 1.0;
/// How far a ray reaches, metres.
pub const GI_REACH: f32 = 4.0;
/// How far behind a surface a ray may pass and still be taken to meet it, metres.
pub const GI_THICKNESS: f32 = 0.5;
/// The history's mip a ray reads at the least (its 4x4 cells: stable, cheap).
pub const GI_FIRST_MIP: f32 = 2.0;
/// How strongly the room probe's irradiance lights what is inside its room, 0 to 1.
pub const PROBE_IRRADIANCE: f32 = 1.0;
/// The most blurs a quality may ask for.
pub(crate) const MAX_BLURS: u32 = 4;

/// The mean light the rays met (rgb, pre-exposed) and the share that met something (a).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(crate) struct Pipes {
    trace: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, kit: &Kit) -> Pipes {
        let module = kit.module(device, "ssgi", include_str!("shaders/ssgi.wgsl"));
        Pipes {
            trace: kit.pipeline(device, &module, "fs_ssgi", FORMAT),
            blur: kit.pipeline(device, &module, "fs_ssgi_blur", FORMAT),
        }
    }
}

/// Its half-size targets: traced into `a`, then blurred `a` to `b` and back, across then down,
/// a half pixel apart and then two.
pub(crate) struct Ssgi {
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    trace: wgpu::BindGroup,
    /// Each blur's group, in order: the even ones read `a`, the odd ones `b`.
    blurs: Vec<wgpu::BindGroup>,
}

impl Ssgi {
    pub fn new(
        device: &wgpu::Device,
        kit: &Kit,
        c: &Common,
        history: &wgpu::TextureView,
        half: (u32, u32),
    ) -> Ssgi {
        let a = target(device, "ssgi", half, FORMAT);
        let b = target(device, "ssgi blur", half, FORMAT);
        let blurs = vec![
            kit.group(device, c, &a, [1.0, 0.0, 1.0, 0.0]),
            kit.group(device, c, &b, [0.0, 1.0, 1.0, 0.0]),
            kit.group(device, c, &a, [1.0, 0.0, 2.0, 0.0]),
            kit.group(device, c, &b, [0.0, 1.0, 2.0, 0.0]),
        ];
        Ssgi {
            trace: kit.group(device, c, history, [0.0; 4]),
            blurs,
            a,
            b,
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.a
    }

    pub fn encode(
        &self,
        enc: &mut wgpu::CommandEncoder,
        timer: &GpuTimer,
        p: &Pipes,
        on: bool,
        blurs: u32,
    ) {
        let none = wgpu::Color::TRANSPARENT;
        if !on {
            run(enc, timer, "ssgi", &self.a, None, none);
            return;
        }
        run(
            enc,
            timer,
            "ssgi",
            &self.a,
            Some((&p.trace, &self.trace)),
            none,
        );
        for (k, group) in self
            .blurs
            .iter()
            .take(blurs.min(MAX_BLURS) as usize)
            .enumerate()
        {
            let into = if k % 2 == 0 { &self.b } else { &self.a };
            run(enc, timer, "ssgi blur", into, Some((&p.blur, group)), none);
        }
    }
}
