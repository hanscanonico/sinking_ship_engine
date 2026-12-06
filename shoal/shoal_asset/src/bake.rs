//! The baked asset cache: glTF models turned offline into files that load with one read each.
//!
//! [`bake_all`] parses each glTF once, decodes every texture it references, makes the full mip
//! chain and block-compresses it (BC7 for base colour and ORM, BC5 for normals; RGBA8 with
//! [`BakeOptions::compress`] off), and writes:
//!
//! - one **model file** per glTF: ready-to-upload [`Vertex`]/index arrays per part, materials,
//!   part and root names, bounds, and the stamp (path, size, mtime, content hash) of every
//!   source file it was made from;
//! - one **texture file** per distinct (role, source images) under `tex/`, named by a hash of
//!   the source bytes, so the many models sharing a texture set share one file.
//!
//! [`load_all`] reads those back on all cores; a model whose sources changed is reported
//! [`AssetError::Stale`] (checked by size and mtime, then by content hash when those differ),
//! and [`load_or_bake`] rebakes what is stale. [`AssetLibrary::upload`] is the single-threaded
//! GPU half: a memcpy per buffer and per texture level.
//!
//! **Pictures of their own** ([`load_or_bake_images`]): a texture set no glTF references (a
//! surface laid out in code) bakes into the same texture files, keyed as a glTF's would be;
//! each picture's size, mtime and hash are stamped under `img/`, so an unchanged one is not
//! even read again.
//!
//! **Skinned figures** (any glTF with a skin) bake like models (bind-pose meshes, materials)
//! and carry their figure in extension chunks of the same file: [`EXT_SKIN`] (skeleton and
//! every skinned part in the [`SkinnedVertex`] layout), [`EXT_ANIMATIONS`] (every clip's keys
//! as stored) and [`EXT_MORPHS`] (morph target deltas). [`load_figures`] and
//! [`load_or_bake_figures`] read them back as the [`Figure`] that `load_figure` gives, with
//! the textures shared with every other model; [`FigureLibrary::upload`] puts them on the GPU.
//!
//! [`SkinnedVertex`]: shoal_render::SkinnedVertex

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

use glam::{Mat4, Vec3};
use shoal_render::{BcFormat, MaterialDesc, MaterialHandle, Renderer, TextureHandle, Vertex};

use crate::bc::{self, Quality, TexFormat};
use crate::cache::{self, Blob, SourceStamp};
use crate::figure::{Figure, GpuFigure};
use crate::hash::{combine, hash_bytes, par_map, threads};
use crate::mips::{mip_chain, MipKind};
use crate::{
    decode_image, make_orm, read_file, read_materials, read_parts, AssetError, GpuModel, Image,
    MaterialLook, ModelMaterial,
};

/// Extension chunk of a figure's skeleton and skinned parts.
pub const EXT_SKIN: u32 = u32::from_le_bytes(*b"SKIN");
/// Extension chunk of a figure's animation clips.
pub const EXT_ANIMATIONS: u32 = u32::from_le_bytes(*b"ANIM");
/// Extension chunk of a figure's morph targets (only when some part has any).
pub const EXT_MORPHS: u32 = u32::from_le_bytes(*b"MRPH");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BakeOptions {
    /// BC7/BC5 when true, RGBA8 otherwise (both with full mip chains).
    pub compress: bool,
    pub quality: Quality,
}

impl Default for BakeOptions {
    fn default() -> Self {
        Self {
            compress: true,
            quality: Quality::Normal,
        }
    }
}

impl BakeOptions {
    /// Everything besides the sources that decides the output; part of every key.
    fn recipe(&self) -> u64 {
        let h = combine(cache::TEX_VERSION as u64, self.compress as u64);
        combine(h, self.quality.tag())
    }
}

/// What a texture is for, which decides its format and how its mips are filtered.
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

    fn mip_kind(self) -> MipKind {
        match self {
            TexRole::BaseColor => MipKind::Srgb,
            TexRole::Normal => MipKind::Normal,
            TexRole::Orm => MipKind::Linear,
        }
    }

    fn format(self, compress: bool, width: u32, height: u32) -> TexFormat {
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

/// A model's link to a shared texture file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureRef {
    pub key: u64,
    pub role: TexRole,
}

#[derive(Clone, Debug)]
pub struct BakedMaterial {
    pub name: String,
    /// Factors and UV transform; the texture handles are filled in at upload.
    pub desc: MaterialDesc,
    /// Indices into [`BakedModel::textures`].
    pub base_color: Option<usize>,
    pub normal: Option<usize>,
    pub orm: Option<usize>,
    pub look: MaterialLook,
}

#[derive(Clone, Debug)]
pub struct BakedPart {
    /// The top-level node this part hangs under: the name a game places the model by.
    pub root_name: String,
    pub node_name: String,
    pub material: Option<usize>,
    pub transform: Mat4,
    pub(crate) vertices: Range<usize>,
    pub(crate) indices: Range<usize>,
}

/// A model read from the cache. Vertex and index arrays are borrowed from the file buffer.
#[derive(Debug)]
pub struct BakedModel {
    /// Hash of the recipe and every source's content.
    pub key: u64,
    pub(crate) blob: Blob,
    pub parts: Vec<BakedPart>,
    pub materials: Vec<BakedMaterial>,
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

