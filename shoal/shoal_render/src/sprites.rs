//! Sprites: lit, transparent cards drawn after the sky and the sea, back to front (ADR 0011).
//!
//! A sprite is a card `size` metres across at `at`, in one of three shapes: turned to the eye
//! (and by `rotation` about the line of sight), stretched along a world vector and turned
//! about it to face the eye, or lying flat in the plane of a normal. Its picture is any
//! texture the renderer holds, `tile` choosing the part of it shown (a sheet's frame).
//!
//! Cards are matte and lit as the opaque pass lights: the sun (through the cascades' shadows),
//! the sky's irradiance (dimmed inside her, `LAYER_INSIDE` without `LAYER_OPEN_AIR`), and the
//! local lights whose layers they share. A card lit from behind passes on part of the sun, as
//! thin spray and dust do, so with the sun behind it it shines rather than goes dark. `glow` is added after pre-exposure,
//! a share of white on the screen whatever the exposure. Blending is premultiplied alpha over
//! the scene; the depth is tested, never written.

use crate::TextureHandle;
use glam::{Vec3, Vec4};

/// How a sprite's card is laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpriteShape {
    /// Turned to the eye, then by the sprite's rotation about the line of sight.
    Facing,
    /// `size` wide along this world vector, its whole length, centred on `at`, turned about it
    /// to face the eye.
    Stretched(Vec3),
    /// Lying flat in the plane whose (unit) normal this is, turned by the rotation about it.
    Lying(Vec3),
}

/// One card to draw this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// World.
    pub at: Vec3,
    /// Metres across.
    pub size: f32,
    /// Radians.
    pub rotation: f32,
    /// Linear, straight alpha: multiplies the picture.
    pub colour: Vec4,
    /// Added on the screen, as a share of white, whatever the exposure; times the coverage.
    pub glow: Vec3,
    pub shape: SpriteShape,
    pub texture: TextureHandle,
    /// The part of the picture shown: offset (x, y) and size (z, w) in uv.
    pub tile: Vec4,
    /// Rendering layers (`LAYER_*`): which local lights reach it, and whether the sky does.
    pub layers: u32,
}

impl Sprite {
    /// The tile `frame` of a sheet `across` by `down`, read across then down.
    pub fn sheet_tile(frame: u32, across: u32, down: u32) -> Vec4 {
        let (w, h) = (1.0 / across.max(1) as f32, 1.0 / down.max(1) as f32);
        let f = frame % (across.max(1) * down.max(1));
        Vec4::new((f % across) as f32 * w, (f / across) as f32 * h, w, h)
    }

    /// The whole picture.
    pub const WHOLE: Vec4 = Vec4::new(0.0, 0.0, 1.0, 1.0);
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct SpriteU {
    at_size: [f32; 4],
    axis_rotation: [f32; 4],
    colour: [f32; 4],
    glow: [f32; 4],
    tile: [f32; 4],
    /// shape (0 facing, 1 stretched, 2 lying), layers.
    kind: [u32; 4],
}

impl SpriteU {
    fn of(s: &Sprite) -> Self {
        let (shape, axis) = match s.shape {
            SpriteShape::Facing => (0, Vec3::ZERO),
            SpriteShape::Stretched(v) => (1, v),
            SpriteShape::Lying(n) => (2, n.normalize_or(Vec3::Y)),
        };
        SpriteU {
            at_size: s.at.extend(s.size).into(),
            axis_rotation: axis.extend(s.rotation).into(),
            colour: s.colour.into(),
            glow: s.glow.extend(0.0).into(),
            tile: s.tile.into(),
            kind: [shape, s.layers, 0, 0],
        }
    }
}

/// A run of sorted sprites sharing a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub texture: TextureHandle,
    pub start: u32,
    pub count: u32,
}

