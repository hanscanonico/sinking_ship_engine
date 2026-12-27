//! The GPU half (feature `gpu`); the rest of the crate is plain data, usable without wgpu.

use crate::baked::{BakedModel, BakedTexture};
use std::collections::HashMap;

use glam::{Mat4, Vec3};
use shoal_render::{
    BcFormat, DrawItem, MaterialDesc, MaterialHandle, MeshHandle, Renderer, SkinnedItem,
    SkinnedMeshHandle, TextureHandle,
};

use crate::bake::{AssetLibrary, BakedFigure, FigureLibrary};
use crate::bc::TexFormat;
use crate::figure::{Figure, FigurePart};
use crate::{Image, Model, ModelMaterial};

fn material(
    m: &ModelMaterial,
    tex: impl Fn(Option<usize>) -> Option<TextureHandle>,
) -> MaterialDesc {
    MaterialDesc {
        base_color_tex: tex(m.base_color),
        normal_tex: tex(m.normal),
        orm_tex: tex(m.orm),
        ..MaterialDesc::from(m.desc)
    }
}

/// Images are sRGB where used as base colour.
fn upload_materials(
    mats: &[ModelMaterial],
    images: &[Image],
    r: &mut Renderer,
) -> Vec<MaterialHandle> {
    let srgb: Vec<bool> = (0..images.len())
        .map(|i| mats.iter().any(|m| m.base_color == Some(i)))
        .collect();
    let textures: Vec<_> = images
        .iter()
        .enumerate()
        .map(|(i, img)| r.add_texture_rgba8(img.width, img.height, &img.rgba, srgb[i]))
        .collect();
    mats.iter()
        .map(|m| r.add_material(&material(m, |i| i.map(|i| textures[i]))))
        .collect()
}

#[derive(Clone, Debug)]
pub struct GpuModel {
    pub parts: Vec<(MeshHandle, MaterialHandle, Mat4)>,
    /// Root node name of each part, parallel to `parts`.
    pub roots: Vec<String>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
}

impl GpuModel {
    pub fn upload(model: &Model, r: &mut Renderer) -> Self {
        let materials = upload_materials(&model.materials, &model.images, r);
        let fallback = r.add_material(&MaterialDesc::default());
        let parts = model
            .parts
            .iter()
            .map(|p| {
                let mesh = r.add_mesh(&p.mesh);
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

    /// Its textures must already be on the GPU (`textures` by key).
    fn upload_baked(
        model: &BakedModel,
        textures: &HashMap<u64, TextureHandle>,
        r: &mut Renderer,
    ) -> Self {
        let tex = |i: Option<usize>| i.map(|i| textures[&model.textures[i].key]);
        let materials: Vec<MaterialHandle> = model
            .materials
            .iter()
            .map(|m| {
                let mut d = MaterialDesc::from(m.desc);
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

    /// Distinct, in file order.
    pub fn root_names(&self) -> Vec<&str> {
        let mut v: Vec<&str> = Vec::new();
        for r in &self.roots {
            if !v.contains(&r.as_str()) {
                v.push(r);
            }
        }
        v
    }

    pub fn draw_root(&self, root: &str, transform: Mat4, out: &mut Vec<DrawItem>) {
        for (i, &(mesh, material, local)) in self.parts.iter().enumerate() {
            if self.roots[i] == root {
                out.push(DrawItem::new(mesh, material, transform * local));
            }
        }
    }
}

impl AssetLibrary {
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

/// As is when the GPU takes its format, else decoded to RGBA8.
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

impl FigureLibrary {
    /// Only the textures and materials the kept parts use, each texture once over every figure.
    pub fn upload(&self, r: &mut Renderer, keep: impl Fn(usize, &str) -> bool) -> Vec<GpuFigure> {
        let mut handles: HashMap<u64, TextureHandle> = HashMap::new();
        let mut out = Vec::with_capacity(self.figures.len());
        for (i, f) in self.figures.iter().enumerate() {
            for p in f.figure.parts.iter().filter(|p| keep(i, &p.name)) {
                let Some(m) = drawn_in(p).map(|m| &f.figure.materials[m]) else {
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

/// None for a part emptied of its triangles: it keeps its place, and no more.
fn drawn_in(part: &FigurePart) -> Option<usize> {
    part.material.filter(|_| !part.indices.is_empty())
}

#[derive(Clone, Debug)]
pub struct GpuFigure {
    pub parts: Vec<(String, SkinnedMeshHandle, MaterialHandle)>,
}

impl GpuFigure {
    /// Outfits and LODs are separate parts.
    pub fn upload(fig: &Figure, r: &mut Renderer, keep: impl Fn(&str) -> bool) -> Self {
        let materials = upload_materials(&fig.materials, &fig.images, r);
        let fallback = r.add_material(&MaterialDesc::default());
        let parts = fig
            .parts
            .iter()
            .filter(|p| keep(&p.name))
            .map(|p| {
                let mesh = r.add_skinned_mesh(&p.vertices, &p.indices);
                let mat = p.material.map(|i| materials[i]).unwrap_or(fallback);
                (p.name.clone(), mesh, mat)
            })
            .collect();
        Self { parts }
    }

    /// Its textures must already be on the GPU; [`FigureLibrary::upload`] does both.
    fn upload_baked(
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
            let material = match drawn_in(p) {
                Some(i) => match materials[i] {
                    Some(h) => h,
                    None => {
                        let m = &f.materials[i];
                        let tex = |t: Option<usize>| t.map(|t| textures[&fig.textures[t].key]);
                        let h = r.add_material(&material(m, tex));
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

    pub fn draw(&self, transform: Mat4, palette_offset: u32, out: &mut Vec<SkinnedItem>) {
        for (_, mesh, material) in &self.parts {
            out.push(SkinnedItem {
                mesh: *mesh,
                material: *material,
                transform,
                palette_offset,
                layers: shoal_render::LAYER_OPEN_AIR,
                wet: shoal_render::Wet::DRY,
            });
        }
    }
}
