//! What a seat wears: its parts, its skin, its tints and its face.

use super::crowd::Crowd;
use crate::figure_shading;
use drawing::figure_look;
use drawing::figure_look::FigureLook;
use glam::Vec3;
use shoal_asset::bake;
use shoal_asset::bake::{default_cache_dir, BakeOptions, ImageSource, TexRole};
use shoal_asset::figure::{Figure, GpuFigure};
use shoal_render::{MaterialHandle, Renderer, Shading, SkinnedMeshHandle};
use std::collections::HashMap;

/// Far: each part's PART_LOD1, else the part itself, a cap say (SeatFigure's LODGroup).
pub(crate) fn worn_parts(figure: &Figure, look: &FigureLook) -> (Vec<usize>, Vec<usize>) {
    let names: Vec<&str> = figure.parts.iter().map(|p| p.name.as_str()).collect();
    let mut near = Vec::new();
    let mut far = Vec::new();
    for (index, name) in names.iter().enumerate() {
        match name.strip_suffix(figure_look::FAR) {
            Some(part) => {
                if look.wears(part) {
                    far.push(index);
                }
            }
            None => {
                if !look.wears(name) {
                    continue;
                }
                near.push(index);
                let thinned = format!("{name}{}", figure_look::FAR);
                if !names.contains(&thinned.as_str()) {
                    far.push(index);
                }
            }
        }
    }
    (near, far)
}

/// `FigureLook::skin`'s six: a man's young, grown and old, then a woman's.
pub(super) struct Skins {
    by_set: HashMap<String, shoal_render::TextureHandle>,
    /// How what the film's people wear is folded (tools/figures/film_folds.py).
    folds: Option<shoal_render::TextureHandle>,
}

impl Skins {
    pub(super) fn load(r: &mut Renderer, figures: &[Figure]) -> Skins {
        let mut sets: Vec<String> = Vec::new();
        for material in figures.iter().flat_map(|f| &f.materials) {
            for set in &material.look.skins {
                if !sets.contains(set) {
                    sets.push(set.clone());
                }
            }
        }
        let textures = crate::paints::textures_dir();
        let sources: Vec<ImageSource> = sets
            .iter()
            .map(|set| ImageSource::new(skin_map(&textures.join(set)), TexRole::BaseColor))
            .collect();
        let by_set =
            match bake::load_or_bake_images(&sources, &default_cache_dir(), BakeOptions::default())
            {
                Ok(baked) => sets
                    .into_iter()
                    .zip(baked.iter().map(|t| bake::upload_texture(t, r)))
                    .collect(),
                Err(e) => {
                    log::warn!("the figures' skins: {e}; each drawn in its file's own");
                    HashMap::new()
                }
            };
        let folds = ImageSource::new(textures.join("garment_folds/folds.png"), TexRole::Orm);
        let folds =
            match bake::load_or_bake_images(&[folds], &default_cache_dir(), BakeOptions::default())
            {
                Ok(baked) => baked.first().map(|t| bake::upload_texture(t, r)),
                Err(e) => {
                    log::warn!("how clothes fold: {e}; the film's drawn pressed flat");
                    None
                }
            };
        Skins { by_set, folds }
    }
}

fn skin_map(dir: &std::path::Path) -> std::path::PathBuf {
    ["jpg", "png"]
        .iter()
        .map(|x| dir.join(format!("base_color.{x}")))
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join("base_color.jpg"))
}

pub fn skin_set<'a>(sets: &'a [String], look: &FigureLook) -> Option<&'a str> {
    if sets.is_empty() {
        return None;
    }
    let at = (look.skin.max(0) as usize).min(sets.len() - 1);
    Some(sets[at].as_str())
}

/// Figure, material index, skin set, tint bits, shading: seats alike share, drawn together.
type Dressing = (usize, usize, Option<String>, [u32; 4], String);

