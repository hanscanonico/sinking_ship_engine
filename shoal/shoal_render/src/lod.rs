//! Levels of detail (ADR 0051): per static mesh, a camera chain and a depth chain welded by place.

use crate::{SkinnedVertex, Vertex};

/// LOD0 among them.
pub(crate) const MAX_LEVELS: usize = 6;
/// Set in `Batch::lod` beside the level's number when the level is from the depth chain.
pub(crate) const DEPTH: u8 = 0x80;
/// A mesh of fewer triangles has no coarser levels: they would spare little.
pub(crate) const LEAST_TRIANGLES: usize = 48;
/// Each level asks the simplifier for this share of the last level's triangles.
const STEP: f32 = 0.5;
/// A level is kept only when it has at most this share of the last level's triangles.
const MOST_KEPT: f32 = 0.8;
/// How far a level may stray from LOD0, as a share of the mesh's bounding radius.
pub(crate) const CAMERA_MOST_ERROR: f32 = 0.1;
pub(crate) const DEPTH_MOST_ERROR: f32 = 0.25;
/// Error of a normal astray by its own length, in widths of the mesh (ADR 0328).
const NORMAL_COST: f32 = 0.25;
/// Floats of a `Vertex` before its normal.
const NORMAL_AT: usize = std::mem::offset_of!(Vertex, normal) / size_of::<f32>();

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Level {
    pub first_index: u32,
    pub index_count: u32,
    /// Corners it uses.
    pub vertices: u32,
    /// How far it strays from LOD0, in metres of the mesh's own space.
    pub error: f32,
}

/// A mesh's levels, LOD0 first, each coarser and erring more than the last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Chain {
    pub levels: [Level; MAX_LEVELS],
    pub count: u8,
}

impl Chain {
    pub fn single(first_index: u32, index_count: u32, vertices: u32) -> Chain {
        let mut levels = [Level::default(); MAX_LEVELS];
        levels[0] = Level {
            first_index,
            index_count,
            vertices,
            error: 0.0,
        };
        Chain { levels, count: 1 }
    }

    /// The coarsest level whose error is at most `allowed` (metres, in the mesh's own space).
    pub fn pick(&self, allowed: f32) -> u8 {
        let coarser = &self.levels[1..self.count as usize];
        coarser.iter().take_while(|l| l.error <= allowed).count() as u8
    }

    pub fn level(&self, level: u8) -> &Level {
        &self.levels[(level & !DEPTH) as usize]
    }
}

/// What the renderer makes of a mesh's indices at load (`Renderer::lod_making`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Making {
    /// Coarser levels made, and the depth chain.
    pub levels: bool,
    /// Off by default: reordering LOD0 changes which of two coplanar triangles wins a depth tie.
    pub reorder: bool,
}

impl Making {
    pub const NONE: Making = Making {
        levels: false,
        reorder: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum For {
    /// Attribute seams crossed at a cost (`NORMAL_COST`); the borders kept when `locked`.
    Camera { locked: bool },
    /// From indices welded by position (`welded`).
    Depth,
}

/// Per level, LOD0 first: its indices, error and corners used.
#[derive(Debug, PartialEq)]
pub(crate) struct Made {
    pub indices: Vec<Vec<u32>>,
    pub errors: Vec<f32>,
    pub vertices: Vec<u32>,
}

impl Made {
    /// Laid out in one index list, level k starting at `at(k)`.
    pub fn chain(&self, at: impl Fn(usize) -> u32) -> Chain {
        let mut chain = Chain::default();
        for (k, indices) in self.indices.iter().enumerate() {
            chain.levels[k] = Level {
                first_index: at(k),
                index_count: indices.len() as u32,
                vertices: self.vertices[k],
                error: self.errors[k],
            };
        }
        chain.count = self.indices.len() as u8;
        chain
    }
}

pub(crate) fn corners_used(indices: &[u32], vertices: usize) -> u32 {
    let mut seen = vec![false; vertices];
    let mut n = 0;
    for &i in indices {
        if let Some(s) = seen.get_mut(i as usize) {
            n += u32::from(!*s);
            *s = true;
        }
    }
    n
}

/// Each corner's first fellow at the same place (itself when first), -0 and 0 alike.
pub(crate) fn weld(vertices: &[Vertex]) -> Vec<u32> {
    let mut first: std::collections::HashMap<[u32; 3], u32> =
        std::collections::HashMap::with_capacity(vertices.len());
    vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let key = v.pos.map(|c| (c + 0.0).to_bits());
            *first.entry(key).or_insert(i as u32)
        })
        .collect()
}

