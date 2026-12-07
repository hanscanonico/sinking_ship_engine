//! Contact shadows (ADR 0036): at full size, a short march from each pixel toward the sun and
//! toward the strongest lamp in reach of the eye (`screen::contact_lamp`) through the prepass's
//! depth. The lit pass takes the sun's as the least of it and the cascades', and the lamp's on
//! that lamp's light alone (`lights.wgsl`'s `lamp_contact`): small things sit on what they
//! stand on where the shadow maps are too coarse to show it.

use crate::screen::{run, target, Common, Kit};
use crate::timing::GpuTimer;

/// How dark the contact shadows are, 0 to 1.
pub const CONTACT_STRENGTH: f32 = 1.0;
/// How far toward the sun the march goes, metres.
pub const CONTACT_SUN_REACH: f32 = 0.35;
/// How far toward the lamp it goes, metres (at most most of the way to it).
pub const CONTACT_LAMP_REACH: f32 = 0.25;
/// How far behind a surface the march may pass and still be in its shadow, metres.
pub const CONTACT_THICKNESS: f32 = 0.08;
/// How far off its face the march sets out, metres.
pub const CONTACT_LIFT: f32 = 0.01;

/// The sun's visibility (r) and the lamp's (g).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;

pub(crate) struct Pipes {
    march: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, kit: &Kit) -> Pipes {
        let module = kit.module(device, "contact", include_str!("shaders/contact.wgsl"));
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
