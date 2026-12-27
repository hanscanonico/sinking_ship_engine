//! What the screen-space passes are made from: their textures, bind group and pipelines.

use crate::bind;
use crate::raster::{self, Raster};
use crate::texture::{self, flat, DRAWN_AND_READ};
use crate::timing::GpuTimer;
use wgpu::util::DeviceExt;

/// One texture, its view of every mip and a view of each.
pub(crate) struct Chain {
    pub view: wgpu::TextureView,
    pub mips: Vec<wgpu::TextureView>,
}

pub(crate) fn chain(
    device: &wgpu::Device,
    label: &str,
    (w, h): (u32, u32),
    format: wgpu::TextureFormat,
    mips: u32,
) -> Chain {
    let texture = texture::made(device, label, flat(w, h), mips, format, DRAWN_AND_READ);
    let mips = (0..mips).map(|m| texture::level(&texture, m)).collect();
    Chain {
        view: texture.create_view(&Default::default()),
        mips,
    }
}

pub(crate) fn target(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    chain(device, label, size, format, 1).view
}

/// What every screen pass's bind group holds beside its own input and numbers.
pub(crate) struct Common<'a> {
    pub globals: &'a wgpu::Buffer,
    pub exposure: &'a wgpu::Buffer,
    pub uniform: &'a wgpu::Buffer,
    pub hiz: &'a wgpu::TextureView,
    pub normal: &'a wgpu::TextureView,
    pub history_exposure: &'a wgpu::Buffer,
}

pub(crate) struct Kit {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
}

impl Kit {
    pub fn new(device: &wgpu::Device) -> Kit {
        let layout = bind::layout(
            device,
            "screen pass",
            &[
                bind::FRAGMENT.uniform(0),
                bind::FRAGMENT.storage(6),
                bind::FRAGMENT.uniform(15),
                bind::FRAGMENT.texels(20, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.texture(30, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.texture(31, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.sampler(34),
                bind::FRAGMENT.storage(35),
                bind::FRAGMENT.uniform(36),
            ],
        );
        let pipeline_layout = bind::pipeline_layout(device, "screen pass", &[&layout]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..texture::linear("screen pass")
        });
        Kit {
            layout,
            pipeline_layout,
            sampler,
        }
    }

    pub fn pipeline(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        entry: &str,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        fullscreen(device, &self.pipeline_layout, module, entry, format)
    }

    pub fn group(
        &self,
        device: &wgpu::Device,
        c: &Common,
        input: &wgpu::TextureView,
        params: [f32; 4],
    ) -> wgpu::BindGroup {
        let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("screen pass params"),
            contents: bytemuck::cast_slice(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        bind::group(
            device,
            "screen pass",
            &self.layout,
            &[
                bind::whole(0, c.globals),
                bind::whole(6, c.exposure),
                bind::whole(15, c.uniform),
                bind::view(20, c.hiz),
                bind::view(30, c.normal),
                bind::view(31, input),
                bind::sampler(34, &self.sampler),
                bind::whole(35, c.history_exposure),
                bind::whole(36, &params),
            ],
        )
    }
}

pub(crate) fn fullscreen(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    Raster {
        label: entry,
        layout: Some(layout),
        module,
        vertex: "vs_full",
        corners: &[],
        cull: None,
        depth: None,
        fragment: Some((entry, &[Some(format.into())])),
    }
    .made(device)
}

/// With no `draw`, only the clear.
pub(crate) fn run(
    enc: &mut wgpu::CommandEncoder,
    timer: &GpuTimer,
    label: &'static str,
    target: &wgpu::TextureView,
    draw: Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)>,
    clear: wgpu::Color,
) {
    let mut pass = raster::begin(
        enc,
        label,
        target,
        wgpu::LoadOp::Clear(clear),
        timer.render(label),
    );
    if let Some((pipe, group)) = draw {
        raster::cover(&mut pass, pipe, group);
    }
}
