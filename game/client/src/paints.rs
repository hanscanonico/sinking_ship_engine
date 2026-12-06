//! Her paints as the Unity version drew them: each `ShipPaint` is its
//! `Assets/Art/Materials/<Paint>.mat` (HDRP Lit, made by `SceneAuthoring.Surface`), a scanned
//! texture set of `assets/textures` under a tint, tiled so many metres a tile.
//!
//! What a `.mat` holds and how it is drawn here:
//!
//! - `_BaseColorMap`, `_NormalMap`, `_MaskMap`: the set's `base_color`, `normal` and `orm`
//!   (`tools/convert_textures.py` turned HDRP's mask, R metal G occlusion A smoothness, into ORM).
//!   HDRP tiles all three by the base map's `m_Scale` (one over the tile's metres), and her faces
//!   are laid out in metres (`MeshBuilder`), as Unity's ShipDrawing laid them out.
//! - `_BaseColor`: the tint, sRGB as Unity keeps it, linear here.
//! - With a mask map HDRP ignores `_Metallic` and `_Smoothness` and takes the mask's, remapped
//!   from `_MetallicRemapMin..Max`, `_SmoothnessRemapMin..Max`, `_AORemapMin..Max`: so the
//!   factors here are 1 and a range other than 0..1 is baked into the paint's ORM
//!   (`ImageSource::remapped`). Only the ceiling's gloss is held down so (`CeilingGloss`).
//! - `_NormalScale`: the normal map's strength.
//! - `_DetailMap` (the slow blotches of `macro`, 13.7 m a tile, at `_DetailAlbedoScale`): Shoal
//!   has no detail map, so they are not drawn; kept in [`PaintLook::blotches`] for when it does.
//!
//! [`PaintTextures::load`] reads (baking first whatever is missing, ADR 0003) the textures on
//! any thread; [`materials`] uploads them once and makes a material to each paint.

use drawing::ShipPaint;
use glam::Vec4;
use shoal_asset::bake::{self, BakeOptions, BakedTexture, ImageSource, TexRole};
use shoal_asset::AssetError;
use shoal_render::{MaterialDesc, MaterialHandle, Renderer};
use std::path::{Path, PathBuf};

/// A paint's look, as its `.mat` has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintLook {
    /// The texture set under `assets/textures` its base colour, normal and mask come from.
    pub set: &'static str,
    /// How many metres wide a tile of the set is laid (`_BaseColorMap`'s `m_Scale` is one over it).
    pub metres: f32,
    /// `_BaseColor`: the tint over the set's colour, sRGB as Unity keeps it.
    pub tint: [f32; 3],
    /// `_NormalScale`.
    pub normal: f32,
    /// `_SmoothnessRemapMin`, `_SmoothnessRemapMax`. The AO and metallic ranges are 0..1 on
    /// every paint.
    pub smoothness: [f32; 2],
    /// `_DetailAlbedoScale`: how strong the slow blotches are (not drawn: no detail maps yet).
    #[cfg_attr(not(test), allow(dead_code))]
    pub blotches: f32,
}

const fn surface(
    set: &'static str,
    metres: f32,
    tint: [f32; 3],
    normal: f32,
    blotches: f32,
) -> PaintLook {
    PaintLook {
        set,
        metres,
        tint,
        normal,
        smoothness: [0.0, 1.0],
        blotches,
    }
}

// SceneAuthoring's tints.
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const PAINT_WHITE: [f32; 3] = [1.0, 0.99, 0.95];
const BUFF: [f32; 3] = [0.86, 0.66, 0.36];
const BLACK: [f32; 3] = [0.19, 0.19, 0.2];
const RED_OXIDE: [f32; 3] = [0.36, 0.09, 0.06];
const DARK_IRON: [f32; 3] = [0.22, 0.22, 0.235];
/// SceneAuthoring.HullBlotches.
const HULL_BLOTCHES: f32 = 0.2;
/// SceneAuthoring.CeilingGloss: the most smoothness her deckheads' paint takes.
const CEILING_GLOSS: f32 = 0.35;

