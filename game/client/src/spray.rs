//! GashFx's grains as Shoal's sprites (ADR 0011).

use drawing::sprites::{Sprite as Grain, SpriteLook};
use glam::Vec3;
use shoal_render::{Renderer, Sprite, SpriteShape, TextureHandle, LAYER_INSIDE, LAYER_OPEN_AIR};
use std::collections::HashMap;
use std::sync::Arc;

pub struct Spray {
    /// In `LOOKS`' order.
    pictures: Vec<TextureHandle>,
    drop: TextureHandle,
}

/// Grains a job makes cards of.
const CARDS_PER_JOB: usize = 4096;

/// In the order `SpriteLook` tells them.
const LOOKS: [SpriteLook; 21] = [
    SpriteLook::Water,
    SpriteLook::Stream,
    SpriteLook::Rain,
    SpriteLook::Mist,
    SpriteLook::Churn,
    SpriteLook::Steam,
    SpriteLook::Soot,
    SpriteLook::Smoke,
    SpriteLook::Dust,
    SpriteLook::Splinter,
    SpriteLook::Grit,
    SpriteLook::Runnel,
    SpriteLook::Breath,
    SpriteLook::Spark,
    SpriteLook::Scuff,
    SpriteLook::PrintLeft,
    SpriteLook::PrintRight,
    SpriteLook::Splash,
    SpriteLook::Froth,
    SpriteLook::Glow,
    SpriteLook::Clot,
];

const SOLE_SIZE: usize = 64;

impl Spray {
    pub fn new(r: &mut Renderer) -> Result<Self, String> {
        let mut pictures = HashMap::new();
        for look in LOOKS {
            let path = look.texture();
            if pictures.contains_key(path) {
                continue;
            }
            let baked = match look {
                SpriteLook::Scuff => Some(scuffs(r)?),
                SpriteLook::Smoke => {
                    let size = drawing::plumes::PICTURE_SIZE as u32;
                    let billows = drawing::plumes::picture().concat();
                    Some(r.add_texture_rgba8(size, size, &billows, true))
                }
                SpriteLook::Splash => {
                    let size = drawing::splash_picture::PICTURE_SIZE as u32;
                    let torn = drawing::splash_picture::picture().concat();
                    Some(r.add_texture_rgba8(size, size, &torn, false))
                }
                SpriteLook::Froth => {
                    let size = drawing::froth_picture::PICTURE_SIZE as u32;
                    let lumps = drawing::froth_picture::picture().concat();
                    Some(r.add_texture_rgba8(size, size, &lumps, false))
                }
                SpriteLook::Glow => {
                    let size = drawing::sprites::GLOW_SIZE as u32;
                    let glow = drawing::sprites::glow_picture().concat();
                    Some(r.add_texture_rgba8(size, size, &glow, true))
                }
                SpriteLook::PrintLeft | SpriteLook::PrintRight => {
                    let sole = drawing::wet_bodies::sole(SOLE_SIZE, look == SpriteLook::PrintLeft);
                    let size = SOLE_SIZE as u32;
                    Some(r.add_texture_rgba8(size, size, &sole.concat(), true))
                }
                _ => None,
            };
            if let Some(picture) = baked {
                pictures.insert(path, picture);
                continue;
            }
            let img = image::open(crate::asset_path(path))
                .map_err(|e| format!("{path}: {e}"))?
                .to_rgba8();
            let handle = r.add_texture_rgba8(img.width(), img.height(), img.as_raw(), true);
            pictures.insert(path, handle);
        }
        let size = drawing::splash_picture::DROP_SIZE as u32;
        let drop = drawing::splash_picture::drop().concat();
        let drop = r.add_texture_rgba8(size, size, &drop, false);
        Ok(Spray {
            pictures: LOOKS.map(|look| pictures[look.texture()]).to_vec(),
            drop,
        })
    }

    /// `day`: the share they shine of the day behind them, whatever lights them.
    pub fn show(&self, r: &mut Renderer, grains: &[Grain], day: f32) {
        let pool = Arc::clone(r.job_pool());
        let cards = r.sprites_mut();
        cards.clear();
        pool.par_extend(cards, grains.len(), CARDS_PER_JOB, |range| {
            grains[range].iter().map(|g| {
                let picture = match beads(g) {
                    true => self.drop,
                    false => self.pictures[g.look as usize],
                };
                card(g, picture, day)
            })
        });
    }
}

