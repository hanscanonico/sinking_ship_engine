//! The sun's cascaded shadow map.

use crate::bind;
use crate::texture::{self, layered, DRAWN_AND_READ};
use crate::{CASCADES, SHADOW_FORMAT, SHADOW_SIZE};

pub(crate) struct ShadowGpu {
    pub bind_groups: Vec<wgpu::BindGroup>,
    /// Each cascade's view-projection.
    pub uniforms: Vec<wgpu::Buffer>,
    _map: wgpu::Texture,
    pub layer_views: Vec<wgpu::TextureView>,
    pub array_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl ShadowGpu {
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        instances: &wgpu::Buffer,
    ) -> ShadowGpu {
        let shadow_map = texture::made(
            device,
            "shadow map",
            layered(SHADOW_SIZE, SHADOW_SIZE, CASCADES as u32),
            1,
            SHADOW_FORMAT,
            DRAWN_AND_READ,
        );
        let shadow_array_view = shadow_map.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let shadow_layer_views = (0..CASCADES as u32)
            .map(|i| {
                shadow_map.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let shadow_uniforms: Vec<wgpu::Buffer> = (0..CASCADES)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("cascade"),
                    size: 64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let bind_groups = make_bind_groups(device, layout, &shadow_uniforms, instances);
        ShadowGpu {
            bind_groups,
            uniforms: shadow_uniforms,
            _map: shadow_map,
            layer_views: shadow_layer_views,
            array_view: shadow_array_view,
            sampler: shadow_sampler,
        }
    }

    /// For when the instance buffer has grown.
    pub fn remake_groups(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        instances: &wgpu::Buffer,
    ) {
        self.bind_groups = make_bind_groups(device, layout, &self.uniforms, instances);
    }
}

fn make_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms: &[wgpu::Buffer],
    instances: &wgpu::Buffer,
) -> Vec<wgpu::BindGroup> {
    uniforms
        .iter()
        .map(|u| {
            bind::group(
                device,
                "shadow",
                layout,
                &[bind::whole(0, u), bind::whole(1, instances)],
            )
        })
        .collect()
}