/// The sprites sorted back to front from `eye`, and the runs of them that share a picture.
pub(crate) fn sorted(sprites: &[Sprite], eye: Vec3, out: &mut Vec<SpriteU>, runs: &mut Vec<Run>) {
    let mut order: Vec<(f32, u32)> = sprites
        .iter()
        .enumerate()
        .filter(|(_, s)| s.size > 0.0 && s.colour.w > 0.0)
        .map(|(i, s)| (s.at.distance_squared(eye), i as u32))
        .collect();
    // Far first; ties in the order given, so a frame draws the same every time.
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    out.clear();
    runs.clear();
    for (_, i) in order {
        let s = &sprites[i as usize];
        match runs.last_mut() {
            Some(r) if r.texture == s.texture => r.count += 1,
            _ => runs.push(Run {
                texture: s.texture,
                start: out.len() as u32,
                count: 1,
            }),
        }
        out.push(SpriteU::of(s));
    }
}

/// The sprites' GPU side: pipeline, instances and a bind group per picture.
pub(crate) struct SpritesGpu {
    pipeline: wgpu::RenderPipeline,
    /// The same, writing its cover into the transparent pass's reactive mask too (ADR 0037).
    reactive_pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    buffer: wgpu::Buffer,
    capacity: u64,
    /// Per texture handle, built when first drawn, rebuilt when the buffer grows.
    groups: Vec<Option<wgpu::BindGroup>>,
    pub pending: Vec<Sprite>,
    scratch: Vec<SpriteU>,
    pub runs: Vec<Run>,
}

impl SpritesGpu {
    pub fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprites"),
            entries: &[
                crate::storage_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                crate::texture_entry(1, wgpu::TextureViewDimension::D2),
                crate::sampler_entry(2, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprites"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let src = format!(
            "{}\n{}\n{}",
            include_str!("shaders/sprites.wgsl"),
            include_str!("shaders/lights.wgsl"),
            include_str!("shaders/shading_models.wgsl")
        );
        let module = crate::shader(device, "sprites", &src);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprites"),
            bind_group_layouts: &[Some(frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let premultiplied = Some(wgpu::BlendState {
            color: blend,
            alpha: blend,
        });
        let make = |label, entry, targets: &[Option<wgpu::ColorTargetState>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let hdr = wgpu::ColorTargetState {
            format: crate::HDR_FORMAT,
            blend: premultiplied,
            write_mask: wgpu::ColorWrites::ALL,
        };
        let reactive = wgpu::ColorTargetState {
            format: crate::taa::REACTIVE_FORMAT,
            blend: premultiplied,
            write_mask: wgpu::ColorWrites::ALL,
        };
        let pipeline = make("sprites", "fs_plain", &[Some(hdr.clone())]);
        let reactive_pipeline = make("sprites reactive", "fs", &[Some(hdr), Some(reactive)]);
        let capacity = 256;
        SpritesGpu {
            pipeline,
            reactive_pipeline,
            layout,
            sampler,
            buffer: Self::buffer(device, capacity),
            capacity,
            groups: Vec::new(),
            pending: Vec::new(),
            scratch: Vec::new(),
            runs: Vec::new(),
        }
    }

    fn buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprites"),
            size: capacity * std::mem::size_of::<SpriteU>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Sorts the pending sprites from `eye`, uploads them and makes the groups their pictures
    /// need. `views` are the renderer's textures, by handle.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        eye: Vec3,
        views: &[Option<&wgpu::TextureView>],
    ) {
        sorted(&self.pending, eye, &mut self.scratch, &mut self.runs);
        if self.scratch.is_empty() {
            return;
        }
        let need = self.scratch.len() as u64;
        if need > self.capacity {
            self.capacity = need.next_power_of_two();
            self.buffer = Self::buffer(device, self.capacity);
            self.groups.clear();
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.scratch));
        for r in &self.runs {
            let i = r.texture.0 as usize;
            if self.groups.len() <= i {
                self.groups.resize_with(i + 1, || None);
            }
            // A picture removed is not drawn (ADR 0016).
            let Some(view) = views.get(i).copied().flatten() else {
                continue;
            };
            if self.groups[i].is_none() {
                self.groups[i] = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sprites"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                }));
            }
        }
    }

    /// Forgets the group made for a texture's slot: the texture was removed, and the slot may
    /// be taken by another.
    pub fn forget_texture(&mut self, slot: u32) {
        if let Some(group) = self.groups.get_mut(slot as usize) {
            *group = None;
        }
    }

    /// Draws the prepared sprites into the lit pass, after the sky, or into the transparent
    /// pass and its reactive mask (`reactive`).
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        frame: &wgpu::BindGroup,
        reactive: bool,
    ) -> u32 {
        if self.runs.is_empty() {
            return 0;
        }
        pass.set_pipeline(if reactive {
            &self.reactive_pipeline
        } else {
            &self.pipeline
        });
        pass.set_bind_group(0, frame, &[]);
        for r in &self.runs {
            if let Some(Some(group)) = self.groups.get(r.texture.0 as usize) {
                pass.set_bind_group(1, group, &[]);
                pass.draw(0..6, r.start..r.start + r.count);
            }
        }
        self.runs.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, texture: u32) -> Sprite {
        Sprite {
            at: Vec3::new(x, 0.0, 0.0),
            size: 1.0,
            rotation: 0.0,
            colour: Vec4::ONE,
            glow: Vec3::ZERO,
            shape: SpriteShape::Facing,
            texture: TextureHandle(texture),
            tile: Sprite::WHOLE,
            layers: 1,
        }
    }

