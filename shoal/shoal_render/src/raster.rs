//! A render pipeline by what differs from one to the next, the rest left as wgpu has it.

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
                compilation_options: Default::default(),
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
