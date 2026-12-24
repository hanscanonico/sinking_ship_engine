//! A film's lens (ADR 0368): depth of field over the HDR target, before the bloom (`lens.wgsl`).

use crate::targets::Targets;
use crate::{depth_entry, sampler_entry, texture_entry, uniform_entry, HDR_FORMAT};
use bytemuck::{Pod, Zeroable};

/// Off its focus a point spreads over a disc; made at the first frame that asks for one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// Metres from the eye at which all is sharp.
    pub focus: f32,
    /// The disc's width across, in the picture's height, of what is endlessly far.
    pub open: f32,
    /// The disc's width over its height: an anamorphic lens's stands on end.
    pub squeeze: f32,
}

/// The height of a full frame of film, metres: what `Lens::of_stop` opens over.
const FILM_HIGH: f32 = 0.024;

/// The widest disc's radius, in the picture's height.
const WIDEST: f32 = 0.05;

/// The half-size picture and its coarser levels, one a widening of the gather.
const LEVELS: u32 = 4;

/// As `lens.wgsl`'s `TILE`.
const TILE: u32 = 8;

impl Lens {
    /// A lens of `fov_y` radians at an f-number, its disc by the thin lens's law.
    pub fn of_stop(focus: f32, stop: f32, fov_y: f32, squeeze: f32) -> Lens {
        let length = FILM_HIGH * 0.5 / (fov_y * 0.5).tan().max(1e-3);
        let focus = focus.max(length * 2.0);
        let open = length * length / (stop.max(0.1) * (focus - length)) / FILM_HIGH;
        Lens {
            focus,
            open,
            squeeze,
        }
    }

    /// Radius in the picture's height, below 0 nearer than the focus, as `radius_of` has it.
    #[cfg(test)]
    fn disc(&self, metres: f32) -> f32 {
        (self.open * 0.5 * (metres - self.focus) / metres).clamp(-WIDEST, WIDEST)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct LensU {
    focus: [f32; 4],
    size: [f32; 4],
    shape: [f32; 4],
}

impl LensU {
    fn of(lens: &Lens, near: f32, (w, h): (u32, u32)) -> LensU {
        let (w, h) = (w as f32, h as f32);
        LensU {
            focus: [lens.focus, near, lens.open * 0.5 * h, WIDEST * h],
            size: [w, h, 1.0 / w, 1.0 / h],
            shape: [lens.squeeze, 0.0, 0.0, 0.0],
        }
    }
}

struct Step {
    label: &'static str,
    pipeline: wgpu::RenderPipeline,
}

/// Its targets, made again with the frame's.
struct Sized {
    half: (u32, u32),
    levels: Vec<wgpu::TextureView>,
    tiles: [wgpu::TextureView; 2],
    gathered: [wgpu::TextureView; 2],
    filled: [wgpu::TextureView; 2],
    halved: wgpu::BindGroup,
    shrunk: Vec<wgpu::BindGroup>,
    nearest: wgpu::BindGroup,
    reaching: wgpu::BindGroup,
    gather: wgpu::BindGroup,
    fill: wgpu::BindGroup,
    laid: wgpu::BindGroup,
}

pub(crate) struct LensGpu {
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    halved: Step,
    shrunk: Step,
    nearest: Step,
    reaching: Step,
    gathered: Step,
    filled: Step,
    laid: Step,
    sized: Sized,
}

impl LensGpu {
    pub fn new(
        device: &wgpu::Device,
        targets: &Targets,
        sampler: &wgpu::Sampler,
        scene: (u32, u32),
    ) -> LensGpu {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lens"),
            entries: &[
                uniform_entry(0, frag),
                texture_entry(1, wgpu::TextureViewDimension::D2),
                texture_entry(2, wgpu::TextureViewDimension::D2),
                texture_entry(3, wgpu::TextureViewDimension::D2),
                depth_entry(4),
                sampler_entry(5, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let module = crate::shader(device, "lens", "lens");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lens"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let step = |label: &'static str, entry: &str, outputs: usize| Step {
            label,
            pipeline: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_full_uv"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &vec![Some(HDR_FORMAT.into()); outputs],
                }),
                multiview_mask: None,
                cache: None,
            }),
        };
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lens"),
            size: std::mem::size_of::<LensU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sized = Sized::new(device, &layout, &uniform, targets, sampler, scene);
        LensGpu {
            halved: step("lens halved", "halved", 1),
            shrunk: step("lens shrunk", "shrunk", 1),
            nearest: step("lens nearest", "nearest", 1),
            reaching: step("lens reaching", "reaching", 1),
            gathered: step("lens gathered", "gathered", 2),
            filled: step("lens filled", "filled", 2),
            laid: step("lens laid", "laid", 1),
            uniform,
            layout,
            sized,
        }
    }

    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        targets: &Targets,
        sampler: &wgpu::Sampler,
        scene: (u32, u32),
    ) {
        let (layout, uniform) = (&self.layout, &self.uniform);
        self.sized = Sized::new(device, layout, uniform, targets, sampler, scene);
    }

    /// Reads the frame copied, writes over it.
    pub fn encode(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        targets: &Targets,
        (lens, near): (&Lens, f32),
        timer: &crate::timing::GpuTimer,
    ) {
        let u = LensU::of(lens, near, self.sized.half);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        targets.copy_color(enc);
        let s = &self.sized;
        let mut run = |step: &Step, group: &wgpu::BindGroup, into: &[&wgpu::TextureView]| {
            let attachments: Vec<_> = into
                .iter()
                .map(|view| {
                    Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })
                })
                .collect();
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(step.label),
                color_attachments: &attachments,
                timestamp_writes: timer.render(step.label),
                ..Default::default()
            });
            pass.set_pipeline(&step.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        run(&self.halved, &s.halved, &[&s.levels[0]]);
        for (group, into) in s.shrunk.iter().zip(&s.levels[1..]) {
            run(&self.shrunk, group, &[into]);
        }
        run(&self.nearest, &s.nearest, &[&s.tiles[0]]);
        run(&self.reaching, &s.reaching, &[&s.tiles[1]]);
        run(&self.gathered, &s.gather, &[&s.gathered[0], &s.gathered[1]]);
        run(&self.filled, &s.fill, &[&s.filled[0], &s.filled[1]]);
        run(&self.laid, &s.laid, &[&targets.hdr_view]);
    }
}