/// The bracing scuffs' picture over the rules' brace arc: straight alpha, row 0 at its back.
fn scuffs(r: &mut Renderer) -> Result<TextureHandle, String> {
    use drawing::brawl_marks::{picture, PICTURE_SIZE};
    let rules = sim::match_rules::MatchRules::load(
        &bots::data_root(),
        sim::match_rules::MatchRules::DEFAULT_PATH,
    )
    .map_err(|e| format!("the brace's arc: {e}"))?;
    // The brace covers its arc either side of its facing (`brawl_marks::fitted`'s half arc).
    let brawl = rules.rules.ok_or("the brace's arc: no brawl rules")?;
    let half_arc = brawl.brace_arc_deg.to_radians();
    let pixels: Vec<u8> = picture(PICTURE_SIZE, half_arc).concat();
    let size = PICTURE_SIZE as u32;
    Ok(r.add_texture_rgba8(size, size, &pixels, true))
}

/// A drop inside her, near enough to see through; the sea's spray is white from afar.
fn beads(g: &Grain) -> bool {
    g.inside && matches!(g.look, SpriteLook::Water | SpriteLook::Stream)
}

pub fn card(g: &Grain, picture: TextureHandle, day: f32) -> Sprite {
    let shape = match (g.stretch, g.lying) {
        (Some(along), _) => SpriteShape::Stretched(along),
        (None, Some(normal)) => SpriteShape::Lying(normal),
        (None, None) => SpriteShape::Facing,
    };
    let tile = match (g.look.sheet(), g.frame) {
        (Some((across, down)), Some(frame)) => Sprite::sheet_tile(frame, across, down),
        _ => Sprite::WHOLE,
    };
    let own = g.colour.truncate();
    let covers = g.colour.w * g.fade;
    let shines = g.look == SpriteLook::Glow;
    Sprite {
        at: g.at,
        size: g.size,
        rotation: g.rotation,
        colour: if shines { Vec3::ZERO } else { own }.extend(covers),
        // A spark glows in its own colour, inside her too: it is its own light.
        glow: match g.look {
            SpriteLook::Spark => own * covers,
            SpriteLook::Glow => own,
            look => look.glow(g.inside) * day,
        },
        shape,
        texture: picture,
        tile,
        // No lamp lights a light.
        layers: match g.inside {
            _ if shines => 0,
            true => LAYER_INSIDE,
            // Thrown off her side: the lamps of her rooms would light it through her plates.
            false if g.look == SpriteLook::Clot => LAYER_OPEN_AIR,
            false => LAYER_OPEN_AIR | LAYER_INSIDE,
        },
        wet: beads(g) || g.look == SpriteLook::Splash,
        froth: g.look == SpriteLook::Froth,
    }
}

pub fn stir(s: &drawing::sea_stir::Stir) -> shoal_render::SeaStir {
    shoal_render::SeaStir {
        at: glam::Vec2::new(s.at.x, s.at.z),
        radius: s.radius,
        going: glam::Vec2::new(s.going.x, s.going.z),
        plunge: s.plunge,
        foam: s.foam,
    }
}

pub fn foam(p: &drawing::sprites::FoamPatch) -> shoal_render::FoamPatch {
    shoal_render::FoamPatch {
        middle: glam::Vec2::new(p.middle.x, p.middle.z),
        along: glam::Vec2::new(p.along.x, p.along.z),
        size: p.size,
        surface: p.surface,
        deep: p.deep,
    }
}

/// Every look in a row before the eye, to see the pass (`--shot … --spray`).
#[cfg(feature = "dev")]
pub fn sampler(camera: &shoal_render::Camera) -> Vec<Grain> {
    let ahead = camera.forward();
    let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    let middle = camera.position + ahead * 6.0;
    let mut grains = Vec::new();
    for (i, look) in LOOKS.into_iter().enumerate() {
        let x = (i as f32 - (LOOKS.len() as f32 - 1.0) / 2.0) * 0.9;
        for k in 0..3 {
            let at = middle + right * x + Vec3::Y * (k as f32 * 0.8 - 0.8);
            grains.push(Grain {
                at,
                size: 0.7,
                rotation: k as f32 * 0.7,
                colour: glam::Vec4::new(1.0, 1.0, 1.0, 0.9),
                fade: 1.0,
                look,
                stretch: (look == SpriteLook::Stream || look == SpriteLook::Rain)
                    .then_some(Vec3::new(0.1, 0.6, 0.0)),
                lying: (look == SpriteLook::Runnel).then_some(Vec3::Y),
                frame: look.sheet().map(|_| k * 5),
                inside: false,
            });
        }
    }
    grains
}

