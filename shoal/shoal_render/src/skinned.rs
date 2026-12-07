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
    /// Last frame's palette, where this frame's joints were (ADR 0037): what the depth
    /// prepass works a skinned point's motion from.
    prev_palette: wgpu::Buffer,
    pub meshes: Vec<crate::GpuMesh>,
    pub triangles: Vec<u32>,
    pub pending: Vec<SkinnedItem>,
    pub pending_palette: Vec<[[f32; 4]; 4]>,
    /// The last frame drawn: a hash of its skinned items (mesh, material, palette offset) and
    /// palette's length, its palette and its items' transforms in batch order.
    last: SkinFrame,
}

/// A frame's skinned figures as the next frame's motion reads them.
#[derive(Default)]
struct SkinFrame {
    hash: u64,
    palette: Vec<[[f32; 4]; 4]>,
    models: Vec<[[f32; 4]; 4]>,
}

/// A hash of what makes two frames' skinned figures the same figures: each item's mesh,
/// material and palette offset, in batch order, and the palette's length.
pub(crate) fn skin_hash<'a>(
    items: impl IntoIterator<Item = &'a SkinnedItem>,
    palette_len: usize,
) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325 ^ palette_len as u64;
    for it in items {
        for v in [
            u64::from(it.mesh.0),
            u64::from(it.material.0),
            u64::from(it.palette_offset),
        ] {
            hash = (hash ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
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
            entries: &[
                crate::storage_entry(0, wgpu::ShaderStages::VERTEX),
                crate::storage_entry(1, wgpu::ShaderStages::VERTEX),
            ],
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
                    Some(crate::taa::VELOCITY_FORMAT.into()),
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
        let (palette, prev_palette, palette_group) =
            Self::make_palette(device, &palette_layout, palette_capacity);
        Self {
            pbr,
            depth,
            shadow,
            palette_layout,
            palette,
            palette_capacity,
            palette_group,
            prev_palette,
            meshes: Vec::new(),
            triangles: Vec::new(),
            pending: Vec::new(),
            pending_palette: Vec::new(),
            last: SkinFrame::default(),
        }
    }

    fn make_palette(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        capacity: u64,
    ) -> (wgpu::Buffer, wgpu::Buffer, wgpu::BindGroup) {
        let make = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: capacity * 64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let (buf, prev) = (make("palette"), make("last palette"));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("palette"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: prev.as_entire_binding(),
                },
            ],
        });
        (buf, prev, group)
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
            base_vertex: 0,
        });
        self.triangles.push(idx.len() as u32 / 3);
        SkinnedMeshHandle(self.meshes.len() as u32 - 1)
    }

    /// No last frame: the next frame's figures have no motion.
    pub fn forget_motion(&mut self) {
        self.last = SkinFrame::default();
        self.last.hash = u64::MAX;
    }

    /// Upload the pending palette, growing the buffers when needed, and last frame's palette
    /// beside it; returns each skinned instance's model last frame. `hash` is this frame's
    /// [`skin_hash`] and `models` its instances' models: where the figures are not last frame's
    /// (one came or went), last frame is taken to be this one, with no motion. With `motion`
    /// false (a probe's face) the frame is not kept as the next one's last.
    pub fn upload_palette(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        hash: u64,
        models: &[[[f32; 4]; 4]],
        motion: bool,
    ) -> Vec<[[f32; 4]; 4]> {
        let n = self.pending_palette.len().max(1) as u64;
        if n > self.palette_capacity {
            self.palette_capacity = n.next_power_of_two();
            let (b, p, g) = Self::make_palette(device, &self.palette_layout, self.palette_capacity);
            self.palette = b;
            self.prev_palette = p;
            self.palette_group = g;
        }
        let same = motion && self.last.hash == hash && self.last.models.len() == models.len();
        if !self.pending_palette.is_empty() {
            queue.write_buffer(
                &self.palette,
                0,
                bytemuck::cast_slice(&self.pending_palette),
            );
            let prev = if same {
                &self.last.palette
            } else {
                &self.pending_palette
            };
            queue.write_buffer(&self.prev_palette, 0, bytemuck::cast_slice(prev));
        }
        let prev_models = if same {
            self.last.models.clone()
        } else {
            models.to_vec()
        };
        if motion {
            self.last = SkinFrame {
                hash,
                palette: self.pending_palette.clone(),
                models: models.to_vec(),
            };
        }
        prev_models
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(mesh: u32, offset: u32) -> SkinnedItem {
        SkinnedItem {
            mesh: SkinnedMeshHandle(mesh),
            material: MaterialHandle(1),
            transform: Mat4::IDENTITY,
            palette_offset: offset,
            layers: 1,
        }
    }

    #[test]
    fn the_same_figures_hash_alike_and_a_change_does_not() {
        let a = [item(0, 0), item(1, 20)];
        assert_eq!(skin_hash(&a, 40), skin_hash(&a, 40));
        // Moved, they are the same figures.
        let mut moved = a;
        moved[0].transform = Mat4::from_translation(glam::Vec3::X);
        assert_eq!(skin_hash(&a, 40), skin_hash(&moved, 40));
        // One gone, one swapped, a longer palette: not.
        assert_ne!(skin_hash(&a, 40), skin_hash(&a[..1], 40));
        assert_ne!(skin_hash(&a, 40), skin_hash(&[item(0, 0), item(2, 20)], 40));
        assert_ne!(skin_hash(&a, 40), skin_hash(&a, 60));
    }
}
