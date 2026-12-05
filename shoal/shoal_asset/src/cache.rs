//! Byte layout of the cache files.
//!
//! Model file (`<stem>-<path hash>.model`), little-endian:
//!
//! ```text
//! 0   "SHOALMDL"  u32 version  u32 0  u64 recipe  u64 key  u64 meta_len  u64 0
//! 48  meta: sources, bounds, textures, materials, parts, extensions (see write_model)
//!     zero padding to 16
//!     bulk: each part's vertices then indices, every array 16-byte aligned
//! ```
//!
//! Texture file (`tex/<key>.tex`):
//!
//! ```text
//! 0   "SHOALTEX"  u32 version  u32 format  u32 width  u32 height  u32 mips  u32 0
//! 32  u64 key  u64 0
//! 48  mips x (u64 offset, u64 len), offsets from the start of the file
//!     each level's bytes, 16-byte aligned
//! ```
//!
//! Files are read whole with one `std::fs::read` into a 16-byte aligned buffer, so vertex,
//! index and texel arrays are borrowed in place (`bytemuck`), never copied.

use std::ops::Range;

use glam::{Mat4, Vec3, Vec4};
use shoal_render::{MaterialDesc, Vertex};

use crate::bake::{BakedMaterial, BakedModel, BakedPart, BakedTexture, TexRole, TextureRef};
use crate::bc::TexFormat;
use crate::AssetError;

pub const VERSION: u32 = 1;
const MODEL_MAGIC: &[u8; 8] = b"SHOALMDL";
const TEX_MAGIC: &[u8; 8] = b"SHOALTEX";
pub const HEADER: usize = 48;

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
    if r.u32()? != VERSION {
        return Err(AssetError::Stale("made by another baker version".into()));
    }
    r.u32()?;
    let _recipe = r.u64()?;
    Ok(ModelHeader { key: r.u64()? })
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
    out.u32(VERSION);
    out.u32(0);
    out.u64(m.recipe);
    out.u64(m.key);
    out.u64(meta.buf.len() as u64);
    out.u64(0);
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
        materials.push(BakedMaterial {
            name,
            desc: MaterialDesc {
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
                ..Default::default()
            },
            base_color: tex_index(r.index()?)?,
            normal: tex_index(r.index()?)?,
            orm: tex_index(r.index()?)?,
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
    w.u32(VERSION);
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
    if r.u32()? != VERSION {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::EXT_SKIN;

    fn sample() -> Vec<u8> {
        let verts: Vec<Vertex> = (0..5)
            .map(|i| Vertex {
                pos: [i as f32, 1.0, 2.0],
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                uv: [0.5, i as f32],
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
                desc: MaterialDesc {
                    alpha_cutoff: 0.5,
                    uv_scale: [2.0, 3.0],
                    ..Default::default()
                },
                base_color: None,
                normal: Some(0),
                orm: None,
            }],
            parts: &parts,
            extensions: &[(EXT_SKIN, b"joints")],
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
        let p = &m.parts[0];
        assert_eq!((p.root_name.as_str(), p.material), ("Root", Some(0)));
        assert_eq!(p.transform, Mat4::from_translation(Vec3::X));
        assert_eq!(m.vertices(p)[4].uv, [0.5, 4.0]);
        assert_eq!(m.indices(p), &[0, 1, 2, 2, 3, 4]);
        assert_eq!(m.extension(EXT_SKIN), Some(&b"joints"[..]));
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
