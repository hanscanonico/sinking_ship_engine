//! Her paints as Unity's `.mat`s drew them, plated (ADR 0026) and in livery (ADR 0038, 0066).

use drawing::livery::{ShipLivery, Srgb};
use drawing::ShipPaint;
use glam::{Vec3, Vec4};
use shoal_asset::bake::{self, BakeOptions, BakedTexture, ImageSource, TexRole};
use shoal_asset::AssetError;
use shoal_render::{MaterialDesc, MaterialHandle, Planking, Plating, Renderer, TextureHandle};
use std::path::PathBuf;

/// A paint's look, as its `.mat` has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintLook {
    /// A texture set under `assets/textures`.
    pub set: &'static str,
    /// A tile's width; `_BaseColorMap`'s `m_Scale` is one over it.
    pub metres: f32,
    /// `_BaseColor`, sRGB as Unity keeps it.
    pub tint: [f32; 3],
    /// `_NormalScale`.
    pub normal: f32,
    /// `_SmoothnessRemapMin`/`Max`; the AO and metallic ranges are 0..1 on every paint.
    pub smoothness: [f32; 2],
    /// `_DetailAlbedoScale` (not drawn: no detail maps yet).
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
const OAK: [f32; 3] = [0.62, 0.44, 0.27];
const WALNUT: [f32; 3] = [0.42, 0.29, 0.19];
/// `panels_inlaid`'s own wood.
const MAHOGANY: [f32; 3] = [0.46, 0.235, 0.15];
const ENAMEL: [f32; 3] = [1.0, 0.985, 0.94];
const OLD_ROSE: [f32; 3] = [0.56, 0.35, 0.34];
/// Four of `set_out::BAY` (tools/make_linings.py).
const PANELS: f32 = 3.2;
/// SceneAuthoring.HullBlotches.
const HULL_BLOTCHES: f32 = 0.2;
/// SceneAuthoring.CeilingGloss: the most smoothness her deckheads' paint takes.
const CEILING_GLOSS: f32 = 0.35;

/// Unity's `Materials/<Paint>.mat`, but for those the test's `OURS` names and her rooms' linings.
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
        ShipPaint::Pine => surface("matchboard", 1.8, [0.86, 0.7, 0.47], 1.0, 0.3),
        ShipPaint::WallTile => surface("wall_tile", 1.27, WHITE, 1.0, 0.1),
        ShipPaint::FloorTile => surface("floor_tile", 2.0, WHITE, 1.0, 0.3),
        ShipPaint::QuarryTile => surface("quarry_tile", 2.08, WHITE, 1.0, 0.4),
        ShipPaint::Carpet => surface("axminster", 1.6, WHITE, 0.6, 0.15),
        ShipPaint::EngineWall => surface("painted_plate", 2.5, [0.47, 0.53, 0.45], 0.9, 0.4),
        ShipPaint::HoldLining => surface("hold_planks", 1.8, [1.0, 0.94, 0.85], 1.0, 0.6),
        ShipPaint::Joinery => PaintLook {
            smoothness: [0.3, 0.8],
            ..surface("joinery", 1.2, [0.6, 0.6, 0.56], 0.6, 0.0)
        },
        ShipPaint::Gilt => PaintLook {
            smoothness: [0.6, 0.9],
            ..surface("painted_iron", 1.0, [0.8, 0.6, 0.22], 0.5, 0.0)
        },
        ShipPaint::Mast => surface("painted_iron", 1.0, [0.6, 0.42, 0.25], 0.6, 0.0),
        ShipPaint::OakPanels => surface("panels_oak", PANELS, OAK, 1.0, 0.0),
        ShipPaint::WhitePanels => surface("panels_white", PANELS, ENAMEL, 1.0, 0.0),
        ShipPaint::WalnutPanels => surface("panels_oak", PANELS, WALNUT, 1.0, 0.0),
        ShipPaint::InlaidPanels => surface("panels_inlaid", PANELS, WHITE, 1.0, 0.0),
        ShipPaint::Oak => surface("oak", 1.2, OAK, 1.0, 0.0),
        ShipPaint::Mahogany => surface("oak", 1.2, MAHOGANY, 1.0, 0.0),
        ShipPaint::HallLino => surface("lino_hall", 2.4, WHITE, 0.6, 0.0),
        ShipPaint::SmokingLino => surface("lino_smoking", 0.96, WHITE, 0.6, 0.0),
        ShipPaint::SecondLino => surface("lino_second", 0.72, WHITE, 0.6, 0.0),
        ShipPaint::SaloonLino => surface("lino_saloon", 0.9, WHITE, 0.6, 0.0),
        ShipPaint::LoungeCarpet => surface("carpet_lounge", 1.28, WHITE, 0.6, 0.0),
        ShipPaint::ReceptionCarpet => surface("carpet_reception", 0.96, WHITE, 0.6, 0.0),
        ShipPaint::PlainCarpet => surface("carpet", 1.6, OLD_ROSE, 0.6, 0.0),
        ShipPaint::PanelledPlaster => surface("plaster_panels", 3.2, ENAMEL, 1.0, 0.0),
        ShipPaint::Strapwork => surface("plaster_straps", 3.2, ENAMEL, 1.0, 0.0),
        ShipPaint::Plaster => surface("plaster_plain", 1.6, ENAMEL, 1.0, 0.0),
        ShipPaint::Chequers => surface("chequers", 0.8, WHITE, 0.6, 0.0),
        ShipPaint::Timbered => surface("timbered", PANELS, WHITE, 1.0, 0.0),
        ShipPaint::GymLino => surface("lino_gym", 0.9, WHITE, 0.6, 0.0),
    }
}

