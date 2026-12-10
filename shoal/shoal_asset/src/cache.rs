//! Byte layout of the cache files, little-endian. A file is read whole into a 16-byte aligned
//! buffer, so arrays are borrowed in place (`bytemuck`), never copied. A figure's extension
//! chunks are each 16-byte aligned and start with their own version, [`FIGURE_CHUNK_VERSION`].
//! ```text
//! <stem>-<path hash>.model
//! 0   "SHOALMDL"  u32 version  u32 0  u64 recipe  u64 key  u64 meta_len  u64 layouts
//! 48  meta: sources, bounds, textures, materials, parts, extensions (see write_model)
//!     zero padding to 16
//!     bulk: each part's vertices then indices, every array 16-byte aligned
//!     layouts: vertex_layouts(), so a file made with other vertex layouts is stale
//!
//! tex/<key>.tex
//! 0   "SHOALTEX"  u32 version  u32 format  u32 width  u32 height  u32 mips  u32 0
//! 32  u64 key  u64 0
//! 48  mips x (u64 offset, u64 len), offsets from the start of the file
//!     each level's bytes, 16-byte aligned
//!
//! figure chunks, in the .model
//! SKIN  u32 version  u32 0  u64 meta_len
//!       meta: u32 nodes x (str name, i32 parent, f32x3 t, f32x4 r, f32x3 s)
//!             u32 joints x (u32 node, f32x16 inverse bind)
//!             u32 parts x (str name, i32 material, u64 voff, u64 vcount, u64 ioff, u64 icount)
//!       zero padding to 16, then each part's SkinnedVertex and u32 index arrays, 16-byte
//!       aligned, offsets from the end of that padding
//! ANIM  u32 version  u32 clips x (str name, f32 duration, u32 tracks x (u32 node, u8 channel,
//!       u8 step, u32 n, f32 times[n], u32 m, f32x4 values[m]))   keys exactly as glTF stores them
//! MRPH  u32 version  u32 entries x (u32 part, u32 targets x (str name, f32 default weight,
//!       u32 n, u8 has_normals, u32 vertices[n], f32x3 positions[n], f32x3 normals[n]?))
//! ```

use std::ops::Range;

use bytemuck::Pod;
use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_mesh::{MaterialFactors, SkinnedVertex, Vertex, VertexAttr};

use crate::bake::{
    BakedMaterial, BakedModel, BakedPart, BakedTexture, TexRole, TextureRef, EXT_ANIMATIONS,
    EXT_MORPHS, EXT_SKIN,
};
use crate::bc::TexFormat;
use crate::figure::{Channel, Clip, FigurePart, MorphTarget, Skeleton, Track, Trs};
use crate::hash::combine;
use crate::{AssetError, MaterialLook};

/// Model file layout. 2: materials carry their [`MaterialLook`]; figures their chunks.
pub const MODEL_VERSION: u32 = 2;
/// Texture file layout (and part of every texture key: bump it and every texture rebakes).
pub const TEX_VERSION: u32 = 1;
/// Layout of the SKIN, ANIM and MRPH chunks.
pub const FIGURE_CHUNK_VERSION: u32 = 1;
const MODEL_MAGIC: &[u8; 8] = b"SHOALMDL";
const TEX_MAGIC: &[u8; 8] = b"SHOALTEX";
pub const HEADER: usize = 48;

/// A hash of the vertex layouts a model file holds ([`Vertex`] in its parts, [`SkinnedVertex`]
/// in its SKIN chunk): their sizes and attributes, so a changed layout rebakes on its own.
pub fn vertex_layouts() -> u64 {
    layouts_hash(&[
        (Vertex::SIZE, &Vertex::ATTRIBUTES),
        (SkinnedVertex::SIZE, &SkinnedVertex::ATTRIBUTES),
    ])
}

/// A hash of vertex layouts, each its size and its attributes.
fn layouts_hash(layouts: &[(usize, &[VertexAttr])]) -> u64 {
    let mut h = 0;
    for &(size, attributes) in layouts {
        h = combine(h, size as u64);
        for a in attributes {
            h = combine(h, a.location as u64);
            h = combine(h, a.format as u64);
            h = combine(h, a.offset as u64);
        }
    }
    h
}

/// A whole cache file, 16-byte aligned so arrays inside can be cast in place.
pub struct Blob(BlobInner);

enum BlobInner {
    Bytes(Vec<u8>),
    /// The allocator gave unaligned bytes (never seen in practice): one copy into words.
    Words(Vec<u128>, usize),
}

impl Blob {
    pub fn new(bytes: Vec<u8>) -> Self {
        if (bytes.as_ptr() as usize).is_multiple_of(16) {
            return Blob(BlobInner::Bytes(bytes));
        }
        let mut words = vec![0u128; bytes.len().div_ceil(16)];
        bytemuck::cast_slice_mut::<u128, u8>(&mut words)[..bytes.len()].copy_from_slice(&bytes);
        Blob(BlobInner::Words(words, bytes.len()))
    }

    pub fn bytes(&self) -> &[u8] {
        match &self.0 {
            BlobInner::Bytes(b) => b,
            BlobInner::Words(w, n) => &bytemuck::cast_slice(w)[..*n],
        }
    }
}

