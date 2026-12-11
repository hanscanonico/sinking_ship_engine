//! Uploads of data prepared offline (by `shoal_asset::bake`): meshes from borrowed slices and
//! textures whose mip chains, block-compressed or not, are already made.

use glam::Vec4;
use wgpu::util::DeviceExt;

use crate::slots::Room;
use crate::{
    lod, GpuMaterial, GpuMesh, GpuTexture, MaterialHandle, MeshData, MeshHandle, MeshSlot,
    Renderer, TextureHandle, Vertex,
};

/// Every mesh buffer can be written again (`update_mesh`).
const MESH_USAGE: wgpu::BufferUsages = wgpu::BufferUsages::COPY_DST;

/// What was added to a renderer between [`Renderer::record_added`] and
/// [`Renderer::take_added`], less what was removed meanwhile: to free together
/// ([`Renderer::free_added`]), as a ship's dressing is when another is dressed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub meshes: Vec<MeshHandle>,
    pub materials: Vec<MaterialHandle>,
    pub textures: Vec<TextureHandle>,
}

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

/// A mesh's parts with their levels of detail made (ADR 0051, 0085): the slow half of
/// [`Renderer::add_mesh_parts`], which [`MeshLevels::of`] does on any thread, leaving the
/// window's only the upload ([`Renderer::add_mesh_parts_made`]).
#[derive(Debug, PartialEq)]
pub struct MeshLevels {
    making: lod::Making,
    locked: bool,
    corners: usize,
    bounds: Vec<Vec4>,
    made: Vec<(lod::Made, Option<lod::Made>)>,
}

impl MeshLevels {
    /// The levels of one set of corners and several index lists over it, as a renderer making
    /// `making` ([`Renderer::lod_making`]) makes them in [`Renderer::add_mesh_parts`]: each
    /// part's borders kept. On the calling thread, one part after another.
    pub fn of(vertices: &[Vertex], parts: &[&[u32]], making: lod::Making) -> MeshLevels {
        levels(vertices, parts, making, true, None)
    }

    /// The levels of a mesh of its own, as [`Renderer::add_mesh_slices`] makes them: its
    /// borders free, since nothing meets them.
    pub fn of_one(vertices: &[Vertex], indices: &[u32], making: lod::Making) -> MeshLevels {
        levels(vertices, &[indices], making, false, None)
    }

    /// Whether these are the levels a renderer making `making` would make of these corners and
    /// parts, their borders `locked` or not, as far as their counts tell.
    fn fits(
        &self,
        vertices: &[Vertex],
        parts: &[&[u32]],
        making: lod::Making,
        locked: bool,
    ) -> bool {
        self.making == making
            && self.locked == locked
            && self.corners == vertices.len()
            && self.made.len() == parts.len()
            && self
                .made
                .iter()
                .zip(parts)
                .all(|((camera, _), part)| camera.indices[0].len() == part.len())
    }
}

