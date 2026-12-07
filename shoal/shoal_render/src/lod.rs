//! Levels of detail (ADR 0051): each static mesh's coarser index lists, made when it is added,
//! and which of them a pass draws an item at.
//!
//! **Two chains to a mesh, made at load.** Each is a list of levels, LOD0 first; a level is an
//! index list over the mesh's own corners (none moved or added), drawn from the same base vertex
//! out of the same place in the mesh pool (ADR 0047), its indices after the mesh's own.
//!
//! - **The camera's chain** (the depth prepass and the lit pass, which read every attribute):
//!   LOD0 is the mesh's own triangles; each coarser level is meshoptimizer's edge collapse
//!   (`meshopt-pure`, its pure Rust port) of LOD0 to half the last level's triangles, keeping
//!   attribute seams (a corner's normal and paint stay its face's), small disconnected pieces
//!   going whole (`SIMPLIFY_PRUNE`), none straying more than [`CAMERA_MOST_ERROR`] of the
//!   mesh's bounding radius. The parts of one `add_mesh_parts` keep their borders
//!   (`SIMPLIFY_LOCK_BORDER`): her body's stretches and her baked fittings' meet their
//!   neighbours there, which may be drawn at another level.
//! - **The depth chain** (the sun's cascades and the lamps' cube faces, which read a corner's
//!   position alone, `shaders/shadow.wgsl`): LOD0 is the mesh's triangles over its corners
//!   *welded by position* — each index turned to the first corner at the same place — so the
//!   same triangles at the same places, drawing the same depth bit for bit, from far fewer
//!   corners (her kit is faceted: most corners are split by their faces' normals). Its coarser
//!   levels are simplified from that, with no seams to keep and no border locked, up to
//!   [`DEPTH_MOST_ERROR`] of the radius.
//!
//! Each level keeps the simplifier's error, in metres of the mesh's own space: how far its
//! surface strays from LOD0's. A level is kept only when it spares a fifth of the last one's
//! triangles. The simplifier is deterministic: the same mesh gives the same levels on every
//! machine and run.
//!
//! **Reordered for the vertex cache** (`optimize_vertex_cache`): every level of both chains but
//! the camera's LOD0, so fewer corners are shaded twice (depth is the nearest whatever the order
//! drawn; far levels' ties matter little). The camera's LOD0 keeps the order given, so what is
//! drawn near the eye is what was before, bit for bit: reordered, where two of its triangles lie
//! in the same plane the later one drawn would win the lit pass's tie. `SHOAL_LOD_REORDER=1`
//! reorders it too.
//!
//! **Chosen per item, per pass** ([`Chain::pick`]): the coarsest level whose error, carried into
//! the world by the item's scale, is under what the pass can show. The camera's passes (one
//! choice for both) allow `LodSettings::pixels` of a pixel at the item's nearest point; a sun
//! cascade allows `LodSettings::texels` of its texel, whatever the distance. The choice holds no
//! state from frame to frame: the same eye picks the same.

use crate::Vertex;

/// The most levels a chain has, LOD0 among them.
pub(crate) const MAX_LEVELS: usize = 4;
/// A batch's level from the depth chain, beside its level's number (`Batch::lod`).
pub(crate) const DEPTH: u8 = 0x80;
/// A mesh of fewer triangles has no coarser levels: they would spare little.
pub(crate) const LEAST_TRIANGLES: usize = 48;
/// Each level asks the simplifier for this share of the last level's triangles.
const STEP: f32 = 0.5;
/// A level is kept only when it has at most this share of the last level's triangles.
const MOST_KEPT: f32 = 0.8;
/// How far a level of the camera's chain may stray from LOD0, as a share of the mesh's bounding
/// radius; and one of the depth chain.
pub(crate) const CAMERA_MOST_ERROR: f32 = 0.1;
pub(crate) const DEPTH_MOST_ERROR: f32 = 0.25;

/// One level of a mesh: its range of indices in the mesh's buffers, the corners it uses, and how
/// far it strays from LOD0 (metres, in the mesh's own space; 0 for LOD0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Level {
    pub first_index: u32,
    pub index_count: u32,
    pub vertices: u32,
    pub error: f32,
}

/// A mesh's levels, LOD0 first, each coarser and erring more than the last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Chain {
    pub levels: [Level; MAX_LEVELS],
    pub count: u8,
}

impl Chain {
    /// LOD0 alone.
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

/// What the renderer makes of a mesh's indices at load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Making {
    /// Coarser levels made, and the depth chain.
    pub levels: bool,
    /// The camera's LOD0 reordered for the vertex cache too.
    pub reorder: bool,
}

impl Making {
    /// Each mesh as given.
    pub const NONE: Making = Making {
        levels: false,
        reorder: false,
    };
}

/// Which chain is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum For {
    /// The camera's: attribute seams kept, and the borders too when `locked`.
    Camera { locked: bool },
    /// The depth-only passes': from indices welded by position (`welded`).
    Depth,
}

/// One index list's levels as made: each level's indices (LOD0 first) and error, and the corners
/// it uses.
#[derive(Debug, PartialEq)]
pub(crate) struct Made {
    pub indices: Vec<Vec<u32>>,
    pub errors: Vec<f32>,
    pub vertices: Vec<u32>,
}

