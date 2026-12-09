//! Material models for people (ADR 0039): how a material's light is worked out where the
//! standard metallic-roughness GGX draws skin as rubber, hair as a helmet and cloth as paint.
//! A material picks one ([`Shading`], `MaterialDesc::shading`); shading_models.wgsl lights it.
//! The models' shapes and strengths are the named constants at the top of that file; what
//! differs from one material to another (a cloth's sheen, an eye's iris) rides in its uniform.

use glam::Vec2;

/// How a material is lit (ADR 0039). Standard by default; the others cost only their own
/// pixels. On a see-through surface it is ignored.
///
/// - **Skin**: pre-integrated diffuse (Penner): the light wraps further round a curved or
///   thin part, red furthest, so the terminator is warm and soft; light through thin parts
///   (ears, fingers, the nose) from behind, red; two GGX lobes (rough 0.35 and 0.6) over an F0
///   of 0.028; and pores in its normal up close. Its mesh may carry how thin it is at each
///   corner in its tangent's w: 2 plus 0 (thick) to 1 (thin); a tangent's w under 1.5 is
///   read as thick. Its base colour is kept as it is (the skin's tone).
/// - **Hair**: two highlights along the strand (Kajiya–Kay, as Scheuermann shifted them): a
///   white one tilted toward the root and a broader one in the hair's colour toward the tip;
///   light wrapped through it; its edges dithered about its alpha cutoff. Its mesh carries the
///   strand's way, root to tip, in its tangent and, in its tangent's w, 2 plus how near the
///   root it is (1 at the root, 0 at the tip), the root darker; a tangent's w under 1.5 has the
///   strand run down the surface and no root.
/// - **Cloth**: [`Cloth`]: a sheen at grazing angles (Charlie, Estevez and Kulla's, as HDRP's
///   fabric), a wrapped diffuse and as much of the GGX gloss as the weave has.
/// - **Eye**: [`Eye`]: a wet cornea's sharp highlight and mirror over the eye, and a dark
///   limbal ring round each iris.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shading {
    #[default]
    Standard,
    Skin,
    Hair,
    Cloth(Cloth),
    Eye(Eye),
}

/// A weave's light (ADR 0039). Strengths 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloth {
    /// How much light its fibres send back at grazing angles (the sheen's colour's brightness).
    pub sheen: f32,
    /// The sheen's roughness (Charlie's): low a narrow rim, as silk's; high a broad haze, as
    /// wool's.
    pub sheen_roughness: f32,
    /// How far the sheen takes the cloth's own colour: 0 white, 1 its hue.
    pub sheen_tint: f32,
    /// How far light wraps round past the terminator (soft, as cloth's fibres scatter it).
    pub wrap: f32,
    /// How much of the GGX gloss (F0 0.04, the material's roughness) it keeps.
    pub specular: f32,
}

impl Cloth {
    /// Wool: coats, trousers, waistcoats, tweed. A broad, faint haze over it, no gloss.
    pub const WOOL: Cloth = Cloth {
        sheen: 0.55,
        sheen_roughness: 0.8,
        sheen_tint: 0.6,
        wrap: 0.3,
        specular: 0.0,
    };
    /// Cotton: shirts, blouses, braces' webbing, lisle stockings.
    pub const COTTON: Cloth = Cloth {
        sheen: 0.4,
        sheen_roughness: 0.6,
        sheen_tint: 0.35,
        wrap: 0.2,
        specular: 0.15,
    };
    /// Starched linen: a collar. Smoother, a little gloss from the starch.
    pub const LINEN: Cloth = Cloth {
        sheen: 0.25,
        sheen_roughness: 0.5,
        sheen_tint: 0.2,
        wrap: 0.15,
        specular: 0.5,
    };
    /// Silk: a tie, a ribbon, a hatband. A narrow bright rim in its own colour, glossy.
    pub const SILK: Cloth = Cloth {
        sheen: 0.8,
        sheen_roughness: 0.3,
        sheen_tint: 0.9,
        wrap: 0.1,
        specular: 1.0,
    };
    /// Felt: a hat, a bowler. Matted fibres, the broadest haze.
    pub const FELT: Cloth = Cloth {
        sheen: 0.45,
        sheen_roughness: 1.0,
        sheen_tint: 0.5,
        wrap: 0.3,
        specular: 0.0,
    };
}