impl std::fmt::Debug for Blob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Blob({} bytes)", self.bytes().len())
    }
}

#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i32(&mut self, v: Option<usize>) {
        self.buf
            .extend_from_slice(&v.map_or(-1, |v| v as i32).to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f32s(&mut self, v: &[f32]) {
        for x in v {
            self.buf.extend_from_slice(&x.to_le_bytes());
        }
    }
    pub fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.buf.extend_from_slice(s.as_bytes());
    }
    /// A plain array, unaligned, with no count.
    pub fn pods<T: Pod>(&mut self, v: &[T]) {
        self.buf.extend_from_slice(bytemuck::cast_slice(v));
    }
    pub fn align16(&mut self) {
        self.buf.resize(self.buf.len().next_multiple_of(16), 0);
    }
    /// Append `bytes` 16-byte aligned; returns where they start.
    pub fn array(&mut self, bytes: &[u8]) -> usize {
        self.align16();
        let at = self.buf.len();
        self.buf.extend_from_slice(bytes);
        at
    }
}

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

fn corrupt(what: &str) -> AssetError {
    AssetError::Corrupt(what.to_string())
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8], pos: usize) -> Self {
        Self { buf, pos }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], AssetError> {
        let s = self
            .buf
            .get(self.pos..self.pos + n)
            .ok_or_else(|| corrupt("truncated"))?;
        self.pos += n;
        Ok(s)
    }
    pub fn u8(&mut self) -> Result<u8, AssetError> {
        Ok(self.take(1)?[0])
    }
    pub fn u32(&mut self) -> Result<u32, AssetError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn index(&mut self) -> Result<Option<usize>, AssetError> {
        let v = i32::from_le_bytes(self.take(4)?.try_into().unwrap());
        Ok((v >= 0).then_some(v as usize))
    }
    pub fn u64(&mut self) -> Result<u64, AssetError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn f32s<const N: usize>(&mut self) -> Result<[f32; N], AssetError> {
        let b = self.take(4 * N)?;
        Ok(std::array::from_fn(|i| {
            f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
        }))
    }
    pub fn str(&mut self) -> Result<String, AssetError> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| corrupt("name"))
    }
    /// `n` plain values, copied out (any alignment).
    pub fn pods<T: Pod>(&mut self, n: usize) -> Result<Vec<T>, AssetError> {
        let bytes = n
            .checked_mul(std::mem::size_of::<T>())
            .ok_or_else(|| corrupt("count"))?;
        Ok(bytemuck::pod_collect_to_vec(self.take(bytes)?))
    }
    pub fn f32(&mut self) -> Result<f32, AssetError> {
        Ok(self.f32s::<1>()?[0])
    }
    /// A count, bounded by the bytes left so a damaged file cannot ask for huge allocations.
    pub fn count(&mut self) -> Result<usize, AssetError> {
        let n = self.u32()? as usize;
        if n > self.buf.len() - self.pos {
            return Err(corrupt("count"));
        }
        Ok(n)
    }
}

/// Where a source file stood when it was baked; paths are relative to the model's folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceStamp {
    pub path: String,
    pub len: u64,
    /// Modification time in ns since the Unix epoch: the cheap check before rehashing.
    pub mtime: u64,
    pub hash: u64,
}

/// The fixed head of a model file. (The recipe is kept for tools; the key already covers it.)
pub struct ModelHeader {
    pub key: u64,
}

pub fn read_model_header(bytes: &[u8]) -> Result<ModelHeader, AssetError> {
    if bytes.len() < HEADER || &bytes[..8] != MODEL_MAGIC {
        return Err(corrupt("not a model file"));
    }
    let mut r = Reader::new(bytes, 8);
    if r.u32()? != MODEL_VERSION {
        return Err(AssetError::Stale("made by another baker version".into()));
    }
    r.u32()?;
    let _recipe = r.u64()?;
    let key = r.u64()?;
    let _meta_len = r.u64()?;
    if r.u64()? != vertex_layouts() {
        return Err(AssetError::Stale("made with other vertex layouts".into()));
    }
    Ok(ModelHeader { key })
}

/// Everything a model file holds, borrowed for writing.
pub struct ModelOut<'a> {
    pub recipe: u64,
    pub key: u64,
    pub sources: &'a [SourceStamp],
    pub bounds: (Vec3, Vec3),
    pub textures: &'a [TextureRef],
    pub materials: &'a [BakedMaterial],
    pub parts: &'a [(BakedPartOut<'a>, &'a [Vertex], &'a [u32])],
    pub extensions: &'a [(u32, &'a [u8])],
}

pub struct BakedPartOut<'a> {
    pub root_name: &'a str,
    pub node_name: &'a str,
    pub material: Option<usize>,
    pub transform: Mat4,
}

