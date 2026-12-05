//! Uploads of data prepared offline (by `shoal_asset::bake`): meshes from borrowed slices and
//! textures whose mip chains, block-compressed or not, are already made.

use wgpu::util::DeviceExt;

use crate::{GpuMesh, GpuTexture, MeshHandle, Renderer, TextureHandle, Vertex};

/// GPU block-compressed texture formats (4x4 blocks of 16 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BcFormat {
    /// RGBA, linear data (ORM).
    Bc7Unorm,
    /// RGBA, sRGB colour (base colour).
    Bc7Srgb,
    /// Two channels (normal map XY); sampling gives (x, y, 0, 1) and the shader rebuilds Z.
    Bc5Unorm,
}

impl BcFormat {
    fn wgpu(self) -> wgpu::TextureFormat {
        match self {
            BcFormat::Bc7Unorm => wgpu::TextureFormat::Bc7RgbaUnorm,
            BcFormat::Bc7Srgb => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            BcFormat::Bc5Unorm => wgpu::TextureFormat::Bc5RgUnorm,
        }
    }
}

impl Renderer {
    /// Whether the device takes BC textures ([`Renderer::add_texture_bc`]); without it, decode
    /// to RGBA8 and use [`Renderer::add_texture_rgba8_mips`].
    pub fn supports_bc(&self) -> bool {
        self.ctx
            .device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    }

    /// Upload a mesh from borrowed slices (e.g. straight out of a baked file).
    pub fn add_mesh_slices(&mut self, vertices: &[Vertex], indices: &[u32]) -> MeshHandle {
        let device = &self.ctx.device;
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.meshes.push(GpuMesh {
            vertices: vb,
            indices: ib,
            first_index: 0,
            index_count: indices.len() as u32,
        });
        self.mesh_triangles.push(indices.len() as u32 / 3);
        self.mesh_bounds
            .push(crate::cull::mesh_sphere(vertices.iter().map(|v| v.pos)));
        MeshHandle(self.meshes.len() as u32 - 1)
    }

    /// Upload one set of corners and several index lists over them, a mesh handle to each —
    /// a stretch of a ship with a list per paint: the parts share one vertex buffer and one
    /// index buffer, each drawn from its own range and culled by the corners it uses.
    pub fn add_mesh_parts(&mut self, vertices: &[Vertex], parts: &[&[u32]]) -> Vec<MeshHandle> {
        let device = &self.ctx.device;
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("part vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let all: Vec<u32> = parts.iter().flat_map(|p| p.iter().copied()).collect();
        let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("part indices"),
            contents: bytemuck::cast_slice(&all),
            usage: wgpu::BufferUsages::INDEX,
        });
        let mut first = 0u32;
        let mut handles = Vec::with_capacity(parts.len());
        for part in parts {
            self.meshes.push(GpuMesh {
                vertices: vb.clone(),
                indices: ib.clone(),
                first_index: first,
                index_count: part.len() as u32,
            });
            first += part.len() as u32;
            self.mesh_triangles.push(part.len() as u32 / 3);
            self.mesh_bounds.push(crate::cull::mesh_sphere(
                part.iter().map(|&i| vertices[i as usize].pos),
            ));
            handles.push(MeshHandle(self.meshes.len() as u32 - 1));
        }
        handles
    }

    /// Upload an RGBA8 texture with its mip chain made beforehand: `mips[0]` is
    /// `width` x `height`, each next level half the size (rounded down, at least 1).
    pub fn add_texture_rgba8_mips(
        &mut self,
        width: u32,
        height: u32,
        mips: &[&[u8]],
        srgb: bool,
    ) -> TextureHandle {
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        self.upload_levels(format, width, height, mips, 1, 4)
    }

    /// Upload a block-compressed texture with its mip chain: `mips[i]` holds the 4x4 blocks
    /// of level i (levels under 4 pixels still take one whole block). `width` and `height`
    /// must be multiples of 4. Needs [`Renderer::supports_bc`].
    pub fn add_texture_bc(
        &mut self,
        format: BcFormat,
        width: u32,
        height: u32,
        mips: &[&[u8]],
    ) -> TextureHandle {
        assert!(
            width.is_multiple_of(4) && height.is_multiple_of(4),
            "BC textures need sides in whole blocks"
        );
        self.upload_levels(format.wgpu(), width, height, mips, 4, 16)
    }

    fn upload_levels(
        &mut self,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        mips: &[&[u8]],
        block: u32,
        block_bytes: u32,
    ) -> TextureHandle {
        let device = &self.ctx.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("material texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (level, data) in mips.iter().enumerate() {
            let (w, h) = ((width >> level).max(1), (height >> level).max(1));
            // Copies of compressed levels cover whole blocks (the level's physical size).
            let (bw, bh) = (w.div_ceil(block), h.div_ceil(block));
            assert_eq!(
                data.len(),
                (bw * bh * block_bytes) as usize,
                "mip {level} size"
            );
            self.ctx.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bw * block_bytes),
                    rows_per_image: Some(bh),
                },
                wgpu::Extent3d {
                    width: bw * block,
                    height: bh * block,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&Default::default());
        self.textures.push(GpuTexture { view });
        TextureHandle(self.textures.len() as u32 - 1)
    }
}
