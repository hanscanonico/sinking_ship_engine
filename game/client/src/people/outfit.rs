//! What a seat wears: its parts, its skin, its tints and its face.

use super::crowd::Crowd;
use crate::figure_shading;
use crate::worn_parts::faced;
use drawing::figure_look;
use drawing::figure_look::FigureLook;
use shoal_asset::bake;
use shoal_asset::bake::{default_cache_dir, BakeOptions, ImageSource};
use shoal_asset::baked::{BakedTexture, TexRole};
use shoal_asset::figure::Figure;
use shoal_asset::gpu::GpuFigure;
use shoal_asset::AssetError;
use shoal_render::{MaterialHandle, Renderer, Shading, SkinnedMeshHandle};
use std::collections::HashMap;

/// What every look is dressed from.
pub(super) struct Skins {
    /// `FigureLook::skin`'s six: a man's young, grown and old, then a woman's.
    by_set: HashMap<String, shoal_render::TextureHandle>,
    /// `metres_a_unit` of each figure's parts, a sort of all its faces: once, not at each look.
    metres: Vec<Vec<Option<f32>>>,
    /// How what the film's people wear is folded (tools/figures/film_folds.py).
    folds: Option<shoal_render::TextureHandle>,
}

type Baked = Result<Vec<BakedTexture>, AssetError>;

/// The sets of skin the figures wear, and a picture each.
pub(super) fn skins_baked<'a>(figures: impl Iterator<Item = &'a Figure>) -> (Vec<String>, Baked) {
    let mut sets: Vec<String> = Vec::new();
    for material in figures.flat_map(|f| &f.materials) {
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
    let baked = bake::load_or_bake_images(&sources, &default_cache_dir(), BakeOptions::default());
    (sets, baked)
}

pub(super) fn folds_baked() -> Baked {
    let folds = crate::paints::textures_dir().join("garment_folds/folds.png");
    let folds = ImageSource::new(folds, TexRole::Orm);
    bake::load_or_bake_images(&[folds], &default_cache_dir(), BakeOptions::default())
}

impl Skins {
    pub(super) fn load(r: &mut Renderer, figures: &[Figure]) -> Skins {
        let (sets, baked) = skins_baked(figures.iter());
        let by_set = match baked {
            Ok(baked) => sets
                .into_iter()
                .zip(baked.iter().map(|t| shoal_asset::gpu::upload_texture(t, r)))
                .collect(),
            Err(e) => {
                log::warn!("the figures' skins: {e}; each drawn in its file's own");
                HashMap::new()
            }
        };
        let folds = match folds_baked() {
            Ok(baked) => baked
                .first()
                .map(|t| shoal_asset::gpu::upload_texture(t, r)),
            Err(e) => {
                log::warn!("how clothes fold: {e}; the film's drawn pressed flat");
                None
            }
        };
        let parts = |figure: &Figure| -> Vec<Option<f32>> {
            let pool = r.job_pool();
            pool.par_map(&figure.parts, 1, figure_shading::metres_a_unit)
        };
        let metres = figures.iter().map(parts).collect();
        Skins {
            by_set,
            metres,
            folds,
        }
    }
}

fn skin_map(dir: &std::path::Path) -> std::path::PathBuf {
    ["jpg", "png"]
        .iter()
        .map(|x| dir.join(format!("base_color.{x}")))
        .find(|p| shoal_os::exists(p))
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
        .zip(&skins.metres[which])
        .map(|((part, (_, _, own)), &metres)| {
            let Some(index) = part.material else {
                return *own;
            };
            let slot = figure.materials[index].name.as_str();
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