pub fn write_model(m: &ModelOut) -> Vec<u8> {
    let mut meta = Writer::default();
    meta.u32(m.sources.len() as u32);
    for s in m.sources {
        meta.str(&s.path);
        meta.u64(s.len);
        meta.u64(s.mtime);
        meta.u64(s.hash);
    }
    meta.f32s(&m.bounds.0.to_array());
    meta.f32s(&m.bounds.1.to_array());
    meta.u32(m.textures.len() as u32);
    for t in m.textures {
        meta.u64(t.key);
        meta.u32(t.role as u32);
    }
    meta.u32(m.materials.len() as u32);
    for mat in m.materials {
        let d = &mat.desc;
        meta.str(&mat.name);
        meta.f32s(&d.base_color.to_array());
        meta.f32s(&[d.metallic, d.roughness]);
        meta.f32s(&d.emissive.to_array());
        meta.f32s(&[d.normal_scale, d.occlusion_strength, d.alpha_cutoff]);
        meta.f32s(&d.uv_scale);
        meta.f32s(&d.uv_offset);
        meta.u8(d.casts_shadow as u8);
        meta.i32(mat.base_color);
        meta.i32(mat.normal);
        meta.i32(mat.orm);
        meta.u8(mat.look.tint_slot.is_some() as u8);
        meta.str(mat.look.tint_slot.as_deref().unwrap_or(""));
        meta.u32(mat.look.skins.len() as u32);
        for skin in &mat.look.skins {
            meta.str(skin);
        }
    }

    let mut bulk = Writer::default();
    meta.u32(m.parts.len() as u32);
    for (p, vertices, indices) in m.parts {
        meta.str(p.root_name);
        meta.str(p.node_name);
        meta.i32(p.material);
        meta.f32s(&p.transform.to_cols_array());
        meta.u64(bulk.array(bytemuck::cast_slice(vertices)) as u64);
        meta.u64(vertices.len() as u64);
        meta.u64(bulk.array(bytemuck::cast_slice(indices)) as u64);
        meta.u64(indices.len() as u64);
    }
    meta.u32(m.extensions.len() as u32);
    for (tag, bytes) in m.extensions {
        meta.u32(*tag);
        meta.u64(bulk.array(bytes) as u64);
        meta.u64(bytes.len() as u64);
    }

    let mut out = Writer::default();
    out.buf.extend_from_slice(MODEL_MAGIC);
    out.u32(MODEL_VERSION);
    out.u32(0);
    out.u64(m.recipe);
    out.u64(m.key);
    out.u64(meta.buf.len() as u64);
    out.u64(vertex_layouts());
    out.buf.extend_from_slice(&meta.buf);
    out.align16();
    out.buf.extend_from_slice(&bulk.buf);
    out.buf
}

fn range(base: usize, off: u64, len: usize, total: usize) -> Result<Range<usize>, AssetError> {
    let start = base + off as usize;
    if !off.is_multiple_of(16) || start.checked_add(len).is_none_or(|end| end > total) {
        return Err(corrupt("array out of bounds"));
    }
    Ok(start..start + len)
}

/// Parse a model file; the sources come back for the caller to check.
pub fn read_model(blob: Blob) -> Result<(BakedModel, Vec<SourceStamp>), AssetError> {
    let bytes = blob.bytes();
    let head = read_model_header(bytes)?;
    let mut r = Reader::new(bytes, 32);
    let meta_len = r.u64()? as usize;
    let total = bytes.len();
    if meta_len > total {
        return Err(corrupt("truncated"));
    }
    let bulk = (HEADER + meta_len).next_multiple_of(16);
    if bulk > total {
        return Err(corrupt("truncated"));
    }
    let mut r = Reader::new(&bytes[..HEADER + meta_len], HEADER);

    let n = r.count()?;
    let mut sources = Vec::with_capacity(n);
    for _ in 0..n {
        sources.push(SourceStamp {
            path: r.str()?,
            len: r.u64()?,
            mtime: r.u64()?,
            hash: r.u64()?,
        });
    }
    let bounds_min = Vec3::from(r.f32s::<3>()?);
    let bounds_max = Vec3::from(r.f32s::<3>()?);

    let n = r.count()?;
    let mut textures = Vec::with_capacity(n);
    for _ in 0..n {
        let key = r.u64()?;
        let role = TexRole::from_tag(r.u32()?).ok_or_else(|| corrupt("texture role"))?;
        textures.push(TextureRef { key, role });
    }
    let tex_index = |i: Option<usize>| match i {
        Some(i) if i >= textures.len() => Err(corrupt("texture index")),
        i => Ok(i),
    };

    let n = r.count()?;
    let mut materials = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.str()?;
        let base_color = Vec4::from(r.f32s::<4>()?);
        let [metallic, roughness] = r.f32s()?;
        let emissive = Vec3::from(r.f32s::<3>()?);
        let [normal_scale, occlusion_strength, alpha_cutoff] = r.f32s()?;
        let uv_scale = r.f32s()?;
        let uv_offset = r.f32s()?;
        let casts_shadow = r.u8()? != 0;
        let (base_color_i, normal_i, orm_i) = (r.index()?, r.index()?, r.index()?);
        let tinted = r.u8()? != 0;
        let slot = r.str()?;
        let skins = (0..r.count()?)
            .map(|_| r.str())
            .collect::<Result<Vec<_>, _>>()?;
        materials.push(BakedMaterial {
            name,
            desc: MaterialFactors {
                base_color,
                metallic,
                roughness,
                emissive,
                normal_scale,
                occlusion_strength,
                alpha_cutoff,
                uv_scale,
                uv_offset,
                casts_shadow,
            },
            base_color: tex_index(base_color_i)?,
            normal: tex_index(normal_i)?,
            orm: tex_index(orm_i)?,
            look: MaterialLook {
                tint_slot: tinted.then_some(slot),
                skins,
            },
        });
    }

    let n = r.count()?;
    let mut parts = Vec::with_capacity(n);
    for _ in 0..n {
        let root_name = r.str()?;
        let node_name = r.str()?;
        let material = r.index()?;
        if material.is_some_and(|m| m >= materials.len()) {
            return Err(corrupt("material index"));
        }
        let transform = Mat4::from_cols_array(&r.f32s::<16>()?);
        let (voff, vn) = (r.u64()?, r.u64()? as usize);
        let (ioff, inn) = (r.u64()?, r.u64()? as usize);
        parts.push(BakedPart {
            root_name,
            node_name,
            material,
            transform,
            vertices: range(bulk, voff, vn * std::mem::size_of::<Vertex>(), total)?,
            indices: range(bulk, ioff, inn * 4, total)?,
        });
    }
    let n = r.count()?;
    let mut extensions = Vec::with_capacity(n);
    for _ in 0..n {
        let tag = r.u32()?;
        let (off, len) = (r.u64()?, r.u64()? as usize);
        extensions.push((tag, range(bulk, off, len, total)?));
    }

    Ok((
        BakedModel {
            key: head.key,
            blob,
            parts,
            materials,
            textures,
            bounds_min,
            bounds_max,
            extensions,
        },
        sources,
    ))
}