    /// The bytes of extension chunk `tag` ([`EXT_SKIN`], ...), if the baker wrote one.
    pub fn extension(&self, tag: u32) -> Option<&[u8]> {
        let (_, r) = self.extensions.iter().find(|(t, _)| *t == tag)?;
        Some(&self.blob.bytes()[r.clone()])
    }

    /// Size of the cache file.
    pub fn file_bytes(&self) -> usize {
        self.blob.bytes().len()
    }
}

/// A texture read from the cache: every mip level, ready to copy to the GPU.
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

    /// Level `level` as stored (BC blocks or RGBA8 pixels).
    pub fn mip(&self, level: usize) -> &[u8] {
        &self.blob.bytes()[self.mips[level].clone()]
    }

    pub fn mips(&self) -> Vec<&[u8]> {
        (0..self.mips.len()).map(|i| self.mip(i)).collect()
    }

    /// Level `level` as RGBA8; BC5 normals get Z rebuilt into blue.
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

/// Models and the textures they share, loaded from the cache.
#[derive(Debug, Default)]
pub struct AssetLibrary {
    /// In the order the glTF paths were given.
    pub models: Vec<BakedModel>,
    pub textures: HashMap<u64, BakedTexture>,
}

impl AssetLibrary {
    /// Bytes read from the cache.
    pub fn file_bytes(&self) -> usize {
        self.models.iter().map(|m| m.file_bytes()).sum::<usize>()
            + self
                .textures
                .values()
                .map(|t| t.file_bytes())
                .sum::<usize>()
    }

    /// Upload every texture once and every model, on this thread.
    pub fn upload(&self, r: &mut Renderer) -> Vec<GpuModel> {
        let mut keys: Vec<u64> = self.textures.keys().copied().collect();
        keys.sort_unstable();
        let handles: HashMap<u64, TextureHandle> = keys
            .into_iter()
            .map(|k| (k, upload_texture(&self.textures[&k], r)))
            .collect();
        self.models
            .iter()
            .map(|m| GpuModel::upload_baked(m, &handles, r))
            .collect()
    }
}

/// Upload one baked texture: as is when the GPU takes its format, else decoded to RGBA8.
pub fn upload_texture(tex: &BakedTexture, r: &mut Renderer) -> TextureHandle {
    let bc = match tex.format {
        TexFormat::Bc7Unorm => Some(BcFormat::Bc7Unorm),
        TexFormat::Bc7Srgb => Some(BcFormat::Bc7Srgb),
        TexFormat::Bc5Unorm => Some(BcFormat::Bc5Unorm),
        TexFormat::Rgba8Unorm | TexFormat::Rgba8Srgb => None,
    };
    match bc {
        Some(f) if r.supports_bc() => r.add_texture_bc(f, tex.width, tex.height, &tex.mips()),
        Some(_) => {
            let levels: Vec<Vec<u8>> = (0..tex.mip_count()).map(|i| tex.decode_rgba8(i)).collect();
            let refs: Vec<&[u8]> = levels.iter().map(|l| l.as_slice()).collect();
            r.add_texture_rgba8_mips(tex.width, tex.height, &refs, tex.format.is_srgb())
        }
        None => r.add_texture_rgba8_mips(tex.width, tex.height, &tex.mips(), tex.format.is_srgb()),
    }
}

