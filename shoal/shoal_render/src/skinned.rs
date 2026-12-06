//! Skinned meshes: vertices with four joint weights, drawn with a per-instance joint palette.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;

use crate::{MaterialHandle, Vertex};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Default)]
pub struct SkinnedVertex {
    pub base: Vertex,
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}

impl SkinnedVertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<SkinnedVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2,
            4 => Uint32x4, 5 => Float32x4
        ],
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkinnedMeshHandle(pub u32);

/// One skinned mesh drawn once: its joints are `palette[palette_offset..]` of the frame's palette.
#[derive(Clone, Copy, Debug)]
pub struct SkinnedItem {
    pub mesh: SkinnedMeshHandle,
    pub material: MaterialHandle,
    pub transform: Mat4,
    pub palette_offset: u32,
    /// `LAYER_*` bits, as `DrawItem::layers`.
    pub layers: u32,
}

pub(crate) struct SkinGpu {
    pub pbr: wgpu::RenderPipeline,
    pub depth: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub palette_layout: wgpu::BindGroupLayout,
    pub palette: wgpu::Buffer,
    pub palette_capacity: u64,
    pub palette_group: wgpu::BindGroup,
    pub meshes: Vec<crate::GpuMesh>,
    pub triangles: Vec<u32>,
    pub pending: Vec<SkinnedItem>,
    pub pending_palette: Vec<[[f32; 4]; 4]>,
}

impl SkinGpu {
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        material_layout: &wgpu::BindGroupLayout,
        shadow_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let palette_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("palette"),
            entries: &[crate::storage_entry(0, wgpu::ShaderStages::VERTEX)],
        });
        let src = format!(
            "{}\n{}",
            crate::pbr_source(),
            include_str!("shaders/skin_pbr.wgsl")
        );
        let module = crate::shader(device, "pbr skinned", &src);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr skinned"),
            bind_group_layouts: &[
                Some(frame_layout),
                Some(material_layout),
                Some(&palette_layout),
            ],
            immediate_size: 0,
        });
        let depth = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pbr skinned depth"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_skinned"),
                compilation_options: Default::default(),
                buffers: &[Some(SkinnedVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_depth"),
                compilation_options: Default::default(),
                targets: &[
                    Some(crate::SEA_MASK_FORMAT.into()),
                    Some(crate::screen::NORMAL_FORMAT.into()),
                ],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pbr = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pbr skinned"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_skinned"),
                compilation_options: Default::default(),
                buffers: &[Some(SkinnedVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(crate::HDR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let smod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow skinned"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/skin_shadow.wgsl").into()),
        });
        let spl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow skinned"),
            bind_group_layouts: &[Some(shadow_layout), Some(&palette_layout)],
            immediate_size: 0,
        });
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow skinned"),
            layout: Some(&spl),
            vertex: wgpu::VertexState {
                module: &smod,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(SkinnedVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let palette_capacity = 4096;
        let (palette, palette_group) =
            Self::make_palette(device, &palette_layout, palette_capacity);
        Self {
            pbr,
            depth,
            shadow,
            palette_layout,
            palette,
            palette_capacity,
            palette_group,
            meshes: Vec::new(),
            triangles: Vec::new(),
            pending: Vec::new(),
            pending_palette: Vec::new(),
        }
    }

    fn make_palette(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        capacity: u64,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("palette"),
            size: capacity * 64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("palette"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buf.as_entire_binding(),
            }],
        });
        (buf, group)
    }

    pub fn add_mesh(
        &mut self,
        device: &wgpu::Device,
        v: &[SkinnedVertex],
        idx: &[u32],
    ) -> SkinnedMeshHandle {
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skinned vertices"),
            contents: bytemuck::cast_slice(v),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skinned indices"),
            contents: bytemuck::cast_slice(idx),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.meshes.push(crate::GpuMesh {
            vertices,
            indices,
            first_index: 0,
            index_count: idx.len() as u32,
        });
        self.triangles.push(idx.len() as u32 / 3);
        SkinnedMeshHandle(self.meshes.len() as u32 - 1)
    }

    /// Upload the pending palette, growing the buffer when needed.
    pub fn upload_palette(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let n = self.pending_palette.len().max(1) as u64;
        if n > self.palette_capacity {
            self.palette_capacity = n.next_power_of_two();
            let (b, g) = Self::make_palette(device, &self.palette_layout, self.palette_capacity);
            self.palette = b;
            self.palette_group = g;
        }
        if !self.pending_palette.is_empty() {
            queue.write_buffer(
                &self.palette,
                0,
                bytemuck::cast_slice(&self.pending_palette),
            );
        }
    }
}
