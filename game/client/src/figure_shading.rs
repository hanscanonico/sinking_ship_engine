//! How each material of a figure is lit (ADR 0039), and its skin and hair readied for it as
//! the figure is loaded.
//!
//! Each slot is lit by what it is made of (`figure_look::matter_of`): skin, hair and eyes by
//! their own models, each piece of clothing by its weave's cloth, leather and horn as the
//! standard (`shading_of`).
//!
//! Skin lets light through where it is thin, so each corner of a skin part carries how thin it
//! is in its tangent's w (`thin_skin`): a ray cast from it straight into the part, the first of
//! the part's faces met from within within THIN_REACH its thickness, 2 + exp(-thickness /
//! THIN_METRES) kept (2 where none is met). Hair is lit along its strands, so each corner of a
//! hair part carries the strand's way in its tangent, combed out from a point (`comb`): from the
//! crown on a head of hair, from the middle of the brows, from under the nose on a moustache;
//! and how near that root it is in its tangent's w, 2 + 1 at the root to 2 + 0 at the furthest.
//! Neither part has a normal map, so nothing else reads their tangents. It is all plain
//! arithmetic in a fixed order: the same files make the same figures.

use drawing::figure_look::{self, Matter};
use glam::{Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart};
use shoal_render::{Cloth, Eye, Shading};

use crate::straps::Clothes;

/// The thickness a thinness of 1/e stands for, metres (shading_models.wgsl's SKIN_THIN_METRES).
pub const THIN_METRES: f32 = 0.01;

/// How far into a skin part its far face is looked for, metres: past it the skin is thick.
const THIN_REACH: f32 = 0.04;

/// How far inside a corner a thinness ray starts, so it does not meet the corner's own faces.
const THIN_START: f32 = 0.0005;

/// How far over a moustache's top its strands are combed from (under the nose), metres.
const MOUSTACHE_ROOT: f32 = 0.02;

/// The irises in the figures' eye texture (`assets/textures/figure_eyes`): both eyes on it,
/// measured off its picture.
pub const EYES: Eye = Eye {
    irises: [Vec2::new(0.706, 0.296), Vec2::new(0.291, 0.708)],
    iris_radius: 0.112,
    limbus: 0.55,
};

/// How a slot made of a matter is lit.
pub fn shading_of(matter: Matter) -> Shading {
    match matter {
        Matter::Skin => Shading::Skin,
        Matter::Hair => Shading::Hair,
        Matter::Eye => Shading::Eye(EYES),
        Matter::Wool => Shading::Cloth(Cloth::WOOL),
        Matter::Cotton => Shading::Cloth(Cloth::COTTON),
        Matter::Linen => Shading::Cloth(Cloth::LINEN),
        Matter::Silk => Shading::Cloth(Cloth::SILK),
        Matter::Felt => Shading::Cloth(Cloth::FELT),
        Matter::Plain => Shading::Standard,
    }
}

/// What a part of a figure is made of: its material's, plain where it has none.
fn matter_of_part(figure: &Figure, part: &FigurePart) -> Matter {
    part.material
        .and_then(|m| figure.materials.get(m))
        .map_or(Matter::Plain, |m| figure_look::matter_of(&m.name))
}

/// A figure's skin parts given their thinness and its hair parts combed. Returns how many
/// parts were readied.
pub fn ready(figure: &mut Figure) -> usize {
    let matters: Vec<Matter> = figure
        .parts
        .iter()
        .map(|part| matter_of_part(figure, part))
        .collect();
    let mut readied = 0;
    for (part, matter) in figure.parts.iter_mut().zip(matters) {
        match matter {
            Matter::Skin => thin_skin(part),
            Matter::Hair => {
                let slot = part
                    .material
                    .and_then(|m| figure.materials.get(m))
                    .map_or("", |m| m.name.as_str());
                comb(part, root_of(slot, part));
            }
            _ => continue,
        }
        readied += 1;
    }
    readied
}

