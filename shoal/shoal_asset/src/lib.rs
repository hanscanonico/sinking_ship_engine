//! [`load_gltf`] is slow (decodes images, no mips); [`bake`] caches ready-to-upload buffers.

pub mod bake;
pub mod baked;
pub mod bc;
mod cache;
mod hash;
pub mod mips;

pub mod figure;
#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "gpu")]
pub use gpu::GpuModel;
pub use hash::par_map;

use std::path::Path;

use glam::{Mat4, Vec3, Vec4};
use shoal_mesh::{MaterialFactors, MeshData, Vertex};

#[derive(Clone, Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct ModelPart {
    /// The top-level node it hangs under: the name a game places the model by.
    pub root_name: String,
    pub node_name: String,
    pub mesh: MeshData,
    pub material: Option<usize>,
    pub transform: Mat4,
}

#[derive(Clone, Debug)]
pub struct ModelMaterial {
    pub name: String,
    pub desc: MaterialFactors,
    pub base_color: Option<usize>,
    pub normal: Option<usize>,
    /// Built here: R occlusion, G roughness, B metallic (glTF keeps occlusion apart).
    pub orm: Option<usize>,
    pub look: MaterialLook,
}

/// From `extras` written by `tools/gltf_art.py`: the Unity port's `FigureLook` tint and skin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaterialLook {
    /// The material's name ("Boots.Leather"); base colour times `FigureLook.Tint(slot)`.
    pub tint_slot: Option<String>,
    /// `assets/textures/<set>` in `FigureLook.Skin`'s order: young, middle, old, then a woman's.
    pub skins: Vec<String>,
}