/// A paint's look (Unity's `Assets/Art/Materials/<Paint>.mat`).
pub fn look(paint: ShipPaint) -> PaintLook {
    match paint {
        ShipPaint::Deck => surface("deck_planks", 1.4, WHITE, 1.0, 0.9),
        ShipPaint::Ceiling => PaintLook {
            smoothness: [0.0, CEILING_GLOSS],
            ..surface("painted_plate", 2.5, PAINT_WHITE, 0.7, 0.1)
        },
        ShipPaint::House => surface("painted_plate", 2.5, PAINT_WHITE, 0.8, 0.12),
        ShipPaint::Hull => surface("painted_plate", 2.5, BLACK, 1.0, HULL_BLOTCHES),
        ShipPaint::HullBottom => surface("painted_plate", 2.5, RED_OXIDE, 1.0, HULL_BLOTCHES),
        ShipPaint::Funnel => surface("painted_plate", 2.5, BUFF, 0.8, 0.3),
        ShipPaint::FunnelTop => surface("painted_plate", 2.5, BLACK, 0.8, 0.6),
        ShipPaint::Steel => surface("painted_iron", 1.0, DARK_IRON, 1.0, 0.0),
        ShipPaint::Tread => surface("hold_planks", 0.9, [0.85, 0.8, 0.75], 1.0, 0.0),
        ShipPaint::Rail => surface("painted_iron", 1.0, PAINT_WHITE, 1.0, 0.0),
        ShipPaint::CabinWall => surface("matchboard", 1.8, WHITE, 1.0, 0.4),
        ShipPaint::CabinFloor => surface("cabin_floor", 2.0, WHITE, 1.0, 0.5),
        ShipPaint::HoldWall => surface("worn_steel", 2.0, [0.8, 0.8, 0.8], 1.0, 0.7),
        ShipPaint::HoldFloor => surface("hold_planks", 1.8, WHITE, 1.0, 0.7),
        ShipPaint::EngineFloor => surface("chequer_plate", 0.5, [0.75, 0.75, 0.75], 1.0, 0.6),
        ShipPaint::Panelling => surface("panelling", 2.1, [0.46, 0.27, 0.17], 1.0, 0.2),
        ShipPaint::OakPanelling => surface("panelling", 2.1, [0.66, 0.47, 0.28], 1.0, 0.2),
        ShipPaint::Pine => surface("matchboard", 1.8, [0.86, 0.7, 0.47], 1.0, 0.3),
        ShipPaint::WallTile => surface("wall_tile", 1.27, WHITE, 1.0, 0.1),
        ShipPaint::FloorTile => surface("floor_tile", 2.0, WHITE, 1.0, 0.3),
        ShipPaint::QuarryTile => surface("quarry_tile", 2.08, WHITE, 1.0, 0.4),
        ShipPaint::Carpet => surface("carpet", 0.6, [0.5, 0.13, 0.15], 0.6, 0.3),
        ShipPaint::EngineWall => surface("painted_plate", 2.5, [0.47, 0.53, 0.45], 0.9, 0.4),
        ShipPaint::HoldLining => surface("hold_planks", 1.8, [1.0, 0.94, 0.85], 1.0, 0.6),
    }
}

/// An sRGB value as linear light (Unity's `Mathf.GammaToLinearSpace`).
pub fn linear(srgb: f32) -> f32 {
    if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

/// A paint's material, textures apart (they are [`PaintTextures`]'): the tint as linear
/// albedo, the mask's metal, roughness and occlusion as they are (factors 1), its normal's
/// strength, and the set tiled `metres` wide. The tiling runs down the picture as her `v` runs
/// up (a scale of −1/metres): `MeshBuilder` lays a wall's `v` upward as Unity did, where a
/// picture's rows run up from its foot, but Shoal reads them down from its head. So a plank
/// stands as it stood in Unity, and the normal map's green (OpenGL's, up the picture) leans the
/// way her bitangent (+v) runs.
pub fn desc(paint: ShipPaint) -> MaterialDesc {
    let look = look(paint);
    let [r, g, b] = look.tint.map(linear);
    let tile = 1.0 / look.metres;
    MaterialDesc {
        base_color: Vec4::new(r, g, b, 1.0),
        metallic: 1.0,
        roughness: 1.0,
        normal_scale: look.normal,
        occlusion_strength: 1.0,
        uv_scale: [tile, -tile],
        uv_offset: [0.0, 0.0],
        ..MaterialDesc::default()
    }
}

/// `assets/textures` of this checkout.
pub fn textures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/textures")
}