/// Each corner's thinness in its tangent's w: 2 + exp(-thickness / THIN_METRES), the part's
/// own faces its flesh.
pub fn thin_skin(part: &mut FigurePart) {
    let flesh = Clothes::new(&[&*part]);
    let thin: Vec<f32> = part
        .vertices
        .iter()
        .map(|v| {
            let at = Vec3::from(v.base.pos);
            let Some(normal) = Vec3::from(v.base.normal).try_normalize() else {
                return 0.0;
            };
            let from = at - normal * THIN_START;
            flesh
                .cast(from, -normal, THIN_REACH, Some(false))
                .map_or(0.0, |found| {
                    let thickness = flesh.point(&found).0.distance(at);
                    (-thickness / THIN_METRES).exp()
                })
        })
        .collect();
    for (v, thin) in part.vertices.iter_mut().zip(thin) {
        v.base.tangent[3] = 2.0 + thin;
    }
}

/// Where a hair part's strands are combed from, by its slot: a moustache from under the nose,
/// brows from between them, a head of hair from its crown.
fn root_of(slot: &str, part: &FigurePart) -> Vec3 {
    let (low, high) = part.vertices.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), v| {
            let p = Vec3::from(v.base.pos);
            (low.min(p), high.max(p))
        },
    );
    let middle = (low + high) * 0.5;
    match figure_look::FigureLook::set_of(slot) {
        figure_look::MOUSTACHE => Vec3::new(middle.x, high.y + MOUSTACHE_ROOT, middle.z),
        "Brows" => middle,
        _ => Vec3::new(middle.x, high.y, middle.z),
    }
}

