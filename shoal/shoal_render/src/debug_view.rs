//! The buffers a frame is drawn from, each shown in the frame's place (ADR 0136).

use crate::{fullscreen_pipeline, uniform_entry};
use bytemuck::{Pod, Zeroable};

/// What the window shows: the frame, or one of the buffers it was drawn from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DebugView {
    #[default]
    Off,
    /// The HDR target through a plain curve: no bloom, grade or tonemap.
    Scene,
    /// Its light in stops from middle grey, false-coloured from -8 (blue) to +8 (red).
    Stops,
    /// Metres ahead on a log scale, 0.25 m to 4 km.
    Depth,
    Normals,
    /// Grey; blue-tinted where the surface is wet-layered.
    Roughness,
    Occlusion,
    BentNormals,
    Reflections,
    Bounce,
    /// Sun red, lamps green.
    Contact,
    /// Hue by direction, brightness by pixels moved; magenta where nothing drew.
    Motion,
    Reactive,
    SeaMask,
    /// The light round each texel the local tonemap reads (ADR 0096).
    Local,
    Bloom,
    /// Every view but the frame, in this order.
    Grid,
}

impl DebugView {
    pub const ALL: [DebugView; 17] = [
        DebugView::Off,
        DebugView::Scene,
        DebugView::Stops,
        DebugView::Depth,
        DebugView::Normals,
        DebugView::Roughness,
        DebugView::Occlusion,
        DebugView::BentNormals,
        DebugView::Reflections,
        DebugView::Bounce,
        DebugView::Contact,
        DebugView::Motion,
        DebugView::Reactive,
        DebugView::SeaMask,
        DebugView::Local,
        DebugView::Bloom,
        DebugView::Grid,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DebugView::Off => "off",
            DebugView::Scene => "scene",
            DebugView::Stops => "stops",
            DebugView::Depth => "depth",
            DebugView::Normals => "normals",
            DebugView::Roughness => "roughness",
            DebugView::Occlusion => "occlusion",
            DebugView::BentNormals => "bent",
            DebugView::Reflections => "reflections",
            DebugView::Bounce => "bounce",
            DebugView::Contact => "contact",
            DebugView::Motion => "motion",
            DebugView::Reactive => "reactive",
            DebugView::SeaMask => "sea_mask",
            DebugView::Local => "local",
            DebugView::Bloom => "bloom",
            DebugView::Grid => "grid",
        }
    }

    pub fn parse(name: &str) -> Option<DebugView> {
        Self::ALL
            .into_iter()
            .find(|v| v.name().eq_ignore_ascii_case(name.trim()))
    }

    pub fn names() -> String {
        Self::ALL.map(DebugView::name).join(", ")
    }

    /// Round the list, `Off` after `Grid`.
    pub fn next(self) -> DebugView {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    /// The grid's tiles, left to right then down.
    pub fn in_grid() -> &'static [DebugView] {
        &Self::ALL[1..Self::ALL.len() - 1]
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|v| *v == self).unwrap_or(0)
    }

    /// Tiles a side of the grid: room for every view but the frame and the grid.
    pub fn tiles() -> u32 {
        let views = Self::ALL.len() - 2;
        (views as f64).sqrt().ceil() as u32
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DebugU {
    view: u32,
    tiles: u32,
    pad: [u32; 2],
}

/// The buffers a debug view reads, in its bindings' order.
pub(crate) struct Sources<'a> {
    pub hdr: &'a wgpu::TextureView,
    pub hiz: &'a wgpu::TextureView,
    pub normals: &'a wgpu::TextureView,
    pub gtao: &'a wgpu::TextureView,
    pub ssr: &'a wgpu::TextureView,
    pub ssgi: &'a wgpu::TextureView,
    pub contact: &'a wgpu::TextureView,
    pub velocity: &'a wgpu::TextureView,
    pub reactive: &'a wgpu::TextureView,
    pub sea_mask: &'a wgpu::TextureView,
    pub local: &'a wgpu::TextureView,
    pub bloom: &'a wgpu::TextureView,
    /// screen.wgsl's `ScreenU`, for its lens.
    pub screen: &'a wgpu::Buffer,
}

/// Made the first time a view is asked for; its group made each frame, as the sources resize.
pub(crate) struct DebugGpu {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
}

const TEXTURES: u32 = 12;

impl DebugGpu {
    pub fn new(device: &wgpu::Device, output: wgpu::TextureFormat) -> DebugGpu {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let mut entries: Vec<wgpu::BindGroupLayoutEntry> = (0..TEXTURES)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: frag,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            })
            .collect();
        entries.push(uniform_entry(TEXTURES, frag));
        entries.push(uniform_entry(TEXTURES + 1, frag));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("debug view"),
            entries: &entries,
        });
        let module = crate::shader(device, "debug view", "debug_view");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("debug view"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = fullscreen_pipeline(device, "debug view", &module, &pl, "fs", output, None);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("debug view"),
            size: std::mem::size_of::<DebugU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        DebugGpu {
            layout,
            pipeline,
            uniform,
        }
    }

    pub fn encode(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        view: DebugView,
        s: &Sources,
    ) {
        let u = DebugU {
            view: view.index() as u32,
            tiles: DebugView::tiles(),
            pad: [0; 2],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let textures = [
            s.hdr, s.hiz, s.normals, s.gtao, s.ssr, s.ssgi, s.contact, s.velocity, s.reactive,
            s.sea_mask, s.local, s.bloom,
        ];
        let mut entries: Vec<wgpu::BindGroupEntry> = textures
            .iter()
            .zip(0..)
            .map(|(t, binding)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(t),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: TEXTURES,
            resource: s.screen.as_entire_binding(),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: TEXTURES + 1,
            resource: self.uniform.as_entire_binding(),
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("debug view"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("debug view"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_view_parses_from_its_name_and_the_list_goes_round() {
        for v in DebugView::ALL {
            assert_eq!(DebugView::parse(v.name()), Some(v));
        }
        assert_eq!(DebugView::parse(" Depth "), Some(DebugView::Depth));
        assert_eq!(DebugView::parse("nothing"), None);
        assert_eq!(DebugView::Off.next(), DebugView::Scene);
        assert_eq!(DebugView::Grid.next(), DebugView::Off);
    }

    #[test]
    fn the_shader_numbers_the_views_as_the_list_does() {
        let src = include_str!("shaders/debug_view.wgsl");
        for (i, v) in DebugView::ALL.iter().enumerate().skip(1) {
            let name = match v {
                DebugView::BentNormals => "BENT".to_string(),
                v => v.name().to_ascii_uppercase(),
            };
            let line = format!("const {name}: u32 = {i}u;");
            assert!(src.contains(&line), "debug_view.wgsl lacks `{line}`");
        }
    }

    #[test]
    fn the_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(&crate::wgsl::source("debug_view"))
            .unwrap_or_else(|e| panic!("debug_view.wgsl: {e}"));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("debug_view.wgsl: {e:?}"));
        assert_eq!(std::mem::size_of::<DebugU>(), 16);
    }

    #[test]
    fn the_grid_holds_every_view_but_the_frame_and_itself() {
        let n = DebugView::tiles() as usize;
        assert!(n * n >= DebugView::ALL.len() - 2);
        assert!((n - 1) * (n - 1) < DebugView::ALL.len() - 2);
        assert_eq!(DebugView::in_grid().first(), Some(&DebugView::Scene));
        assert_eq!(DebugView::in_grid().last(), Some(&DebugView::Bloom));
    }
}
