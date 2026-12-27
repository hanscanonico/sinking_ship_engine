//! Contact shadows (ADR 0036): a short depth march toward the sun and the nearest strong lamp.

use crate::screen_pass::{run, target, Common, Kit};
use crate::timing::GpuTimer;

/// 0 to 1.
pub const CONTACT_STRENGTH: f32 = 1.0;
/// Metres.
pub const CONTACT_SUN_REACH: f32 = 0.35;
/// Metres, at most most of the way to the lamp.
pub const CONTACT_LAMP_REACH: f32 = 0.25;
/// Metres behind a surface the march may pass and still be in its shadow.
pub const CONTACT_THICKNESS: f32 = 0.08;
/// Metres off its face the march sets out.
pub const CONTACT_LIFT: f32 = 0.01;

/// The sun's visibility (r) and the lamp's (g).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;

pub(crate) struct Pipes {
    march: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, kit: &Kit) -> Pipes {
        let module = crate::shader(device, "contact", "contact");
        Pipes {
            march: kit.pipeline(device, &module, "fs_contact", FORMAT),
        }
    }
}

pub(crate) struct Contact {
    out: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Contact {
    pub fn new(device: &wgpu::Device, kit: &Kit, c: &Common, size: (u32, u32)) -> Contact {
        Contact {
            // It reads no input: given the normal target, which it does not write.
            group: kit.group(device, c, c.normal, [0.0; 4]),
            out: target(device, "contact shadows", size, FORMAT),
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.out
    }

    pub fn encode(&self, enc: &mut wgpu::CommandEncoder, timer: &GpuTimer, p: &Pipes, on: bool) {
        let lit = wgpu::Color::WHITE;
        let draw = on.then_some((&p.march, &self.group));
        run(enc, timer, "contact shadows", &self.out, draw, lit);
    }
}