/// Each part's sphere and two chains (ADR 0051): the camera's, and the depth-only passes' over
/// its corners welded by position (none where that is the camera's LOD0 again, or levels are
/// off). Made side by side on `jobs` when given and there is anything to make.
fn levels(
    vertices: &[Vertex],
    parts: &[&[u32]],
    making: lod::Making,
    locked: bool,
    jobs: Option<&shoal_jobs::JobPool>,
) -> MeshLevels {
    let bounds: Vec<Vec4> = parts
        .iter()
        .map(|part| crate::cull::mesh_sphere(part.iter().map(|&i| vertices[i as usize].pos)))
        .collect();
    let weld = making.levels.then(|| lod::weld(vertices));
    let make = |&(part, radius): &(&[u32], f32)| {
        let camera = lod::make(vertices, part, radius, making, lod::For::Camera { locked });
        let depth = weld.as_ref().map(|weld| {
            let welded = lod::welded(part, weld);
            lod::make(vertices, &welded, radius, making, lod::For::Depth)
        });
        let depth = depth.filter(|d| d.indices.len() > 1 || d.indices[0] != camera.indices[0]);
        (camera, depth)
    };
    let each: Vec<(&[u32], f32)> = parts.iter().zip(&bounds).map(|(p, b)| (*p, b.w)).collect();
    let made = match jobs {
        Some(jobs) if making != lod::Making::NONE => jobs.par_map(&each, 1, make),
        _ => each.iter().map(make).collect(),
    };
    MeshLevels {
        making,
        locked,
        corners: vertices.len(),
        bounds,
        made,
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

    /// What is made of a mesh's indices as it is added (ADR 0051): what [`MeshLevels::of`] is
    /// asked for, to make them as this renderer would.
    pub fn lod_making(&self) -> lod::Making {
        lod::Making {
            levels: self.lod_levels,
            reorder: self.lod_reorder,
        }
    }

    /// Upload a mesh from borrowed slices (e.g. straight out of a baked file): into the mesh
    /// pool (ADR 0047), or buffers of its own when the pool is off or the mesh is empty. Its
    /// levels of detail are made from it (ADR 0051), their indices after its own.
    pub fn add_mesh_slices(&mut self, vertices: &[Vertex], indices: &[u32]) -> MeshHandle {
        self.add_parts(vertices, &[indices], false)[0]
    }

    /// Upload one set of corners and several index lists over it (a ship's stretch, a list per
    /// paint), a handle to each, culled by the corners it uses. Each part's LODs are made side by
    /// side on the pool (ADR 0051) with its borders kept, since the next stretch meets them.
    pub fn add_mesh_parts(&mut self, vertices: &[Vertex], parts: &[&[u32]]) -> Vec<MeshHandle> {
        self.add_parts(vertices, parts, true)
    }

    /// [`Renderer::add_mesh_parts`] of parts whose levels are made already ([`MeshLevels::of`]
    /// these very corners and parts): the upload alone. Levels made otherwise than this
    /// renderer makes them now are made again here.
    pub fn add_mesh_parts_made(
        &mut self,
        vertices: &[Vertex],
        parts: &[&[u32]],
        levels: &MeshLevels,
    ) -> Vec<MeshHandle> {
        if levels.fits(vertices, parts, self.lod_making(), true) {
            self.add_levels(vertices, parts, levels)
        } else {
            self.add_mesh_parts(vertices, parts)
        }
    }

    /// [`Renderer::add_mesh_slices`] of a mesh whose levels are made already
    /// ([`MeshLevels::of_one`] these very corners and indices): the upload alone. Levels made
    /// otherwise than this renderer makes them now are made again here.
    pub fn add_mesh_slices_made(
        &mut self,
        vertices: &[Vertex],
        indices: &[u32],
        levels: &MeshLevels,
    ) -> MeshHandle {
        if levels.fits(vertices, &[indices], self.lod_making(), false) {
            self.add_levels(vertices, &[indices], levels)[0]
        } else {
            self.add_mesh_slices(vertices, indices)
        }
    }

    /// `add_mesh_parts`, the parts' borders locked in their coarser levels or not.
    fn add_parts(
        &mut self,
        vertices: &[Vertex],
        parts: &[&[u32]],
        locked: bool,
    ) -> Vec<MeshHandle> {
        let made = levels(vertices, parts, self.lod_making(), locked, Some(&self.jobs));
        self.add_levels(vertices, parts, &made)
    }

    /// The parts uploaded with their levels as made.
    fn add_levels(
        &mut self,
        vertices: &[Vertex],
        parts: &[&[u32]],
        levels: &MeshLevels,
    ) -> Vec<MeshHandle> {
        let (bounds, made) = (&levels.bounds, &levels.made);
        // The index list laid out: every part's LOD0, then each part's coarser levels, then
        // each part's depth chain (where it is not its LOD0 alone); where each level starts.
        let mut all: Vec<u32> = Vec::new();
        let mut at: Vec<[[u32; lod::MAX_LEVELS]; 2]> = vec![[[0; lod::MAX_LEVELS]; 2]; parts.len()];
        let lay = |all: &mut Vec<u32>, at: &mut u32, indices: &[u32]| {
            *at = all.len() as u32;
            all.extend_from_slice(indices);
        };
        for (k, (camera, _)) in made.iter().enumerate() {
            lay(&mut all, &mut at[k][0][0], &camera.indices[0]);
        }
        for (k, (camera, _)) in made.iter().enumerate() {
            for (l, indices) in camera.indices.iter().enumerate().skip(1) {
                lay(&mut all, &mut at[k][0][l], indices);
            }
        }
        for (k, (_, depth)) in made.iter().enumerate() {
            for (l, indices) in depth.iter().flat_map(|d| d.indices.iter().enumerate()) {
                lay(&mut all, &mut at[k][1][l], indices);
            }
        }
        let (gpu, pooled) = self.mesh_buffers(vertices, &all, parts.len() as u32);
        let mut handles = Vec::with_capacity(parts.len());
        for (k, (part, (camera, depth))) in parts.iter().zip(made).enumerate() {
            let chain = camera.chain(|l| gpu.first_index + at[k][0][l]);
            let depth = match depth {
                Some(d) => d.chain(|l| gpu.first_index + at[k][1][l]),
                // Its LOD0 drawn whole by the depth-only passes too.
                None => {
                    let l = chain.levels[0];
                    lod::Chain::single(l.first_index, l.index_count, l.vertices)
                }
            };
            let slot = self.tables.meshes.insert(MeshSlot {
                gpu: GpuMesh {
                    vertices: gpu.vertices.clone(),
                    indices: gpu.indices.clone(),
                    first_index: chain.levels[0].first_index,
                    index_count: part.len() as u32,
                    base_vertex: gpu.base_vertex,
                },
                triangles: part.len() as u32 / 3,
                bounds: bounds[k],
                room: Room {
                    vertices: vertices.len() as u64,
                    indices: all.len() as u64,
                    // A pooled mesh rewritten takes buffers of its own.
                    shared: parts.len() > 1 || pooled.is_some(),
                },
                pooled,
                chain,
                depth,
            });
            handles.push(MeshHandle::of(slot));
        }
        handles
    }

    /// Buffers for `users` meshes over these corners and indices: a place in the pool when it
    /// is on and they are not empty, else buffers of their own; and the place taken.
    fn mesh_buffers(
        &mut self,
        vertices: &[Vertex],
        indices: &[u32],
        users: u32,
    ) -> (GpuMesh, Option<(crate::slots::Key, u32)>) {
        let device = &self.ctx.device;
        if self.pool_meshes {
            if let Some(p) =
                self.tables
                    .mesh_pool
                    .add(device, &self.ctx.queue, vertices, indices, users)
            {
                return (
                    GpuMesh {
                        vertices: p.vertices,
                        indices: p.indices,
                        first_index: p.first_index,
                        index_count: 0,
                        base_vertex: p.base_vertex,
                    },
                    Some((p.taken, p.page)),
                );
            }
        }
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: MESH_USAGE | wgpu::BufferUsages::VERTEX,
        });
        let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("indices"),
            contents: bytemuck::cast_slice(indices),
            usage: MESH_USAGE | wgpu::BufferUsages::INDEX,
        });
        (
            GpuMesh {
                vertices: vb,
                indices: ib,
                first_index: 0,
                index_count: 0,
                base_vertex: 0,
            },
            None,
        )
    }

    /// Rewrite a mesh's corners, indices and bounds: in place while they fit, else into new
    /// buffers with room to grow (ADR 0016). A part of `add_mesh_parts` takes buffers of its own,
    /// leaving its fellows. Panics for a mesh removed.
    pub fn update_mesh(&mut self, mesh: MeshHandle, data: &MeshData) {
        self.update_mesh_slices(mesh, &data.vertices, &data.indices);
    }

    /// [`Renderer::update_mesh`] from borrowed slices.
    pub fn update_mesh_slices(&mut self, mesh: MeshHandle, vertices: &[Vertex], indices: &[u32]) {
        let device = &self.ctx.device;
        let queue = &self.ctx.queue;
        let slot = self
            .tables
            .meshes
            .get_mut(mesh.key())
            .unwrap_or_else(|| panic!("update_mesh: {mesh:?} was removed"));
        let rewrite = slot
            .room
            .rewrite(vertices.len() as u64, indices.len() as u64);
        let buffer = |room: u64, size: usize, usage: wgpu::BufferUsages, label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: room * size as u64,
                usage: MESH_USAGE | usage,
                mapped_at_creation: false,
            })
        };
        // A pooled mesh rewritten leaves its place in the pool (its room is shared, so it gets
        // buffers of its own just below).
        if let Some((taken, _)) = slot.pooled.take() {
            self.tables.mesh_pool.release(taken);
        }
        if let Some(room) = rewrite.vertices {
            slot.gpu.vertices = buffer(
                room,
                std::mem::size_of::<Vertex>(),
                wgpu::BufferUsages::VERTEX,
                "dynamic vertices",
            );
        }
        if let Some(room) = rewrite.indices {
            slot.gpu.indices = buffer(room, 4, wgpu::BufferUsages::INDEX, "dynamic indices");
        }
        if !vertices.is_empty() {
            queue.write_buffer(&slot.gpu.vertices, 0, bytemuck::cast_slice(vertices));
        }
        if !indices.is_empty() {
            queue.write_buffer(&slot.gpu.indices, 0, bytemuck::cast_slice(indices));
        }
        slot.room = slot.room.after(rewrite);
        slot.gpu.first_index = 0;
        slot.gpu.base_vertex = 0;
        slot.gpu.index_count = indices.len() as u32;
        slot.triangles = indices.len() as u32 / 3;
        slot.bounds = crate::cull::mesh_sphere(vertices.iter().map(|v| v.pos));
        // A mesh rewritten as things change is drawn whole: no levels are made for it.
        slot.chain = lod::Chain::single(0, indices.len() as u32, vertices.len() as u32);
        slot.depth = slot.chain;
    }

    /// Free a mesh: its buffers go once nothing holds them (the GPU done with its frames, the other
    /// `add_mesh_parts` parts removed). Its handle goes stale (an item drawing it is skipped, a
    /// debug panic) and its slot is reused under a new generation. A second removal does nothing.
    pub fn remove_mesh(&mut self, mesh: MeshHandle) {
        if let Some(MeshSlot {
            pooled: Some((taken, _)),
            ..
        }) = self.tables.meshes.remove(mesh.key())
        {
            // Its place in the pool is taken again once its last part goes; the frames already
            // submitted that drew it are done before anything written there next.
            self.tables.mesh_pool.release(taken);
        }
    }

    /// Free a material, as [`Renderer::remove_mesh`] frees a mesh. Its textures stay.
    pub fn remove_material(&mut self, material: MaterialHandle) {
        self.tables.materials.remove(material.key());
    }

    /// Free a texture, as [`Renderer::remove_mesh`] frees a mesh: the materials made with it
    /// keep it until they are removed too; sprites of it are no longer drawn. The renderer's
    /// own defaults cannot be removed.
    pub fn remove_texture(&mut self, texture: TextureHandle) {
        let own = [
            self.tables.default_white,
            self.tables.default_normal,
            self.tables.default_wear,
        ];
        assert!(
            !own.contains(&texture),
            "remove_texture: the renderer's own default texture"
        );
        if self.tables.textures.remove(texture.key()).is_some() {
            self.sprites_gpu.forget_texture(texture);
        }
    }

    /// Starts noting every mesh, material and texture added (a recording already going starts
    /// again; recordings do not nest).
    pub fn record_added(&mut self) {
        self.tables.meshes.record();
        self.tables.materials.record();
        self.tables.textures.record();
    }

    /// What was added since [`Renderer::record_added`] and is still held; the recording stops.
    pub fn take_added(&mut self) -> Added {
        Added {
            meshes: self
                .tables
                .meshes
                .take_recorded()
                .into_iter()
                .map(MeshHandle::of)
                .collect(),
            materials: self
                .tables
                .materials
                .take_recorded()
                .into_iter()
                .map(MaterialHandle::of)
                .collect(),
            textures: self
                .tables
                .textures
                .take_recorded()
                .into_iter()
                .map(TextureHandle::of)
                .collect(),
        }
    }

    /// Frees all of a recording. What its owner removed itself since is stale and left be.
    pub fn free_added(&mut self, added: &Added) {
        for &mesh in &added.meshes {
            self.remove_mesh(mesh);
        }
        for &material in &added.materials {
            self.remove_material(material);
        }
        for &texture in &added.textures {
            self.remove_texture(texture);
        }
    }

    /// How many meshes, materials and textures are held (the renderer's three default textures
    /// among them): for a game to see what it leaks.
    pub fn held(&self) -> (usize, usize, usize) {
        (
            self.tables.meshes.count(),
            self.tables.materials.count(),
            self.tables.textures.count(),
        )
    }

    pub(crate) fn mesh_slot(&self, mesh: MeshHandle) -> &MeshSlot {
        self.tables
            .meshes
            .get(mesh.key())
            .unwrap_or_else(|| panic!("{mesh:?} was removed"))
    }

    pub(crate) fn mesh_gpu(&self, mesh: MeshHandle) -> &GpuMesh {
        &self.mesh_slot(mesh).gpu
    }

    pub(crate) fn material_gpu(&self, material: MaterialHandle) -> &GpuMaterial {
        self.tables
            .materials
            .get(material.key())
            .unwrap_or_else(|| panic!("{material:?} was removed"))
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
        TextureHandle::of(self.tables.textures.insert(GpuTexture { view }))
    }

    pub fn add_mesh(&mut self, mesh: &MeshData) -> MeshHandle {
        self.add_mesh_slices(&mesh.vertices, &mesh.indices)
    }

    /// Upload an RGBA8 image with a full mip chain made on the CPU (gamma-correct when `srgb`).
    pub fn add_texture_rgba8(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
        srgb: bool,
    ) -> TextureHandle {
        assert_eq!(rgba.len(), (width * height * 4) as usize);
        let mips = mip_chain(width, height, rgba, srgb);
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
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
        for (level, (w, h, data)) in mips.iter().enumerate() {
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
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(*h),
                },
                wgpu::Extent3d {
                    width: *w,
                    height: *h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&Default::default());
        TextureHandle::of(self.tables.textures.insert(GpuTexture { view }))
    }

    /// A mesh's bounding sphere in its own space: centre (xyz) and radius (w).
    /// Panics for a mesh removed.
    pub fn mesh_sphere(&self, mesh: MeshHandle) -> Vec4 {
        self.mesh_slot(mesh).bounds
    }

    /// A mesh's levels of detail (ADR 0051), LOD0 first, of the camera's chain or (`depth`) the
    /// depth-only passes': each one's triangles, the corners they use, and how far it strays
    /// from LOD0 (metres, in the mesh's own space). Panics for a mesh removed.
    pub fn mesh_levels(&self, mesh: MeshHandle, depth: bool) -> Vec<(u32, u32, f32)> {
        let slot = self.mesh_slot(mesh);
        let chain = if depth { &slot.depth } else { &slot.chain };
        chain.levels[..chain.count as usize]
            .iter()
            .map(|l| (l.index_count / 3, l.vertices, l.error))
            .collect()
    }
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