pub(crate) fn welded(indices: &[u32], weld: &[u32]) -> Vec<u32> {
    indices.iter().map(|&i| weld[i as usize]).collect()
}

/// Triangles reordered for the vertex cache when `reorder`, each wound as it was.
fn reordered(indices: &[u32], vertices: usize, reorder: bool) -> Vec<u32> {
    let mut out = vec![0u32; indices.len()];
    if reorder
        && indices.len() > 3
        && meshoptimizer::optimize_vertex_cache(&mut out, indices, indices.len(), vertices).is_ok()
    {
        return out;
    }
    out.copy_from_slice(indices);
    out
}

/// LOD0 and its coarser levels; for the depth chain, `indices` come already welded.
pub(crate) fn make(
    vertices: &[Vertex],
    indices: &[u32],
    radius: f32,
    making: Making,
    chain: For,
) -> Made {
    let n = vertices.len();
    let triangles = indices.len() / 3;
    // The depth chain's order changes nothing drawn, and coarser levels show only far off.
    let reorder = making.levels && (making.reorder || chain == For::Depth);
    let lod0 = reordered(indices, n, reorder);
    let mut made = Made {
        vertices: vec![corners_used(&lod0, n)],
        indices: vec![lod0],
        errors: vec![0.0],
    };
    if !making.levels || triangles < LEAST_TRIANGLES || radius <= 0.0 || !radius.is_finite() {
        return made;
    }
    let positions: &[f32] = bytemuck::cast_slice(vertices);
    let stride = std::mem::size_of::<Vertex>();
    let mut options = meshoptimizer::SIMPLIFY_ERROR_ABSOLUTE
        | meshoptimizer::SIMPLIFY_SPARSE
        | meshoptimizer::SIMPLIFY_PRUNE;
    let share = match chain {
        For::Camera { locked } => {
            options |= meshoptimizer::SIMPLIFY_PERMISSIVE;
            if locked {
                options |= meshoptimizer::SIMPLIFY_LOCK_BORDER;
            }
            CAMERA_MOST_ERROR
        }
        For::Depth => DEPTH_MOST_ERROR,
    };
    let most_error = radius * share;
    let mut out = vec![0u32; indices.len()];
    let (normals, weights): (&[f32], &[f32]) = match chain {
        For::Camera { .. } => (&positions[NORMAL_AT..], &[NORMAL_COST; 3]),
        For::Depth => (&[], &[]),
    };
    while made.indices.len() < MAX_LEVELS {
        let source = &made.indices[made.indices.len() - 1];
        let last_error = made.errors[made.errors.len() - 1];
        let last = source.len();
        if last < LEAST_TRIANGLES * 3 {
            break;
        }
        let target = ((last as f32 * STEP) as usize / 3) * 3;
        let mut error = 0.0f32;
        let Ok(count) = meshoptimizer::simplify_with_attributes(
            &mut out,
            source,
            last,
            positions,
            n,
            stride,
            normals,
            stride,
            weights,
            weights.len(),
            None,
            target,
            most_error - last_error,
            options,
            Some(&mut error),
        ) else {
            break;
        };
        // Not worth a level: too few triangles spared, or none left.
        if count == 0 || count as f32 > last as f32 * MOST_KEPT {
            break;
        }
        let level = reordered(&out[..count], n, true);
        made.vertices.push(corners_used(&level, n));
        made.indices.push(level);
        // Made of the last level, not of LOD0, for speed; each strays its own way (quadric means).
        made.errors.push(last_error.hypot(error));
    }
    made
}

/// Of a figure at rest, as few faces as stray `most` metres, its corners `held` by 1 all kept.
pub fn simplified(vertices: &[SkinnedVertex], indices: &[u32], held: &[u8], most: f32) -> Vec<u32> {
    /// Of a normal's own length, how far astray it is as bad as a corner `most` metres off.
    const NORMAL_STRAYS: f32 = 0.35;
    let places = indices.iter().map(|&at| vertices[at as usize].base.pos);
    let places = places.map(glam::Vec3::from);
    let low = places.clone().fold(glam::Vec3::MAX, glam::Vec3::min);
    let wide = (places.fold(glam::Vec3::MIN, glam::Vec3::max) - low).max_element();
    if indices.is_empty() || wide <= 0.0 {
        return indices.to_vec();
    }
    let floats: &[f32] = bytemuck::cast_slice(vertices);
    let stride = std::mem::size_of::<SkinnedVertex>();
    let mut out = vec![0u32; indices.len()];
    let left = meshoptimizer::simplify_with_attributes(
        &mut out,
        indices,
        indices.len(),
        floats,
        vertices.len(),
        stride,
        &floats[NORMAL_AT..],
        stride,
        &[most / NORMAL_STRAYS / wide; 3],
        3,
        Some(held),
        0,
        most,
        meshoptimizer::SIMPLIFY_ERROR_ABSOLUTE
            | meshoptimizer::SIMPLIFY_SPARSE
            | meshoptimizer::SIMPLIFY_PRUNE
            | meshoptimizer::SIMPLIFY_PERMISSIVE,
        None,
    );
    match left {
        Ok(left) => reordered(&out[..left], vertices.len(), true),
        Err(_) => indices.to_vec(),
    }
}

