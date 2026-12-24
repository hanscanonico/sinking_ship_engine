//! Material models for people (ADR 0039): GGX alone draws skin as rubber, hair as a helmet.

use crate::TextureHandle;
use glam::{Vec2, Vec3};

/// The non-standard models cost only their own pixels; ignored on see-through surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shading {
    #[default]
    Standard,
    /// Tangent w: 2 plus thinness, 0 thick to 1 thin; under 1.5 reads as thick.
    Skin(Skin),
    /// Kajiya–Kay. Tangent: the strand, root to tip; w 2 plus nearness to the root, under 1.5 none.
    Hair(Hair),
    /// A Charlie sheen (Estevez and Kulla), wrapped diffuse, some GGX gloss.
    Cloth(Cloth),
    Eye(Eye),
}

/// Strengths 0 to 1. Each corner's uv1 says where: x stubble, y flush over 0.5 and roots under it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Skin {
    /// Creases and pores raised from its base colour's own darks (1 as deep as they look).
    pub relief: f32,
    pub flush: f32,
    pub stubble: f32,
    /// What it is where hair stands in it, linear, and how much; none where that is not drawn.
    pub roots: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hair {
    /// Strands to a unit of uv on shells (uv1 x how far out, y how thick); 0 for textured hair.
    pub fur: f32,
    /// As thin as its picture's alpha, not cut out where that passes the material's cutoff.
    pub sheer: bool,
    /// Hairs across a lock: u its number and how far across, v from root to tip; under 0 whole.
    pub locks: f32,
}

/// Laid out on the mesh's own uv, before `uv_scale`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weave {
    /// Threads to a unit of uv; 0 none.
    pub threads: f32,
    pub twill: bool,
    /// 0 flat, 1 as coarse as homespun.
    pub relief: f32,
    pub pattern: Pattern,
    /// Repeats of the pattern to a unit of uv.
    pub repeats: f32,
    /// -1 its yarn near black, 1 near white.
    pub contrast: f32,
    pub folds: Option<Folds>,
}

/// As it is worn, laid out in uv1 (coat.wgsl): not on a material with a `Wear`, whose place it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Folds {
    /// Linear: slopes round and along what is worn in R and G, how open it lies in B.
    pub map: TextureHandle,
    /// Times the picture's own depth, to 1.
    pub deep: f32,
}

impl Weave {
    pub const NONE: Weave = Weave {
        threads: 0.0,
        twill: false,
        relief: 0.0,
        pattern: Pattern::Plain,
        repeats: 0.0,
        contrast: 0.0,
        folds: None,
    };
}

/// As figure_detail.wgsl's `PATTERN_*`, in order from 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pattern {
    #[default]
    Plain,
    Pinstripe,
    Stripe,
    Herringbone,
    Check,
    Spots,
    /// No threads but stitches, a thread's width each: u across the ribs, v along them.
    Knit,
    /// None, but a heavy coat's folds, seams and nap: its map is in metres (coat.wgsl).
    Tailored,
    /// A lifebelt's canvas gathered over its blocks, its map in metres too.
    Quilted,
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
    pub weave: Weave,
}

impl Cloth {
    pub const WOOL: Cloth = Cloth {
        sheen: 0.55,
        sheen_roughness: 0.8,
        sheen_tint: 0.6,
        wrap: 0.3,
        specular: 0.0,
        weave: Weave::NONE,
    };
    pub const COTTON: Cloth = Cloth {
        sheen: 0.4,
        sheen_roughness: 0.6,
        sheen_tint: 0.35,
        wrap: 0.2,
        specular: 0.15,
        weave: Weave::NONE,
    };
    /// Starched: a collar, a little gloss from the starch.
    pub const LINEN: Cloth = Cloth {
        sheen: 0.25,
        sheen_roughness: 0.5,
        sheen_tint: 0.2,
        wrap: 0.15,
        specular: 0.5,
        weave: Weave::NONE,
    };
    pub const SILK: Cloth = Cloth {
        sheen: 0.8,
        sheen_roughness: 0.3,
        sheen_tint: 0.9,
        wrap: 0.1,
        specular: 1.0,
        weave: Weave::NONE,
    };
    pub const FELT: Cloth = Cloth {
        sheen: 0.45,
        sheen_roughness: 1.0,
        sheen_tint: 0.5,
        wrap: 0.3,
        specular: 0.0,
        weave: Weave::NONE,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// In the texture's own uv (before `uv_scale`); the same twice for a texture of one eye.
    pub irises: [Vec2; 2],
    pub iris_radius: f32,
    /// 0 none, 1 black at its middle.
    pub limbus: f32,
    /// Linear; the texture's own brown where none.
    pub iris: Option<Vec3>,
}

/// As shading_models.wgsl's `SHADE_*`.
const STANDARD: f32 = 0.0;
const SKIN: f32 = 1.0;
const HAIR: f32 = 2.0;
const CLOTH: f32 = 3.0;
const EYE: f32 = 4.0;

impl Shading {
    /// Hair whose edges are blended over the picture, on a skinned mesh (`hair_fringed`, ADR 0447).
    pub(crate) fn fringed(&self) -> bool {
        matches!(self, Shading::Hair(h) if h.sheer || h.locks > 0.0)
    }