/// A map of a set (`base_color`, `normal`, `orm`), whichever picture format it was kept in.
fn map_of(set: &str, map: &str) -> PathBuf {
    let dir = textures_dir().join(set);
    ["jpg", "png"]
        .iter()
        .map(|x| dir.join(format!("{map}.{x}")))
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join(format!("{map}.png")))
}

/// The pictures a paint is drawn with: base colour, normal, ORM. Its ORM carries its smoothness
/// range baked in when that is not 0..1: roughness `1 - lerp(min, max, smoothness)`, which on
/// the ORM's own roughness `g = 1 - smoothness` is `(1 - max) + (max - min) g`.
pub fn sources(paint: ShipPaint) -> [ImageSource; 3] {
    let look = look(paint);
    let mut orm = ImageSource::new(map_of(look.set, "orm"), TexRole::Orm);
    let [least, most] = look.smoothness;
    if [least, most] != [0.0, 1.0] {
        orm = orm.remapped([[0.0, 1.0], [1.0 - most, 1.0 - least], [0.0, 1.0]]);
    }
    [
        ImageSource::new(map_of(look.set, "base_color"), TexRole::BaseColor),
        ImageSource::new(map_of(look.set, "normal"), TexRole::Normal),
        orm,
    ]
}

/// Every paint's textures read from the asset cache: each distinct picture once.
pub struct PaintTextures {
    textures: Vec<BakedTexture>,
    /// Each paint's base colour, normal and ORM, as indices into `textures`.
    of: Vec<[usize; 3]>,
}

impl PaintTextures {
    /// The paints' textures from `target/asset-cache`, baking first whatever is missing or
    /// stale (ADR 0003). On any thread.
    pub fn load() -> Result<PaintTextures, AssetError> {
        let mut distinct: Vec<ImageSource> = Vec::new();
        let of = ShipPaint::ALL
            .iter()
            .map(|&paint| {
                sources(paint).map(|s| match distinct.iter().position(|d| *d == s) {
                    Some(i) => i,
                    None => {
                        distinct.push(s);
                        distinct.len() - 1
                    }
                })
            })
            .collect();
        let textures = bake::load_or_bake_images(
            &distinct,
            &bake::default_cache_dir(),
            BakeOptions::default(),
        )?;
        Ok(PaintTextures { textures, of })
    }

    /// How many distinct textures the paints use.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn count(&self) -> usize {
        self.textures.len()
    }
}

