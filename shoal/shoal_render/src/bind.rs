//! What a shader binds, an entry a line: its layout by who sees it, and its group.

use wgpu::{BindGroupEntry, BindGroupLayoutEntry, BindingResource, BindingType, ShaderStages};

/// Nothing written in it yet.
pub(crate) fn bare_buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

/// The stages a layout's entries are seen from: `bind::FRAGMENT.texture(1, D2)`.
#[derive(Clone, Copy)]
pub(crate) struct Stages(ShaderStages);

pub(crate) const VERTEX: Stages = Stages(ShaderStages::VERTEX);
pub(crate) const FRAGMENT: Stages = Stages(ShaderStages::FRAGMENT);
pub(crate) const BOTH: Stages = Stages(ShaderStages::VERTEX_FRAGMENT);
pub(crate) const COMPUTE: Stages = Stages(ShaderStages::COMPUTE);

impl Stages {
    fn entry(self, binding: u32, ty: BindingType) -> BindGroupLayoutEntry {
        BindGroupLayoutEntry {
            binding,
            visibility: self.0,
            ty,
            count: None,
        }
    }

    pub fn uniform(self, binding: u32) -> BindGroupLayoutEntry {
        self.entry(binding, buffer(wgpu::BufferBindingType::Uniform))
    }

    /// `size` bytes of a buffer of many, from the offset its pass gives.
    pub fn stepped(self, binding: u32, size: u64) -> BindGroupLayoutEntry {
        let ty = BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: wgpu::BufferSize::new(size),
        };
        self.entry(binding, ty)
    }

    pub fn storage(self, binding: u32) -> BindGroupLayoutEntry {
        let ty = wgpu::BufferBindingType::Storage { read_only: true };
        self.entry(binding, buffer(ty))
    }

    pub fn written(self, binding: u32) -> BindGroupLayoutEntry {
        let ty = wgpu::BufferBindingType::Storage { read_only: false };
        self.entry(binding, buffer(ty))
    }

    pub fn texture(self, binding: u32, dim: wgpu::TextureViewDimension) -> BindGroupLayoutEntry {
        let ty = wgpu::TextureSampleType::Float { filterable: true };
        self.entry(binding, texture(ty, dim))
    }

    /// Read texel by texel: no sampler blends it.
    pub fn texels(self, binding: u32, dim: wgpu::TextureViewDimension) -> BindGroupLayoutEntry {
        let ty = wgpu::TextureSampleType::Float { filterable: false };
        self.entry(binding, texture(ty, dim))
    }

    pub fn depth(self, binding: u32, dim: wgpu::TextureViewDimension) -> BindGroupLayoutEntry {
        self.entry(binding, texture(wgpu::TextureSampleType::Depth, dim))
    }

    pub fn image(
        self,
        binding: u32,
        format: wgpu::TextureFormat,
        view_dimension: wgpu::TextureViewDimension,
    ) -> BindGroupLayoutEntry {
        let ty = BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension,
        };
        self.entry(binding, ty)
    }

    pub fn sampler(self, binding: u32) -> BindGroupLayoutEntry {
        let ty = wgpu::SamplerBindingType::Filtering;
        self.entry(binding, BindingType::Sampler(ty))
    }

    /// A shadow's: it tells how much of what it reads passes.
    pub fn comparison(self, binding: u32) -> BindGroupLayoutEntry {
        let ty = wgpu::SamplerBindingType::Comparison;
        self.entry(binding, BindingType::Sampler(ty))
    }
}

fn buffer(ty: wgpu::BufferBindingType) -> BindingType {
    BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn texture(
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> BindingType {
    BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    }
}

pub(crate) fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

/// Its groups in turn, from group 0.
pub(crate) fn pipeline_layout(
    device: &wgpu::Device,
    label: &str,
    layouts: &[&wgpu::BindGroupLayout],
) -> wgpu::PipelineLayout {
    let layouts: Vec<_> = layouts.iter().map(|layout| Some(*layout)).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &layouts,
        immediate_size: 0,
    })
}

pub(crate) fn group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    entries: &[BindGroupEntry],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries,
    })
}

pub(crate) fn whole(binding: u32, buffer: &wgpu::Buffer) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

pub(crate) fn part(
    binding: u32,
    buffer: &wgpu::Buffer,
    offset: u64,
    size: u64,
) -> BindGroupEntry<'_> {
    let part = wgpu::BufferBinding {
        buffer,
        offset,
        size: wgpu::BufferSize::new(size),
    };
    BindGroupEntry {
        binding,
        resource: BindingResource::Buffer(part),
    }
}

pub(crate) fn view(binding: u32, view: &wgpu::TextureView) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: BindingResource::TextureView(view),
    }
}

pub(crate) fn sampler(binding: u32, sampler: &wgpu::Sampler) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: BindingResource::Sampler(sampler),
    }
}