/// Each corner's tangent along its strand, combed out from `root` over the surface, and its
/// tangent's w 2 + how near the root it is (1 at it, 0 at the furthest corner).
pub fn comb(part: &mut FigurePart, root: Vec3) {
    let furthest = part
        .vertices
        .iter()
        .map(|v| Vec3::from(v.base.pos).distance(root))
        .fold(0.0_f32, f32::max)
        .max(1e-4);
    for v in &mut part.vertices {
        let at = Vec3::from(v.base.pos);
        let normal = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
        let along = |way: Vec3| (way - normal * way.dot(normal)).try_normalize();
        let strand = along(at - root)
            .or_else(|| along(Vec3::NEG_Y))
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        let near = 1.0 - (at.distance(root) / furthest).clamp(0.0, 1.0);
        v.base.tangent = [strand.x, strand.y, strand.z, 2.0 + near];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_render::SkinnedVertex;

    fn corner(pos: Vec3, normal: Vec3) -> SkinnedVertex {
        let mut v = SkinnedVertex::default();
        v.base.pos = pos.into();
        v.base.normal = normal.into();
        v.base.tangent = [1.0, 0.0, 0.0, 1.0];
        v.weights = [1.0, 0.0, 0.0, 0.0];
        v
    }

    fn part(vertices: Vec<SkinnedVertex>, indices: Vec<u32>) -> FigurePart {
        FigurePart {
            name: "Body".into(),
            vertices,
            indices,
            material: None,
            morphs: Vec::new(),
        }
    }

    /// A slab of flesh `thickness` thick: a square 4 cm a side facing +Z at z = 0, over one
    /// 6 cm a side facing -Z behind it.
    fn slab(thickness: f32) -> FigurePart {
        let mut vertices = Vec::new();
        for (z, normal, half) in [(0.0, Vec3::Z, 0.02), (-thickness, Vec3::NEG_Z, 0.03)] {
            for (x, y) in [(-half, -half), (half, -half), (half, half), (-half, half)] {
                vertices.push(corner(Vec3::new(x, y, z), normal));
            }
        }
        // Front wound to face +Z, back to face -Z.
        let indices = vec![0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6];
        part(vertices, indices)
    }

    #[test]
    fn thin_skin_is_marked_by_how_thin_it_is() {
        let mut ear = slab(0.005);
        thin_skin(&mut ear);
        let want = 2.0 + (-0.5_f32).exp();
        for v in &ear.vertices[..4] {
            assert!(
                (v.base.tangent[3] - want).abs() < 2e-3,
                "{}",
                v.base.tangent[3]
            );
        }
        let mut finger = slab(0.016);
        thin_skin(&mut finger);
        assert!(finger.vertices[0].base.tangent[3] < ear.vertices[0].base.tangent[3]);
        // Past the reach, or with no far face at all, it is thick.
        let mut thick = slab(0.06);
        thin_skin(&mut thick);
        let mut lone = slab(0.005);
        lone.indices.truncate(6);
        thin_skin(&mut lone);
        assert_eq!(thick.vertices[0].base.tangent[3], 2.0);
        assert_eq!(lone.vertices[0].base.tangent[3], 2.0);
    }

    #[test]
    fn hair_is_combed_out_from_its_root_over_its_surface() {
        // A cap of corners on a 10 cm ball, its crown at the top.
        let mut vertices = Vec::new();
        for ring in 1..6 {
            let tilt = ring as f32 * 0.25;
            for at in 0..8 {
                let turn = at as f32 * std::f32::consts::TAU / 8.0;
                let normal =
                    Vec3::new(tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin());
                vertices.push(corner(normal * 0.1, normal));
            }
        }
        let mut hair = part(vertices, Vec::new());
        let crown = Vec3::new(0.0, 0.1, 0.0);
        comb(&mut hair, crown);
        for v in &hair.vertices {
            let t = Vec3::new(v.base.tangent[0], v.base.tangent[1], v.base.tangent[2]);
            let normal = Vec3::from(v.base.normal);
            assert!((t.length() - 1.0).abs() < 1e-4);
            assert!(t.dot(normal).abs() < 1e-4, "along the surface");
            assert!(t.y < 0.0, "down from the crown");
            assert!((2.0..=3.0).contains(&v.base.tangent[3]));
        }
        // Nearer the crown, nearer the root.
        assert!(hair.vertices[0].base.tangent[3] > hair.vertices[39].base.tangent[3]);
        assert!((hair.vertices[39].base.tangent[3] - 2.0).abs() < 1e-4);
    }

    #[test]
    fn a_corner_at_its_root_is_combed_down() {
        let mut hair = part(vec![corner(Vec3::ZERO, Vec3::Z)], Vec::new());
        comb(&mut hair, Vec3::ZERO);
        let t = hair.vertices[0].base.tangent;
        assert_eq!([t[0], t[1], t[2]], [0.0, -1.0, 0.0]);
        // Facing straight up, nothing is down the surface: any way along it.
        let mut flat = part(vec![corner(Vec3::ZERO, Vec3::Y)], Vec::new());
        comb(&mut flat, Vec3::ZERO);
        let t = flat.vertices[0].base.tangent;
        assert!(Vec3::new(t[0], t[1], t[2]).dot(Vec3::Y).abs() < 1e-4);
    }

    #[test]
    fn each_matter_is_lit_by_its_model() {
        assert_eq!(shading_of(Matter::Skin), Shading::Skin);
        assert_eq!(shading_of(Matter::Hair), Shading::Hair);
        assert_eq!(shading_of(Matter::Eye), Shading::Eye(EYES));
        assert_eq!(shading_of(Matter::Silk), Shading::Cloth(Cloth::SILK));
        assert_eq!(shading_of(Matter::Wool), Shading::Cloth(Cloth::WOOL));
        assert_eq!(shading_of(Matter::Plain), Shading::Standard);
    }

    /// The thinness is encoded as shading_models.wgsl decodes it.
    #[test]
    fn the_thinness_is_measured_as_the_shader_reads_it() {
        let wgsl = include_str!("../../../shoal/shoal_render/src/shaders/shading_models.wgsl");
        assert!(wgsl.contains(&format!("const SKIN_THIN_METRES: f32 = {THIN_METRES};")));
    }

    /// Every part of the figures' files: each skin and hair part readied, none else touched.
    #[test]
    fn the_figures_skin_and_hair_are_readied() {
        let path = &crate::people::figure_paths()[0];
        let before = shoal_asset::figure::load_figure(path)
            .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        let mut figure = before.clone();
        let readied = ready(&mut figure);
        assert!(readied >= 4, "{readied}");
        let mut thin = 0;
        for (part, was) in figure.parts.iter().zip(&before.parts) {
            let matter = matter_of_part(&before, was);
            for (v, w) in part.vertices.iter().zip(&was.vertices) {
                match matter {
                    Matter::Skin | Matter::Hair => {
                        assert!((2.0..=3.0).contains(&v.base.tangent[3]), "{}", part.name);
                        thin += usize::from(matter == Matter::Skin && v.base.tangent[3] > 2.3);
                    }
                    _ => assert_eq!(v.base.tangent, w.base.tangent, "{}", part.name),
                }
            }
        }
        // Ears, fingers, the nose's wings and eyelids are thin.
        assert!(thin > 100, "{thin}");
    }
}