/// What a pass allows a level to stray, and what it leaves out as too small to show (ADR 0051).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodSettings {
    /// Off, every item is drawn at LOD0 (the levels are kept).
    pub select: bool,
    /// Camera passes: the most a level may stray, in pixels at the item's nearest point.
    pub pixels: f32,
    /// Sun cascades, in texels; their depth bias holds off half a texel (`shaders/shadows.wgsl`).
    pub texels: f32,
    /// A caster narrower than this many cascade texels is left out; 0 leaves none out.
    pub cull_texels: f32,
    /// The nearest this many cascades draw every caster at depth LOD0 and leave none out.
    pub exact_cascades: u8,
}

impl Default for LodSettings {
    fn default() -> Self {
        LodSettings {
            select: true,
            pixels: 0.5,
            texels: 0.5,
            cull_texels: 1.0,
            exact_cascades: 1,
        }
    }
}

impl LodSettings {
    pub const OFF: LodSettings = LodSettings {
        select: false,
        pixels: 0.0,
        texels: 0.0,
        cull_texels: 0.0,
        exact_cascades: crate::CASCADES as u8,
    };
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Choosing {
    pub settings: LodSettings,
    pub eye: glam::Vec3,
    /// At a metre's distance.
    pub pixels_per_metre: f32,
    /// Each cascade's texel across, in metres.
    pub texels: [f32; crate::CASCADES],
    /// The camera's pass leaves out what is narrower, in its pixels; 0 leaves none out.
    pub least_pixels: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Level(u8),
    /// Too small for the pass to show.
    Out,
}

impl Choosing {
    /// `p`: 0 the camera's pass, 1 + c cascade c; `fixed` (a wire) is always drawn at LOD0.
    #[inline]
    pub fn choose(
        &self,
        p: usize,
        sphere: glam::Vec4,
        radius: f32,
        chain: &Chain,
        fixed: bool,
    ) -> Choice {
        let s = &self.settings;
        if !s.select || (p > 0 && p <= usize::from(s.exact_cascades)) {
            return Choice::Level(0);
        }
        if p > 0 {
            let texel = self.texels[p - 1];
            if 2.0 * sphere.w < s.cull_texels * texel {
                return Choice::Out;
            }
        } else if self.least_pixels > 0.0 && !fixed {
            let nearest = (sphere.truncate() - self.eye).length() - sphere.w;
            if 2.0 * sphere.w * self.pixels_per_metre < self.least_pixels * nearest {
                return Choice::Out;
            }
        }
        if chain.count < 2 || fixed || radius <= 0.0 {
            return Choice::Level(0);
        }
        // How far the item's own metres are stretched into the world's (its largest scale).
        let scale = sphere.w / radius;
        let allowed = if p == 0 {
            let nearest = (sphere.truncate() - self.eye).length() - sphere.w;
            if nearest <= 0.0 {
                return Choice::Level(0);
            }
            s.pixels * nearest / self.pixels_per_metre
        } else {
            s.texels * self.texels[p - 1]
        };
        Choice::Level(chain.pick(allowed / scale))
    }
}

/// In metres: x spans 2 / |row 0| (as `shaders/shadows.wgsl`'s `cascade_texel`).
pub(crate) fn cascade_texel(m: &glam::Mat4, size: u32) -> f32 {
    2.0 / m.row(0).truncate().length().max(1e-9) / size as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MeshData;
    use glam::{Mat4, Vec3, Vec4};

    fn making() -> Making {
        Making {
            levels: true,
            reorder: true,
        }
    }

    const CAMERA: For = For::Camera { locked: false };

    /// Each triangle turned to start at its least corner, sorted: comparable whatever the order.
    fn triangles(indices: &[u32]) -> Vec<[u32; 3]> {
        let mut t: Vec<[u32; 3]> = indices.as_chunks::<3>().0.to_vec();
        for t in &mut t {
            let k = (0..3).min_by_key(|&k| t[k]).unwrap_or(0);
            t.rotate_left(k);
        }
        t.sort_unstable();
        t
    }

    #[test]
    fn a_dense_ball_gets_coarser_levels_each_erring_more() {
        let ball = MeshData::sphere(1.0, 48, 96);
        for (chain, most) in [(CAMERA, CAMERA_MOST_ERROR), (For::Depth, DEPTH_MOST_ERROR)] {
            let made = make(&ball.vertices, &ball.indices, 1.0, making(), chain);
            assert!(made.indices.len() >= 3, "{} levels", made.indices.len());
            assert_eq!(made.indices[0].len(), ball.indices.len(), "LOD0 whole");
            for k in 1..made.indices.len() {
                let (now, last) = (made.indices[k].len(), made.indices[k - 1].len());
                assert!(now as f32 <= last as f32 * MOST_KEPT);
                assert!(made.errors[k] >= made.errors[k - 1]);
                assert!(made.errors[k] <= most + 1e-6);
                assert!(made.vertices[k] <= made.vertices[k - 1]);
                assert!(made.indices[k]
                    .iter()
                    .all(|&i| (i as usize) < ball.vertices.len()));
            }
            assert_eq!(
                triangles(&made.indices[0]),
                triangles(&ball.indices),
                "LOD0 is the same triangles, each wound as it was"
            );
        }
    }

    #[test]
    fn the_same_mesh_makes_the_same_levels() {
        let ball = MeshData::sphere(0.7, 24, 40);
        let a = make(&ball.vertices, &ball.indices, 0.7, making(), CAMERA);
        let b = make(&ball.vertices, &ball.indices, 0.7, making(), CAMERA);
        assert_eq!(a, b);
    }

    #[test]
    fn a_small_mesh_keeps_lod0_alone_and_nothing_is_touched_when_off() {
        let cube = MeshData::cuboid(Vec3::ONE);
        let made = make(&cube.vertices, &cube.indices, 0.87, making(), CAMERA);
        assert_eq!(made.indices.len(), 1);
        let ball = MeshData::sphere(1.0, 48, 96);
        let off = make(&ball.vertices, &ball.indices, 1.0, Making::NONE, CAMERA);
        assert_eq!(off.indices, vec![ball.indices], "untouched when off");
    }

    #[test]
    fn welded_corners_draw_the_same_triangles_at_the_same_places() {
        // A cube's faces each have corners of their own (their normals): 24 corners at 8 places.
        let cube = MeshData::cuboid(Vec3::new(1.0, 2.0, 0.5));
        let fellows = weld(&cube.vertices);
        let w = welded(&cube.indices, &fellows);
        assert_eq!(corners_used(&cube.indices, cube.vertices.len()), 24);
        assert_eq!(corners_used(&w, cube.vertices.len()), 8);
        for (a, b) in cube.indices.iter().zip(&w) {
            assert_eq!(
                cube.vertices[*a as usize].pos,
                cube.vertices[*b as usize].pos
            );
        }
        // A faceted ball: welded, it simplifies further than across its seams.
        let mut ball = MeshData::sphere(1.0, 24, 48);
        let faceted: Vec<Vertex> = ball
            .indices
            .iter()
            .map(|&i| ball.vertices[i as usize])
            .collect();
        ball.indices = (0..faceted.len() as u32).collect();
        ball.vertices = faceted;
        let seams = make(&ball.vertices, &ball.indices, 1.0, making(), CAMERA);
        assert!(seams.indices.len() > 2, "its seams crossed, at a cost");
        let fellows = weld(&ball.vertices);
        let depth = make(
            &ball.vertices,
            &welded(&ball.indices, &fellows),
            1.0,
            making(),
            For::Depth,
        );
        assert!(seams.indices.len() < depth.indices.len());
        assert!(
            depth.vertices[0] * 4 < seams.vertices[0],
            "{:?}",
            depth.vertices
        );
    }

    #[test]
    fn a_figure_is_simplified_as_far_as_it_may_stray_and_what_is_held_stays() {
        let ball = MeshData::sphere(0.2, 48, 96);
        let one = |base: &Vertex| SkinnedVertex {
            base: *base,
            ..SkinnedVertex::default()
        };
        let corners: Vec<_> = ball.vertices.iter().map(one).collect();
        let faces = |held: u8, most: f32| {
            let held = vec![held; corners.len()];
            simplified(&corners, &ball.indices, &held, most).len() / 3
        };
        let [whole, near, far] = [0.0, 0.001, 0.01].map(|most| faces(0, most));
        assert!(near < whole / 3 && far < near / 2 && far > 8);
        assert!(faces(1, 0.01) > whole * 9 / 10, "none let go");
    }

    #[test]
    fn a_level_is_picked_by_what_the_pass_allows() {
        let mut chain = Chain::single(0, 300, 100);
        for (k, e) in [(1, 0.01), (2, 0.04), (3, 0.2)] {
            chain.levels[k] = Level {
                first_index: 300,
                index_count: 30,
                vertices: 10,
                error: e,
            };
        }
        chain.count = 4;
        assert_eq!(chain.pick(0.0), 0);
        assert_eq!(chain.pick(0.01), 1);
        assert_eq!(chain.pick(0.1), 2);
        assert_eq!(chain.pick(1.0), 3);
        let choosing = Choosing {
            settings: LodSettings::default(),
            eye: Vec3::ZERO,
            pixels_per_metre: 1000.0,
            texels: [0.005, 0.01, 0.04, 0.1],
            least_pixels: 0.0,
        };
        // Near the eye LOD0; far off coarser; inside it LOD0.
        let at = |z: f32| Vec4::new(0.0, 0.0, -z, 1.0);
        assert_eq!(
            choosing.choose(0, at(2.0), 1.0, &chain, false),
            Choice::Level(0)
        );
        assert_eq!(
            choosing.choose(0, at(30.0), 1.0, &chain, false),
            Choice::Level(1)
        );
        assert_eq!(
            choosing.choose(0, at(500.0), 1.0, &chain, false),
            Choice::Level(3)
        );
        assert_eq!(
            choosing.choose(0, at(0.5), 1.0, &chain, false),
            Choice::Level(0)
        );
        // Scaled up twice, it errs twice as much.
        let big = Vec4::new(0.0, 0.0, -30.0, 2.0);
        assert_eq!(
            choosing.choose(0, big, 1.0, &chain, false),
            Choice::Level(0)
        );
        // A wire always whole.
        assert_eq!(
            choosing.choose(0, at(500.0), 1.0, &chain, true),
            Choice::Level(0)
        );
        // Cascades by their texels, wherever the item stands.
        assert_eq!(
            choosing.choose(1, at(2.0), 1.0, &chain, false),
            Choice::Level(0)
        );
        assert_eq!(
            choosing.choose(4, at(2.0), 1.0, &chain, false),
            Choice::Level(2)
        );
        // A mirror's picture: what is under its least pixels across is left out, a wire never.
        let coarse = Choosing {
            least_pixels: 8.0,
            ..choosing
        };
        let glass = |z: f32| Vec4::new(0.0, 0.0, -z, 0.05);
        assert_eq!(
            coarse.choose(0, glass(20.0), 0.05, &chain, false),
            Choice::Out
        );
        assert_eq!(
            coarse.choose(0, glass(5.0), 0.05, &chain, false),
            Choice::Level(0)
        );
        assert_eq!(
            coarse.choose(0, glass(20.0), 0.05, &chain, true),
            Choice::Level(0)
        );
        assert_eq!(
            choosing.choose(0, glass(20.0), 0.05, &chain, false),
            Choice::Level(0)
        );
        // Under a texel across: no shadow worth drawing.
        let speck = Vec4::new(0.0, 0.0, -2.0, 0.04);
        assert_eq!(choosing.choose(4, speck, 0.04, &chain, false), Choice::Out);
        assert_eq!(
            choosing.choose(1, speck, 0.04, &chain, false),
            Choice::Level(0)
        );
        // A cascade kept exact draws LOD0 and leaves nothing out.
        let exact = Choosing {
            settings: LodSettings {
                exact_cascades: 4,
                ..LodSettings::default()
            },
            ..choosing
        };
        assert_eq!(
            exact.choose(4, speck, 0.04, &chain, false),
            Choice::Level(0)
        );
        assert_eq!(
            exact.choose(4, at(2.0), 1.0, &chain, false),
            Choice::Level(0)
        );
        // Off: LOD0 everywhere, nothing left out.
        let off = Choosing {
            settings: LodSettings::OFF,
            ..choosing
        };
        assert_eq!(off.choose(4, speck, 1.0, &chain, false), Choice::Level(0));
        assert_eq!(
            off.choose(0, at(500.0), 1.0, &chain, false),
            Choice::Level(0)
        );
    }

    #[test]
    fn a_cascades_texel_is_read_off_its_matrix() {
        let m = crate::camera::sphere_shadow_matrix(Vec3::ZERO, 32.0, Vec3::Y, 2048);
        assert!((cascade_texel(&m, 2048) - 64.0 / 2048.0).abs() < 1e-5);
        assert!((cascade_texel(&Mat4::IDENTITY, 2) - 1.0).abs() < 1e-6);
    }
}