/// Tints are gamma, as Unity's, so made linear.
pub(super) fn dress(
    r: &mut Renderer,
    look: &FigureLook,
    figures: &[Figure],
    gpu: &[GpuFigure],
    skins: &Skins,
    made: &mut HashMap<Dressing, MaterialHandle>,
) -> Vec<MaterialHandle> {
    let which = look.figure.min(figures.len() - 1);
    let figure = &figures[which];
    figure
        .parts
        .iter()
        .zip(&gpu[which].parts)
        .map(|(part, (_, _, own))| {
            let Some(index) = part.material else {
                return *own;
            };
            let slot = figure.materials[index].name.as_str();
            let metres = figure_shading::metres_a_unit(part);
            // The film's people are seen from nearer than a match ever shows one.
            let folds = skins.folds.filter(|_| look.costume.is_some());
            let shading = figure_shading::dressed(look, slot, metres, folds);
            let material = &figure.materials[index].look;
            let skin = skin_set(&material.skins, look)
                .and_then(|set| skins.by_set.get(set).map(|texture| (set, *texture)));
            let tint = material
                .tint_slot
                .as_deref()
                .map(|slot| drawing::maths::linear(look.tint(slot)))
                .or_else(|| (slot == figure_look::SKIN_SLOT).then_some(look.complexion));
            if skin.is_none() && tint.is_none() && shading == Shading::Standard {
                return *own;
            }
            let key = (
                which,
                index,
                skin.map(|(set, _)| set.to_owned()),
                tint.unwrap_or(glam::Vec4::ONE).to_array().map(f32::to_bits),
                format!("{shading:?}"),
            );
            *made.entry(key).or_insert_with(|| {
                let mut desc = r.material_desc(*own).clone();
                if let Some((_, texture)) = skin {
                    desc.base_color_tex = Some(texture);
                }
                if let Some(tint) = tint {
                    let tint = glam::Vec4::new(tint.x, tint.y, tint.z, 1.0);
                    // With no map the tint is the colour itself; the file's grey stood in for it.
                    desc.base_color = match desc.base_color_tex {
                        Some(_) => desc.base_color * tint,
                        None => tint,
                    };
                }
                desc.shading = shading;
                r.add_material(&desc)
            })
        })
        .collect()
}

/// None for a part the face (`FigureLook::face`) leaves as it is.
pub fn faced(
    part: &shoal_asset::figure::FigurePart,
    look: &FigureLook,
) -> Option<Vec<shoal_render::SkinnedVertex>> {
    let taken: Vec<_> = part
        .morphs
        .iter()
        .map(|morph| (morph, look.face(&morph.name)))
        .filter(|(_, weight)| *weight > 0.0)
        .collect();
    if taken.is_empty() {
        return None;
    }
    let mut vertices = part.vertices.clone();
    for (morph, weight) in taken {
        for (at, &vertex) in morph.vertices.iter().enumerate() {
            let base = &mut vertices[vertex as usize].base;
            let moved = Vec3::from(morph.positions[at]) * weight;
            base.pos = (Vec3::from(base.pos) + moved).into();
            if let Some(normal) = morph.normals.get(at) {
                base.normal = (Vec3::from(base.normal) + Vec3::from(*normal) * weight).into();
            }
        }
    }
    for vertex in &mut vertices {
        let normal = Vec3::from(vertex.base.normal).normalize_or(Vec3::Y);
        vertex.base.normal = normal.into();
    }
    Some(vertices)
}

/// Each baked once for every seat with that figure and face.
pub(super) fn faces(
    r: &mut Renderer,
    crowd: &Crowd,
    seat: usize,
    baked: &mut HashMap<(usize, usize, Vec<u32>), SkinnedMeshHandle>,
) -> Vec<Option<SkinnedMeshHandle>> {
    let which = crowd.figure_of(seat);
    let look = crowd.look(seat);
    let figure = &crowd.figures()[which];
    figure
        .parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if part.morphs.is_empty() {
                return None;
            }
            let key: Vec<u32> = part
                .morphs
                .iter()
                .map(|m| look.face(&m.name).to_bits())
                .collect();
            if key.iter().all(|&bits| bits == 0) {
                return None;
            }
            let key = (which, index, key);
            if let Some(handle) = baked.get(&key) {
                return Some(*handle);
            }
            let vertices = faced(part, look)?;
            let handle = r.add_skinned_mesh(&vertices, &part.indices);
            baked.insert(key, handle);
            Some(handle)
        })
        .collect()
}