pub fn write_texture(
    key: u64,
    format: TexFormat,
    width: u32,
    height: u32,
    mips: &[Vec<u8>],
) -> Vec<u8> {
    let mut w = Writer::default();
    w.buf.extend_from_slice(TEX_MAGIC);
    w.u32(TEX_VERSION);
    w.u32(format as u32);
    w.u32(width);
    w.u32(height);
    w.u32(mips.len() as u32);
    w.u32(0);
    w.u64(key);
    w.u64(0);
    let table = w.buf.len();
    w.buf.resize(table + mips.len() * 16, 0);
    for (i, m) in mips.iter().enumerate() {
        let at = w.array(m);
        let e = table + i * 16;
        w.buf[e..e + 8].copy_from_slice(&(at as u64).to_le_bytes());
        w.buf[e + 8..e + 16].copy_from_slice(&(m.len() as u64).to_le_bytes());
    }
    w.buf
}

pub fn read_texture(blob: Blob) -> Result<BakedTexture, AssetError> {
    let bytes = blob.bytes();
    if bytes.len() < HEADER || &bytes[..8] != TEX_MAGIC {
        return Err(corrupt("not a texture file"));
    }
    let mut r = Reader::new(bytes, 8);
    if r.u32()? != TEX_VERSION {
        return Err(AssetError::Stale(
            "texture made by another baker version".into(),
        ));
    }
    let format = TexFormat::from_tag(r.u32()?).ok_or_else(|| corrupt("texture format"))?;
    let (width, height) = (r.u32()?, r.u32()?);
    let n = r.u32()? as usize;
    r.u32()?;
    let key = r.u64()?;
    let mut r = Reader::new(bytes, HEADER);
    let mut mips = Vec::with_capacity(n.min(32));
    for level in 0..n {
        let (off, len) = (r.u64()?, r.u64()? as usize);
        let (w, h) = ((width >> level).max(1), (height >> level).max(1));
        if len != format.level_bytes(w, h) {
            return Err(corrupt("mip size"));
        }
        mips.push(range(0, off, len, bytes.len())?);
    }
    Ok(BakedTexture {
        key,
        blob,
        format,
        width,
        height,
        mips,
    })
}

// ---------------------------------------------------------------------------------------------
// Figure chunks

fn channel_tag(c: Channel) -> u8 {
    match c {
        Channel::Translation => 0,
        Channel::Rotation => 1,
        Channel::Scale => 2,
    }
}

fn write_skin(skeleton: &Skeleton, parts: &[FigurePart]) -> Vec<u8> {
    let mut meta = Writer::default();
    meta.u32(skeleton.names.len() as u32);
    for i in 0..skeleton.names.len() {
        meta.str(&skeleton.names[i]);
        meta.i32(skeleton.parents[i]);
        let r = &skeleton.rest[i];
        meta.f32s(&r.t.to_array());
        meta.f32s(&r.r.to_array());
        meta.f32s(&r.s.to_array());
    }
    meta.u32(skeleton.joint_nodes.len() as u32);
    for (&n, ib) in skeleton.joint_nodes.iter().zip(&skeleton.inverse_bind) {
        meta.u32(n as u32);
        meta.f32s(&ib.to_cols_array());
    }
    let mut bulk = Writer::default();
    meta.u32(parts.len() as u32);
    for p in parts {
        meta.str(&p.name);
        meta.i32(p.material);
        meta.u64(bulk.array(bytemuck::cast_slice(&p.vertices)) as u64);
        meta.u64(p.vertices.len() as u64);
        meta.u64(bulk.array(bytemuck::cast_slice(&p.indices)) as u64);
        meta.u64(p.indices.len() as u64);
    }
    let mut out = Writer::default();
    out.u32(FIGURE_CHUNK_VERSION);
    out.u32(0);
    out.u64(meta.buf.len() as u64);
    out.buf.extend_from_slice(&meta.buf);
    out.align16();
    out.buf.extend_from_slice(&bulk.buf);
    out.buf
}