    #[test]
    fn far_first_and_runs_split_where_the_picture_changes() {
        let sprites = [at(1.0, 0), at(5.0, 0), at(3.0, 1), at(4.0, 0), at(2.0, 0)];
        let (mut out, mut runs) = (Vec::new(), Vec::new());
        sorted(&sprites, Vec3::ZERO, &mut out, &mut runs);
        let xs: Vec<f32> = out.iter().map(|u| u.at_size[0]).collect();
        assert_eq!(xs, [5.0, 4.0, 3.0, 2.0, 1.0]);
        let shape: Vec<(u32, u32, u32)> = runs
            .iter()
            .map(|r| (r.texture.0, r.start, r.count))
            .collect();
        assert_eq!(shape, [(0, 0, 2), (1, 2, 1), (0, 3, 2)]);
    }

    #[test]
    fn unseen_sprites_are_left_out() {
        let mut clear = at(1.0, 0);
        clear.colour.w = 0.0;
        let mut empty = at(2.0, 0);
        empty.size = 0.0;
        let (mut out, mut runs) = (Vec::new(), Vec::new());
        sorted(&[clear, empty], Vec3::ZERO, &mut out, &mut runs);
        assert!(out.is_empty() && runs.is_empty());
    }

    #[test]
    fn a_sheet_is_read_across_then_down() {
        assert_eq!(Sprite::sheet_tile(0, 4, 4), Vec4::new(0.0, 0.0, 0.25, 0.25));
        assert_eq!(
            Sprite::sheet_tile(5, 4, 4),
            Vec4::new(0.25, 0.25, 0.25, 0.25)
        );
        assert_eq!(
            Sprite::sheet_tile(15, 4, 4),
            Vec4::new(0.75, 0.75, 0.25, 0.25)
        );
        assert_eq!(Sprite::sheet_tile(16, 4, 4), Sprite::sheet_tile(0, 4, 4));
    }

    /// Every lit shader, as the renderer assembles it, parses and validates (no GPU needed).
    #[test]
    fn the_lit_shaders_validate() {
        let common = include_str!("shaders/common.wgsl");
        let lights = format!(
            "{}\n{}",
            include_str!("shaders/lights.wgsl"),
            include_str!("shaders/shading_models.wgsl")
        );
        let skin = format!(
            "{}
{}",
            crate::pbr_source(),
            include_str!("shaders/skin_pbr.wgsl")
        );
        let sprites = format!(
            "{}
{}",
            include_str!("shaders/sprites.wgsl"),
            lights
        );
        for (name, body) in [
            ("pbr", crate::pbr_source()),
            ("skin", skin),
            ("sprites", sprites),
            ("ocean", include_str!("shaders/ocean.wgsl").to_string()),
        ] {
            let src = format!(
                "{common}
{body}"
            );
            let module = naga::front::wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        }
    }
}
