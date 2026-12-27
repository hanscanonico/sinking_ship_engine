//! SSGI at half size (ADR 0036): the history holds last frame's bounce, so light bounces on.

use crate::screen_pass::{run, target, Common, Kit};
use crate::timing::GpuTimer;

pub const GI_STRENGTH: f32 = 1.0;
/// Metres.
pub const GI_REACH: f32 = 4.0;
/// Metres behind a surface a ray may pass and still meet it.
pub const GI_THICKNESS: f32 = 0.5;
/// Its 4x4 cells: stable, cheap.
pub const GI_FIRST_MIP: f32 = 2.0;
pub const PROBE_IRRADIANCE: f32 = 1.0;
pub(crate) const MAX_BLURS: u32 = 4;

/// Mean light met (rgb, pre-exposed), the share that met something in a.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(crate) struct Pipes {
    trace: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, kit: &Kit) -> Pipes {
        let module = crate::shader(device, "ssgi", "ssgi");
        Pipes {
            trace: kit.pipeline(device, &module, "fs_ssgi", FORMAT),
            blur: kit.pipeline(device, &module, "fs_ssgi_blur", FORMAT),
        }
    }
}

/// Traced into `a`, then blurred `a` to `b` and back, across then down.
pub(crate) struct Ssgi {
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    trace: wgpu::BindGroup,
    /// The even ones read `a`, the odd ones `b`.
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