impl GpuModel {
    /// Upload a baked model whose textures are already on the GPU (`textures` by key).
    pub fn upload_baked(
        model: &BakedModel,
        textures: &HashMap<u64, TextureHandle>,
        r: &mut Renderer,
    ) -> Self {
        let tex = |i: Option<usize>| i.map(|i| textures[&model.textures[i].key]);
        let materials: Vec<MaterialHandle> = model
            .materials
            .iter()
            .map(|m| {
                let mut d = m.desc.clone();
                d.base_color_tex = tex(m.base_color);
                d.normal_tex = tex(m.normal);
                d.orm_tex = tex(m.orm);
                r.add_material(&d)
            })
            .collect();
        let fallback = r.add_material(&MaterialDesc::default());
        let parts = model
            .parts
            .iter()
            .map(|p| {
                let mesh = r.add_mesh_slices(model.vertices(p), model.indices(p));
                let mat = p.material.map(|i| materials[i]).unwrap_or(fallback);
                (mesh, mat, p.transform)
            })
            .collect();
        Self {
            parts,
            roots: model.parts.iter().map(|p| p.root_name.clone()).collect(),
            bounds_min: model.bounds_min,
            bounds_max: model.bounds_max,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Paths

/// `asset-cache` beside a shipped game's executable, else `target/asset-cache` of this
/// workspace (`shoal_paths::made`).
pub fn default_cache_dir() -> PathBuf {
    shoal_paths::made(
        "asset-cache",
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/asset-cache"),
    )
}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// `p` made absolute and its `.` and `..` folded away, without asking the file system (the
/// cache's folder may not be made yet).
fn lexical(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in std::path::absolute(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .components()
    {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// How the cache names a source: its path from the cache's folder, `/`-separated, so a cache
/// moved along with its sources (a shipped game's) still finds them; its whole path where no
/// path leads there from the cache (another drive).
fn source_name(cache_dir: &Path, source: &Path) -> String {
    let (from, to) = (lexical(cache_dir), lexical(source));
    let (from, to): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    if shared == 0 {
        return to
            .iter()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
    }
    let up = std::iter::repeat_n("..".into(), from.len() - shared);
    up.chain(to[shared..].iter().map(|c| c.as_os_str().to_string_lossy()))
        .collect::<Vec<_>>()
        .join("/")
}

/// The model file for `glb`: its stem plus a hash of its path from the cache
/// ([`source_name`]), so equal names in different folders do not collide.
pub fn model_cache_path(cache_dir: &Path, glb: &Path) -> PathBuf {
    let id = hash_bytes(source_name(cache_dir, glb).as_bytes());
    let stem = glb.file_stem().unwrap_or_default().to_string_lossy();
    cache_dir.join(format!("{stem}-{:08x}.model", id as u32))
}

pub fn texture_cache_path(cache_dir: &Path, key: u64) -> PathBuf {
    cache_dir.join("tex").join(format!("{key:016x}.tex"))
}

/// Every .glb/.gltf under `root` (recursively), sorted.
pub fn find_models(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("glb") || x.eq_ignore_ascii_case("gltf"))
            {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn mtime_ns(md: &std::fs::Metadata) -> u64 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as u64)
}

fn io_err(p: &Path) -> impl FnOnce(std::io::Error) -> AssetError + '_ {
    move |e| AssetError::Io(p.display().to_string(), e)
}

/// Write through a temporary file and a rename, so a reader never sees half a file. The
/// temporary file is this write's own (process and a count), so two threads writing the same
/// file race only at the rename.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), AssetError> {
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(io_err(d))?;
    }
    let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("tmp{}-{n}", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(io_err(&tmp))?;
    std::fs::rename(&tmp, path).map_err(io_err(path))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------------------------------------
// Loading

/// Check each source against its stamp: size and mtime first, the content hash if they differ.
fn check_sources(dir: &Path, sources: &[SourceStamp]) -> Result<(), AssetError> {
    for s in sources {
        let p = dir.join(&s.path);
        let md = std::fs::metadata(&p)
            .map_err(|_| AssetError::Stale(format!("{} is gone", p.display())))?;
        if md.len() == s.len && mtime_ns(&md) == s.mtime {
            continue;
        }
        if md.len() != s.len || hash_bytes(&read_file(&p)?) != s.hash {
            return Err(AssetError::Stale(format!("{} changed", p.display())));
        }
    }
    Ok(())
}

/// Load the baked form of `glb`, or [`AssetError::Stale`] if it is missing or out of date.
pub fn load_baked(glb: &Path, cache_dir: &Path) -> Result<BakedModel, AssetError> {
    let path = model_cache_path(cache_dir, glb);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(AssetError::Stale(format!("{} is not baked", glb.display())))
        }
        Err(e) => return Err(AssetError::Io(path.display().to_string(), e)),
    };
    let (model, sources) = cache::read_model(Blob::new(bytes))?;
    check_sources(glb.parent().unwrap_or(Path::new("")), &sources)?;
    Ok(model)
}

pub fn load_texture(cache_dir: &Path, key: u64) -> Result<BakedTexture, AssetError> {
    let path = texture_cache_path(cache_dir, key);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(AssetError::Stale(format!(
                "texture {key:016x} is not baked"
            )))
        }
        Err(e) => return Err(AssetError::Io(path.display().to_string(), e)),
    };
    let t = cache::read_texture(Blob::new(bytes))?;
    if t.key != key {
        return Err(AssetError::Corrupt(format!(
            "texture {key:016x} holds another key"
        )));
    }
    Ok(t)
}

/// Load every model in `glbs` and the textures they use, on all cores.
pub fn load_all(glbs: &[PathBuf], cache_dir: &Path) -> Result<AssetLibrary, AssetError> {
    let models = par_map(glbs, |g| load_baked(g, cache_dir))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let mut keys: Vec<u64> = models
        .iter()
        .flat_map(|m| m.textures.iter().map(|t| t.key))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let textures = par_map(&keys, |&k| load_texture(cache_dir, k))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(AssetLibrary {
        models,
        textures: keys.into_iter().zip(textures).collect(),
    })
}