fn write_animations(clips: &[Clip]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(FIGURE_CHUNK_VERSION);
    w.u32(clips.len() as u32);
    for c in clips {
        w.str(&c.name);
        w.f32s(&[c.duration]);
        w.u32(c.tracks.len() as u32);
        for t in &c.tracks {
            w.u32(t.node as u32);
            w.u8(channel_tag(t.channel));
            w.u8(t.step as u8);
            w.u32(t.times.len() as u32);
            w.pods(&t.times);
            w.u32(t.values.len() as u32);
            for v in &t.values {
                w.f32s(&v.to_array());
            }
        }
    }
    w.buf
}

fn write_morphs(parts: &[FigurePart]) -> Option<Vec<u8>> {
    let with: Vec<(usize, &FigurePart)> = parts
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.morphs.is_empty())
        .collect();
    if with.is_empty() {
        return None;
    }
    let mut w = Writer::default();
    w.u32(FIGURE_CHUNK_VERSION);
    w.u32(with.len() as u32);
    for (i, p) in with {
        w.u32(i as u32);
        w.u32(p.morphs.len() as u32);
        for m in &p.morphs {
            w.str(&m.name);
            w.f32s(&[m.default_weight]);
            w.u32(m.vertices.len() as u32);
            w.u8(!m.normals.is_empty() as u8);
            w.pods(&m.vertices);
            w.pods(&m.positions);
            w.pods(&m.normals);
        }
    }
    Some(w.buf)
}

/// The SKIN, ANIM and (when any part has morph targets) MRPH chunks of a figure.
pub fn write_figure_chunks(
    skeleton: &Skeleton,
    clips: &[Clip],
    parts: &[FigurePart],
) -> Vec<(u32, Vec<u8>)> {
    let mut out = vec![
        (EXT_SKIN, write_skin(skeleton, parts)),
        (EXT_ANIMATIONS, write_animations(clips)),
    ];
    if let Some(m) = write_morphs(parts) {
        out.push((EXT_MORPHS, m));
    }
    out
}

fn chunk_version(r: &mut Reader) -> Result<(), AssetError> {
    if r.u32()? != FIGURE_CHUNK_VERSION {
        return Err(AssetError::Stale(
            "figure made by another baker version".into(),
        ));
    }
    Ok(())
}

fn node_index(i: usize, nodes: usize) -> Result<usize, AssetError> {
    if i < nodes {
        Ok(i)
    } else {
        Err(corrupt("node index"))
    }
}

fn read_skin(bytes: &[u8], materials: usize) -> Result<(Skeleton, Vec<FigurePart>), AssetError> {
    let mut r = Reader::new(bytes, 0);
    chunk_version(&mut r)?;
    r.u32()?;
    let meta_len = r.u64()? as usize;
    let meta_end = 16usize
        .checked_add(meta_len)
        .filter(|&e| e <= bytes.len())
        .ok_or_else(|| corrupt("truncated"))?;
    let bulk = meta_end.next_multiple_of(16);
    let mut r = Reader::new(&bytes[..meta_end], 16);

    let n = r.count()?;
    let mut skeleton = Skeleton {
        names: Vec::with_capacity(n),
        parents: Vec::with_capacity(n),
        rest: Vec::with_capacity(n),
        joint_nodes: Vec::new(),
        inverse_bind: Vec::new(),
    };
    for i in 0..n {
        skeleton.names.push(r.str()?);
        let parent = r.index()?;
        // Parents first, so a pose's globals are one pass in order.
        if parent.is_some_and(|p| p >= i) {
            return Err(corrupt("parent order"));
        }
        skeleton.parents.push(parent);
        skeleton.rest.push(Trs {
            t: Vec3::from(r.f32s::<3>()?),
            r: Quat::from_array(r.f32s::<4>()?),
            s: Vec3::from(r.f32s::<3>()?),
        });
    }
    let joints = r.count()?;
    for _ in 0..joints {
        skeleton.joint_nodes.push(node_index(r.u32()? as usize, n)?);
        skeleton
            .inverse_bind
            .push(Mat4::from_cols_array(&r.f32s::<16>()?));
    }
    let count = r.count()?;
    let mut parts = Vec::with_capacity(count);
    for _ in 0..count {
        let name = r.str()?;
        let material = r.index()?;
        if material.is_some_and(|m| m >= materials) {
            return Err(corrupt("material index"));
        }
        let (voff, vn) = (r.u64()?, r.u64()? as usize);
        let (ioff, inn) = (r.u64()?, r.u64()? as usize);
        let vsize = vn
            .checked_mul(std::mem::size_of::<SkinnedVertex>())
            .ok_or_else(|| corrupt("count"))?;
        let isize = inn.checked_mul(4).ok_or_else(|| corrupt("count"))?;
        let vr = range(bulk, voff, vsize, bytes.len())?;
        let ir = range(bulk, ioff, isize, bytes.len())?;
        let vertices: Vec<SkinnedVertex> = bytemuck::pod_collect_to_vec(&bytes[vr]);
        let indices: Vec<u32> = bytemuck::pod_collect_to_vec(&bytes[ir]);
        if indices.iter().any(|&i| i as usize >= vn) {
            return Err(corrupt("vertex index"));
        }
        parts.push(FigurePart {
            name,
            vertices,
            indices,
            material,
            morphs: Vec::new(),
        });
    }
    Ok((skeleton, parts))
}

