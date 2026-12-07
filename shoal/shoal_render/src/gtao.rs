//! Ground-truth ambient occlusion with bent normals (Jimenez et al. 2016, after Intel's XeGTAO;
//! ADR 0036): at half size from the nearest-depth pyramid and the prepass's normals, then two
//! edge-aware blurs. The lit pass takes its visibility, with Jimenez's multi-bounce fit, onto
//! the ambient diffuse light it looks up along the bent normal, and its bent cone against the
//! specular lobe for the specular occlusion (`indirect.wgsl`).

use crate::screen::{run, target, Common, Kit};
use crate::timing::GpuTimer;

/// The radius the hemisphere is searched over, metres.
pub const AO_RADIUS: f32 = 0.6;
/// The outer share of the radius over which an occluder's weight fades to none.
pub const AO_FALLOFF: f32 = 0.6;
/// The power the visibility is raised to (XeGTAO's final value power).
pub const AO_POWER: f32 = 2.2;
/// How much of the occlusion shows, 0 to 1.
pub const AO_STRENGTH: f32 = 1.0;

/// The bent normal (rgb, 0..1) and the visibility (a).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// What a target holds where nothing is occluded: no bent normal, visibility 1.
const NONE: wgpu::Color = wgpu::Color {
    r: 0.5,
    g: 0.5,
    b: 0.5,
    a: 1.0,
};

pub(crate) struct Pipes {
    trace: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, kit: &Kit) -> Pipes {
        let module = kit.module(device, "gtao", include_str!("shaders/gtao.wgsl"));
        Pipes {
            trace: kit.pipeline(device, &module, "fs_gtao", FORMAT),
            blur: kit.pipeline(device, &module, "fs_gtao_blur", FORMAT),
        }
    }
}

/// Its half-size targets: traced into `a`, blurred across into `b` and down back into `a`.
pub(crate) struct Gtao {
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    trace: wgpu::BindGroup,
    across: wgpu::BindGroup,
    down: wgpu::BindGroup,
}

impl Gtao {
    pub fn new(device: &wgpu::Device, kit: &Kit, c: &Common, half: (u32, u32)) -> Gtao {
        let a = target(device, "gtao", half, FORMAT);
        let b = target(device, "gtao blur", half, FORMAT);
        Gtao {
            // The trace reads no input: given `b`, the target it does not write.
            trace: kit.group(device, c, &b, [0.0; 4]),
            across: kit.group(device, c, &a, [1.0, 0.0, 1.0, 0.0]),
            down: kit.group(device, c, &b, [0.0, 1.0, 1.0, 0.0]),
            a,
            b,
        }
    }

    /// What the lit pass reads.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.a
    }

    pub fn encode(&self, enc: &mut wgpu::CommandEncoder, timer: &GpuTimer, p: &Pipes, on: bool) {
        if !on {
            run(enc, timer, "gtao", &self.a, None, NONE);
            return;
        }
        run(
            enc,
            timer,
            "gtao",
            &self.a,
            Some((&p.trace, &self.trace)),
            NONE,
        );
        run(
            enc,
            timer,
            "gtao blur",
            &self.b,
            Some((&p.blur, &self.across)),
            NONE,
        );
        run(
            enc,
            timer,
            "gtao blur",
            &self.a,
            Some((&p.blur, &self.down)),
            NONE,
        );
    }
}
