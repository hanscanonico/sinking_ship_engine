//! Screen-sized render targets, rebuilt on resize.

use crate::{DEPTH_FORMAT, HDR_FORMAT};
use wgpu::util::DeviceExt;

pub(crate) struct Targets {
    pub hdr_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
    /// 1 where the nearest surface keeps the sea off (`LAYER_NO_SEA`).
    pub sea_mask_view: wgpu::TextureView,
}

impl Targets {
    pub fn new(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let make = |label, format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        Self {
            hdr_view: make("hdr", HDR_FORMAT, rt),
            // Copied for the sea to read (`OceanGpu::copy_depth`).
            depth_view: make("depth", DEPTH_FORMAT, rt | wgpu::TextureUsages::COPY_SRC),
            sea_mask_view: make("sea mask", crate::SEA_MASK_FORMAT, rt),
        }
    }
}

/// The bloom mip chain at half resolution and down, with a bind group per pass.
pub(crate) struct BloomChain {
    pub mip_views: Vec<wgpu::TextureView>,
    /// down_groups[i] reads the level above level i (the HDR target for i = 0).
    pub down_groups: Vec<wgpu::BindGroup>,
    /// up_groups[i] reads level i + 1 to add into level i.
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
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bloom"),
            size: wgpu::Extent3d {
                width: bw,
                height: bh,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mip_views: Vec<wgpu::TextureView> = (0..levels)
            .map(|i| {
                tex.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: i,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let params = |texel: [f32; 2], first: bool| {
            let data: [f32; 4] = [texel[0], texel[1], 1.0, if first { 1.0 } else { 0.0 }];
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("bloom params"),
                contents: bytemuck::cast_slice(&data),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let group = |view: &wgpu::TextureView, buf: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: buf.as_entire_binding(),
                    },
                ],
            })
        };
        let size_of = |level: u32| ((bw >> level).max(1), (bh >> level).max(1));
        let mut down_groups = Vec::new();
        for i in 0..levels {
            // Texel size of the source being read.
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