fn read_animations(bytes: &[u8], nodes: usize) -> Result<Vec<Clip>, AssetError> {
    let mut r = Reader::new(bytes, 0);
    chunk_version(&mut r)?;
    let n = r.count()?;
    let mut clips = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.str()?;
        let duration = r.f32()?;
        let nt = r.count()?;
        let mut tracks = Vec::with_capacity(nt);
        for _ in 0..nt {
            let node = node_index(r.u32()? as usize, nodes)?;
            let channel = match r.u8()? {
                0 => Channel::Translation,
                1 => Channel::Rotation,
                2 => Channel::Scale,
                _ => return Err(corrupt("channel")),
            };
            let step = r.u8()? != 0;
            let k = r.count()?;
            let times: Vec<f32> = r.pods(k)?;
            let k = r.count()?;
            let values: Vec<[f32; 4]> = r.pods(k)?;
            tracks.push(Track {
                node,
                channel,
                times,
                values: values.into_iter().map(Vec4::from).collect(),
                step,
            });
        }
        clips.push(Clip {
            name,
            duration,
            tracks,
        });
    }
    Ok(clips)
}

fn read_morphs(bytes: &[u8], parts: &mut [FigurePart]) -> Result<(), AssetError> {
    let mut r = Reader::new(bytes, 0);
    chunk_version(&mut r)?;
    for _ in 0..r.count()? {
        let part = r.u32()? as usize;
        let vn = parts
            .get(part)
            .ok_or_else(|| corrupt("morph part"))?
            .vertices
            .len();
        let nt = r.count()?;
        let mut morphs = Vec::with_capacity(nt);
        for _ in 0..nt {
            let name = r.str()?;
            let default_weight = r.f32()?;
            let k = r.count()?;
            let has_normals = r.u8()? != 0;
            let vertices: Vec<u32> = r.pods(k)?;
            if vertices.iter().any(|&v| v as usize >= vn) {
                return Err(corrupt("morph vertex"));
            }
            let positions = r.pods(k)?;
            let normals = if has_normals { r.pods(k)? } else { Vec::new() };
            morphs.push(MorphTarget {
                name,
                default_weight,
                vertices,
                positions,
                normals,
            });
        }
        parts[part].morphs = morphs;
    }
    Ok(())
}

/// The skeleton, clips and skinned parts of a figure.
pub type FigureChunks = (Skeleton, Vec<Clip>, Vec<FigurePart>);