impl MaterialLook {
    /// Absent or foreign extras give none.
    pub(crate) fn from_gltf(m: &gltf::Material) -> Self {
        let Some(raw) = m.extras() else {
            return Self::default();
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw.get()) else {
            return Self::default();
        };
        Self {
            tint_slot: v
                .get("tint")
                .is_some()
                .then(|| m.name().unwrap_or("").to_string()),
            skins: v
                .get("skins")
                .and_then(|s| s.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Model {
    pub parts: Vec<ModelPart>,
    pub materials: Vec<ModelMaterial>,
    pub images: Vec<Image>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
}

#[derive(Debug)]
pub enum AssetError {
    Gltf(gltf::Error),
    Unsupported(String),
    Io(String, std::io::Error),
    Image(String),
    /// Missing, made by another baker version, or a source changed.
    Stale(String),
    Corrupt(String),
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssetError::Gltf(e) => write!(f, "glTF: {e}"),
            AssetError::Unsupported(s) => write!(f, "unsupported: {s}"),
            AssetError::Io(p, e) => write!(f, "{p}: {e}"),
            AssetError::Image(s) => write!(f, "image: {s}"),
            AssetError::Stale(s) => write!(f, "stale cache: {s}"),
            AssetError::Corrupt(s) => write!(f, "corrupt cache: {s}"),
        }
    }
}
impl std::error::Error for AssetError {}
impl From<gltf::Error> for AssetError {
    fn from(e: gltf::Error) -> Self {
        AssetError::Gltf(e)
    }
}

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>, AssetError> {
    shoal_os::fs::read(path).map_err(|e| AssetError::Io(path.display().to_string(), e))
}

fn to_rgba8(img: &gltf::image::Data) -> Result<Image, AssetError> {
    rgba8_from(img.format, img.width, img.height, &img.pixels)
}

/// As `gltf::import` decodes, so the baker sees exactly the pixels [`load_gltf`] would.
pub(crate) fn decode_image(bytes: &[u8]) -> Result<Image, AssetError> {
    use gltf::image::Format;
    use image::DynamicImage as D;
    let img = image::load_from_memory(bytes).map_err(|e| AssetError::Image(e.to_string()))?;
    let format = match &img {
        D::ImageLuma8(_) => Format::R8,
        D::ImageLumaA8(_) => Format::R8G8,
        D::ImageRgb8(_) => Format::R8G8B8,
        D::ImageRgba8(_) => Format::R8G8B8A8,
        D::ImageLuma16(_) => Format::R16,
        D::ImageLumaA16(_) => Format::R16G16,
        D::ImageRgb16(_) => Format::R16G16B16,
        D::ImageRgba16(_) => Format::R16G16B16A16,
        other => {
            return Err(AssetError::Unsupported(format!(
                "image color type {:?}",
                other.color()
            )))
        }
    };
    let (w, h) = (img.width(), img.height());
    if format == Format::R8G8B8A8 {
        return Ok(Image {
            width: w,
            height: h,
            rgba: img.into_bytes(),
        });
    }
    rgba8_from(format, w, h, img.as_bytes())
}

fn rgba8_from(
    format: gltf::image::Format,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<Image, AssetError> {
    use gltf::image::Format;
    let px = (width * height) as usize;
    let rgba = match format {
        Format::R8G8B8A8 => pixels.to_vec(),
        Format::R8G8B8 => {
            let mut v = Vec::with_capacity(px * 4);
            for c in pixels.as_chunks::<3>().0 {
                v.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            v
        }
        Format::R8G8 => {
            let mut v = Vec::with_capacity(px * 4);
            for c in pixels.as_chunks::<2>().0 {
                v.extend_from_slice(&[c[0], c[1], 0, 255]);
            }
            v
        }
        Format::R8 => {
            let mut v = Vec::with_capacity(px * 4);
            for &c in pixels {
                v.extend_from_slice(&[c, c, c, 255]);
            }
            v
        }
        Format::R16G16B16A16 | Format::R16G16B16 | Format::R16 | Format::R16G16 => {
            let ch = match format {
                Format::R16 => 1,
                Format::R16G16 => 2,
                Format::R16G16B16 => 3,
                _ => 4,
            };
            let mut v = Vec::with_capacity(px * 4);
            for p in pixels.chunks_exact(2 * ch) {
                let c = |i: usize| -> u8 {
                    if i < ch {
                        p[i * 2 + 1] // high byte: gltf keeps 16-bit PNG as decoded LE u16
                    } else if i == 3 {
                        255
                    } else {
                        0
                    }
                };
                v.extend_from_slice(&[c(0), c(1), c(2), c(3)]);
            }
            v
        }
        other => return Err(AssetError::Unsupported(format!("image format {other:?}"))),
    };
    Ok(Image {
        width,
        height,
        rgba,
    })
}

/// Occlusion's R, metallic-roughness's G and B.
fn make_orm(occlusion: Option<&Image>, mr: Option<&Image>) -> Image {
    let (w, h) = mr
        .or(occlusion)
        .map(|i| (i.width, i.height))
        .unwrap_or((1, 1));
    let sample = |img: &Image, x: u32, y: u32, c: usize| -> u8 {
        let sx = (x as u64 * img.width as u64 / w as u64) as u32;
        let sy = (y as u64 * img.height as u64 / h as u64) as u32;
        img.rgba[((sy * img.width + sx) * 4) as usize + c]
    };
    let mut rgba = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            if let Some(o) = occlusion {
                rgba[i] = sample(o, x, y, 0);
            }
            if let Some(m) = mr {
                rgba[i + 1] = sample(m, x, y, 1);
                rgba[i + 2] = sample(m, x, y, 2);
            }
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

/// With the glTF image index of each map it samples.
pub(crate) struct MaterialSource {
    pub name: String,
    pub desc: MaterialFactors,
    pub base_color: Option<usize>,
    pub normal: Option<usize>,
    pub metallic_roughness: Option<usize>,
    pub occlusion: Option<usize>,
    pub look: MaterialLook,
}

pub(crate) fn read_materials(doc: &gltf::Document) -> Vec<MaterialSource> {
    doc.materials()
        .map(|m| {
            let pbr = m.pbr_metallic_roughness();
            let bc = pbr.base_color_factor();
            let em = m.emissive_factor();
            let (uv_scale, uv_offset) = pbr
                .base_color_texture()
                .and_then(|t| t.texture_transform())
                .map(|t| (t.scale(), t.offset()))
                .unwrap_or(([1.0, 1.0], [0.0, 0.0]));
            let alpha_cutoff = match m.alpha_mode() {
                gltf::material::AlphaMode::Mask => m.alpha_cutoff().unwrap_or(0.5),
                _ => 0.0,
            };
            MaterialSource {
                name: m.name().unwrap_or("").to_string(),
                desc: MaterialFactors {
                    base_color: Vec4::from(bc),
                    metallic: pbr.metallic_factor(),
                    roughness: pbr.roughness_factor(),
                    emissive: Vec3::from(em) * m.emissive_strength().unwrap_or(1.0),
                    normal_scale: m.normal_texture().map(|t| t.scale()).unwrap_or(1.0),
                    occlusion_strength: m.occlusion_texture().map(|t| t.strength()).unwrap_or(1.0),
                    alpha_cutoff,
                    uv_scale,
                    uv_offset,
                    ..Default::default()
                },
                base_color: pbr
                    .base_color_texture()
                    .map(|t| t.texture().source().index()),
                normal: m.normal_texture().map(|t| t.texture().source().index()),
                metallic_roughness: pbr
                    .metallic_roughness_texture()
                    .map(|t| t.texture().source().index()),
                occlusion: m.occlusion_texture().map(|t| t.texture().source().index()),
                look: MaterialLook::from_gltf(&m),
            }
        })
        .collect()
}

pub(crate) fn materials_and_images(
    doc: &gltf::Document,
    images: &[gltf::image::Data],
) -> Result<(Vec<ModelMaterial>, Vec<Image>), AssetError> {
    let mut out_images: Vec<Image> = images.iter().map(to_rgba8).collect::<Result<_, _>>()?;

    // Materials, with ORM images merged on the way.
    let mut materials = Vec::new();
    for m in read_materials(doc) {
        let (mr, occ) = (m.metallic_roughness, m.occlusion);
        let orm = if mr.is_some() || occ.is_some() {
            let img = make_orm(occ.map(|i| &out_images[i]), mr.map(|i| &out_images[i]));
            out_images.push(img);
            Some(out_images.len() - 1)
        } else {
            None
        };
        materials.push(ModelMaterial {
            name: m.name,
            desc: m.desc,
            base_color: m.base_color,
            normal: m.normal,
            orm,
            look: m.look,
        });
    }
    Ok((materials, out_images))
}

/// Every node's primitives baked to model space.
pub fn load_gltf(path: impl AsRef<Path>) -> Result<Model, AssetError> {
    let path = path.as_ref();
    let (doc, buffers) = opened(path)?;
    let images = gltf::import_images(&doc, path.parent(), &buffers)?;
    let (materials, out_images) = materials_and_images(&doc, &images)?;

    let (parts, bounds_min, bounds_max) = read_parts(&doc, &buffers)?;
    Ok(Model {
        parts,
        materials,
        images: out_images,
        bounds_min,
        bounds_max,
    })
}

/// Its buffers read, and no image.
fn opened(path: &Path) -> Result<(gltf::Document, Vec<gltf::buffer::Data>), AssetError> {
    let bytes = shoal_os::fs::read(path).map_err(gltf::Error::Io)?;
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&bytes)?;
    let buffers = gltf::import_buffers(&document, path.parent(), blob)?;
    Ok((document, buffers))
}

/// No image read: every material's texture indices are `None` and `images` is empty.
pub fn load_gltf_meshes(path: impl AsRef<Path>) -> Result<Model, AssetError> {
    let (document, buffers) = opened(path.as_ref())?;
    let (parts, bounds_min, bounds_max) = read_parts(&document, &buffers)?;
    Ok(Model {
        parts,
        materials: bare_materials(&document),
        images: Vec::new(),
        bounds_min,
        bounds_max,
    })
}

fn bare_materials(doc: &gltf::Document) -> Vec<ModelMaterial> {
    read_materials(doc)
        .into_iter()
        .map(|m| ModelMaterial {
            name: m.name,
            desc: m.desc,
            base_color: None,
            normal: None,
            orm: None,
            look: m.look,
        })
        .collect()
}

/// The default scene only, in model space.
pub(crate) fn read_parts(
    doc: &gltf::Document,
    buffers: &[gltf::buffer::Data],
) -> Result<(Vec<ModelPart>, Vec3, Vec3), AssetError> {
    let mut parts = Vec::new();
    let mut bmin = Vec3::splat(f32::MAX);
    let mut bmax = Vec3::splat(f32::MIN);
    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or_else(|| AssetError::Unsupported("no scene".into()))?;
    let mut stack: Vec<(gltf::Node, Mat4, String)> = scene
        .nodes()
        .map(|n| {
            (
                n.clone(),
                Mat4::IDENTITY,
                n.name().unwrap_or("").to_string(),
            )
        })
        .collect();
    while let Some((node, parent, root)) = stack.pop() {
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        for child in node.children() {
            stack.push((child, world, root.clone()));
        }
        let Some(mesh) = node.mesh() else { continue };
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| Some(&buffers[b.index()]));
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<[f32; 3]> = positions.collect();
            let normals: Vec<[f32; 3]> = reader
                .read_normals()
                .map(|n| n.collect())
                .unwrap_or_default();
            let uvs: Vec<[f32; 2]> = reader
                .read_tex_coords(0)
                .map(|t| t.into_f32().collect())
                .unwrap_or_default();
            // Its places on a picture baked for it (`Vertex::uv1`), where it has them.
            let uv1s: Vec<[f32; 2]> = reader
                .read_tex_coords(1)
                .map(|t| t.into_f32().collect())
                .unwrap_or_default();
            let tangents: Vec<[f32; 4]> = reader
                .read_tangents()
                .map(|t| t.collect())
                .unwrap_or_default();
            let indices: Vec<u32> = reader
                .read_indices()
                .map(|i| i.into_u32().collect())
                .unwrap_or_else(|| (0..positions.len() as u32).collect());
            let mut md = MeshData {
                vertices: (0..positions.len())
                    .map(|i| {
                        let normal = normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                        Vertex {
                            pos: positions[i],
                            normal,
                            tangent: tangent_along(tangents.get(i).copied(), normal),
                            uv: uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                            uv1: uv1s.get(i).copied().map_or([0, 0], Vertex::uv1_from),
                        }
                    })
                    .collect(),
                indices,
            };
            if normals.is_empty() {
                flat_normals(&mut md);
            }
            if tangents.is_empty() {
                md.compute_tangents();
            }
            for v in &md.vertices {
                let p = world.transform_point3(Vec3::from(v.pos));
                bmin = bmin.min(p);
                bmax = bmax.max(p);
            }
            parts.push(ModelPart {
                root_name: root.clone(),
                node_name: node.name().unwrap_or("").to_string(),
                mesh: md,
                material: prim.material().index(),
                transform: world,
            });
        }
    }
    if parts.is_empty() {
        bmin = Vec3::ZERO;
        bmax = Vec3::ZERO;
    }
    Ok((parts, bmin, bmax))
}

/// Of faces too thin to have one it is told as nought, which lights a pixel to no number.
pub(crate) fn tangent_along(told: Option<[f32; 4]>, normal: [f32; 3]) -> [f32; 4] {
    let told = told.unwrap_or([1.0, 0.0, 0.0, 1.0]);
    if Vec3::from_slice(&told).length_squared() > 1e-6 {
        return told;
    }
    let along = Vec3::from(normal).any_orthogonal_vector();
    along.normalize_or(Vec3::X).extend(told[3]).to_array()
}

fn flat_normals(m: &mut MeshData) {
    let mut acc = vec![Vec3::ZERO; m.vertices.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let p: [Vec3; 3] = [0, 1, 2].map(|k| Vec3::from(m.vertices[t[k] as usize].pos));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        for &i in t {
            acc[i as usize] += n;
        }
    }
    for (v, n) in m.vertices.iter_mut().zip(acc) {
        v.normal = n.normalize_or(Vec3::Y).into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orm_defaults_occlusion_to_one() {
        let mr = Image {
            width: 1,
            height: 1,
            rgba: vec![0, 128, 64, 255],
        };
        let o = make_orm(None, Some(&mr));
        assert_eq!(o.rgba, vec![255, 128, 64, 255]);
    }

    #[test]
    fn no_tangent_is_nought() {
        for normal in [Vec3::X, Vec3::Y, -Vec3::Z, Vec3::ONE.normalize()] {
            let found = tangent_along(Some([0.0, 0.0, 0.0, -1.0]), normal.to_array());
            let along = Vec3::from_slice(&found);
            assert!(along.is_normalized() && along.dot(normal).abs() < 1e-5);
            assert_eq!(found[3], -1.0, "the way its picture is turned is kept");
        }
        // A strand's, which carries more than a way in its last.
        let told = [0.0, 0.6, 0.0, 2.4];
        assert_eq!(tangent_along(Some(told), [0.0, 0.0, 1.0]), told);
        assert_eq!(tangent_along(None, [0.0; 3]), [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn meshes_only_match_the_full_load() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models/anchors.glb");
        if !p.exists() {
            return;
        }
        let full = load_gltf(&p).expect("load");
        let bare = load_gltf_meshes(&p).expect("load meshes");
        assert!(bare.images.is_empty());
        assert_eq!(bare.parts.len(), full.parts.len());
        for (a, b) in bare.parts.iter().zip(&full.parts) {
            assert_eq!(a.node_name, b.node_name);
            assert_eq!(a.root_name, b.root_name);
            assert_eq!(a.mesh.indices, b.mesh.indices);
            assert_eq!(a.mesh.vertices.len(), b.mesh.vertices.len());
            assert_eq!(a.material, b.material);
        }
        assert_eq!(bare.materials.len(), full.materials.len());
        for (a, b) in bare.materials.iter().zip(&full.materials) {
            assert_eq!(a.name, b.name);
            assert_eq!(a.desc.base_color, b.desc.base_color);
            assert!(a.base_color.is_none() && a.orm.is_none() && a.normal.is_none());
        }
        assert_eq!(bare.bounds_min, full.bounds_min);
    }

    /// Only when the Godot game's checkout sits beside this one.
    #[test]
    fn loads_a_prop_when_available() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../sinking_ship/assets/models/lifeboat/lifeboat.glb");
        if !p.exists() {
            return;
        }
        let m = load_gltf(&p).expect("load");
        assert!(!m.parts.is_empty());
        let size = m.bounds_max - m.bounds_min;
        assert!(
            size.max_element() > 1.0 && size.max_element() < 20.0,
            "a lifeboat is metres long: {size}"
        );
    }
}
