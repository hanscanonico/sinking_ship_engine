//! Material models for people (ADR 0039): GGX alone draws skin as rubber, hair as a helmet.

use glam::Vec2;

/// The non-standard models cost only their own pixels; ignored on see-through surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shading {
    #[default]
    Standard,
    /// Tangent w: 2 plus thinness, 0 thick to 1 thin; under 1.5 reads as thick.
    Skin,
    /// Kajiya–Kay. Tangent: the strand, root to tip; w 2 plus nearness to the root, under 1.5 none.
    Hair,
    /// A Charlie sheen (Estevez and Kulla), wrapped diffuse, some GGX gloss.
    Cloth(Cloth),
    Eye(Eye),
}

/// Strengths 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloth {
    pub sheen: f32,
    /// Charlie's: low a narrow rim, as silk's; high a broad haze, as wool's.
    pub sheen_roughness: f32,
    /// 0 white, 1 the cloth's hue.
    pub sheen_tint: f32,
    /// How far light wraps round past the terminator.
    pub wrap: f32,
    /// The GGX gloss kept (F0 0.04, the material's roughness).
    pub specular: f32,
}

impl Cloth {
    pub const WOOL: Cloth = Cloth {
        sheen: 0.55,
        sheen_roughness: 0.8,
        sheen_tint: 0.6,
        wrap: 0.3,
        specular: 0.0,
    };
    pub const COTTON: Cloth = Cloth {
        sheen: 0.4,
        sheen_roughness: 0.6,
        sheen_tint: 0.35,
        wrap: 0.2,
        specular: 0.15,
    };
    /// Starched: a collar, a little gloss from the starch.
    pub const LINEN: Cloth = Cloth {
        sheen: 0.25,
        sheen_roughness: 0.5,
        sheen_tint: 0.2,
        wrap: 0.15,
        specular: 0.5,
    };
    pub const SILK: Cloth = Cloth {
        sheen: 0.8,
        sheen_roughness: 0.3,
        sheen_tint: 0.9,
        wrap: 0.1,
        specular: 1.0,
    };
    pub const FELT: Cloth = Cloth {
        sheen: 0.45,
        sheen_roughness: 1.0,
        sheen_tint: 0.5,
        wrap: 0.3,
        specular: 0.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// In the texture's own uv (before `uv_scale`); the same twice for a texture of one eye.
    pub irises: [Vec2; 2],
    pub iris_radius: f32,
    /// 0 none, 1 black at its middle.
    pub limbus: f32,
}

/// As shading_models.wgsl's `SHADE_*`.
const STANDARD: f32 = 0.0;
const SKIN: f32 = 1.0;
const HAIR: f32 = 2.0;
const CLOTH: f32 = 3.0;
const EYE: f32 = 4.0;

impl Shading {
    /// As material.wgsl's `Material.shading` and `shading_more`; Standard is zeros.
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

    /// Standard all zeros, so a material that picks none reads as before.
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