/// `painted_plate`'s strap (seam) rows as shares of its picture, off its normal map.
pub const STRAP_ROW: f32 = 0.212;
pub const STRAP_HALF: f32 = 0.0183;

/// Riveted plate over one of her paints (ADR 0026): Shoal's, not Unity's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateLook {
    /// Metres, two strakes: 2.5 m as Unity's; 3.6 m on her shell (a Titanic's plates 1.8 m by 9 m).
    pub tile: f32,
    /// Butt to butt.
    pub length: f32,
    /// Frame (or a house's stiffener) spacing, riveted through the plate.
    pub frame: f32,
    pub relief: f32,
    pub weather: f32,
    /// sRGB: soot and rust on white, dust and rust on black.
    pub grime: [f32; 3],
    /// Reach of the scum band either side of her boot line (her shell's paints only).
    pub tide: f32,
}

/// A well-kept ship on her maiden voyage: the weathering is faint, the plate's shape is not.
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

pub fn tile(paint: ShipPaint) -> f32 {
    plate_look(paint).map_or(look(paint).metres, |p| p.tile)
}

/// A seam at each strap, rivets half way to its edge, heads 0.3 of its half-width; metres.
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

/// Its picture's fifteen planks to a tile (`look`), weathered as an open deck is.
pub fn planking(paint: ShipPaint) -> Option<Planking> {
    (paint == ShipPaint::Deck).then(|| Planking {
        wide: look(paint).metres / 15.0,
        long: 5.6,
        varied: 0.7,
        weather: 0.6,
        silver: Vec3::from([0.6, 0.57, 0.52].map(linear)),
    })
}

/// Unity's `Mathf.GammaToLinearSpace`.
pub fn linear(srgb: f32) -> f32 {
    if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

/// The v scale is negative: Shoal reads pictures down from their head where Unity's `v` ran up.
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
        planking: planking(paint),
        ..MaterialDesc::default()
    }
}

pub fn textures_dir() -> PathBuf {
    crate::asset_path("textures")
}

/// Whichever picture format the map was kept in.
fn map_of(set: &str, map: &str) -> PathBuf {
    let dir = textures_dir().join(set);
    ["jpg", "png"]
        .iter()
        .map(|x| dir.join(format!("{map}.{x}")))
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join(format!("{map}.png")))
}

/// The smoothness range baked into the ORM: roughness `g` becomes `(1 - max) + (max - min) g`.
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

/// Each distinct picture once.
pub struct PaintTextures {
    textures: Vec<BakedTexture>,
    /// Each paint's base colour, normal and ORM, as indices into `textures`.
    of: Vec<[usize; 3]>,
}

impl PaintTextures {
    /// Baking first whatever is missing or stale (ADR 0003). On any thread.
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

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.textures.len()
    }
}

/// Kept from ship to ship.
pub struct Uploaded {
    handles: Vec<TextureHandle>,
    of: Vec<[usize; 3]>,
}

/// On the render thread.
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

/// In `ShipPaint`'s order. On the render thread.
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

/// Weathering by `Scheme::age`: a new liner (0.25) a little under Unity's, a trawler (1.7) twice.
pub const WEATHER_NEW: f32 = 0.6;
pub const WEATHER_PER_AGE: f32 = 0.6;

pub const RUST: Srgb = [0.54, 0.31, 0.17];

/// Her type's tint over Unity's, her plate weathered as she is worn, her shell in livery.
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
        let glow = crate::her_lights::photometry::port_glow();
        d.extension = Some(crate::livery::block(livery, linear3(RUST), glow));
    }
    d
}

