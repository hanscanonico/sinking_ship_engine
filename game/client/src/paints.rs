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
//! Over her plated paints (shell, bottom, houses, funnels) Shoal lays riveted plate and its
//! weathering ([`plate_look`], `shoal_render::Plating`, ADR 0026): rivets along the set's straps,
//! which are her seams, butts and frames, each plate its own, grime streaked down from the
//! seams, a scum band at her boot line. Her shell's tile is laid wider than Unity's for it.
//!
//! Each ship wears her own livery over them (`drawing::livery`, ADR 0038): her type's tints
//! where they differ from Unity's, her plate weathered as she is worn (`dressed`), and on her
//! shell's two paints Shoal's `Livery`: her bands, ports, name, draft marks and rust.
//!
//! [`PaintTextures::load`] reads (baking first whatever is missing, ADR 0003) the textures on
//! any thread; [`upload`] uploads them once; [`ship_materials`] makes a material to each paint
//! for the ship dressed.

use drawing::livery::{ShipLivery, Srgb};
use drawing::ShipPaint;
use glam::{Vec3, Vec4};
use shoal_asset::bake::{self, BakeOptions, BakedTexture, ImageSource, TexRole};
use shoal_asset::AssetError;
use shoal_render::{
    Band, DraftMarks, Letters, Livery, MaterialDesc, MaterialHandle, Plating, PortRow, Renderer,
    TextureHandle, PORT_ROWS, UP_TO_THE_SKY,
};
use sim::sinking::ship_power::Power;
use std::path::PathBuf;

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

/// Where `painted_plate`'s straps (her seams) lie in its picture, as shares of it: the middle of
/// one so far down from its head, the other half a picture under it; and half a strap's width.
/// Read off its normal map (`the_straps_are_where_the_picture_has_them`).
pub const STRAP_ROW: f32 = 0.212;
pub const STRAP_HALF: f32 = 0.0183;

/// Riveted plate over one of her paints (ADR 0026): Shoal's, not Unity's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateLook {
    /// How many metres a tile of `painted_plate` is laid: two strakes, its straps her seams.
    /// Unity's 2.5 m (1.25 m strakes) on her houses and funnels, whose plate was light; her
    /// shell's strakes were broader (a Titanic's plates 1.8 m by 9 m), so 3.6 m there.
    pub tile: f32,
    /// A plate's length along its strake, from butt to butt.
    pub length: f32,
    /// How far apart her frames (or a house's stiffeners) are, riveted through the plate.
    pub frame: f32,
    /// How strongly the plate is shaped: rivets, dishing, each plate's lean.
    pub relief: f32,
    /// How weathered: blotches, streaks, grime in the crevices, worn edges.
    pub weather: f32,
    /// The grime's colour, sRGB: soot and rust on white, dust and rust on black.
    pub grime: [f32; 3],
    /// How far either side of her boot line its scum band reaches (her shell's paints only).
    pub tide: f32,
}

/// Her plated paints' plate (ADR 0026); `None` for the rest. A well-kept ship on her maiden
/// voyage: clean, but not new-white — the weathering is faint, the plate's shape is not.
pub fn plate_look(paint: ShipPaint) -> Option<PlateLook> {
    let plate = |tile, length, frame, weather, grime, tide| PlateLook {
        tile,
        length,
        frame,
        relief: 1.0,
        weather,
        grime,
        tide,
    };
    match paint {
        ShipPaint::Hull => Some(plate(3.6, 7.5, 0.9, 0.8, [0.29, 0.25, 0.22], 0.6)),
        ShipPaint::HullBottom => Some(plate(3.6, 7.5, 0.9, 0.6, [0.2, 0.17, 0.13], 0.5)),
        ShipPaint::House => Some(plate(2.5, 4.5, 0.76, 0.6, [0.48, 0.44, 0.37], 0.0)),
        ShipPaint::Funnel => Some(plate(2.5, 3.0, 0.0, 0.5, [0.25, 0.235, 0.22], 0.0)),
        _ => None,
    }
}

/// How many metres a tile of a paint's set is laid: its `.mat`'s, or its plate's.
pub fn tile(paint: ShipPaint) -> f32 {
    plate_look(paint).map_or(look(paint).metres, |p| p.tile)
}

