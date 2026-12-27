//! Screen-sized render targets, rebuilt on resize.

use crate::texture::{self, flat, DRAWN_AND_READ};
use crate::{bind, DEPTH_FORMAT, HDR_FORMAT};
use wgpu::util::DeviceExt;

pub(crate) struct Targets {
    pub hdr_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
    /// 1 where the nearest surface keeps the sea off (`LAYER_NO_SEA`).
    pub sea_mask_view: wgpu::TextureView,
    /// Shading normals and roughness for the screen-space passes (ADR 0036).
    pub normal_view: wgpu::TextureView,
    /// Prepass depth copied before the sea: a pass can't read what it tests (ADR 0021, 0028).
    pub scene_depth_view: wgpu::TextureView,
    /// The lit pass's result, for water to read what is behind it (ADR 0028).
    pub scene_color_view: wgpu::TextureView,
    /// Motion since last frame in UV, `taa::NO_VELOCITY` where nothing drew (ADR 0037).
    pub velocity_view: wgpu::TextureView,
    /// Cover of the transparent pass and sprites: where TAA keeps little history.
    pub reactive_view: wgpu::TextureView,
    /// The depth with simulated water's nearest faces in it; none till any is drawn.
    pub front_depth_view: Option<wgpu::TextureView>,
}

impl Targets {
    pub fn copy_depth(&self, enc: &mut wgpu::CommandEncoder) {
        copy_whole(enc, &self.depth_view, &self.scene_depth_view);
    }

    pub fn hold_front(&mut self, device: &wgpu::Device) {
        let size = self.depth_view.texture().size();
        let usage = DRAWN_AND_READ | wgpu::TextureUsages::COPY_DST;
        self.front_depth_view.get_or_insert_with(|| {
            texture::target(device, "front depth", size, DEPTH_FORMAT, usage)
        });
    }

    pub fn before_sea<'a>(&'a self, sampler: &'a wgpu::Sampler) -> SceneViews<'a> {
        SceneViews {
            mask: &self.sea_mask_view,
            depth: &self.scene_depth_view,
            color: &self.scene_color_view,
            sampler,
        }
    }

    pub fn copy_color(&self, enc: &mut wgpu::CommandEncoder) {
        copy_whole(enc, &self.hdr_view, &self.scene_color_view);
    }

    pub fn new(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let make = |label, format, usage| texture::target(device, label, flat(w, h), format, usage);
        let rt = DRAWN_AND_READ;
        let copy = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING;
        Self {
            hdr_view: make("hdr", HDR_FORMAT, rt | wgpu::TextureUsages::COPY_SRC),
            depth_view: make("depth", DEPTH_FORMAT, rt | wgpu::TextureUsages::COPY_SRC),
            sea_mask_view: make("sea mask", crate::SEA_MASK_FORMAT, rt),
            normal_view: make("normals", NORMAL_FORMAT, rt),
            scene_depth_view: make("scene depth", DEPTH_FORMAT, copy),
            scene_color_view: make("scene colour", HDR_FORMAT, copy),
            velocity_view: make("velocity", VELOCITY_FORMAT, rt),
            reactive_view: make("reactive", REACTIVE_FORMAT, rt),
            front_depth_view: None,
        }
    }
}

pub(crate) fn copy_whole(
    enc: &mut wgpu::CommandEncoder,
    from: &wgpu::TextureView,
    to: &wgpu::TextureView,
) {
    let (source, dest) = (from.texture(), to.texture());
    enc.copy_texture_to_texture(source.as_image_copy(), dest.as_image_copy(), source.size());
}

/// The bloom mip chain, from half resolution down.
pub(crate) struct BloomChain {
    pub mip_views: Vec<wgpu::TextureView>,
    /// `[i]` reads level i - 1 (the HDR target for i = 0).
    pub down_groups: Vec<wgpu::BindGroup>,
    /// `[i]` reads level i + 1 to add into level i.
    pub up_groups: Vec<wgpu::BindGroup>,
}

impl BloomChain {
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        targets: &Targets,
        w: u32,
        h: u32,
    ) -> Self {
        let (bw, bh) = ((w / 2).max(1), (h / 2).max(1));
        let levels = 6u32.min(32 - bw.min(bh).leading_zeros()).max(1);
        let tex = texture::made(
            device,
            "bloom",
            flat(bw, bh),
            levels,
            HDR_FORMAT,
            DRAWN_AND_READ,
        );
        let mip_views: Vec<wgpu::TextureView> =
            (0..levels).map(|i| texture::level(&tex, i)).collect();
        let params = |texel: [f32; 2], first: bool| {
            let data: [f32; 4] = [
                texel[0],
                texel[1],
                crate::post::BLOOM_THRESHOLD,
                if first { 1.0 } else { 0.0 },
            ];
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("bloom params"),
                contents: bytemuck::cast_slice(&data),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let group = |view: &wgpu::TextureView, buf: &wgpu::Buffer| {
            bind::group(
                device,
                "bloom",
                layout,
                &[
                    bind::view(0, view),
                    bind::sampler(1, sampler),
                    bind::whole(2, buf),
                ],
            )
        };
        let size_of = |level: u32| ((bw >> level).max(1), (bh >> level).max(1));
        let mut down_groups = Vec::new();
        for i in 0..levels {
            let (sw, sh) = if i == 0 { (w, h) } else { size_of(i - 1) };
            let src = if i == 0 {
                &targets.hdr_view
            } else {
                &mip_views[i as usize - 1]
            };
            down_groups.push(group(
                src,
                &params([1.0 / sw as f32, 1.0 / sh as f32], i == 0),
            ));
        }
        let mut up_groups = Vec::new();
        for i in 0..levels.saturating_sub(1) {
            let (sw, sh) = size_of(i + 1);
            up_groups.push(group(
                &mip_views[i as usize + 1],
                &params([1.0 / sw as f32, 1.0 / sh as f32], false),
            ));
        }
        Self {
            mip_views,
            down_groups,
            up_groups,
        }
    }
}

/// Octahedral normal (rg), roughness (b), 1 inside her (a).
pub(crate) const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;

/// The frame as drawn before the sea, which it is seen through and mirrors.
pub(crate) struct SceneViews<'a> {
    pub mask: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub color: &'a wgpu::TextureView,
    /// Clamping.
    pub sampler: &'a wgpu::Sampler,
}

pub(crate) struct TaaInputs<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub scene_depth: &'a wgpu::TextureView,
    pub velocity: &'a wgpu::TextureView,
    pub reactive: &'a wgpu::TextureView,
    pub sampler: &'a wgpu::Sampler,
    pub exposure: &'a wgpu::Buffer,
}

/// Motion since the last frame in UV: where it was minus where it is.
pub const VELOCITY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// How much of each pixel the see-through pass and sprites cover, and what tells its own motion.
pub const REACTIVE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
