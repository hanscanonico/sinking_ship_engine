//! A film's shutter (ADR 0430): what moves is smeared along its way after TAA (`shutter.wgsl`).

use crate::taa::TaaInputs;
use crate::targets::{target, Targets};
use crate::{depth_entry, sampler_entry, texture_entry, uniform_entry, HDR_FORMAT};

/// The longest streak of motion, in the picture's height: a whip of the eye stays readable.
pub(crate) const LONGEST: f32 = 1.0 / 12.0;

/// Pixels a side: half the longest streak spans no more than two tiles beside its own.
pub(crate) fn tile(height: u32) -> u32 {
    (LONGEST * height as f32 / 4.0).floor() as u32 + 2
}

/// The frame it is laid over: `taa` is `Taa::params`, which tells the shutter and its tiles.
pub(crate) struct Over<'a> {
    pub device: &'a wgpu::Device,
    pub taa: &'a wgpu::Buffer,
    pub inputs: TaaInputs<'a>,
    pub targets: &'a Targets,
    pub scene: (u32, u32),
}

/// Its targets, made again with the frame's.
struct Sized {
    moved: wgpu::TextureView,
    tiles: [wgpu::TextureView; 2],
    /// A step's, in the order they are taken.
    groups: [wgpu::BindGroup; 4],
    /// Whether simulated water has a depth of its own in them.
    front: bool,
}

pub(crate) struct ShutterGpu {
    layout: wgpu::BindGroupLayout,
    steps: [(&'static str, wgpu::RenderPipeline); 4],
    sized: Option<Sized>,
}

impl ShutterGpu {
    pub fn new(device: &wgpu::Device) -> ShutterGpu {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let picture = |binding| texture_entry(binding, wgpu::TextureViewDimension::D2);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shutter"),
            entries: &[
                uniform_entry(0, frag),
                picture(1),
                picture(2),
                picture(3),
                depth_entry(4),
                depth_entry(5),
                depth_entry(6),
                sampler_entry(7, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let module = crate::shader(device, "shutter", "shutter");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shutter"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let step = |label: &'static str, entry| {
            let made =
                crate::fullscreen_pipeline(device, label, &module, &pl, entry, HDR_FORMAT, None);
            (label, made)
        };
        ShutterGpu {
            steps: [
                step("shutter moved", "moved"),
                step("shutter fastest", "fastest"),
                step("shutter reaching", "reaching"),
                step("shutter smeared", "smeared"),
            ],
            layout,
            sized: None,
        }
    }

    /// The frame's targets are others now.
    pub fn forget(&mut self) {
        self.sized = None;
    }

    /// Reads the frame copied, writes over it.
    pub fn encode(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        over: &Over,
        timer: &crate::timing::GpuTimer,
    ) {
        let targets = over.targets;
        let front = targets.front_depth_view.is_some();
        let layout = &self.layout;
        let known = self.sized.take().filter(|sized| sized.front == front);
        let s = self
            .sized
            .insert(known.unwrap_or_else(|| Sized::new(layout, over)));
        targets.copy_color(enc);
        let into = [&s.moved, &s.tiles[0], &s.tiles[1], &targets.hdr_view];
        for (((label, pipeline), group), view) in self.steps.iter().zip(&s.groups).zip(into) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: timer.render(label),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

impl Sized {
    fn new(layout: &wgpu::BindGroupLayout, over: &Over) -> Sized {
        let Over {
            device,
            taa,
            inputs,
            targets,
            scene: (width, height),
        } = over;
        let make = |label, width, height| {
            let size = wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            };
            let usage =
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            target(device, label, size, HDR_FORMAT, usage)
        };
        let side = tile(*height);
        let tiled = || make("shutter tiles", width.div_ceil(side), height.div_ceil(side));
        let moved = make("shutter moved", *width, *height);
        let tiles = [tiled(), tiled()];
        let scene = &targets.scene_color_view;
        let front = targets.front_depth_view.as_ref();
        let group = |first, second, third| {
            let entry = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shutter"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: taa.as_entire_binding(),
                    },
                    entry(1, first),
                    entry(2, second),
                    entry(3, third),
                    entry(4, inputs.depth),
                    entry(5, inputs.scene_depth),
                    entry(6, front.unwrap_or(inputs.depth)),
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::Sampler(inputs.sampler),
                    },
                ],
            })
        };
        Sized {
            // A step's own target is bound by none of its slots: the rest take the scene.
            groups: [
                group(inputs.velocity, inputs.reactive, scene),
                group(&moved, scene, scene),
                group(&tiles[0], scene, scene),
                group(scene, &moved, &tiles[1]),
            ],
            moved,
            tiles,
            front: front.is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_reaches_no_further_than_two_tiles_beside_its_own() {
        for height in [360, 720, 900, 1080, 1440, 2160] {
            let reach = LONGEST * height as f32 / 2.0;
            assert!(2.0 * tile(height) as f32 > reach, "{height}");
            assert!(tile(height) as f32 <= reach, "{height}: a coarse one");
        }
        let src = crate::wgsl::source("shutter");
        assert!(src.contains("const TILES_ROUND: i32 = 2;"));
        naga::front::wgsl::parse_str(&src).expect("shutter.wgsl parses");
    }
}