/// A patch of foam on the sea ahead of the eye, to see the ocean's lying foam (`--spray`).
#[cfg(feature = "dev")]
pub fn foam_sampler(camera: &shoal_render::Camera) -> shoal_render::FoamPatch {
    let ahead = camera.forward();
    let flat = glam::Vec2::new(ahead.x, ahead.z).normalize_or(glam::Vec2::X);
    let at = glam::Vec2::new(camera.position.x, camera.position.z) + flat * 60.0;
    shoal_render::FoamPatch {
        middle: at,
        along: flat,
        size: glam::Vec2::new(14.0, 40.0),
        surface: 1.0,
        deep: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grain(look: SpriteLook) -> Grain {
        Grain {
            at: Vec3::new(1.0, 2.0, 3.0),
            size: 0.5,
            rotation: 0.25,
            colour: glam::Vec4::new(1.0, 1.0, 1.0, 0.8),
            fade: 0.5,
            look,
            stretch: None,
            lying: None,
            frame: Some(5),
            inside: false,
        }
    }

    #[test]
    fn a_puff_shows_its_tile_and_fades() {
        let c = card(&grain(SpriteLook::Mist), TextureHandle::placeholder(7), 1.0);
        assert_eq!(c.tile, Sprite::sheet_tile(5, 4, 4));
        assert!((c.colour.w - 0.4).abs() < 1e-6);
        assert_eq!(c.shape, SpriteShape::Facing);
        assert_eq!(c.layers, LAYER_OPEN_AIR | LAYER_INSIDE);
        assert!(c.glow.x > 0.0);
        let by_night = |look| card(&grain(look), TextureHandle::placeholder(7), 0.0).glow;
        assert_eq!(by_night(SpriteLook::Mist), Vec3::ZERO);
        let clot = card(&grain(SpriteLook::Clot), TextureHandle::placeholder(7), 0.0);
        assert_eq!(clot.layers, LAYER_OPEN_AIR);
        assert!(
            by_night(SpriteLook::Spark).x > 0.0,
            "a spark is its own light"
        );
    }

    #[test]
    fn a_drop_inside_her_is_lit_by_her_lamps_alone_and_never_glows() {
        let mut g = grain(SpriteLook::Stream);
        g.inside = true;
        g.stretch = Some(Vec3::Y);
        let c = card(&g, TextureHandle::placeholder(0), 1.0);
        assert_eq!(c.tile, Sprite::WHOLE);
        assert_eq!(c.shape, SpriteShape::Stretched(Vec3::Y));
        assert_eq!(c.layers, LAYER_INSIDE);
        assert_eq!(c.glow, Vec3::ZERO);
    }

    #[test]
    fn every_look_has_its_picture() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for (i, look) in LOOKS.into_iter().enumerate() {
            assert_eq!(look as usize, i, "{look:?} finds another's picture");
            if look.texture().starts_with("baked:") {
                continue;
            }
            assert!(root.join(look.texture()).is_file(), "{:?}", look);
        }
    }

    #[test]
    fn the_scuffs_picture_is_baked_over_the_rules_brace_arc() {
        use drawing::brawl_marks::{picture, PICTURE_SIZE};
        let rules = sim::match_rules::MatchRules::load(
            &bots::data_root(),
            sim::match_rules::MatchRules::DEFAULT_PATH,
        )
        .expect("the rules");
        let arc = rules.rules.expect("brawl rules").brace_arc_deg;
        assert!(arc > 0.0);
        let pixels = picture(PICTURE_SIZE, arc.to_radians());
        assert_eq!(pixels.len(), PICTURE_SIZE * PICTURE_SIZE);
        assert_eq!(pixels[0][3], 0, "row 0 is its back: clear");
        assert!(pixels.iter().any(|p| p[3] > 100), "dust somewhere");
    }
}