impl Made {
    /// Laid out in one index list: the chain, with `at(k)` where level k starts.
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

/// How many of `vertices` corners `indices` uses.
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

/// Each corner's first fellow at the same place (itself when it is the first): the corners
/// welded by position, -0 and 0 alike.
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

/// `indices` with each corner turned to its first fellow at the same place (`weld`).
pub(crate) fn welded(indices: &[u32], weld: &[u32]) -> Vec<u32> {
    indices.iter().map(|&i| weld[i as usize]).collect()
}

/// `indices` (a triangle list over `vertices` corners), its triangles reordered for the vertex
/// cache when `reorder` (each wound as it was), else as they are.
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

/// A chain of `indices` (a triangle list over `vertices`, bounded by a sphere of `radius`; for
/// the depth chain, already welded): LOD0 and its coarser levels.
pub(crate) fn make(
    vertices: &[Vertex],
    indices: &[u32],
    radius: f32,
    making: Making,
    chain: For,
) -> Made {
    let n = vertices.len();
    let triangles = indices.len() / 3;
    // The depth chain's order changes nothing drawn: always reordered; as are coarser levels
    // (below), drawn only far from the eye.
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
            if locked {
                options |= meshoptimizer::SIMPLIFY_LOCK_BORDER;
            }
            CAMERA_MOST_ERROR
        }
        For::Depth => DEPTH_MOST_ERROR,
    };
    let most_error = radius * share;
    let source = made.indices[0].clone();
    let mut out = vec![0u32; source.len()];
    while made.indices.len() < MAX_LEVELS {
        let last = made.indices.last().map_or(0, Vec::len);
        let target = ((last as f32 * STEP) as usize / 3) * 3;
        let mut error = 0.0f32;
        let Ok(count) = meshoptimizer::simplify(
            &mut out,
            &source,
            source.len(),
            positions,
            n,
            stride,
            target,
            most_error,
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
        let last_error = made.errors.last().copied().unwrap_or(0.0);
        made.vertices.push(corners_used(&level, n));
        made.indices.push(level);
        // Each level errs at least as much as the last: `pick` stops at the first too coarse.
        made.errors.push(error.max(last_error));
    }
    made
}

/// What a pass allows a level to stray, and which items it leaves out for being too small to
/// show (ADR 0051). Read every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodSettings {
    /// Whether levels are chosen: off, every item is drawn at LOD0 (the levels are kept).
    pub select: bool,
    /// The camera's passes: the most a level may stray from LOD0, in pixels at the item's
    /// nearest point.
    pub pixels: f32,
    /// A sun cascade: the most a caster's level may stray, in the cascade's texels (its depth
    /// bias holds off half a texel and more, `shaders/shadows.wgsl`).
    pub texels: f32,
    /// A sun cascade leaves out a caster whose bounding sphere is narrower than this many of
    /// its texels: its shadow would be under a texel of the map. 0 leaves none out.
    pub cull_texels: f32,
    /// The nearest this many cascades draw every caster at its depth chain's LOD0 (the same
    /// depth as before, from welded corners) and leave none out: the shadows near the eye are
    /// exactly what they were.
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
    /// Nothing chosen or left out: every item at LOD0, as before levels.
    pub const OFF: LodSettings = LodSettings {
        select: false,
        pixels: 0.0,
        texels: 0.0,
        cull_texels: 0.0,
        exact_cascades: crate::CASCADES as u8,
    };

    /// The defaults, or as `SHOAL_LOD=0` (off) and `SHOAL_LOD_PIXELS`, `SHOAL_LOD_TEXELS`,
    /// `SHOAL_LOD_CULL_TEXELS`, `SHOAL_LOD_EXACT_CASCADES` set them.
    pub fn from_env() -> LodSettings {
        if crate::env_off("SHOAL_LOD") {
            return LodSettings::OFF;
        }
        let number = |name: &str, or: f32| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(or)
        };
        let d = LodSettings::default();
        LodSettings {
            select: true,
            pixels: number("SHOAL_LOD_PIXELS", d.pixels),
            texels: number("SHOAL_LOD_TEXELS", d.texels),
            cull_texels: number("SHOAL_LOD_CULL_TEXELS", d.cull_texels),
            exact_cascades: number("SHOAL_LOD_EXACT_CASCADES", f32::from(d.exact_cascades))
                .min(crate::CASCADES as f32) as u8,
        }
    }
}

/// What a frame's passes choose levels by: the camera's eye and pixels per metre at a metre's
/// distance, and each cascade's texel across in metres.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Choosing {
    pub settings: LodSettings,
    pub eye: glam::Vec3,
    pub pixels_per_metre: f32,
    pub texels: [f32; crate::CASCADES],
}

/// What one pass does with an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Drawn at this level.
    Level(u8),
    /// Left out: too small for the pass to show.
    Out,
}

impl Choosing {
    /// Pass `p` (0 the camera's, 1 + c cascade c) over an item whose world sphere is `sphere`,
    /// drawing a mesh whose own sphere's radius is `radius` with levels `chain`; `fixed` (a wire)
    /// is always drawn at LOD0.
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

/// A cascade's texel across, in metres, from its orthographic view-projection: x spans
/// 2 / |row 0| (as `shaders/shadows.wgsl`'s `cascade_texel`).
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

    /// Each triangle of `indices`, turned to start at its least corner, sorted: the same set
    /// of triangles, each wound as it was, whatever their order.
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
        assert_eq!(
            off.indices,
            vec![ball.indices.clone()],
            "untouched when off"
        );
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
        // A faceted ball: welded, it simplifies where its seams kept it whole.
        let mut ball = MeshData::sphere(1.0, 24, 48);
        let faceted: Vec<Vertex> = ball
            .indices
            .iter()
            .map(|&i| ball.vertices[i as usize])
            .collect();
        ball.indices = (0..faceted.len() as u32).collect();
        ball.vertices = faceted;
        let seams = make(&ball.vertices, &ball.indices, 1.0, making(), CAMERA);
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
