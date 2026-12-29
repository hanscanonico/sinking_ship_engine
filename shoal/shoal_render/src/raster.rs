//! Render pipelines and passes by what differs from one to the next, the rest as wgpu has it.

pub(crate) struct Raster<'a> {
    pub label: &'a str,
    /// None: as the shader binds.
    pub layout: Option<&'a wgpu::PipelineLayout>,
    pub module: &'a wgpu::ShaderModule,
    pub vertex: &'a str,
    pub corners: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub cull: Option<wgpu::Face>,
    pub depth: Option<wgpu::DepthStencilState>,
    /// None: the depth alone.
    pub fragment: Option<(&'a str, &'a [Option<wgpu::ColorTargetState>])>,
}

impl Raster<'_> {
    pub fn made(self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        self.made_with(device, &[])
    }

    /// `constants`: the fragment stage's, over what its shader's `override`s have.
    pub fn made_with(
        self,
        device: &wgpu::Device,
        constants: &[(&str, f64)],
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: self.layout,
            vertex: wgpu::VertexState {
                module: self.module,
                entry_point: Some(self.vertex),
                compilation_options: Default::default(),
                buffers: self.corners,
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: self.cull,
                ..Default::default()
            },
            depth_stencil: self.depth,
            multisample: Default::default(),
            fragment: self.fragment.map(|(entry, targets)| wgpu::FragmentState {
                module: self.module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    ..Default::default()
                },
                targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

pub(crate) fn depth(
    format: wgpu::TextureFormat,
    writes: bool,
    passes: wgpu::CompareFunction,
) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format,
        depth_write_enabled: Some(writes),
        depth_compare: Some(passes),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

/// A shadow map's, its casters pushed off by so much, or it would shade them.
pub(crate) fn shadow_depth(constant: i32, slope_scale: f32) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        bias: wgpu::DepthBiasState {
            constant,
            slope_scale,
            clamp: 0.0,
        },
        ..depth(
            wgpu::TextureFormat::Depth32Float,
            true,
            wgpu::CompareFunction::LessEqual,
        )
    }
}

pub(crate) const CLEARED: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::BLACK);

/// A target drawn onto and kept.
pub(crate) fn onto(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        resolve_target: None,
        depth_slice: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    })
}

/// A depth drawn onto and kept.
pub(crate) fn onto_depth(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<f32>,
) -> Option<wgpu::RenderPassDepthStencilAttachment<'_>> {
    Some(wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        }),
        stencil_ops: None,
    })
}

/// A pass onto one target, with no depth.
pub(crate) fn begin<'e>(
    enc: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites>,
) -> wgpu::RenderPass<'e> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[onto(view, load)],
        timestamp_writes,
        ..Default::default()
    })
}

/// One triangle over all of the pass's target.
pub(crate) fn cover(
    pass: &mut wgpu::RenderPass,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
) {
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}