    /// Its own, bound where a `Wear`'s would be.
    pub(crate) fn picture(&self) -> Option<TextureHandle> {
        match self {
            Shading::Cloth(c) => c.weave.folds.map(|f| f.map),
            _ => None,
        }
    }

    /// As material.wgsl's `Material.shading`, `_more` and `_extra`; Standard is zeros.
    pub(crate) fn packed(&self) -> [[f32; 4]; 3] {
        let unit = |x: f32| x.clamp(0.0, 1.0);
        match self {
            Shading::Standard => [[STANDARD, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4]],
            Shading::Skin(s) => [
                [SKIN, s.relief.max(0.0), unit(s.flush), unit(s.stubble)],
                [0.0; 4],
                s.roots
                    .map_or([0.0; 4], |hair| hair.max(Vec3::ZERO).extend(1.0).into()),
            ],
            Shading::Hair(h) => [
                [
                    HAIR,
                    h.fur.max(0.0),
                    f32::from(u8::from(h.sheer)),
                    h.locks.max(0.0),
                ],
                [0.0; 4],
                [0.0; 4],
            ],
            Shading::Cloth(c) => [
                [
                    CLOTH,
                    unit(c.sheen),
                    c.sheen_roughness.clamp(0.02, 1.0),
                    unit(c.sheen_tint),
                ],
                [
                    unit(c.wrap),
                    unit(c.specular),
                    unit(c.weave.relief),
                    c.weave.folds.map_or(0.0, |f| unit(f.deep)),
                ],
                [
                    c.weave.threads.max(0.0) * if c.weave.twill { -1.0 } else { 1.0 },
                    f32::from(c.weave.pattern as u8),
                    c.weave.repeats.max(0.0),
                    c.weave.contrast.clamp(-1.0, 1.0),
                ],
            ],
            Shading::Eye(e) => [
                [EYE, e.irises[0].x, e.irises[0].y, e.irises[1].x],
                [e.irises[1].y, e.iris_radius.max(1e-4), unit(e.limbus), 0.0],
                e.iris
                    .map_or([0.0; 4], |iris| iris.max(Vec3::ZERO).extend(1.0).into()),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR 0270: in full shadow the curve let 2e-5 of the sun's red through, 20 times its blue.
    #[test]
    fn skin_in_full_shadow_takes_nothing_of_the_sun() {
        let wgsl = include_str!("shaders/shading_models.wgsl");
        let after = |name: &str| {
            let at = wgsl.find(name).unwrap_or_else(|| panic!("{name}")) + name.len();
            wgsl[at..].split(';').next().unwrap().to_owned()
        };
        let numbers = |text: &str| -> Vec<f32> {
            text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .filter_map(|word| word.parse().ok())
                .collect()
        };
        let power = numbers(&after("const SKIN_PENUMBRA: vec3<f32> = vec3<f32>"));
        let most = numbers(&after("const SKIN_PENUMBRA_MOST: f32 ="))[0];
        assert_eq!(power.len(), 3);
        assert!(wgsl.contains("return sh * min(gain, vec3<f32>(SKIN_PENUMBRA_MOST));"));
        let power = [power[0], power[1], power[2]];
        let through = |sh: f32| power.map(|p| sh * sh.max(1e-6).powf(p - 1.0).min(most));
        assert_eq!(through(0.0), [0.0; 3]);
        for sh in [1e-6f32, 1e-4, 1e-2, 0.05] {
            let [red, _, blue] = through(sh);
            assert!(red / blue <= most * 1.0001, "{sh}: {red} {blue}");
        }
        for sh in [0.2f32, 0.5, 0.9, 1.0] {
            let [red, green, blue] = through(sh);
            assert!(
                (red - sh.powf(power[0])).abs() < 1e-6,
                "a penumbra's red at {sh}"
            );
            assert!((green - sh.powf(power[1])).abs() < 1e-6 && (blue - sh).abs() < 1e-6);
        }
    }

    /// ADR 0369: a dark coat facing both its lamp and the eye had a black hole in its sheen.
    #[test]
    fn a_cloth_facing_lamp_and_eye_keeps_its_sheen() {
        let wgsl = include_str!("shaders/shading_models.wgsl");
        let told = wgsl.split("const SHEEN_FILL: f32 = ").nth(1).expect("told");
        let fill: f32 = told.split(';').next().unwrap().parse().expect("a number");
        assert!(wgsl.contains("mix(SHEEN_FILL, 1.0, clamp(1.0 - nh * nh, 0.0, 1.0))"));
        let sheen = |off: f32, rough: f32| {
            let sin2 = fill + (1.0 - fill) * off.to_radians().sin().powi(2);
            (2.0 + 1.0 / rough) * sin2.powf(0.5 / rough)
        };
        for rough in [Cloth::WOOL, Cloth::FELT, Cloth::COTTON].map(|c| c.sheen_roughness) {
            let kept = sheen(0.0, rough) / sheen(30.0, rough);
            assert!(kept > 0.35 && kept < 0.8, "{rough}: {kept}");
            assert!(sheen(80.0, rough) > 1.5 * sheen(30.0, rough), "{rough}");
        }
    }

    /// Standard all zeros, so a material that picks none reads as before.
    #[test]
    fn each_model_is_packed_as_shading_models_wgsl_reads_it() {
        assert_eq!(Shading::default().packed(), [[0.0; 4]; 3]);
        let wgsl = include_str!("shaders/shading_models.wgsl");
        for (shading, name) in [
            (Shading::Skin(Skin::default()), "SHADE_SKIN"),
            (Shading::Hair(Hair::default()), "SHADE_HAIR"),
            (Shading::Cloth(Cloth::WOOL), "SHADE_CLOTH"),
            (
                Shading::Eye(Eye {
                    irises: [Vec2::ZERO; 2],
                    iris_radius: 0.1,
                    limbus: 0.5,
                    iris: None,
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
            weave: Weave {
                threads: 900.0,
                twill: true,
                relief: 0.5,
                pattern: Pattern::Herringbone,
                repeats: 60.0,
                contrast: -2.0,
                folds: Some(Folds {
                    map: TextureHandle::placeholder(4),
                    deep: 0.75,
                }),
            },
        };
        assert_eq!(
            Shading::Cloth(c).picture(),
            Some(TextureHandle::placeholder(4))
        );
        assert_eq!(Shading::Cloth(Cloth::WOOL).picture(), None);
        assert_eq!(
            Shading::Cloth(c).packed(),
            [
                [3.0, 1.0, 0.02, 0.5],
                [0.0, 0.25, 0.5, 0.75],
                [-900.0, 3.0, 60.0, -1.0]
            ]
        );
    }

    #[test]
    fn an_eye_is_packed_with_both_irises() {
        let e = Eye {
            irises: [Vec2::new(0.7, 0.3), Vec2::new(0.29, 0.7)],
            iris_radius: 0.12,
            limbus: 2.0,
            iris: Some(Vec3::new(0.1, 0.2, 0.3)),
        };
        assert_eq!(
            Shading::Eye(e).packed(),
            [
                [4.0, 0.7, 0.3, 0.29],
                [0.7, 0.12, 1.0, 0.0],
                [0.1, 0.2, 0.3, 1.0]
            ]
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

    #[test]
    fn each_pattern_is_numbered_as_figure_detail_wgsl_reads_it() {
        let wgsl = include_str!("shaders/figure_detail.wgsl");
        for (pattern, name) in [
            (Pattern::Pinstripe, "PINSTRIPE"),
            (Pattern::Stripe, "STRIPE"),
            (Pattern::Herringbone, "HERRINGBONE"),
            (Pattern::Check, "CHECK"),
            (Pattern::Spots, "SPOTS"),
            (Pattern::Knit, "KNIT"),
            (Pattern::Tailored, "TAILORED"),
            (Pattern::Quilted, "QUILTED"),
        ] {
            let line = format!("const PATTERN_{name}: u32 = {}u;", pattern as u8);
            assert!(wgsl.contains(&line), "{line}");
        }
    }
}