/// An eye's (ADR 0039): where the irises are in its texture, for the limbal ring round them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// The middle of each iris drawn in its texture (uv, the material's own before its
    /// `uv_scale` and `uv_offset`; two for a texture with both eyes on it, the same twice for one).
    pub irises: [Vec2; 2],
    /// An iris's radius, in uv.
    pub iris_radius: f32,
    /// How dark the ring round the iris is: 0 none, 1 black at its middle.
    pub limbus: f32,
}

/// The kinds as shading_models.wgsl reads them (`SHADE_*`).
const STANDARD: f32 = 0.0;
const SKIN: f32 = 1.0;
const HAIR: f32 = 2.0;
const CLOTH: f32 = 3.0;
const EYE: f32 = 4.0;

impl Shading {
    /// As the material's uniform carries it (material.wgsl's `Material.shading` and
    /// `shading_more`): the kind first, then the model's own. Standard is zeros. Strengths are
    /// kept to 0..1, roughness to 0.02..1.
    pub(crate) fn packed(&self) -> [[f32; 4]; 2] {
        let unit = |x: f32| x.clamp(0.0, 1.0);
        match self {
            Shading::Standard => [[STANDARD, 0.0, 0.0, 0.0], [0.0; 4]],
            Shading::Skin => [[SKIN, 0.0, 0.0, 0.0], [0.0; 4]],
            Shading::Hair => [[HAIR, 0.0, 0.0, 0.0], [0.0; 4]],
            Shading::Cloth(c) => [
                [
                    CLOTH,
                    unit(c.sheen),
                    c.sheen_roughness.clamp(0.02, 1.0),
                    unit(c.sheen_tint),
                ],
                [unit(c.wrap), unit(c.specular), 0.0, 0.0],
            ],
            Shading::Eye(e) => [
                [EYE, e.irises[0].x, e.irises[0].y, e.irises[1].x],
                [e.irises[1].y, e.iris_radius.max(1e-4), unit(e.limbus), 0.0],
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each kind as shading_models.wgsl decodes it: its number where `SHADE_*` says, standard
    /// all zeros (so a material that picks none reads as before).
    #[test]
    fn each_model_is_packed_as_shading_models_wgsl_reads_it() {
        assert_eq!(Shading::default().packed(), [[0.0; 4]; 2]);
        let wgsl = include_str!("shaders/shading_models.wgsl");
        for (shading, name) in [
            (Shading::Skin, "SHADE_SKIN"),
            (Shading::Hair, "SHADE_HAIR"),
            (Shading::Cloth(Cloth::WOOL), "SHADE_CLOTH"),
            (
                Shading::Eye(Eye {
                    irises: [Vec2::ZERO; 2],
                    iris_radius: 0.1,
                    limbus: 0.5,
                }),
                "SHADE_EYE",
            ),
        ] {
            let kind = shading.packed()[0][0];
            assert!(
                wgsl.contains(&format!("const {name}: u32 = {}u;", kind as u32)),
                "{name}"
            );
        }
    }

    #[test]
    fn a_cloth_is_packed_kept_to_its_ranges() {
        let c = Cloth {
            sheen: 1.5,
            sheen_roughness: 0.0,
            sheen_tint: 0.5,
            wrap: -1.0,
            specular: 0.25,
        };
        assert_eq!(
            Shading::Cloth(c).packed(),
            [[3.0, 1.0, 0.02, 0.5], [0.0, 0.25, 0.0, 0.0]]
        );
    }

    #[test]
    fn an_eye_is_packed_with_both_irises() {
        let e = Eye {
            irises: [Vec2::new(0.7, 0.3), Vec2::new(0.29, 0.7)],
            iris_radius: 0.12,
            limbus: 2.0,
        };
        assert_eq!(
            Shading::Eye(e).packed(),
            [[4.0, 0.7, 0.3, 0.29], [0.7, 0.12, 1.0, 0.0]]
        );
    }

    /// Every preset weave within the ranges the shader is written for, silk the glossiest and
    /// the narrowest sheen, felt the broadest.
    #[test]
    fn the_weaves_differ_as_their_cloths_do() {
        let all = [
            Cloth::WOOL,
            Cloth::COTTON,
            Cloth::LINEN,
            Cloth::SILK,
            Cloth::FELT,
        ];
        for c in all {
            for x in [c.sheen, c.sheen_roughness, c.sheen_tint, c.wrap, c.specular] {
                assert!((0.0..=1.0).contains(&x), "{c:?}");
            }
            assert!(c.specular <= Cloth::SILK.specular);
            assert!(c.sheen_roughness >= Cloth::SILK.sheen_roughness);
            assert!(c.sheen_roughness <= Cloth::FELT.sheen_roughness);
        }
    }
}