/// Read a baked figure's chunks back; `None` when the model has no skin (not a figure).
pub fn read_figure_chunks(model: &BakedModel) -> Result<Option<FigureChunks>, AssetError> {
    let Some(skin) = model.extension(EXT_SKIN) else {
        return Ok(None);
    };
    let (skeleton, mut parts) = read_skin(skin, model.materials.len())?;
    let clips = match model.extension(EXT_ANIMATIONS) {
        Some(b) => read_animations(b, skeleton.names.len())?,
        None => Vec::new(),
    };
    if let Some(b) = model.extension(EXT_MORPHS) {
        read_morphs(b, &mut parts)?;
    }
    Ok(Some((skeleton, clips, parts)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXT_TEST: u32 = u32::from_le_bytes(*b"TEST");

    fn sample() -> Vec<u8> {
        sample_with(&[(EXT_TEST, b"joints")])
    }

    fn sample_with(extensions: &[(u32, &[u8])]) -> Vec<u8> {
        let verts: Vec<Vertex> = (0..5)
            .map(|i| Vertex {
                pos: [i as f32, 1.0, 2.0],
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                uv: [0.5, i as f32],
                uv1: [9000 * i as u16, 65535],
            })
            .collect();
        let idx = [0u32, 1, 2, 2, 3, 4];
        let part = BakedPartOut {
            root_name: "Root",
            node_name: "Node",
            material: Some(0),
            transform: Mat4::from_translation(Vec3::X),
        };
        let parts = [(part, verts.as_slice(), &idx[..])];
        write_model(&ModelOut {
            recipe: 7,
            key: 42,
            sources: &[SourceStamp {
                path: "../textures/a.png".into(),
                len: 3,
                mtime: 4,
                hash: 5,
            }],
            bounds: (Vec3::ZERO, Vec3::ONE),
            textures: &[TextureRef {
                key: 9,
                role: TexRole::Normal,
            }],
            materials: &[BakedMaterial {
                name: "Mat".into(),
                desc: MaterialFactors {
                    alpha_cutoff: 0.5,
                    uv_scale: [2.0, 3.0],
                    ..Default::default()
                },
                base_color: None,
                normal: Some(0),
                orm: None,
                look: MaterialLook {
                    tint_slot: Some("Boots.Leather".into()),
                    skins: vec!["figure_skin_young".into(), "figure_skin_old".into()],
                },
            }],
            parts: &parts,
            extensions,
        })
    }

    #[test]
    fn model_file_round_trips() {
        let (m, sources) = read_model(Blob::new(sample())).unwrap();
        assert_eq!(m.key, 42);
        assert_eq!(sources[0].path, "../textures/a.png");
        assert_eq!(m.textures[0].role, TexRole::Normal);
        assert_eq!(m.materials[0].normal, Some(0));
        assert_eq!(m.materials[0].desc.uv_scale, [2.0, 3.0]);
        assert_eq!(
            m.materials[0].look.tint_slot.as_deref(),
            Some("Boots.Leather")
        );
        assert_eq!(m.materials[0].look.skins.len(), 2);
        let p = &m.parts[0];
        assert_eq!((p.root_name.as_str(), p.material), ("Root", Some(0)));
        assert_eq!(p.transform, Mat4::from_translation(Vec3::X));
        assert_eq!(m.vertices(p)[4].uv, [0.5, 4.0]);
        assert_eq!(m.vertices(p)[4].uv1, [36000, 65535]);
        assert_eq!(m.indices(p), &[0, 1, 2, 2, 3, 4]);
        assert_eq!(m.extension(EXT_TEST), Some(&b"joints"[..]));
        assert!(read_figure_chunks(&m).unwrap().is_none());
        // Arrays are borrowed in place: they point into the file buffer.
        let file = m.blob.bytes().as_ptr_range();
        assert!(file.contains(&(m.vertices(p).as_ptr() as *const u8)));
    }

    #[test]
    fn damaged_files_are_rejected_not_trusted() {
        let good = sample();
        for cut in [0, 10, HEADER, good.len() / 2, good.len() - 1] {
            let r = read_model(Blob::new(good[..cut].to_vec()));
            assert!(matches!(r, Err(AssetError::Corrupt(_))), "cut at {cut}");
        }
        let mut old = good.clone();
        old[8] = 99; // another version
        assert!(matches!(
            read_model(Blob::new(old)),
            Err(AssetError::Stale(_))
        ));
        let mut other = good.clone();
        other[40] ^= 1; // other vertex layouts
        assert!(matches!(
            read_model(Blob::new(other)),
            Err(AssetError::Stale(_))
        ));
    }

    /// A file made before vertices had a second UV (48 bytes, four attributes; a skinned one
    /// 80, six) is stale by its header's hash alone: `MODEL_VERSION` did not need a bump.
    #[test]
    fn the_layouts_before_the_second_uv_hash_otherwise() {
        use shoal_mesh::AttrFormat::{Float32x2, Float32x3, Float32x4, Uint32x4};
        let attr = |location, format, offset| VertexAttr {
            location,
            format,
            offset,
        };
        let vertex = [
            attr(0, Float32x3, 0),
            attr(1, Float32x3, 12),
            attr(2, Float32x4, 24),
            attr(3, Float32x2, 40),
        ];
        let mut skinned = vertex.to_vec();
        skinned.extend([attr(4, Uint32x4, 48), attr(5, Float32x4, 64)]);
        let before = layouts_hash(&[(48, &vertex), (80, &skinned)]);
        // What the files baked before it carry at byte 40.
        assert_eq!(before, 0x3fda_e683_8fe8_5439);
        assert_ne!(before, vertex_layouts());
        // Now: the first four as they were, then the second UV.
        assert_eq!(Vertex::ATTRIBUTES[..4], vertex);
        assert_eq!((Vertex::SIZE, SkinnedVertex::SIZE), (52, 84));
    }

    fn figure() -> FigureChunks {
        let skeleton = Skeleton {
            names: vec!["Rig".into(), "Hips".into(), "Spine".into()],
            parents: vec![None, Some(0), Some(1)],
            rest: vec![
                Trs::default(),
                Trs {
                    t: Vec3::new(0.0, 1.0, 0.0),
                    r: Quat::from_rotation_x(0.3),
                    s: Vec3::ONE,
                },
                Trs::default(),
            ],
            joint_nodes: vec![1, 2],
            inverse_bind: vec![Mat4::IDENTITY, Mat4::from_translation(-Vec3::Y)],
        };
        let vertices: Vec<SkinnedVertex> = (0..4)
            .map(|i| SkinnedVertex {
                base: Vertex {
                    pos: [i as f32, 0.5, -0.25],
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, -1.0],
                    uv: [0.25, i as f32],
                    uv1: [7, i as u16],
                },
                joints: [i % 2, 1, 0, 0],
                weights: [0.75, 0.25, 0.0, 0.0],
            })
            .collect();
        let parts = vec![
            FigurePart {
                name: "Body".into(),
                vertices: vertices.clone(),
                indices: vec![0, 1, 2, 2, 3, 0],
                material: Some(0),
                morphs: vec![
                    MorphTarget {
                        name: "JawWide".into(),
                        default_weight: 0.0,
                        vertices: vec![1, 3],
                        positions: vec![[0.1, 0.0, -0.0], [0.0, 0.2, 0.0]],
                        normals: vec![[0.0; 3], [0.01, 0.0, 0.0]],
                    },
                    MorphTarget {
                        name: "Gaunt".into(),
                        default_weight: 0.5,
                        vertices: vec![2],
                        positions: vec![[0.0, 0.0, 0.3]],
                        normals: Vec::new(),
                    },
                ],
            },
            FigurePart {
                name: "Hat".into(),
                vertices,
                indices: vec![0, 1, 2],
                material: None,
                morphs: Vec::new(),
            },
        ];
        let clips = vec![Clip {
            name: "Walk".into(),
            duration: 1.0 / 15.0,
            tracks: vec![
                Track {
                    node: 2,
                    channel: Channel::Rotation,
                    times: vec![0.0, 1.0 / 30.0, 1.0 / 15.0],
                    values: vec![
                        Vec4::new(0.0, 0.0, 0.0, 1.0),
                        Vec4::from(Quat::from_rotation_y(0.5)),
                        Vec4::from(Quat::from_rotation_y(1.0)),
                    ],
                    step: false,
                },
                Track {
                    node: 0,
                    channel: Channel::Scale,
                    times: vec![0.0, 1.0],
                    values: vec![Vec4::ONE.with_w(0.0); 2],
                    step: true,
                },
            ],
        }];
        (skeleton, clips, parts)
    }

    fn with_chunks(chunks: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let ext: Vec<(u32, &[u8])> = chunks.iter().map(|(t, b)| (*t, b.as_slice())).collect();
        sample_with(&ext)
    }

    #[test]
    fn figure_chunks_round_trip() {
        let (skeleton, clips, parts) = figure();
        let chunks = write_figure_chunks(&skeleton, &clips, &parts);
        let tags: Vec<u32> = chunks.iter().map(|c| c.0).collect();
        assert_eq!(tags, [EXT_SKIN, EXT_ANIMATIONS, EXT_MORPHS]);
        let (m, _) = read_model(Blob::new(with_chunks(&chunks))).unwrap();
        let (s2, c2, p2) = read_figure_chunks(&m).unwrap().unwrap();
        assert_eq!(s2, skeleton);
        assert_eq!(c2, clips);
        assert_eq!(p2.len(), parts.len());
        for (a, b) in p2.iter().zip(&parts) {
            assert_eq!(
                (&a.name, a.material, &a.indices),
                (&b.name, b.material, &b.indices)
            );
            let (av, bv): (&[u8], &[u8]) = (
                bytemuck::cast_slice(&a.vertices),
                bytemuck::cast_slice(&b.vertices),
            );
            assert_eq!(av, bv);
            assert_eq!(a.morphs, b.morphs);
        }
        // -0.0 survives bit for bit.
        assert_eq!(
            p2[0].morphs[0].positions[0][2].to_bits(),
            (-0.0f32).to_bits()
        );
    }

    #[test]
    fn damaged_figure_chunks_are_rejected_not_trusted() {
        let (skeleton, clips, parts) = figure();
        let good = write_figure_chunks(&skeleton, &clips, &parts);
        for which in 0..good.len() {
            let len = good[which].1.len();
            for cut in [0, 3, 4, 17, len / 3, len / 2, len - 1] {
                let mut chunks = good.clone();
                chunks[which].1.truncate(cut);
                let (m, _) = read_model(Blob::new(with_chunks(&chunks))).unwrap();
                assert!(
                    matches!(read_figure_chunks(&m), Err(AssetError::Corrupt(_))),
                    "chunk {which} cut at {cut}"
                );
            }
        }
        // A bad joint parent or another chunk version.
        let mut chunks = good.clone();
        chunks[0].1[0] = 9;
        let (m, _) = read_model(Blob::new(with_chunks(&chunks))).unwrap();
        assert!(matches!(read_figure_chunks(&m), Err(AssetError::Stale(_))));
        let mut bad = skeleton.clone();
        bad.parents[1] = Some(2);
        let chunks = write_figure_chunks(&bad, &clips, &parts);
        let (m, _) = read_model(Blob::new(with_chunks(&chunks))).unwrap();
        assert!(matches!(
            read_figure_chunks(&m),
            Err(AssetError::Corrupt(_))
        ));
    }

    #[test]
    fn texture_file_round_trips() {
        let mips = vec![vec![1u8; 32], vec![2u8; 16], vec![3u8; 16]];
        let bytes = write_texture(77, TexFormat::Bc5Unorm, 8, 4, &mips);
        let t = read_texture(Blob::new(bytes)).unwrap();
        assert_eq!((t.key, t.width, t.height, t.mip_count()), (77, 8, 4, 3));
        assert_eq!(t.mip(1), &[2u8; 16]);
        let bad = write_texture(77, TexFormat::Bc5Unorm, 8, 8, &mips);
        assert!(read_texture(Blob::new(bad)).is_err());
    }
}