fn linear3(srgb: Srgb) -> Vec3 {
    Vec3::from(srgb.map(linear))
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

    #[test]
    fn the_looks_are_the_unity_materials() {
        // Off the `.mat`s by hand: set, m_Scale, _BaseColor, _NormalScale, _DetailAlbedoScale.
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
                "axminster",
                0.625,
                [1.0, 1.0, 1.0],
                0.6,
                0.15,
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
        assert_eq!(look(ShipPaint::Ceiling).smoothness, [0.0, 0.35]);
        assert_eq!(
            sources(ShipPaint::Ceiling)[2].remap,
            Some([[0.0, 1.0], [0.65, 1.0], [0.0, 1.0]])
        );
    }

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
            assert!((0.012..=0.025).contains(&p.rivet), "{paint:?}: {}", p.rivet);
            assert!(p.rows + p.rivet < STRAP_HALF * plate.tile, "{paint:?}");
            // A seam on a strap's middle, `v` running up as the picture's rows run down.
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

    /// Each row's mean green over the middle, every fourth pixel, from the head.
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

    /// A strap's top edge leans up the picture, its foot down.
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

    /// White marine paint returns about 3/4 of the light (0.81 measured), a semi-gloss enamel.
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

    /// `../sinking_ship_unity` beside this checkout (or a worktree of it).
    fn unity_materials() -> Option<PathBuf> {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .map(|a| a.join("sinking_ship_unity/Assets/Art"))
            .find(|p| p.join("Materials").is_dir())
    }

    fn after<'a>(mat: &'a str, key: &str) -> &'a str {
        let at = mat.find(key).unwrap_or_else(|| panic!("no {key}"));
        &mat[at + key.len()..]
    }

    fn number(text: &str) -> f32 {
        let end = text.find([',', '}', '\n']).unwrap_or(text.len());
        text[..end].trim().parse().expect("a number")
    }

    fn float(mat: &str, name: &str) -> f32 {
        number(after(mat, &format!("- {name}: ")))
    }

    #[test]
    fn every_look_matches_its_mat_file() {
        let Some(art) = unity_materials() else {
            eprintln!("no sinking_ship_unity beside this checkout: skipped");
            return;
        };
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
        // Our own: her carpet (ADR 0173), her balustrades' (ADR 0203) and a liner's masts (ADR 0385).
        const OURS: [ShipPaint; 4] = [
            ShipPaint::Carpet,
            ShipPaint::Joinery,
            ShipPaint::Gilt,
            ShipPaint::Mast,
        ];
        // And from the oak panels on, her rooms' linings (ADR 0402).
        let hers = ShipPaint::ALL
            .into_iter()
            .take_while(|&paint| paint != ShipPaint::OakPanels);
        for paint in hers.filter(|p| !OURS.contains(p)) {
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
        let l = hull.extension.expect("her shell's livery");
        assert_eq!(l[11][3], 0.0, "her name is cut letters (ADR 0385)");
        assert!(
            l[16..].iter().filter(|r| r[2] != 0.0).count() >= 3,
            "her runs"
        );
        assert_eq!(crate::livery::lit(&l), 0.0);
        assert!(l[5][..3].iter().any(|&g| g > 1.0), "her ports' glow");
        assert!(
            dressed(ShipPaint::House, desc(ShipPaint::House), Some(&titanic))
                .extension
                .is_none()
        );
        assert_eq!(hull.base_color, desc(ShipPaint::Hull).base_color);
        let steamer = ship("steamer");
        let hers = dressed(ShipPaint::Hull, desc(ShipPaint::Hull), Some(&steamer));
        let name = drawing::livery::scheme("steamer").bow;
        let l = hers.extension.expect("her shell's livery");
        assert_eq!(l[11][3], name.len() as f32, "her bow's name's count");
        assert!(l[0][1] > l[0][0] || l[0][3] > l[0][2] || l[1][1] > l[1][0]);
        let funnel = dressed(ShipPaint::Funnel, desc(ShipPaint::Funnel), Some(&steamer));
        assert!(funnel.base_color.x > 4.0 * funnel.base_color.y);
        let weather = |name: &str| {
            dressed(ShipPaint::Hull, desc(ShipPaint::Hull), Some(&ship(name)))
                .plating
                .unwrap()
                .weather
        };
        assert!(weather("titanic") < desc(ShipPaint::Hull).plating.unwrap().weather);
        assert!(weather("trawler") > 1.5 * weather("titanic"));
        let plain = dressed(ShipPaint::Hull, desc(ShipPaint::Hull), None);
        assert!(plain.extension.is_none());
        assert_eq!(plain.plating, desc(ShipPaint::Hull).plating);
    }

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