/// The paints' textures uploaded, each once, and a material made to each paint, in
/// `ShipPaint`'s order. On the render thread.
pub fn materials(r: &mut Renderer, textures: &PaintTextures) -> Vec<MaterialHandle> {
    let handles: Vec<_> = textures
        .textures
        .iter()
        .map(|t| bake::upload_texture(t, r))
        .collect();
    ShipPaint::ALL
        .iter()
        .zip(&textures.of)
        .map(|(&paint, &[base, normal, orm])| {
            r.add_material(&MaterialDesc {
                base_color_tex: Some(handles[base]),
                normal_tex: Some(handles[normal]),
                orm_tex: Some(handles[orm]),
                ..desc(paint)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn every_paint_has_a_look_and_its_set_its_maps() {
        for paint in ShipPaint::ALL {
            let look = look(paint);
            assert!(look.metres > 0.0, "{paint:?}");
            assert!(
                look.tint.iter().all(|c| (0.0..=1.0).contains(c)),
                "{paint:?}"
            );
            assert!((0.0..=1.0).contains(&look.normal), "{paint:?}");
            for source in sources(paint) {
                assert!(
                    source.path.is_file(),
                    "{paint:?}: {}",
                    source.path.display()
                );
                assert!(
                    source.path.starts_with(textures_dir().join(look.set)),
                    "{paint:?}"
                );
            }
            let d = desc(paint);
            assert!(
                d.base_color.is_finite() && d.base_color.w == 1.0,
                "{paint:?}"
            );
            assert_eq!(
                (d.metallic, d.roughness, d.occlusion_strength),
                (1.0, 1.0, 1.0)
            );
            assert!(d.uv_scale[0] > 0.0 && close(d.uv_scale[1], -d.uv_scale[0]));
        }
    }

    #[test]
    fn every_set_named_is_in_the_manifest() {
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(textures_dir().join("../manifest.json")).expect("manifest"),
        )
        .expect("manifest json");
        for paint in ShipPaint::ALL {
            let set = look(paint).set;
            let files = manifest["texture_sets"][set]["files"]
                .as_array()
                .unwrap_or_else(|| panic!("{paint:?}: {set}"));
            for source in sources(paint) {
                let name = source.path.file_name().unwrap().to_string_lossy();
                assert!(
                    files
                        .iter()
                        .any(|f| f.as_str() == Some(&format!("textures/{set}/{name}"))),
                    "{paint:?}: {name}"
                );
            }
        }
    }

    /// The values read off the `.mat` files by hand.
    #[test]
    fn the_looks_are_the_unity_materials() {
        // (paint, set, _BaseColorMap m_Scale, _BaseColor, _NormalScale, _DetailAlbedoScale)
        let by_hand = [
            (
                ShipPaint::Deck,
                "deck_planks",
                0.714_285_73,
                [1.0, 1.0, 1.0],
                1.0,
                0.9,
            ),
            (
                ShipPaint::CabinWall,
                "matchboard",
                0.555_555_6,
                [1.0, 1.0, 1.0],
                1.0,
                0.4,
            ),
            (
                ShipPaint::Hull,
                "painted_plate",
                0.4,
                [0.19, 0.19, 0.2],
                1.0,
                0.2,
            ),
            (
                ShipPaint::Carpet,
                "carpet",
                1.666_666_6,
                [0.5, 0.13, 0.15],
                0.6,
                0.3,
            ),
            (
                ShipPaint::EngineFloor,
                "chequer_plate",
                2.0,
                [0.75, 0.75, 0.75],
                1.0,
                0.6,
            ),
        ];
        for (paint, set, scale, tint, normal, blotches) in by_hand {
            let look = look(paint);
            assert_eq!(look.set, set, "{paint:?}");
            assert!(close(1.0 / look.metres, scale), "{paint:?}");
            assert_eq!(look.tint, tint, "{paint:?}");
            assert_eq!(look.normal, normal, "{paint:?}");
            assert_eq!(look.blotches, blotches, "{paint:?}");
            assert_eq!(look.smoothness, [0.0, 1.0], "{paint:?}");
            let d = desc(paint);
            assert!(close(d.uv_scale[0], scale), "{paint:?}");
            assert_eq!(d.normal_scale, normal);
            assert!(sources(paint)[2].remap.is_none());
        }
        // Black paint is about 0.03 of the light back (SceneAuthoring's note on its tints).
        let hull = desc(ShipPaint::Hull).base_color;
        assert!((hull.x - 0.031).abs() < 0.001, "{hull}");
        assert!(close(desc(ShipPaint::Deck).base_color.x, 1.0));
        // The ceiling's paint keeps under 0.35 smoothness: roughness 0.65..1 over its mask's.
        assert_eq!(look(ShipPaint::Ceiling).smoothness, [0.0, 0.35]);
        assert_eq!(
            sources(ShipPaint::Ceiling)[2].remap,
            Some([[0.0, 1.0], [0.65, 1.0], [0.0, 1.0]])
        );
    }

    /// `../sinking_ship_unity` beside this checkout (or a worktree of it), if it is there.
    fn unity_materials() -> Option<PathBuf> {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .map(|a| a.join("sinking_ship_unity/Assets/Art"))
            .find(|p| p.join("Materials").is_dir())
    }

    /// The text after `key` in a `.mat`.
    fn after<'a>(mat: &'a str, key: &str) -> &'a str {
        let at = mat.find(key).unwrap_or_else(|| panic!("no {key}"));
        &mat[at + key.len()..]
    }

    /// A number in a `.mat` running up to the first of `,}\n`.
    fn number(text: &str) -> f32 {
        let end = text.find([',', '}', '\n']).unwrap_or(text.len());
        text[..end].trim().parse().expect("a number")
    }

    fn float(mat: &str, name: &str) -> f32 {
        number(after(mat, &format!("- {name}: ")))
    }

    /// Every paint against its `.mat`, where the Unity repo is beside this one.
    #[test]
    fn every_look_matches_its_mat_file() {
        let Some(art) = unity_materials() else {
            eprintln!("no sinking_ship_unity beside this checkout: skipped");
            return;
        };
        // Each texture's guid to the set folder it is in.
        let mut sets = std::collections::HashMap::new();
        for folder in std::fs::read_dir(art.join("Textures")).unwrap().flatten() {
            let Ok(files) = std::fs::read_dir(folder.path()) else {
                continue;
            };
            for meta in files.flatten() {
                if meta.path().extension().is_some_and(|x| x == "meta") {
                    let text = std::fs::read_to_string(meta.path()).unwrap();
                    let guid = after(&text, "guid: ")
                        .lines()
                        .next()
                        .unwrap()
                        .trim()
                        .to_owned();
                    sets.insert(guid, folder.file_name().to_string_lossy().into_owned());
                }
            }
        }
        for paint in ShipPaint::ALL {
            let mat = std::fs::read_to_string(art.join(format!("Materials/{paint:?}.mat")))
                .unwrap_or_else(|_| panic!("{paint:?}.mat"));
            let look = look(paint);
            for map in ["_BaseColorMap", "_NormalMap", "_MaskMap"] {
                let entry = after(&mat, &format!("- {map}:"));
                let guid = after(entry, "guid: ");
                let guid = &guid[..guid.find(',').unwrap()];
                assert_eq!(
                    sets.get(guid).map(String::as_str),
                    Some(look.set),
                    "{paint:?} {map}"
                );
            }
            let base = after(&mat, "- _BaseColorMap:");
            let scale = after(base, "m_Scale: {x: ");
            assert!(close(number(scale), 1.0 / look.metres), "{paint:?}");
            assert!(
                close(number(after(scale, "y: ")), 1.0 / look.metres),
                "{paint:?}"
            );
            let offset = after(base, "m_Offset: {x: ");
            assert_eq!(number(offset), 0.0, "{paint:?}");
            assert_eq!(number(after(offset, "y: ")), 0.0, "{paint:?}");
            let colour = after(&mat, "- _BaseColor: {r: ");
            let tint = [
                number(colour),
                number(after(colour, "g: ")),
                number(after(colour, "b: ")),
            ];
            assert_eq!(tint, look.tint, "{paint:?}");
            assert_eq!(float(&mat, "_NormalScale"), look.normal, "{paint:?}");
            assert_eq!(
                [
                    float(&mat, "_SmoothnessRemapMin"),
                    float(&mat, "_SmoothnessRemapMax")
                ],
                look.smoothness,
                "{paint:?}"
            );
            for range in ["_AORemap", "_MetallicRemap"] {
                assert_eq!(
                    [
                        float(&mat, &format!("{range}Min")),
                        float(&mat, &format!("{range}Max"))
                    ],
                    [0.0, 1.0],
                    "{paint:?} {range}"
                );
            }
            assert!(
                mat.contains("- _MASKMAP"),
                "{paint:?}: its mask decides metal and gloss"
            );
            let detail = if mat.contains("- _DETAIL_MAP") {
                float(&mat, "_DetailAlbedoScale")
            } else {
                0.0
            };
            assert_eq!(detail, look.blotches, "{paint:?}");
        }
    }

    /// Reads (and the first time bakes, which takes a while) every paint's textures.
    #[test]
    #[ignore = "bakes the paints' textures into target/asset-cache"]
    fn the_paints_textures_bake_and_load() {
        let t = std::time::Instant::now();
        let textures = PaintTextures::load().expect("the paints' textures");
        println!("{} textures in {:?}", textures.count(), t.elapsed());
        // 13 sets of three, and the ceiling's ORM of its own.
        assert_eq!(textures.count(), 13 * 3 + 1);
        for t in &textures.textures {
            assert!(t.mip_count() > 1);
        }
    }
}
