//! Lit transparent cards drawn back to front after sky and sea, premultiplied (ADR 0011, 0401).

use crate::TextureHandle;
use glam::{Vec3, Vec4};
use shoal_jobs::JobPool;
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpriteShape {
    Facing,
    /// `size` wide along this world vector, its whole length, turned about it to face the eye.
    Stretched(Vec3),
    /// Flat in the plane of this (unit) normal, turned by the rotation about it.
    Lying(Vec3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub at: Vec3,
    /// Metres across.
    pub size: f32,
    /// Radians.
    pub rotation: f32,
    /// Linear, straight alpha.
    pub colour: Vec4,
    /// Added after pre-exposure, as a share of white, times the coverage.
    pub glow: Vec3,
    pub shape: SpriteShape,
    pub texture: TextureHandle,
    /// Offset (x, y) and size (z, w) in uv.
    pub tile: Vec4,
    /// `LAYER_*`: which local lights reach it, and whether the sky does.
    pub layers: u32,
    /// Clear water: its picture, linear, holds a normal (r, g), a thickness (b) and its cover.
    pub wet: bool,
    /// White water, of a picture as `wet`'s: lit as foam is, not seen through.
    pub froth: bool,
}

impl Sprite {
    /// Read across then down.
    pub fn sheet_tile(frame: u32, across: u32, down: u32) -> Vec4 {
        let (w, h) = (1.0 / across.max(1) as f32, 1.0 / down.max(1) as f32);
        let f = frame % (across.max(1) * down.max(1));
        Vec4::new((f % across) as f32 * w, (f / across) as f32 * h, w, h)
    }

    pub const WHOLE: Vec4 = Vec4::new(0.0, 0.0, 1.0, 1.0);

    fn seen(&self) -> bool {
        self.size > 0.0 && self.colour.w > 0.0
    }
}

/// Pictures bound together (sprites.wgsl's own count): a draw ends where one past them is needed.
const PICTURES: usize = 8;

/// Cards a job lays.
const LAID_PER_JOB: usize = 4096;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SpriteU {
    at_size: [f32; 4],
    axis_rotation: [f32; 4],
    colour: [f32; 4],
    glow: [f32; 4],
    tile: [f32; 4],
    /// Shape (0 facing, 1 stretched, 2 lying), layers, 1 water or 2 froth, which picture bound.
    kind: [u32; 4],
}

impl SpriteU {
    fn of(s: &Sprite, picture: usize) -> Self {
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
            kind: [
                shape,
                s.layers,
                if s.froth { 2 } else { u32::from(s.wet) },
                (picture % PICTURES) as u32,
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    /// Which `PICTURES` of the frame's are bound for it.
    page: usize,
    start: u32,
    pub count: u32,
}

/// A frame's sprites as the shader reads them: as they were given, and the order they are drawn in.
#[derive(Default)]
struct Laid {
    cards: Vec<SpriteU>,
    order: Vec<u32>,
    pictures: Vec<TextureHandle>,
    /// Those of removed textures, which are not drawn.
    stale: u32,
    keys: Vec<u64>,
    sorted: Vec<u64>,
}

impl Laid {
    fn lay(
        &mut self,
        jobs: &JobPool,
        sprites: &[Sprite],
        eye: Vec3,
        held: impl Fn(TextureHandle) -> bool,
        runs: &mut Vec<Run>,
    ) {
        let (used, stale) = pictures_of(sprites, held);
        (self.pictures, self.stale) = (used, stale);
        let pictures = &self.pictures;
        let picture = |s: &Sprite| pictures.iter().position(|&p| p == s.texture);
        self.cards.clear();
        jobs.par_extend(&mut self.cards, sprites.len(), LAID_PER_JOB, |range| {
            let laid = sprites[range].iter();
            laid.map(|s| SpriteU::of(s, picture(s).unwrap_or(0)))
        });
        self.keys.clear();
        // The farthest first, and ties as given, so a frame draws the same every time.
        self.keys.extend(
            (sprites.iter().zip(0u64..))
                .filter(|(s, _)| s.seen() && (stale == 0 || picture(s).is_some()))
                .map(|(s, i)| u64::from(!s.at.distance_squared(eye).to_bits()) << 32 | i),
        );
        by_key(&mut self.keys, &mut self.sorted);
        self.order.clear();
        self.order.extend(self.keys.iter().map(|&key| key as u32));
        runs.clear();
        if self.pictures.len() <= PICTURES {
            let count = self.order.len() as u32;
            runs.extend((count > 0).then_some(Run {
                page: 0,
                start: 0,
                count,
            }));
            return;
        }
        for (start, &i) in (0..).zip(&self.order) {
            let page = picture(&sprites[i as usize]).unwrap_or(0) / PICTURES;
            match runs.last_mut() {
                Some(run) if run.page == page => run.count += 1,
                _ => runs.push(Run {
                    page,
                    start,
                    count: 1,
                }),
            }
        }
    }

    fn page(&self, page: usize) -> &[TextureHandle] {
        let first = page * PICTURES;
        &self.pictures[first..self.pictures.len().min(first + PICTURES)]
    }
}

/// The pictures of what is seen, and how many sprites are of one no longer held.
fn pictures_of(
    sprites: &[Sprite],
    held: impl Fn(TextureHandle) -> bool,
) -> (Vec<TextureHandle>, u32) {
    let mut used: Vec<(TextureHandle, u32)> = Vec::new();
    let mut last = 0;
    for s in sprites.iter().filter(|s| s.seen()) {
        if used.get(last).is_none_or(|&(p, _)| p != s.texture) {
            let known = used.iter().position(|&(p, _)| p == s.texture);
            last = known.unwrap_or_else(|| {
                used.push((s.texture, 0));
                used.len() - 1
            });
        }
        used[last].1 += 1;
    }
    let mut stale = 0;
    used.retain(|&(picture, count)| {
        let held = held(picture);
        stale += if held { 0 } else { count };
        held
    });
    // More than are bound at once, and the rare ones are left to runs of their own.
    match used.len() > PICTURES {
        true => used.sort_by_key(|&(picture, count)| (Reverse(count), picture.index())),
        false => used.sort_by_key(|&(picture, _)| picture.index()),
    }
    (
        used.into_iter().map(|(picture, _)| picture).collect(),
        stale,
    )
}

/// By the high half, eleven bits at a time, equals kept in the order they stand in.
fn by_key(keys: &mut Vec<u64>, spare: &mut Vec<u64>) {
    const BITS: u32 = 11;
    spare.clear();
    spare.resize(keys.len(), 0);
    for pass in 0..3 {
        let digit = |key: u64| (key >> (32 + BITS * pass)) as usize & ((1 << BITS) - 1);
        let mut starts = [0u32; 1 << BITS];
        for &key in keys.iter() {
            starts[digit(key)] += 1;
        }
        let mut before = 0;
        for start in &mut starts {
            before += std::mem::replace(start, before);
        }
        for &key in keys.iter() {
            let start = &mut starts[digit(key)];
            spare[*start as usize] = key;
            *start += 1;
        }
        std::mem::swap(keys, spare);
    }
}

/// A storage buffer that grows to what is written in it.
struct Grown {
    buffer: wgpu::Buffer,
    label: &'static str,
}

impl Grown {
    fn new(device: &wgpu::Device, label: &'static str, bytes: u64) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Grown { buffer, label }
    }

    /// Whether it had to be made anew.
    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) -> bool {
        let need = bytes.len() as u64;
        let grew = need > self.buffer.size();
        if grew {
            *self = Self::new(device, self.label, need.next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, bytes);
        grew
    }
}

pub(crate) struct SpritesGpu {
    pipeline: wgpu::RenderPipeline,
    /// Also writes its cover into the transparent pass's reactive mask (ADR 0037).
    reactive_pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    cards: Grown,
    order: Grown,
    /// By page: the pictures bound, and their group; made anew when one or a buffer changes.
    groups: Vec<(Vec<TextureHandle>, wgpu::BindGroup)>,
    pub pending: Vec<Sprite>,
    laid: Laid,
    pub runs: Vec<Run>,
}

impl SpritesGpu {
    pub fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> Self {
        let mut entries = vec![
            crate::storage_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
            crate::storage_entry(1, wgpu::ShaderStages::VERTEX),
            crate::sampler_entry(2, wgpu::SamplerBindingType::Filtering),
        ];
        let pictures = (0..PICTURES as u32)
            .map(|i| crate::texture_entry(3 + i, wgpu::TextureViewDimension::D2));
        entries.extend(pictures);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprites"),
            entries: &entries,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprites"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let module = crate::shader(device, "sprites", "sprites");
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
        // That pass's third target is simulated water's motion, which no card touches.
        let motion = wgpu::ColorTargetState {
            format: crate::taa::VELOCITY_FORMAT,
            blend: None,
            write_mask: wgpu::ColorWrites::empty(),
        };
        let pipeline = make("sprites", "fs_plain", &[Some(hdr.clone())]);
        let reactive_pipeline = make(
            "sprites reactive",
            "fs",
            &[Some(hdr), Some(reactive), Some(motion)],
        );
        let first = 256;
        SpritesGpu {
            pipeline,
            reactive_pipeline,
            layout,
            sampler,
            cards: Grown::new(
                device,
                "sprites",
                first * std::mem::size_of::<SpriteU>() as u64,
            ),
            order: Grown::new(
                device,
                "sprites' order",
                first * std::mem::size_of::<u32>() as u64,
            ),
            groups: Vec::new(),
            pending: Vec::new(),
            laid: Laid::default(),
            runs: Vec::new(),
        }
    }

    /// Returns how many sprites have a stale texture handle: they are not drawn.
    pub fn prepare<'v>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        jobs: &JobPool,
        eye: Vec3,
        view_of: impl Fn(TextureHandle) -> Option<&'v wgpu::TextureView>,
    ) -> u32 {
        // ADR 0016, 0063.
        let held = |picture| view_of(picture).is_some();
        self.laid
            .lay(jobs, &self.pending, eye, held, &mut self.runs);
        if self.runs.is_empty() {
            return self.laid.stale;
        }
        let cards = bytemuck::cast_slice(&self.laid.cards);
        let order = bytemuck::cast_slice(&self.laid.order);
        let mut grew = self.cards.write(device, queue, cards);
        grew |= self.order.write(device, queue, order);
        if grew {
            self.groups.clear();
        }
        for page in 0..self.laid.pictures.len().div_ceil(PICTURES) {
            let bound = self.laid.page(page);
            if self.groups.get(page).is_some_and(|(of, _)| of == bound) {
                continue;
            }
            // A page not full shows its first where nothing asks for one.
            let views: Vec<_> = (0..PICTURES)
                .map(|i| view_of(*bound.get(i).unwrap_or(&bound[0])).expect("a picture held"))
                .collect();
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.cards.buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.order.buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ];
            entries.extend(
                (3..)
                    .zip(&views)
                    .map(|(binding, view)| wgpu::BindGroupEntry {
                        binding,
                        resource: wgpu::BindingResource::TextureView(view),
                    }),
            );
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sprites"),
                layout: &self.layout,
                entries: &entries,
            });
            self.groups.truncate(page);
            self.groups.push((bound.to_vec(), group));
        }
        self.laid.stale
    }

    pub fn forget_texture(&mut self, texture: TextureHandle) {
        if let Some(page) = (self.groups.iter()).position(|(of, _)| of.contains(&texture)) {
            self.groups.truncate(page);
        }
    }

    /// Into the lit pass after the sky, or into the transparent pass and its reactive mask.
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
            if let Some((_, group)) = self.groups.get(r.page) {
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
            texture: TextureHandle::placeholder(texture),
            tile: Sprite::WHOLE,
            layers: 1,
            wet: false,
            froth: false,
        }
    }

    fn laid(sprites: &[Sprite], held: impl Fn(TextureHandle) -> bool) -> (Laid, Vec<Run>) {
        let (mut laid, mut runs) = (Laid::default(), Vec::new());
        laid.lay(&JobPool::new(3), sprites, Vec3::ZERO, held, &mut runs);
        (laid, runs)
    }

    fn drawn(laid: &Laid) -> Vec<f32> {
        let cards = laid.order.iter().map(|&i| &laid.cards[i as usize]);
        cards.map(|card| card.at_size[0]).collect()
    }

    #[test]
    fn far_first_in_one_draw_whatever_their_pictures() {
        let sprites = [at(1.0, 0), at(5.0, 0), at(3.0, 1), at(4.0, 0), at(2.0, 7)];
        let (laid, runs) = laid(&sprites, |_| true);
        assert_eq!(drawn(&laid), [5.0, 4.0, 3.0, 2.0, 1.0]);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].count, 5);
        for (card, sprite) in laid.cards.iter().zip(&sprites) {
            assert_eq!(laid.page(0)[card.kind[3] as usize], sprite.texture);
        }
    }

    #[test]
    fn a_draw_ends_only_at_a_picture_past_those_bound() {
        // Ten pictures, the last two of one sprite each: they alone break the draw.
        let mut sprites: Vec<Sprite> = (0..80).map(|i| at(i as f32 + 1.0, i % 8)).collect();
        sprites.extend([at(20.5, 8), at(60.5, 9)]);
        let (laid, runs) = laid(&sprites, |_| true);
        let pages: Vec<(usize, u32)> = runs.iter().map(|r| (r.page, r.count)).collect();
        assert_eq!(pages, [(0, 20), (1, 1), (0, 40), (1, 1), (0, 20)]);
        assert_eq!((laid.page(0).len(), laid.page(1).len()), (8, 2));
    }

    #[test]
    fn unseen_sprites_are_left_out_and_so_are_those_of_a_removed_picture() {
        let mut clear = at(1.0, 0);
        clear.colour.w = 0.0;
        let mut empty = at(2.0, 0);
        empty.size = 0.0;
        let (none, runs) = laid(&[clear, empty], |_| true);
        assert!(none.order.is_empty() && runs.is_empty());
        let gone = TextureHandle::placeholder(4);
        let (left, runs) = laid(&[at(3.0, 4), at(1.0, 0), at(2.0, 4)], |t| t != gone);
        assert_eq!((left.stale, drawn(&left)), (2, vec![1.0]));
        assert_eq!(runs.len(), 1);
    }

    #[test]
    fn keys_are_sorted_as_a_stable_sort_would() {
        let mut state = 7u64;
        let mut keys: Vec<u64> = (0..5000u64)
            .map(|i| {
                state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(1);
                (((state >> 40) % 900) << 41) | i
            })
            .collect();
        let mut wanted = keys.clone();
        wanted.sort_by_key(|key| key >> 32);
        by_key(&mut keys, &mut Vec::new());
        assert!(keys == wanted);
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
}
