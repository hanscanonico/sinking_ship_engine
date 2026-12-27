//! What the cache holds, read back: models and pictures ready to upload.

use crate::bc::{self, TexFormat};
use crate::mips::MipKind;
use crate::ModelMaterial;
use glam::{Mat4, Vec3};
use shoal_mesh::Vertex;
use std::ops::Range;

pub const EXT_SKIN: u32 = u32::from_le_bytes(*b"SKIN");
pub const EXT_ANIMATIONS: u32 = u32::from_le_bytes(*b"ANIM");

/// Written only when some part has morph targets.
pub const EXT_MORPHS: u32 = u32::from_le_bytes(*b"MRPH");

/// Decides a texture's format and how its mips are filtered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TexRole {
    BaseColor = 0,
    Normal = 1,
    /// Occlusion, roughness, metallic in R, G, B (merged from glTF's two maps).
    Orm = 2,
}

impl TexRole {
    pub(crate) fn from_tag(t: u32) -> Option<Self> {
        Some(match t {
            0 => Self::BaseColor,
            1 => Self::Normal,
            2 => Self::Orm,
            _ => return None,
        })
    }

    pub(crate) fn mip_kind(self) -> MipKind {
        match self {
            TexRole::BaseColor => MipKind::Srgb,
            TexRole::Normal => MipKind::Normal,
            TexRole::Orm => MipKind::Linear,
        }
    }

    pub(crate) fn format(self, compress: bool, width: u32, height: u32) -> TexFormat {
        // BC textures need whole 4x4 blocks at level 0.
        let bc = compress && width.is_multiple_of(4) && height.is_multiple_of(4);
        match (self, bc) {
            (TexRole::BaseColor, true) => TexFormat::Bc7Srgb,
            (TexRole::BaseColor, false) => TexFormat::Rgba8Srgb,
            (TexRole::Normal, true) => TexFormat::Bc5Unorm,
            (TexRole::Orm, true) => TexFormat::Bc7Unorm,
            (_, false) => TexFormat::Rgba8Unorm,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureRef {
    pub key: u64,
    pub role: TexRole,
}

#[derive(Clone, Debug)]
pub struct BakedPart {
    /// The top-level node it hangs under: the name a game places the model by.
    pub root_name: String,
    pub node_name: String,
    pub material: Option<usize>,
    pub transform: Mat4,
    pub(crate) vertices: Range<usize>,
    pub(crate) indices: Range<usize>,
}

/// Vertex and index arrays are borrowed from the file buffer.
#[derive(Debug)]
pub struct BakedModel {
    /// Hash of the recipe and every source's content.
    pub key: u64,
    pub(crate) blob: Blob,
    pub parts: Vec<BakedPart>,
    pub materials: Vec<ModelMaterial>,
    pub textures: Vec<TextureRef>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub(crate) extensions: Vec<(u32, Range<usize>)>,
}

impl BakedModel {
    pub fn vertices(&self, part: &BakedPart) -> &[Vertex] {
        bytemuck::cast_slice(&self.blob.bytes()[part.vertices.clone()])
    }

    pub fn indices(&self, part: &BakedPart) -> &[u32] {
        bytemuck::cast_slice(&self.blob.bytes()[part.indices.clone()])
    }

    pub fn extension(&self, tag: u32) -> Option<&[u8]> {
        let (_, r) = self.extensions.iter().find(|(t, _)| *t == tag)?;
        Some(&self.blob.bytes()[r.clone()])
    }

    pub fn file_bytes(&self) -> usize {
        self.blob.bytes().len()
    }
}

#[derive(Debug)]
pub struct BakedTexture {
    pub key: u64,
    pub(crate) blob: Blob,
    pub format: TexFormat,
    pub width: u32,
    pub height: u32,
    pub(crate) mips: Vec<Range<usize>>,
}

impl BakedTexture {
    pub fn mip_count(&self) -> usize {
        self.mips.len()
    }

    pub fn mip_size(&self, level: usize) -> (u32, u32) {
        ((self.width >> level).max(1), (self.height >> level).max(1))
    }

    /// As stored: BC blocks or RGBA8 pixels.
    pub fn mip(&self, level: usize) -> &[u8] {
        &self.blob.bytes()[self.mips[level].clone()]
    }

    pub fn mips(&self) -> Vec<&[u8]> {
        (0..self.mips.len()).map(|i| self.mip(i)).collect()
    }

    /// BC5 normals get Z rebuilt into blue.
    pub fn decode_rgba8(&self, level: usize) -> Vec<u8> {
        let (w, h) = self.mip_size(level);
        let mut px = bc::decode(self.format, w, h, self.mip(level));
        if self.format == TexFormat::Bc5Unorm {
            for p in px.as_chunks_mut::<4>().0 {
                let (x, y) = (p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0);
                let z = (1.0 - x * x - y * y).max(0.0).sqrt();
                p[2] = ((z + 1.0) * 127.5 + 0.5) as u8;
            }
        }
        px
    }

    pub fn file_bytes(&self) -> usize {
        self.blob.bytes().len()
    }
}

/// 16-byte aligned so arrays inside can be cast in place.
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