/// A paint's plate as Shoal draws it, in metres on her faces: a seam at each strap of the
/// set's picture (whose rows run down as her `v` runs up, `desc`), a row of rivets half way
/// from a strap's middle to its edge, heads of 0.3 of its half-width.
pub fn plating(paint: ShipPaint) -> Option<Plating> {
    plate_look(paint).map(|p| Plating {
        strake: 0.5 * p.tile,
        seam: (0.5 - STRAP_ROW) * p.tile,
        rows: 0.5 * STRAP_HALF * p.tile,
        rivet: 0.3 * STRAP_HALF * p.tile,
        length: p.length,
        frame: p.frame,
        relief: p.relief,
        weather: p.weather,
        grime: Vec3::from(p.grime.map(linear)),
        tide: p.tide,
    })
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
/// strength, the set tiled `metres` wide (or its plate's [`tile`]) and its plate. The tiling runs down the picture as her `v` runs
/// up (a scale of −1/metres): `MeshBuilder` lays a wall's `v` upward as Unity did, where a
/// picture's rows run up from its foot, but Shoal reads them down from its head. So a plank
/// stands as it stood in Unity, and the normal map's green (OpenGL's, up the picture) leans the
/// way her bitangent (+v) runs.
pub fn desc(paint: ShipPaint) -> MaterialDesc {
    let look = look(paint);
    let [r, g, b] = look.tint.map(linear);
    let tile = 1.0 / tile(paint);
    MaterialDesc {
        base_color: Vec4::new(r, g, b, 1.0),
        metallic: 1.0,
        roughness: 1.0,
        normal_scale: look.normal,
        occlusion_strength: 1.0,
        uv_scale: [tile, -tile],
        uv_offset: [0.0, 0.0],
        plating: plating(paint),
        ..MaterialDesc::default()
    }
}

/// `assets/textures` ([`crate::asset_path`]).
pub fn textures_dir() -> PathBuf {
    crate::asset_path("textures")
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

/// The paints' textures on the GPU, each once: kept from ship to ship.
pub struct Uploaded {
    handles: Vec<TextureHandle>,
    of: Vec<[usize; 3]>,
}

/// The paints' textures uploaded, each once. On the render thread.
pub fn upload(r: &mut Renderer, textures: &PaintTextures) -> Uploaded {
    Uploaded {
        handles: textures
            .textures
            .iter()
            .map(|t| bake::upload_texture(t, r))
            .collect(),
        of: textures.of.clone(),
    }
}

/// The paints' textures uploaded, each once, and a material made to each paint, in
/// `ShipPaint`'s order, no livery over them. On the render thread.
#[cfg_attr(not(test), allow(dead_code))]
pub fn materials(r: &mut Renderer, textures: &PaintTextures) -> Vec<MaterialHandle> {
    let uploaded = upload(r, textures);
    ship_materials(r, &uploaded, None)
}

/// A material made to each paint for a ship, in `ShipPaint`'s order: her livery over them
/// where she has one (`dressed`). On the render thread.
pub fn ship_materials(
    r: &mut Renderer,
    uploaded: &Uploaded,
    livery: Option<&ShipLivery>,
) -> Vec<MaterialHandle> {
    ShipPaint::ALL
        .iter()
        .zip(&uploaded.of)
        .map(|(&paint, &[base, normal, orm])| {
            r.add_material(&MaterialDesc {
                base_color_tex: Some(uploaded.handles[base]),
                normal_tex: Some(uploaded.handles[normal]),
                orm_tex: Some(uploaded.handles[orm]),
                ..dressed(paint, desc(paint), livery)
            })
        })
        .collect()
}

/// How her plate's weathering grows with her age (`Scheme::age`): so much at none, and so
/// much more for each unit of it. A liner new from her builders (0.25) a little under Unity's,
/// a working ship (1) half as much again, the trawler (1.7) nearly twice.
pub const WEATHER_NEW: f32 = 0.6;
pub const WEATHER_PER_AGE: f32 = 0.6;

/// Rust's colour on her paint, sRGB.
pub const RUST: Srgb = [0.54, 0.31, 0.17];

/// A lit room's light through a port of her shell, seen from outside: as her lit panes'
/// (`lit_panes`), in nits, once the day has gone.
pub fn port_glow() -> Vec3 {
    shoal_render::kelvin(drawing::ship_lamps::KELVIN)
        * drawing::lit_panes::LINING
        * drawing::lit_panes::NITS
}

/// A paint's material as her livery has it: her type's tint over Unity's, her plate weathered
/// as she is worn, and on her shell's paints (her topsides and bottom) Shoal's `Livery`.
pub fn dressed(paint: ShipPaint, mut d: MaterialDesc, livery: Option<&ShipLivery>) -> MaterialDesc {
    let Some(livery) = livery else {
        return d;
    };
    let scheme = &livery.scheme;
    let tint = match paint {
        ShipPaint::Hull => scheme.hull,
        ShipPaint::HullBottom => scheme.bottom,
        ShipPaint::House => scheme.house,
        ShipPaint::Funnel => scheme.funnel,
        ShipPaint::FunnelTop => scheme.funnel_top,
        _ => None,
    };
    if let Some(tint) = tint {
        let [r, g, b] = tint.map(linear);
        d.base_color = Vec4::new(r, g, b, 1.0);
    }
    if let Some(plating) = d.plating.as_mut() {
        plating.weather *= WEATHER_NEW + WEATHER_PER_AGE * scheme.age;
    }
    if matches!(paint, ShipPaint::Hull | ShipPaint::HullBottom) {
        d.livery = Some(shoal_livery(livery));
    }
    d
}

fn linear3(srgb: Srgb) -> Vec3 {
    Vec3::from(srgb.map(linear))
}

/// Her livery as Shoal lays it over her shell's paint: her last three bands (her sheer line
/// over the rest), her first PORT_ROWS runs of ports, her lettering and draft marks, unlit.
pub fn shoal_livery(livery: &ShipLivery) -> Livery {
    let mut bands = [Band::NONE; 3];
    let from = livery.bands.len().saturating_sub(3);
    for (slot, band) in bands.iter_mut().zip(&livery.bands[from..]) {
        *slot = Band {
            from: band.from,
            to: band.to.min(UP_TO_THE_SKY),
            colour: linear3(band.colour),
        };
    }
    // Her starboard side's faces have a positive hand (her `u` runs forward along them, her
    // `v` up, her plating seen from outside), her port side's a negative.
    let row = |r: &drawing::livery::Row| PortRow {
        v: r.v,
        from: r.from,
        to: r.to,
        pitch: r.pitch,
        near: r.near,
        hand: r.side as f32,
    };
    let mut ports = [PortRow::NONE; PORT_ROWS];
    for (slot, r) in ports.iter_mut().zip(&livery.ports) {
        *slot = row(r);
    }
    let letters = |l: &Option<drawing::livery::Lettered>| {
        l.as_ref().map_or(Letters::NONE, |l| {
            Letters::new(&l.words, l.at, l.foot, l.height)
        })
    };
    Livery {
        bands,
        age: livery.scheme.age,
        rust: linear3(RUST),
        ports,
        port_radius: livery.port_radius,
        port_rim: livery.port_rim,
        glow: port_glow(),
        lit: 0.0,
        hawse: livery.hawse.unwrap_or([0.0; 3]),
        scuppers: livery.scuppers.as_ref().map_or(PortRow::NONE, row),
        bow: letters(&livery.bow),
        stern: letters(&livery.stern),
        port_of: letters(&livery.port_of),
        lettering: linear3(livery.scheme.lettering),
        draft: livery.draft.map(|d| DraftMarks {
            fore: d.fore,
            aft: d.aft,
            keel: d.keel,
            top: d.top,
            colour: linear3(drawing::livery::DRAFT_WHITE),
        }),
    }
}

/// How much of a lit room's light shows through her ports from outside: as her lit panes
/// glow (`lit_panes::glow`, none by day), on the share of her cells her lamps light (`lit`,
/// the pose's: dimmed on her emergency power; all of them where it is empty).
pub fn ports_lit(sun_degrees: f32, lit: &[u8]) -> f32 {
    let day = drawing::window_daylight::nits(sun_degrees);
    let dark = drawing::lit_panes::glow(day) / drawing::lit_panes::NITS;
    let share = if lit.is_empty() {
        1.0
    } else {
        let emergency = drawing::ship_lamps::EMERGENCY_LUMENS / drawing::ship_lamps::LUMENS;
        lit.iter()
            .map(|&power| match Power::from_i32(power as i32) {
                Some(Power::Main) => 1.0,
                Some(Power::Emergency) => emergency,
                _ => 0.0,
            })
            .sum::<f32>()
            / lit.len() as f32
    };
    dark * share
}

/// A change of `ports_lit` too small to write her shell's materials again for.
pub const PORTS_SETTLED: f32 = 0.01;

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
            assert!(close(d.uv_scale[0], 1.0 / tile(paint)), "{paint:?}");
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

    /// Her unplated paints are tiled as Unity's; her plated ones carry their plate, its seams
    /// at the straps of `painted_plate`, its strakes and plates of a riveted ship's sizes.
    #[test]
    fn her_plated_paints_carry_their_plate() {
        for paint in ShipPaint::ALL {
            let d = desc(paint);
            let Some(plate) = plate_look(paint) else {
                assert!(d.plating.is_none(), "{paint:?}");
                assert!(close(d.uv_scale[0], 1.0 / look(paint).metres), "{paint:?}");
                continue;
            };
            assert_eq!(look(paint).set, "painted_plate", "{paint:?}");
            let p = d.plating.expect("its plating");
            assert!(close(d.uv_scale[0], 1.0 / plate.tile), "{paint:?}");
            assert!((1.2..=2.0).contains(&p.strake), "{paint:?}: {}", p.strake);
            assert!((2.5..=9.5).contains(&p.length), "{paint:?}");
            assert!(
                p.frame == 0.0 || (0.6..=1.0).contains(&p.frame),
                "{paint:?}"
            );
            // A head of 12 to 25 mm radius, its row inside its strap.
            assert!((0.012..=0.025).contains(&p.rivet), "{paint:?}: {}", p.rivet);
            assert!(p.rows + p.rivet < STRAP_HALF * plate.tile, "{paint:?}");
            // A seam where a strap's middle is drawn: a picture row of STRAP_ROW or half a
            // picture on, `v` running up as the picture's rows run down.
            for k in [-2.0f32, 0.0, 3.0] {
                let v = p.seam + k * p.strake;
                let row = (-v * d.uv_scale[0]).rem_euclid(1.0);
                let off = (row - STRAP_ROW).rem_euclid(0.5);
                assert!(off.min(0.5 - off) < 1e-4, "{paint:?}: {row}");
            }
            assert!(p.grime.cmple(Vec3::ONE).all() && p.grime.cmpge(Vec3::ZERO).all());
        }
        // Only her shell's paints have a boot line to lay a scum band along.
        for paint in [ShipPaint::Hull, ShipPaint::HullBottom] {
            assert!(desc(paint).plating.unwrap().tide > 0.0);
        }
        assert_eq!(desc(ShipPaint::House).plating.unwrap().tide, 0.0);
    }

    /// The rows of a normal map, from its head: how far each leans up the picture (its green
    /// over the middle, the mean of every fourth pixel along it).
    fn rows_leaning(path: &std::path::Path) -> Vec<f32> {
        let picture = image::open(path).expect("the picture").to_rgb8();
        let (w, h) = picture.dimensions();
        (0..h)
            .map(|y| {
                let sum: f32 = (0..w)
                    .step_by(4)
                    .map(|x| picture.get_pixel(x, y)[1] as f32 - 128.0)
                    .sum();
                sum / w.div_ceil(4) as f32
            })
            .collect()
    }

    /// Each strap of `painted_plate` stands out of it: its top edge leans up the picture, its
    /// foot down; its middle and half-width are STRAP_ROW and STRAP_HALF.
    #[test]
    fn the_straps_are_where_the_picture_has_them() {
        let lean = rows_leaning(&map_of("painted_plate", "normal"));
        let h = lean.len();
        for half in 0..2 {
            let rows = half * h / 2..(half + 1) * h / 2;
            let top = rows
                .clone()
                .max_by(|&a, &b| lean[a].total_cmp(&lean[b]))
                .unwrap();
            let foot = rows.min_by(|&a, &b| lean[a].total_cmp(&lean[b])).unwrap();
            assert!(
                lean[top] > 15.0 && lean[foot] < -15.0,
                "a strap in half {half}"
            );
            let middle = (top + foot) as f32 * 0.5 / h as f32;
            let width = (foot as f32 - top as f32) / h as f32;
            assert!(
                (middle - (STRAP_ROW + 0.5 * half as f32)).abs() < 0.003,
                "half {half}: {middle}"
            );
            assert!(
                (width * 0.5 - STRAP_HALF).abs() < 0.003,
                "half {half}: {width}"
            );
        }
    }

    /// White marine paint sends back about three-quarters of the light and is no mirror: her
    /// white's picture under its tint averages so (0.81 when measured), its gloss a semi-gloss
    /// enamel's (roughness about 0.28).
    #[test]
    fn her_white_is_a_paints_white() {
        let d = desc(ShipPaint::House);
        let picture = image::open(map_of("painted_plate", "base_color"))
            .expect("the picture")
            .thumbnail_exact(256, 256)
            .to_rgb8();
        let mut sum = Vec3::ZERO;
        for p in picture.pixels() {
            sum += Vec3::from(p.0.map(|c| linear(c as f32 / 255.0)));
        }
        let albedo = sum / picture.pixels().len() as f32 * d.base_color.truncate();
        let luminance = albedo.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        assert!((0.72..=0.86).contains(&luminance), "{albedo} {luminance}");
        let orm = image::open(map_of("painted_plate", "orm"))
            .expect("the picture")
            .thumbnail_exact(256, 256)
            .to_rgb8();
        let rough =
            orm.pixels().map(|p| p.0[1] as f32 / 255.0).sum::<f32>() / orm.pixels().len() as f32;
        assert!((0.2..=0.45).contains(&rough), "{rough}");
    }

    /// `../sinking_ship_unity` beside this checkout (or a worktree of it), if it is there.
    fn unity_materials() -> Option<PathBuf> {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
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

    /// Each type wears her own: the Titanic's shell carries her livery (her gold line, her
    /// name), the steamer's funnel is red, the trawler's plate more weathered than the liner's,
    /// and a paint off her shell takes no livery.
    #[test]
    fn each_ship_is_dressed_in_her_livery() {
        let ship = |name: &str| {
            let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
            let mut layout = sim::data::ship_loaders::ShipLoaders::read_ship_layout(
                &sim::data::data_files::DataFiles::new(root)
                    .file(&format!("ships/{name}.json"))
                    .unwrap(),
                name,
                None,
            )
            .unwrap();
            layout.resource_name = name.to_owned();
            ShipLivery::of(&layout)
        };
        let titanic = ship("titanic");
        let hull = dressed(ShipPaint::Hull, desc(ShipPaint::Hull), Some(&titanic));
        let l = hull.livery.expect("her shell's livery");
        assert_eq!(l.bow.count, "TITANIC".len());
        assert!(l.bands.iter().any(|b| b.to > b.from));
        assert!(l.ports.iter().filter(|r| r.pitch != 0.0).count() >= 3);
        assert_eq!(l.lit, 0.0);
        assert!(l.glow.max_element() > 1.0);
        assert!(
            dressed(ShipPaint::House, desc(ShipPaint::House), Some(&titanic))
                .livery
                .is_none()
        );
        // Her black kept, the steamer's funnel red.
        assert_eq!(hull.base_color, desc(ShipPaint::Hull).base_color);
        let steamer = ship("steamer");
        let funnel = dressed(ShipPaint::Funnel, desc(ShipPaint::Funnel), Some(&steamer));
        assert!(funnel.base_color.x > 4.0 * funnel.base_color.y);
        // Worn as she is.
        let weather = |name: &str| {
            dressed(ShipPaint::Hull, desc(ShipPaint::Hull), Some(&ship(name)))
                .plating
                .unwrap()
                .weather
        };
        assert!(weather("titanic") < desc(ShipPaint::Hull).plating.unwrap().weather);
        assert!(weather("trawler") > 1.5 * weather("titanic"));
        // No livery, Unity's paint.
        let plain = dressed(ShipPaint::Hull, desc(ShipPaint::Hull), None);
        assert!(plain.livery.is_none());
        assert_eq!(plain.plating, desc(ShipPaint::Hull).plating);
    }

    /// Her ports glow only once the day goes, on as many of her cells as her lamps light.
    #[test]
    fn her_ports_glow_at_night_as_her_lamps_are_lit() {
        assert_eq!(ports_lit(40.0, &[]), 0.0);
        let night = ports_lit(-20.0, &[]);
        assert!((night - 1.0).abs() < 1e-6, "{night}");
        assert!((ports_lit(-20.0, &[2, 0]) - 0.5).abs() < 1e-6);
        let emergency = ports_lit(-20.0, &[1]);
        assert!(emergency > 0.0 && emergency < 0.5);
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