/// Box-filtered mip chain; colour channels averaged in linear light when `srgb`.
fn mip_chain(width: u32, height: u32, rgba: &[u8], srgb: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let lut: Vec<f32> = (0..=255u8).map(srgb_to_linear).collect();
    let mut out = vec![(width, height, rgba.to_vec())];
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let prev = &out.last().unwrap().2;
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut sum = 0.0f32;
                    let mut n = 0.0f32;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let sx = (x * 2 + dx).min(w - 1);
                            let sy = (y * 2 + dy).min(h - 1);
                            let v = prev[((sy * w + sx) * 4 + c) as usize];
                            sum += if srgb && c < 3 {
                                lut[v as usize]
                            } else {
                                v as f32 / 255.0
                            };
                            n += 1.0;
                        }
                    }
                    let avg = sum / n;
                    next[((y * nw + x) * 4 + c) as usize] = if srgb && c < 3 {
                        linear_to_srgb(avg)
                    } else {
                        (avg * 255.0 + 0.5) as u8
                    };
                }
            }
        }
        out.push((nw, nh, next));
        w = nw;
        h = nh;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mips_reach_one_pixel() {
        let m = mip_chain(8, 4, &[200; 8 * 4 * 4], true);
        assert_eq!(m.len(), 4);
        assert_eq!((m[3].0, m[3].1), (1, 1));
        // A flat image stays the same colour at every level.
        assert!(m
            .iter()
            .all(|(_, _, d)| d.iter().all(|&v| (v as i32 - 200).abs() <= 1)));
    }
}