impl Sized {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        targets: &Targets,
        sampler: &wgpu::Sampler,
        (width, height): (u32, u32),
    ) -> Sized {
        let half = (width.div_ceil(2).max(1), height.div_ceil(2).max(1));
        let levels = LEVELS.min(half.0.min(half.1).ilog2() + 1);
        let make = |label, (w, h): (u32, u32), mips| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let picture = make("lens half", half, levels);
        let whole = picture.create_view(&Default::default());
        let levels: Vec<_> = (0..levels)
            .map(|level| {
                picture.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let tiled = (half.0.div_ceil(TILE), half.1.div_ceil(TILE));
        let one = |label, size| make(label, size, 1).create_view(&Default::default());
        let two = |label, size| [one(label, size), one(label, size)];
        let tiles = two("lens tiles", tiled);
        let gathered = two("lens gathered", half);
        let filled = two("lens filled", half);
        let scene = &targets.scene_color_view;
        let group = |first, second, third| {
            let entry = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lens"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    entry(1, first),
                    entry(2, second),
                    entry(3, third),
                    entry(4, &targets.depth_view),
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            })
        };
        Sized {
            half,
            // A step's own target is bound by none of its slots: the rest take the scene.
            halved: group(scene, scene, scene),
            shrunk: levels[..levels.len() - 1]
                .iter()
                .map(|level| group(level, scene, scene))
                .collect(),
            nearest: group(&levels[0], scene, scene),
            reaching: group(&tiles[0], scene, scene),
            gather: group(&whole, &tiles[1], scene),
            fill: group(&gathered[0], &gathered[1], &levels[0]),
            laid: group(scene, &filled[0], &filled[1]),
            levels,
            tiles,
            gathered,
            filled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_open_long_lens_blurs_what_is_off_its_focus() {
        // 85 mm at f/1.4, two metres off: an endlessly far light's disc is 2.7 mm wide on film.
        let fov = 2.0 * (0.012f32 / 0.085).atan();
        let lens = Lens::of_stop(2.0, 1.4, fov, 1.0);
        assert!((lens.open * FILM_HIGH - 0.0027).abs() < 0.0002, "{lens:?}");
        assert_eq!(lens.disc(2.0), 0.0);
        assert!(lens.disc(4.0) > 0.0 && lens.disc(1.0) < 0.0);
        assert!(lens.disc(40.0) > lens.disc(4.0));
        assert_eq!(lens.disc(0.05), -WIDEST, "held to the widest");
        let shut = Lens::of_stop(2.0, 16.0, fov, 1.0);
        assert!(shut.open < lens.open / 10.0);
    }

    #[test]
    fn its_uniform_and_tiles_are_the_shaders() {
        let src = crate::wgsl::source("lens");
        let module = naga::front::wgsl::parse_str(&src).expect("lens.wgsl parses");
        let of = |name: &str| {
            let (_, ty) = module
                .types
                .iter()
                .find(|(_, ty)| ty.name.as_deref() == Some(name))
                .expect("the struct");
            match &ty.inner {
                naga::TypeInner::Struct { span, .. } => *span as usize,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(of("Lens"), std::mem::size_of::<LensU>());
        assert!(src.contains(&format!("const TILE: i32 = {TILE};")));
    }
}