/// [`load_all`], baking first whatever is missing, stale or damaged.
pub fn load_or_bake(
    glbs: &[PathBuf],
    cache_dir: &Path,
    options: BakeOptions,
) -> Result<(AssetLibrary, Option<BakeReport>), AssetError> {
    match load_all(glbs, cache_dir) {
        Ok(lib) => Ok((lib, None)),
        Err(AssetError::Stale(_) | AssetError::Corrupt(_)) => {
            let report = bake_all(glbs, cache_dir, options)?;
            Ok((load_all(glbs, cache_dir)?, Some(report)))
        }
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------------------------
// Pictures of their own

/// A picture file baked by itself rather than through a glTF: the surfaces a game lays out in
/// code draw with textures no model need reference. Its texture is keyed as a glTF's would be
/// for the same file and role (an ORM file standing for both its occlusion and its
/// metal-roughness), so a model pointing at the same file shares it; and by its remap.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageSource {
    pub path: PathBuf,
    pub role: TexRole,
    /// R, G and B each taken from [0, 1] onto `[lo, hi]` as stored, before the mips are made
    /// (an ORM's occlusion, roughness and metallic ranges, baked in); `None` keeps the picture.
    pub remap: Option<[[f32; 2]; 3]>,
}

impl ImageSource {
    pub fn new(path: impl Into<PathBuf>, role: TexRole) -> Self {
        Self {
            path: path.into(),
            role,
            remap: None,
        }
    }

    /// The picture with its channels remapped (see [`ImageSource::remap`]).
    pub fn remapped(self, remap: [[f32; 2]; 3]) -> Self {
        Self {
            remap: Some(remap),
            ..self
        }
    }

    /// Its texture's key, for a file whose bytes hash to `hash` (as `plan` keys a glTF's).
    fn key(&self, recipe: u64, hash: u64) -> u64 {
        let second = match self.role {
            TexRole::Orm => hash ^ 1,
            TexRole::BaseColor | TexRole::Normal => 0,
        };
        let mut key = combine(combine(combine(recipe, self.role as u64), hash ^ 1), second);
        if let Some(remap) = self.remap {
            for v in remap.as_flattened() {
                key = combine(key, v.to_bits() as u64);
            }
        }
        key
    }
}

/// Where a picture file's stamp is kept: its size, mtime and content hash.
fn image_stamp_path(cache_dir: &Path, path: &Path) -> PathBuf {
    let id = hash_bytes(source_name(cache_dir, path).as_bytes());
    cache_dir.join("img").join(format!("{id:016x}.stamp"))
}

/// A picture file's content hash: its stamp's while its size and mtime hold, else read and
/// hashed afresh and stamped again (the bytes read given back too).
fn image_hash(path: &Path, cache_dir: &Path) -> Result<(u64, Option<Vec<u8>>), AssetError> {
    let md = std::fs::metadata(path).map_err(io_err(path))?;
    let mtime = mtime_ns(&md);
    let stamp = image_stamp_path(cache_dir, path);
    if let Ok(b) = std::fs::read(&stamp) {
        if let Ok(words) = <[u8; 24]>::try_from(b.as_slice()) {
            let word = |i: usize| u64::from_le_bytes(words[i * 8..i * 8 + 8].try_into().unwrap());
            if word(0) == md.len() && word(1) == mtime {
                return Ok((word(2), None));
            }
        }
    }
    let bytes = read_file(path)?;
    let hash = hash_bytes(&bytes);
    let out: Vec<u8> = [bytes.len() as u64, mtime, hash]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    // A stamp only spares the next read: a cache it cannot be written into (a game shipped
    // into a read-only folder) still loads.
    let _ = write_atomic(&stamp, &out);
    Ok((hash, Some(bytes)))
}

/// Each of R, G, B taken from [0, 1] onto its `[lo, hi]`.
fn remap_image(image: &mut Image, remap: [[f32; 2]; 3]) {
    for px in image.rgba.as_chunks_mut::<4>().0 {
        for (c, [lo, hi]) in remap.iter().enumerate() {
            let v = px[c] as f32 / 255.0;
            px[c] = ((lo + (hi - lo) * v).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

/// Every picture of `sources` from the cache, in their order, baking first (on all cores)
/// whatever is missing, stale or damaged. A picture unchanged since it was last stamped is not
/// read at all, only its texture file. The sources should be distinct.
pub fn load_or_bake_images(
    sources: &[ImageSource],
    cache_dir: &Path,
    options: BakeOptions,
) -> Result<Vec<BakedTexture>, AssetError> {
    let recipe = options.recipe();
    let inner = (threads() / sources.len().max(1)).max(1);
    par_map(sources, |source| {
        let (hash, bytes) = image_hash(&source.path, cache_dir)?;
        let key = source.key(recipe, hash);
        match load_texture(cache_dir, key) {
            Err(AssetError::Stale(_) | AssetError::Corrupt(_)) => {}
            loaded => return loaded,
        }
        let bytes = match bytes {
            Some(b) => b,
            None => read_file(&source.path)?,
        };
        let decoded = decode_image(&bytes)
            .map_err(|e| AssetError::Image(format!("{}: {e}", source.path.display())))?;
        let mut base = match source.role {
            TexRole::Orm => make_orm(Some(&decoded), Some(&decoded)),
            TexRole::BaseColor | TexRole::Normal => decoded,
        };
        if let Some(remap) = source.remap {
            remap_image(&mut base, remap);
        }
        write_texture_file(key, source.role, base, options, cache_dir, inner)?;
        load_texture(cache_dir, key)
    })
    .into_iter()
    .collect()
}

// ---------------------------------------------------------------------------------------------
// Figures

/// A figure read from the cache: the [`Figure`] `load_figure` gives, but with no decoded
/// images. Its materials' texture indices point into `textures`, whose keys find the
/// GPU-ready files in [`FigureLibrary::textures`].
#[derive(Clone, Debug)]
pub struct BakedFigure {
    pub figure: Figure,
    pub textures: Vec<TextureRef>,
}

impl BakedFigure {
    /// Decode the figure chunks of a baked model (copies the vertex arrays out of the file).
    pub fn from_baked(model: &BakedModel) -> Result<Self, AssetError> {
        let (skeleton, clips, parts) = cache::read_figure_chunks(model)?
            .ok_or_else(|| AssetError::Unsupported("no skin: not a figure".into()))?;
        let materials = model
            .materials
            .iter()
            .map(|m| ModelMaterial {
                name: m.name.clone(),
                desc: m.desc.clone(),
                base_color: m.base_color,
                normal: m.normal,
                orm: m.orm,
                look: m.look.clone(),
            })
            .collect();
        Ok(Self {
            figure: Figure {
                skeleton,
                clips,
                parts,
                materials,
                images: Vec::new(),
            },
            textures: model.textures.clone(),
        })
    }
}

/// Figures and the textures they share, loaded from the cache.
#[derive(Debug, Default)]
pub struct FigureLibrary {
    /// In the order the glTF paths were given.
    pub figures: Vec<BakedFigure>,
    pub textures: HashMap<u64, BakedTexture>,
    /// Bytes read from the cache.
    pub file_bytes: usize,
}

impl FigureLibrary {
    /// Upload the parts `keep(figure index, part name)` accepts, with only the textures and
    /// materials those parts use (each texture once over every figure), on this thread.
    pub fn upload(&self, r: &mut Renderer, keep: impl Fn(usize, &str) -> bool) -> Vec<GpuFigure> {
        let mut handles: HashMap<u64, TextureHandle> = HashMap::new();
        let mut out = Vec::with_capacity(self.figures.len());
        for (i, f) in self.figures.iter().enumerate() {
            for p in f.figure.parts.iter().filter(|p| keep(i, &p.name)) {
                let Some(m) = p.material.map(|m| &f.figure.materials[m]) else {
                    continue;
                };
                for t in [m.base_color, m.normal, m.orm].into_iter().flatten() {
                    let key = f.textures[t].key;
                    if let std::collections::hash_map::Entry::Vacant(e) = handles.entry(key) {
                        e.insert(upload_texture(&self.textures[&key], r));
                    }
                }
            }
            out.push(GpuFigure::upload_baked(f, &handles, r, |n| keep(i, n)));
        }
        out
    }
}

/// Load every figure in `glbs` and the textures they use, on all cores; a glTF without a skin
/// is [`AssetError::Unsupported`].
pub fn load_figures(glbs: &[PathBuf], cache_dir: &Path) -> Result<FigureLibrary, AssetError> {
    let lib = load_all(glbs, cache_dir)?;
    let file_bytes = lib.file_bytes();
    let figures = par_map(&lib.models, BakedFigure::from_baked)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(FigureLibrary {
        figures,
        textures: lib.textures,
        file_bytes,
    })
}

/// [`load_figures`], baking first whatever is missing, stale or damaged.
pub fn load_or_bake_figures(
    glbs: &[PathBuf],
    cache_dir: &Path,
    options: BakeOptions,
) -> Result<(FigureLibrary, Option<BakeReport>), AssetError> {
    match load_figures(glbs, cache_dir) {
        Ok(lib) => Ok((lib, None)),
        Err(AssetError::Stale(_) | AssetError::Corrupt(_)) => {
            let report = bake_all(glbs, cache_dir, options)?;
            Ok((load_figures(glbs, cache_dir)?, Some(report)))
        }
        Err(e) => Err(e),
    }
}

impl GpuFigure {
    /// Upload a baked figure's parts that `keep` accepts, whose textures are already on the
    /// GPU (`textures` by key; [`FigureLibrary::upload`] does both). Only the materials those
    /// parts use are made.
    pub fn upload_baked(
        fig: &BakedFigure,
        textures: &HashMap<u64, TextureHandle>,
        r: &mut Renderer,
        keep: impl Fn(&str) -> bool,
    ) -> Self {
        let f = &fig.figure;
        let mut materials: Vec<Option<MaterialHandle>> = vec![None; f.materials.len()];
        let mut fallback = None;
        let mut parts = Vec::new();
        for p in f.parts.iter().filter(|p| keep(&p.name)) {
            let material = match p.material {
                Some(i) => match materials[i] {
                    Some(h) => h,
                    None => {
                        let m = &f.materials[i];
                        let tex = |t: Option<usize>| t.map(|t| textures[&fig.textures[t].key]);
                        let mut d = m.desc.clone();
                        d.base_color_tex = tex(m.base_color);
                        d.normal_tex = tex(m.normal);
                        d.orm_tex = tex(m.orm);
                        let h = r.add_material(&d);
                        materials[i] = Some(h);
                        h
                    }
                },
                None => *fallback.get_or_insert_with(|| r.add_material(&MaterialDesc::default())),
            };
            let mesh = r.add_skinned_mesh(&p.vertices, &p.indices);
            parts.push((p.name.clone(), mesh, material));
        }
        Self { parts }
    }
}

// ---------------------------------------------------------------------------------------------
// Baking

#[derive(Clone, Debug)]
pub struct ModelReport {
    pub source: PathBuf,
    pub cache_file: PathBuf,
    /// Nothing to do: the cache already matched the sources.
    pub up_to_date: bool,
    /// Building and writing the model file (textures are reported apart).
    pub seconds: f64,
    /// The glTF plus every image it references.
    pub source_bytes: u64,
    pub cache_bytes: u64,
    pub parts: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub textures: usize,
    /// What the figure chunks hold (all zero for a model without a skin, or up to date).
    pub figure: FigureStats,
}

/// A baked figure's size, for reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureStats {
    pub joints: usize,
    pub clips: usize,
    pub skinned_parts: usize,
    /// Over every part (the body's nine faces and the moustache's count apart).
    pub morph_targets: usize,
}

#[derive(Clone, Debug)]
pub struct TextureReport {
    pub key: u64,
    pub sources: Vec<PathBuf>,
    pub role: TexRole,
    pub format: TexFormat,
    pub width: u32,
    pub height: u32,
    pub seconds: f64,
    pub cache_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct BakeReport {
    pub models: Vec<ModelReport>,
    /// Textures baked in this run (shared ones once).
    pub textures: Vec<TextureReport>,
    pub seconds: f64,
    /// Every distinct source file: glTFs and the images they reference.
    pub source_bytes: u64,
    /// Every model file plus every texture file they reference.
    pub cache_bytes: u64,
}

/// One glTF image, before dedup across models.
enum ImageSrc {
    File { path: PathBuf, rel: String },
    Embedded(Vec<u8>),
}

/// A distinct image file (or embedded image) with its stamp and bytes.
struct ImageEntry {
    path: Option<PathBuf>,
    bytes: Vec<u8>,
    len: u64,
    mtime: u64,
    hash: u64,
}

struct Scan {
    glb: PathBuf,
    stamp: SourceStamp,
    doc: gltf::Document,
    buffers: Vec<gltf::buffer::Data>,
    materials: Vec<crate::MaterialSource>,
    images: Vec<ImageSrc>,
}

fn scan(glb: &Path) -> Result<Scan, AssetError> {
    let md = std::fs::metadata(glb).map_err(io_err(glb))?;
    let bytes = read_file(glb)?;
    let stamp = SourceStamp {
        path: glb
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        len: bytes.len() as u64,
        mtime: mtime_ns(&md),
        hash: hash_bytes(&bytes),
    };
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&bytes)?;
    let dir = glb.parent().unwrap_or(Path::new(""));
    let buffers = gltf::import_buffers(&document, Some(dir), blob)?;
    let mut images = Vec::new();
    for img in document.images() {
        images.push(match img.source() {
            gltf::image::Source::Uri { uri, .. } => {
                if uri.starts_with("data:") {
                    return Err(AssetError::Unsupported("data: URI images".into()));
                }
                let rel = percent_decode(uri);
                ImageSrc::File {
                    path: dir.join(&rel),
                    rel,
                }
            }
            gltf::image::Source::View { view, .. } => {
                let buf = &buffers[view.buffer().index()];
                let start = view.offset();
                ImageSrc::Embedded(buf[start..start + view.length()].to_vec())
            }
        });
    }
    let materials = read_materials(&document);
    Ok(Scan {
        glb: glb.to_path_buf(),
        stamp,
        doc: document,
        buffers,
        materials,
        images,
    })
}

struct TexJob {
    key: u64,
    role: TexRole,
    /// Global image ids: [the image] for colour and normal, [occlusion, metal-rough] for ORM.
    sources: [Option<usize>; 2],
    est: u64,
}

struct Plan {
    key: u64,
    stamps: Vec<SourceStamp>,
    textures: Vec<TextureRef>,
    materials: Vec<BakedMaterial>,
    jobs: Vec<TexJob>,
    cache_path: PathBuf,
    up_to_date: bool,
}

fn plan(
    scan: &Scan,
    image_ids: &[usize],
    images: &[ImageEntry],
    recipe: u64,
    cache_dir: &Path,
) -> Plan {
    let mut stamps = vec![scan.stamp.clone()];
    let mut key = combine(recipe, scan.stamp.hash);
    for (src, &id) in scan.images.iter().zip(image_ids) {
        if let ImageSrc::File { rel, .. } = src {
            if stamps.iter().any(|s| &s.path == rel) {
                continue;
            }
            let e = &images[id];
            stamps.push(SourceStamp {
                path: rel.clone(),
                len: e.len,
                mtime: e.mtime,
                hash: e.hash,
            });
            key = combine(key, e.hash);
        }
    }

    let mut textures: Vec<TextureRef> = Vec::new();
    let mut jobs: Vec<TexJob> = Vec::new();
    let mut tex = |role: TexRole, srcs: [Option<usize>; 2]| -> Option<usize> {
        if srcs.iter().all(Option::is_none) {
            return None;
        }
        let ids = srcs.map(|s| s.map(|i| image_ids[i]));
        let mut k = combine(recipe, role as u64);
        for id in ids {
            k = combine(k, id.map_or(0, |id| images[id].hash ^ 1));
        }
        if let Some(i) = textures.iter().position(|t| t.key == k) {
            return Some(i);
        }
        textures.push(TextureRef { key: k, role });
        jobs.push(TexJob {
            key: k,
            role,
            sources: ids,
            est: ids
                .iter()
                .flatten()
                .map(|&id| images[id].len)
                .max()
                .unwrap_or(0),
        });
        Some(textures.len() - 1)
    };
    let materials = scan
        .materials
        .iter()
        .map(|m| BakedMaterial {
            name: m.name.clone(),
            desc: m.desc.clone(),
            base_color: tex(TexRole::BaseColor, [m.base_color, None]),
            normal: tex(TexRole::Normal, [m.normal, None]),
            orm: tex(TexRole::Orm, [m.occlusion, m.metallic_roughness]),
            look: m.look.clone(),
        })
        .collect();

    let cache_path = model_cache_path(cache_dir, &scan.glb);
    // Up to date when the file has this key and these exact stamps (stale mtimes would make
    // every load rehash) and every texture exists.
    let up_to_date = std::fs::read(&cache_path)
        .ok()
        .and_then(|b| cache::read_model(Blob::new(b)).ok())
        .is_some_and(|(m, s)| m.key == key && s == stamps)
        && textures
            .iter()
            .all(|t| texture_cache_path(cache_dir, t.key).exists());
    Plan {
        key,
        stamps,
        textures,
        materials,
        jobs,
        cache_path,
        up_to_date,
    }
}

fn bake_texture(
    job: &TexJob,
    images: &[ImageEntry],
    options: BakeOptions,
    cache_dir: &Path,
    threads: usize,
) -> Result<TextureReport, AssetError> {
    let t0 = Instant::now();
    let decode = |id: usize| -> Result<Image, AssetError> {
        decode_image(&images[id].bytes).map_err(|e| match &images[id].path {
            Some(p) => AssetError::Image(format!("{}: {e}", p.display())),
            None => e,
        })
    };
    let [a, b] = job.sources;
    let base = match job.role {
        TexRole::BaseColor | TexRole::Normal => decode(a.or(b).expect("a source"))?,
        TexRole::Orm => {
            // glTF usually points occlusion and metal-rough at the same file: decode it once.
            let occ = a.map(decode).transpose()?;
            let mr = match b {
                Some(id) if Some(id) != a => Some(decode(id)?),
                _ => None,
            };
            let mr_ref = if b.is_some() && b == a {
                occ.as_ref()
            } else {
                mr.as_ref()
            };
            make_orm(occ.as_ref(), mr_ref)
        }
    };
    let (width, height) = (base.width, base.height);
    let (format, cache_bytes) =
        write_texture_file(job.key, job.role, base, options, cache_dir, threads)?;
    let mut sources: Vec<PathBuf> = job
        .sources
        .iter()
        .flatten()
        .filter_map(|&id| images[id].path.clone())
        .collect();
    sources.dedup();
    Ok(TextureReport {
        key: job.key,
        sources,
        role: job.role,
        format,
        width,
        height,
        seconds: t0.elapsed().as_secs_f64(),
        cache_bytes,
    })
}

/// A decoded picture's mip chain made, encoded for its role and written as texture `key`:
/// its format and its file's size.
fn write_texture_file(
    key: u64,
    role: TexRole,
    base: Image,
    options: BakeOptions,
    cache_dir: &Path,
    threads: usize,
) -> Result<(TexFormat, u64), AssetError> {
    let (width, height) = (base.width, base.height);
    let format = role.format(options.compress, width, height);
    let levels = mip_chain(base, role.mip_kind());
    let mips: Vec<Vec<u8>> = levels
        .iter()
        .map(|l| bc::encode(format, l, options.quality, threads))
        .collect();
    let bytes = cache::write_texture(key, format, width, height, &mips);
    write_atomic(&texture_cache_path(cache_dir, key), &bytes)?;
    Ok((format, bytes.len() as u64))
}

fn bake_model(scan: &Scan, plan: &Plan, recipe: u64) -> Result<ModelReport, AssetError> {
    let t0 = Instant::now();
    let (parts, bmin, bmax) = read_parts(&scan.doc, &scan.buffers)?;
    let out: Vec<_> = parts
        .iter()
        .map(|p| {
            (
                cache::BakedPartOut {
                    root_name: &p.root_name,
                    node_name: &p.node_name,
                    material: p.material,
                    transform: p.transform,
                },
                p.mesh.vertices.as_slice(),
                p.mesh.indices.as_slice(),
            )
        })
        .collect();
    // A skinned glTF is a figure: its skeleton, clips and skinned parts go in chunks.
    let mut figure = FigureStats::default();
    let chunks = if scan.doc.skins().next().is_some() {
        let (skeleton, clips, fparts) = crate::figure::read_figure(&scan.doc, &scan.buffers)?;
        figure = FigureStats {
            joints: skeleton.joint_nodes.len(),
            clips: clips.len(),
            skinned_parts: fparts.len(),
            morph_targets: fparts.iter().map(|p| p.morphs.len()).sum(),
        };
        cache::write_figure_chunks(&skeleton, &clips, &fparts)
    } else {
        Vec::new()
    };
    let extensions: Vec<(u32, &[u8])> = chunks.iter().map(|(t, b)| (*t, b.as_slice())).collect();
    let bytes = cache::write_model(&cache::ModelOut {
        recipe,
        key: plan.key,
        sources: &plan.stamps,
        bounds: (bmin, bmax),
        textures: &plan.textures,
        materials: &plan.materials,
        parts: &out,
        extensions: &extensions,
    });
    write_atomic(&plan.cache_path, &bytes)?;
    Ok(ModelReport {
        figure,
        source: scan.glb.clone(),
        cache_file: plan.cache_path.clone(),
        up_to_date: false,
        seconds: t0.elapsed().as_secs_f64(),
        source_bytes: plan.stamps.iter().map(|s| s.len).sum(),
        cache_bytes: bytes.len() as u64,
        parts: parts.len(),
        vertices: parts.iter().map(|p| p.mesh.vertices.len()).sum(),
        triangles: parts.iter().map(|p| p.mesh.indices.len() / 3).sum(),
        textures: plan.textures.len(),
    })
}

/// Bake (or confirm up to date) every glTF in `glbs` into `cache_dir`, on all cores.
pub fn bake_all(
    glbs: &[PathBuf],
    cache_dir: &Path,
    options: BakeOptions,
) -> Result<BakeReport, AssetError> {
    let t0 = Instant::now();
    let recipe = options.recipe();
    let mut seen = std::collections::HashSet::new();
    let glbs: Vec<PathBuf> = glbs
        .iter()
        .filter(|g| seen.insert(canonical(g)))
        .cloned()
        .collect();

    // 1. Parse every glTF (JSON and buffers; images stay encoded).
    let scans = par_map(&glbs, |g| scan(g))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;

    // 2. Distinct images across all models: read, stamp and hash each once.
    let mut by_path: HashMap<PathBuf, usize> = HashMap::new();
    let mut sources: Vec<(Option<PathBuf>, Option<Vec<u8>>)> = Vec::new();
    let mut image_ids: Vec<Vec<usize>> = Vec::new();
    for s in &scans {
        let mut ids = Vec::new();
        for img in &s.images {
            ids.push(match img {
                ImageSrc::File { path, .. } => {
                    *by_path.entry(canonical(path)).or_insert_with(|| {
                        sources.push((Some(path.clone()), None));
                        sources.len() - 1
                    })
                }
                ImageSrc::Embedded(bytes) => {
                    sources.push((None, Some(bytes.clone())));
                    sources.len() - 1
                }
            });
        }
        image_ids.push(ids);
    }
    let images = par_map(
        &sources,
        |(path, embedded)| -> Result<ImageEntry, AssetError> {
            match (path, embedded) {
                (Some(p), _) => {
                    let md = std::fs::metadata(p).map_err(io_err(p))?;
                    let bytes = read_file(p)?;
                    Ok(ImageEntry {
                        path: Some(p.clone()),
                        len: bytes.len() as u64,
                        mtime: mtime_ns(&md),
                        hash: hash_bytes(&bytes),
                        bytes,
                    })
                }
                (None, Some(b)) => Ok(ImageEntry {
                    path: None,
                    len: b.len() as u64,
                    mtime: 0,
                    hash: hash_bytes(b),
                    bytes: b.clone(),
                }),
                (None, None) => unreachable!(),
            }
        },
    )
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;

    // 3. Keys and up-to-date checks.
    let plans: Vec<Plan> = scans
        .iter()
        .zip(&image_ids)
        .map(|(s, ids)| plan(s, ids, &images, recipe, cache_dir))
        .collect();

    // 4. Missing textures (shared ones once, biggest first) and stale models, on all cores.
    let mut jobs: Vec<&TexJob> = Vec::new();
    for p in plans.iter().filter(|p| !p.up_to_date) {
        for j in &p.jobs {
            if !jobs.iter().any(|o| o.key == j.key)
                && !texture_cache_path(cache_dir, j.key).exists()
            {
                jobs.push(j);
            }
        }
    }
    jobs.sort_by_key(|j| std::cmp::Reverse(j.est));
    enum Work<'a> {
        Texture(&'a TexJob),
        Model(usize),
    }
    let mut work: Vec<Work> = jobs.iter().map(|j| Work::Texture(j)).collect();
    work.extend(
        (0..plans.len())
            .filter(|&i| !plans[i].up_to_date)
            .map(Work::Model),
    );
    // Few jobs: split each texture's rows over the spare cores instead.
    let inner = (threads() / work.len().max(1)).max(1);
    enum Done {
        Texture(TextureReport),
        Model(usize, ModelReport),
    }
    let done = par_map(&work, |w| match w {
        Work::Texture(j) => bake_texture(j, &images, options, cache_dir, inner).map(Done::Texture),
        Work::Model(i) => bake_model(&scans[*i], &plans[*i], recipe).map(|r| Done::Model(*i, r)),
    });

    let mut report = BakeReport::default();
    let mut models: Vec<Option<ModelReport>> = vec![None; plans.len()];
    for d in done {
        match d? {
            Done::Texture(t) => report.textures.push(t),
            Done::Model(i, m) => models[i] = Some(m),
        }
    }
    for (i, m) in models.into_iter().enumerate() {
        let p = &plans[i];
        report.models.push(match m {
            Some(m) => m,
            None => ModelReport {
                source: scans[i].glb.clone(),
                cache_file: p.cache_path.clone(),
                up_to_date: true,
                seconds: 0.0,
                source_bytes: p.stamps.iter().map(|s| s.len).sum(),
                cache_bytes: std::fs::metadata(&p.cache_path).map_or(0, |m| m.len()),
                parts: 0,
                vertices: 0,
                triangles: 0,
                textures: p.textures.len(),
                figure: FigureStats::default(),
            },
        });
    }
    report.source_bytes = scans.iter().map(|s| s.stamp.len).sum::<u64>()
        + images
            .iter()
            .filter(|e| e.path.is_some())
            .map(|e| e.len)
            .sum::<u64>();
    let mut keys: Vec<u64> = plans
        .iter()
        .flat_map(|p| p.textures.iter().map(|t| t.key))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    report.cache_bytes = report.models.iter().map(|m| m.cache_bytes).sum::<u64>()
        + keys
            .iter()
            .map(|&k| std::fs::metadata(texture_cache_path(cache_dir, k)).map_or(0, |m| m.len()))
            .sum::<u64>();
    report.seconds = t0.elapsed().as_secs_f64();
    Ok(report)
}

/// Bake one glTF.
pub fn bake(glb: &Path, cache_dir: &Path, options: BakeOptions) -> Result<BakeReport, AssetError> {
    bake_all(&[glb.to_path_buf()], cache_dir, options)
}
