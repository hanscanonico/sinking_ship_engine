//! A working man's braces made anew on the clothes under them, once for each figure as it is
//! loaded (ADR 0032).
//!
//! The figures' `Braces` (made by the Unity repo's `tools/figures/dress.py`) are two flat
//! ribbons cast onto the shirt in its T-pose: a row of two corners 34 mm apart every 3 cm up
//! each strap, the pair lifted 9 mm off the shirt along its normal at the row's middle (the lift
//! meant for the shirt's front, used all the way), each corner given the skin of the shirt corner
//! nearest the row's middle. So they stood 9 to 16 mm off the cloth in every pose, ran straight
//! from row to row across its folds and over its edges, and stopped 2 to 5 cm short of the
//! trousers. On the stout and the slight figures some rays went in through gaps in the shirt
//! and the rows are joined out of their order: sheets 40 cm long run from the small of the back
//! through the body to the shoulder.
//!
//! So each strap is cast again here along the path `dress.py` took ([`WAIST`], [`CHEST`], the
//! strap's way across the chest and back), onto the clothes as the game has them ([`UNDER`]),
//! from the trousers' waistband in front ([`LAP`] under its top, where braces button on), up,
//! over the shoulder and down to the waistband behind: a row every [`ROW`] of it at most. Each
//! corner is then laid on the outermost of the clothes under it, [`LIFT`] off them along their
//! normal there, with that normal and with the clothes' own skin at that very point: their
//! three corners' weights blended as the point lies between them. The near strap has each quad
//! split in four [`SPLITS`] times, the corners so made settled onto the folds as a taut strap
//! lies ([`settle`]); the far figure's ([`FAR_BRACES`]) is the rows as cast. Only the file's
//! material for the braces is kept. All of it is plain arithmetic in a fixed order: the same
//! files make the same braces every time.

use glam::{Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart};
use shoal_render::SkinnedVertex;
use std::collections::HashMap;

/// The part made anew, and its thinned mesh, made here too.
pub const BRACES: &str = "Braces";
pub const FAR_BRACES: &str = "Braces_LOD1";

/// The parts braces are worn over: the hand's shirt and trousers, the front closing the
/// shirt's neck and the band round it.
pub const UNDER: [&str; 3] = ["Hand", "HandFront", "HandBand"];

/// How far a strap's corner stands off the clothes, metres: about a strap's thickness.
pub const LIFT: f32 = 0.0025;

/// The same for the far figure's braces, whose shirt is thinned too.
pub const FAR_LIFT: f32 = 0.004;

/// How many times each quad of a near strap is split in four: a 3 cm by 34 mm quad into
/// sixteen of 8 mm.
pub const SPLITS: usize = 2;

/// How far below the trousers' top a strap's end reaches, metres: over the waistband.
pub const LAP: f32 = 0.015;

/// How far under the line between its laid neighbours a split corner follows the clothes down
/// into a fold, metres; over a deeper drop it is left on the line, as a taut strap bridges it.
pub const DIP: f32 = 0.006;

/// The path `dress.py` cast the braces along, in the figure's own space (+Y up, +Z ahead, +X
/// its left), metres: up the front from the waist to the chest, a strap's middle `FRONT_X`
/// off the figure's middle at the waist and `FRONT_X + FRONT_OUT` at the chest; over the
/// shoulder round a line across the body at the chest's height, `SHOULDER_X` (and up to
/// `SHOULDER_OUT` more over the top) off its middle; down the back from there, coming in by
/// `BACK_IN` to the waist.
pub const WAIST: f32 = 1.045;
pub const CHEST: f32 = 1.30;
const FRONT_X: f32 = 0.070;
const FRONT_OUT: f32 = 0.022;
const SHOULDER_X: f32 = 0.092;
const SHOULDER_OUT: f32 = 0.004;
const BACK_IN: f32 = 0.062;

/// How many steps the path takes over the shoulder, a half turn.
const OVER: usize = 18;

/// How wide a strap is, metres.
pub const WIDTH: f32 = 0.034;

/// How far apart a strap's rows are up its front and down its back at most, metres.
pub const ROW: f32 = 0.03;

/// How far either way across from a strap's end the trousers' top under it is looked for.
const WAIST_REACH: f32 = 0.025;

/// How far a middle of the path may stand from the last for each step of it since, metres: a
/// row or a step over the shoulder is 3 cm.
const MOST_STEP: f32 = 0.045;

/// How far from the figure the path's rays start, metres.
const FAR_OFF: f32 = 1.0;

/// How far either side of a corner, along its normal, the clothes under it are looked for.
const REACH: f32 = 0.045;

/// The side of the cells the clothes' triangles are sorted into, metres.
const CELL: f32 = 0.02;

/// What the trousers' materials are named after their outfit's ("Hand.Trousers").
const TROUSERS: &str = ".Trousers";

/// Makes a figure's braces anew on the clothes under them, near and far: whether it had
/// braces and clothes to make them on.
pub fn lay_braces(figure: &mut Figure) -> bool {
    let Some(braces) = figure.parts.iter().position(|p| p.name == BRACES) else {
        return false;
    };
    let under: Vec<&FigurePart> = figure
        .parts
        .iter()
        .filter(|p| UNDER.contains(&p.name.as_str()))
        .collect();
    if under.is_empty() {
        return false;
    }
    let clothes = Clothes::new(&under);
    let waist: Vec<Vec3> = under
        .iter()
        .filter(|p| {
            p.material
                .and_then(|m| figure.materials.get(m))
                .is_some_and(|m| m.name.ends_with(TROUSERS))
        })
        .flat_map(|p| p.vertices.iter().map(|v| Vec3::from(v.base.pos)))
        .collect();
    let Some(like) = figure.parts[braces].vertices.first().copied() else {
        return false;
    };
    let (vertices, indices) = straps(&clothes, &waist, like);
    if indices.is_empty() {
        return false;
    }

    let far_vertices = lay(&vertices, &clothes, FAR_LIFT);
    let far_indices = outward(&far_vertices, &indices);
    let mut near_vertices = lay(&vertices, &clothes, LIFT);
    let mut near_indices = indices;
    for _ in 0..SPLITS {
        let laid = near_vertices.len();
        (near_vertices, near_indices) = split(&near_vertices, &near_indices);
        settle(&mut near_vertices[laid..], &clothes, LIFT);
    }
    let near_indices = outward(&near_vertices, &near_indices);

    let material = figure.parts[braces].material;
    let made = &mut figure.parts[braces];
    made.vertices = near_vertices;
    made.indices = near_indices;
    made.morphs.clear();
    let far = FigurePart {
        name: FAR_BRACES.to_owned(),
        vertices: far_vertices,
        indices: far_indices,
        material,
        morphs: Vec::new(),
    };
    match figure.parts.iter().position(|p| p.name == FAR_BRACES) {
        Some(at) => figure.parts[at] = far,
        None => figure.parts.push(far),
    }
    true
}

/// The middle of a strap: where it meets the clothes, and their normal there.
#[derive(Clone, Copy, Debug)]
struct Middle {
    at: Vec3,
    normal: Vec3,
}

/// Both straps, as rows of two corners across each, cast onto the clothes along `dress.py`'s
/// path from the waistband in front to the waistband behind, and their quads: each corner made
/// like `like` (the file's own braces' first corner), its normal the clothes', its cloth laid
/// out in metres (across, along).
pub fn straps(
    clothes: &Clothes,
    waist: &[Vec3],
    like: SkinnedVertex,
) -> (Vec<SkinnedVertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for side in [-1.0f32, 1.0] {
        let middles = path(clothes, waist, side);
        if middles.len() < 2 {
            continue;
        }
        let first = vertices.len() as u32;
        let mut along = 0.0;
        for (at, middle) in middles.iter().enumerate() {
            let before = middles[at.saturating_sub(1)].at;
            let after = middles[(at + 1).min(middles.len() - 1)].at;
            if at > 0 {
                along += middle.at.distance(middles[at - 1].at);
            }
            let ahead = (after - before).normalize_or(Vec3::Y);
            let across = ahead.cross(middle.normal).normalize_or(Vec3::X);
            for (share, u) in [(-0.5f32, 0.0f32), (0.5, WIDTH)] {
                let mut corner = like;
                corner.base.pos = (middle.at + across * (WIDTH * share)).into();
                corner.base.normal = middle.normal.into();
                corner.base.tangent = [across.x, across.y, across.z, 1.0];
                corner.base.uv = [u, along];
                vertices.push(corner);
            }
        }
        for row in 0..middles.len() as u32 - 1 {
            let (left, right) = (first + row * 2, first + row * 2 + 1);
            let (next_left, next_right) = (left + 2, right + 2);
            indices.extend_from_slice(&[left, right, next_right, left, next_right, next_left]);
        }
    }
    let indices = outward(&vertices, &indices);
    (vertices, indices)
}

/// The middles of one strap (side: -1 its right, 1 its left), in order from the waistband in
/// front, up, over the shoulder and down to the waistband behind: each the outermost of the
/// clothes met by a ray at the path from outside, as `dress.py` cast them. A ray that meets
/// none is passed over.
fn path(clothes: &Clothes, waist: &[Vec3], side: f32) -> Vec<Middle> {
    // A ray that slipped past the clothes' edges to some piece of them deep within comes back
    // further from the path's last middle than its steps since could carry it: passed over.
    let mut kept: Vec<Middle> = Vec::new();
    let mut steps = 1.0;
    for hit in rays(clothes, waist, side) {
        match (hit, kept.last()) {
            (Some((middle, _)), Some(last)) if last.at.distance(middle.at) > MOST_STEP * steps => {
                steps += 1.0;
            }
            (Some((middle, _)), _) => {
                kept.push(middle);
                steps = 1.0;
            }
            (None, _) => steps += 1.0,
        }
    }
    kept
}

/// What each ray along the path met, in order.
fn rays(clothes: &Clothes, waist: &[Vec3], side: f32) -> Vec<Option<(Middle, Found)>> {
    // The first of the clothes the ray meets, seen from outside; a ray that meets them first
    // from within came in through a gap (where the shirt is open under its front, or between
    // its front and the band at its neck) and is passed over.
    let cast = |from: Vec3, to: Vec3| -> Option<(Middle, Found)> {
        let way = (to - from).normalize();
        let found = clothes.cast(from, way, from.distance(to) * 2.0, None)?;
        if !clothes.outside(&found, way) {
            return None;
        }
        let (at, normal) = clothes.point(&found);
        Some((Middle { at, normal }, found))
    };
    let front_x = |y: f32| side * (FRONT_X + FRONT_OUT * ((y - WAIST) / (CHEST - WAIST)).max(0.0));
    let back_x = |y: f32| side * (SHOULDER_X - BACK_IN * ((CHEST - y) / (CHEST - WAIST)).min(1.0));
    // Each end as low as the waistband under it; the waist where there are no trousers.
    let end = |x: f32, ahead: f32| {
        waist
            .iter()
            .filter(|w| (w.x - x).abs() < WAIST_REACH && w.z * ahead > 0.0)
            .map(|w| w.y - LAP)
            .reduce(f32::max)
            .unwrap_or(WAIST)
            .min(WAIST)
    };
    let low_front = end(front_x(WAIST), 1.0);
    let low_back = end(back_x(WAIST), -1.0);
    let heights = |low: f32| {
        let rows = ((CHEST - low) / ROW).ceil().max(1.0) as usize;
        (0..=rows).map(move |row| low + (CHEST - low) * row as f32 / rows as f32)
    };

    let mut middles = Vec::new();
    for y in heights(low_front) {
        let x = front_x(y);
        middles.push(cast(Vec3::new(x, y, FAR_OFF), Vec3::new(x, y, 0.0)));
    }
    for step in 1..OVER {
        let turn = std::f32::consts::PI * step as f32 / OVER as f32;
        let x = side * (SHOULDER_X + SHOULDER_OUT * turn.sin());
        let pivot = Vec3::new(x, CHEST, 0.0);
        let away = Vec3::new(0.0, turn.sin(), turn.cos());
        middles.push(cast(pivot + away * FAR_OFF, pivot));
    }
    let mut back: Vec<f32> = heights(low_back).collect();
    back.reverse();
    for y in back {
        let x = back_x(y);
        middles.push(cast(Vec3::new(x, y, -FAR_OFF), Vec3::new(x, y, 0.0)));
    }
    middles
}

/// One corner of the clothes: where it is, its normal and its skin.
#[derive(Clone, Copy, Debug)]
struct Corner {
    pos: Vec3,
    normal: Vec3,
    joints: [u32; 4],
    weights: [f32; 4],
}

/// Where on the clothes a point was found: the triangle and the point's share of each of its
/// corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub triangle: usize,
    pub shares: [f32; 3],
}

/// The clothes a strap is laid on, as one soup of triangles sorted into cells.
pub struct Clothes {
    corners: Vec<Corner>,
    triangles: Vec<[u32; 3]>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

fn cell_of(p: Vec3) -> [i32; 3] {
    let c = (p / CELL).floor();
    [c.x as i32, c.y as i32, c.z as i32]
}

impl Clothes {
    /// The parts' corners and triangles as they stand (in the bind pose, or posed when the
    /// parts given are).
    pub fn new(parts: &[&FigurePart]) -> Clothes {
        let mut corners = Vec::new();
        let mut triangles = Vec::new();
        for part in parts {
            let base = corners.len() as u32;
            corners.extend(part.vertices.iter().map(|v| Corner {
                pos: Vec3::from(v.base.pos),
                normal: Vec3::from(v.base.normal),
                joints: v.joints,
                weights: v.weights,
            }));
            triangles.extend(
                part.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| [base + t[0], base + t[1], base + t[2]]),
            );
        }
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (at, t) in triangles.iter().enumerate() {
            let [a, b, c] = t.map(|i| corners[i as usize].pos);
            let (low, high) = (cell_of(a.min(b).min(c)), cell_of(a.max(b).max(c)));
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    for z in low[2]..=high[2] {
                        cells.entry([x, y, z]).or_default().push(at as u32);
                    }
                }
            }
        }
        Clothes {
            corners,
            triangles,
            cells,
        }
    }

    fn corners_of(&self, triangle: usize) -> [Corner; 3] {
        self.triangles[triangle].map(|i| self.corners[i as usize])
    }

    /// The triangles in the cells a box between two points touches, each once.
    fn near(&self, low: Vec3, high: Vec3) -> Vec<u32> {
        let (low, high) = (cell_of(low), cell_of(high));
        let mut found = Vec::new();
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    if let Some(cell) = self.cells.get(&[x, y, z]) {
                        found.extend_from_slice(cell);
                    }
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The first of the clothes met going from a point along a way, within a length: of those
    /// seen from outside (their normal there against the way) when `outside` is so, of those
    /// seen from within when it is not, of any when it is none.
    pub fn cast(&self, from: Vec3, way: Vec3, length: f32, outside: Option<bool>) -> Option<Found> {
        let to = from + way * length;
        let mut best: Option<(f32, Found)> = None;
        for at in self.near(from.min(to), from.max(to)) {
            let [a, b, c] = self.corners_of(at as usize).map(|c| c.pos);
            let Some((t, u, v)) = ray_triangle(from, way, a, b, c) else {
                continue;
            };
            if t < 0.0 || t > length || best.is_some_and(|(nearest, _)| t >= nearest) {
                continue;
            }
            let found = Found {
                triangle: at as usize,
                shares: [1.0 - u - v, u, v],
            };
            if outside.is_some_and(|outside| self.outside(&found, way) != outside) {
                continue;
            }
            best = Some((t, found));
        }
        best.map(|(_, found)| found)
    }

    /// Whether a found point of the clothes is seen from outside going along a way: their
    /// normal there against it.
    pub fn outside(&self, found: &Found, way: Vec3) -> bool {
        self.point(found).1.dot(way) < 0.0
    }

    /// The point of the clothes nearest a point, looked for within a few cells of it.
    pub fn nearest(&self, p: Vec3) -> Option<(Found, f32)> {
        for reach in 1..=4 {
            let round = Vec3::splat(CELL * reach as f32);
            let mut best: Option<(f32, Found)> = None;
            for at in self.near(p - round, p + round) {
                let [a, b, c] = self.corners_of(at as usize).map(|c| c.pos);
                let shares = closest_shares(p, a, b, c);
                let distance = p.distance(a * shares[0] + b * shares[1] + c * shares[2]);
                if best.is_none_or(|(nearest, _)| distance < nearest) {
                    best = Some((
                        distance,
                        Found {
                            triangle: at as usize,
                            shares,
                        },
                    ));
                }
            }
            if let Some((distance, found)) = best {
                if distance <= CELL * reach as f32 {
                    return Some((found, distance));
                }
            }
        }
        None
    }

    /// Where a found point is, and the clothes' normal there (its corners' blended, or its
    /// triangle's where those cancel).
    pub fn point(&self, found: &Found) -> (Vec3, Vec3) {
        let corners = self.corners_of(found.triangle);
        let [s0, s1, s2] = found.shares;
        let pos = corners[0].pos * s0 + corners[1].pos * s1 + corners[2].pos * s2;
        let face = (corners[1].pos - corners[0].pos)
            .cross(corners[2].pos - corners[0].pos)
            .normalize_or(Vec3::Y);
        let normal = (corners[0].normal * s0 + corners[1].normal * s1 + corners[2].normal * s2)
            .normalize_or(face);
        (pos, normal)
    }

    /// The clothes' skin at a found point: its corners' joints, each weighed by the corner's
    /// weight for it and the point's share of the corner, the four heaviest kept and made to
    /// sum to one.
    pub fn skin(&self, found: &Found) -> ([u32; 4], [f32; 4]) {
        let mut sum: Vec<(u32, f32)> = Vec::with_capacity(12);
        for (corner, share) in self.corners_of(found.triangle).iter().zip(found.shares) {
            for (&joint, &weight) in corner.joints.iter().zip(&corner.weights) {
                let weight = weight * share.max(0.0);
                if weight <= 0.0 {
                    continue;
                }
                match sum.iter_mut().find(|(j, _)| *j == joint) {
                    Some((_, w)) => *w += weight,
                    None => sum.push((joint, weight)),
                }
            }
        }
        sum.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        sum.truncate(4);
        let total: f32 = sum.iter().map(|(_, w)| w).sum();
        let mut joints = [0; 4];
        let mut weights = [0.0; 4];
        if total <= 0.0 {
            let first = self.corners_of(found.triangle)[0];
            return (first.joints, first.weights);
        }
        for (at, (joint, weight)) in sum.into_iter().enumerate() {
            joints[at] = joint;
            weights[at] = weight / total;
        }
        (joints, weights)
    }
}

/// Where a ray from a point along a way meets a triangle, either face: how far along, and the
/// point's shares of the second and third corners (Möller and Trumbore's).
fn ray_triangle(from: Vec3, way: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<(f32, f32, f32)> {
    let (ab, ac) = (b - a, c - a);
    let p = way.cross(ac);
    let det = ab.dot(p);
    // A ray along a triangle's face, or a triangle with no face, meets nothing.
    if det.abs() <= 1e-4 * ab.length() * ac.length() {
        return None;
    }
    let inverse = 1.0 / det;
    let s = from - a;
    let u = s.dot(p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(ab);
    let v = way.dot(q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some((ac.dot(q) * inverse, u, v))
}

/// The shares of a triangle's corners of its point nearest a point (Ericson's
/// closest point on a triangle).
fn closest_shares(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> [f32; 3] {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let denominator = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denominator, vc * denominator);
    [1.0 - v - w, v, w]
}

/// A strap's corners laid on the clothes: each cast along its own normal onto the outermost
/// of them (or, where none is met, the nearest), put a lift off them along their normal there,
/// with that normal and their skin at that point. A corner with no clothes near is left be.
pub fn lay(vertices: &[SkinnedVertex], clothes: &Clothes, lift: f32) -> Vec<SkinnedVertex> {
    vertices
        .iter()
        .map(|vertex| match under(vertex, clothes) {
            Some(found) => laid_on(vertex, clothes, &found, lift),
            None => *vertex,
        })
        .collect()
}

/// The corners a split made, settled onto the clothes as a taut strap lies: down onto them
/// where they are at most [`DIP`] under the line between the corners laid either side (a
/// fold), out of them where they stand over it, and left on that line over anything deeper
/// (the edge of the shirt's front, a step), carried there by the clothes under them.
pub fn settle(vertices: &mut [SkinnedVertex], clothes: &Clothes, lift: f32) {
    for vertex in vertices {
        let Some(found) = under(vertex, clothes) else {
            continue;
        };
        let (on, normal) = clothes.point(&found);
        let out = Vec3::from(vertex.base.normal);
        let over = (Vec3::from(vertex.base.pos) - on).dot(if normal.dot(out) < 0.0 {
            -normal
        } else {
            normal
        });
        if over <= lift + DIP {
            *vertex = laid_on(vertex, clothes, &found, lift);
        } else {
            (vertex.joints, vertex.weights) = clothes.skin(&found);
        }
    }
}

/// Where the clothes are under a strap's corner: cast along its own normal onto the outermost
/// of them within [`REACH`] either side of it, or else the point of them nearest it.
fn under(vertex: &SkinnedVertex, clothes: &Clothes) -> Option<Found> {
    let at = Vec3::from(vertex.base.pos);
    let out = Vec3::from(vertex.base.normal).normalize_or(Vec3::Z);
    clothes
        .cast(at + out * REACH, -out, REACH * 2.0, Some(true))
        .or_else(|| clothes.nearest(at).map(|(found, _)| found))
}

/// A strap's corner put a lift off the clothes at a point of them, along their normal there
/// (turned to the corner's side), with that normal and their skin.
fn laid_on(vertex: &SkinnedVertex, clothes: &Clothes, found: &Found, lift: f32) -> SkinnedVertex {
    let out = Vec3::from(vertex.base.normal);
    let (on, mut normal) = clothes.point(found);
    if normal.dot(out) < 0.0 {
        normal = -normal;
    }
    let (joints, weights) = clothes.skin(found);
    let tangent = Vec3::from_slice(&vertex.base.tangent[..3]);
    let tangent =
        (tangent - normal * normal.dot(tangent)).normalize_or(normal.any_orthonormal_vector());
    let mut laid = *vertex;
    laid.base.pos = (on + normal * lift).into();
    laid.base.normal = normal.into();
    laid.base.tangent = [tangent.x, tangent.y, tangent.z, vertex.base.tangent[3]];
    laid.joints = joints;
    laid.weights = weights;
    laid
}

/// A mesh's triangles each wound to face the way its corners' normals do, out of the clothes,
/// so that none is a back face to the eye outside.
pub fn outward(vertices: &[SkinnedVertex], indices: &[u32]) -> Vec<u32> {
    let at = |i: u32| &vertices[i as usize].base;
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(at(i).pos));
            let out: Vec3 = t.iter().map(|&i| Vec3::from(at(i).normal)).sum();
            if (b - a).cross(c - a).dot(out) < 0.0 {
                [t[0], t[2], t[1]]
            } else {
                [t[0], t[1], t[2]]
            }
        })
        .collect()
}

/// A mesh with each triangle split in four at its sides' middles, each middle made once.
pub fn split(vertices: &[SkinnedVertex], indices: &[u32]) -> (Vec<SkinnedVertex>, Vec<u32>) {
    let mut out = vertices.to_vec();
    let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
    let mut middle = |a: u32, b: u32, out: &mut Vec<SkinnedVertex>| -> u32 {
        let key = (a.min(b), a.max(b));
        if let Some(&at) = middles.get(&key) {
            return at;
        }
        let (va, vb) = (&vertices[key.0 as usize], &vertices[key.1 as usize]);
        let mut made = *va;
        made.base.pos = ((Vec3::from(va.base.pos) + Vec3::from(vb.base.pos)) * 0.5).into();
        made.base.normal = (Vec3::from(va.base.normal) + Vec3::from(vb.base.normal))
            .normalize_or(Vec3::from(va.base.normal))
            .into();
        let tangent = (Vec3::from_slice(&va.base.tangent[..3])
            + Vec3::from_slice(&vb.base.tangent[..3]))
        .normalize_or(Vec3::from_slice(&va.base.tangent[..3]));
        made.base.tangent = [tangent.x, tangent.y, tangent.z, va.base.tangent[3]];
        made.base.uv = ((Vec2::from(va.base.uv) + Vec2::from(vb.base.uv)) * 0.5).into();
        let at = out.len() as u32;
        out.push(made);
        middles.insert(key, at);
        at
    };
    let mut triangles = Vec::with_capacity(indices.len() * 4);
    for t in indices.as_chunks::<3>().0 {
        let (a, b, c) = (t[0], t[1], t[2]);
        let ab = middle(a, b, &mut out);
        let bc = middle(b, c, &mut out);
        let ca = middle(c, a, &mut out);
        triangles.extend_from_slice(&[a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca]);
    }
    (out, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::{palette_into, Bones};
    use drawing::figure_look::{self, FigureLook};
    use drawing::figure_sway::Bend;
    use glam::{Mat4, Quat};
    use shoal_asset::figure::load_figure;
    use std::sync::OnceLock;

    /// The men's figures, by their files' names: as the file has them, and with their braces
    /// laid. Each loaded once.
    fn men() -> &'static [(String, Figure, Figure)] {
        static MEN: OnceLock<Vec<(String, Figure, Figure)>> = OnceLock::new();
        MEN.get_or_init(|| {
            crate::people::figure_paths()
                .iter()
                .enumerate()
                .filter(|(at, _)| !figure_look::woman_of(*at))
                .map(|(_, path)| {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let figure =
                        load_figure(path).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                    let mut laid = figure.clone();
                    assert!(lay_braces(&mut laid), "{name}: no braces laid");
                    (name, figure, laid)
                })
                .collect()
        })
    }

    fn part<'a>(figure: &'a Figure, name: &str) -> &'a FigurePart {
        figure
            .parts
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    }

    fn under(figure: &Figure) -> Vec<&FigurePart> {
        figure
            .parts
            .iter()
            .filter(|p| UNDER.contains(&p.name.as_str()))
            .collect()
    }

    /// A part's corners moved by a palette, as the skinned shader moves them.
    fn posed(part: &FigurePart, palette: &[Mat4]) -> FigurePart {
        let mut out = part.clone();
        for v in &mut out.vertices {
            let skin = v
                .joints
                .iter()
                .zip(v.weights)
                .fold(Mat4::ZERO, |m, (&j, w)| m + palette[j as usize] * w);
            v.base.pos = skin.transform_point3(Vec3::from(v.base.pos)).into();
            v.base.normal = skin
                .transform_vector3(Vec3::from(v.base.normal))
                .normalize_or(Vec3::Y)
                .into();
        }
        out
    }

    /// How a strap's points stand on the clothes: the middle, the 95th hundredth and the most
    /// of how far each is off them, and the most of the clothes over any (cast out along its
    /// normal: cloth come through the strap), metres.
    #[derive(Clone, Copy, Debug)]
    struct Stand {
        middle: f32,
        most_of_95: f32,
        most: f32,
        through: f32,
        /// How many points have cloth over them, and where the deepest is.
        covered: usize,
        deepest: Vec3,
    }

    impl std::fmt::Display for Stand {
        fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(
                f,
                "{:.1} mm off, 95% within {:.1} mm, at most {:.1} mm; cloth over {} by up to \
                 {:.1} mm (at {:?} mm)",
                self.middle * 1e3,
                self.most_of_95 * 1e3,
                self.most * 1e3,
                self.covered,
                self.through * 1e3,
                (self.deepest * 1e3).round()
            )
        }
    }

    fn stand(points: &[(Vec3, Vec3)], clothes: &Clothes) -> Stand {
        let mut offs: Vec<f32> = Vec::with_capacity(points.len());
        let mut through: f32 = 0.0;
        let mut covered = 0;
        let mut deepest = Vec3::ZERO;
        for &(p, normal) in points {
            let (_, distance) = clothes.nearest(p).expect("clothes near the strap");
            offs.push(distance);
            // Any of the clothes over the point (seen from it, their inside), out to a centimetre.
            if let Some(found) = clothes.cast(p, normal.normalize_or(Vec3::Y), 0.01, Some(false)) {
                let (on, _) = clothes.point(&found);
                if on.distance(p) > 0.001 {
                    covered += 1;
                }
                if on.distance(p) > through {
                    through = on.distance(p);
                    deepest = p;
                }
            }
        }
        offs.sort_by(f32::total_cmp);
        Stand {
            middle: offs[offs.len() / 2],
            most_of_95: offs[offs.len() * 95 / 100],
            most: offs[offs.len() - 1],
            through,
            covered,
            deepest,
        }
    }

    /// A strap's corners, and the middle of each of its triangles, with their normals.
    fn corners(strap: &FigurePart) -> Vec<(Vec3, Vec3)> {
        strap
            .vertices
            .iter()
            .map(|v| (Vec3::from(v.base.pos), Vec3::from(v.base.normal)))
            .collect()
    }

    fn middles(strap: &FigurePart) -> Vec<(Vec3, Vec3)> {
        strap
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] =
                    [0, 1, 2].map(|k| Vec3::from(strap.vertices[t[k] as usize].base.pos));
                ((a + b + c) / 3.0, (b - a).cross(c - a))
            })
            .collect()
    }

    #[test]
    fn the_braces_lie_on_the_clothes_in_the_bind_pose() {
        for (name, file, laid) in men() {
            let clothes = Clothes::new(&under(laid));
            let was = stand(&corners(part(file, BRACES)), &clothes);
            let now = stand(&corners(part(laid, BRACES)), &clothes);
            let flat = stand(&middles(part(laid, BRACES)), &clothes);
            println!("{name}: the file's braces {was}\n  laid {now}\n  their middles {flat}");
            assert!(was.middle > 0.008, "{name}: the file's braces stood {was}");
            assert!(now.middle <= LIFT + 0.0002, "{name}: {now}");
            assert!(now.most_of_95 <= LIFT + 0.0005, "{name}: {now}");
            // Bridging the step from the shirt's front to the shoulder at most.
            assert!(now.most <= 0.03, "{name}: {now}");
            assert!(
                now.covered * 200 <= corners(part(laid, BRACES)).len(),
                "{name}: {now}"
            );
            assert!(flat.middle <= LIFT + 0.0005, "{name}: {flat}");
            assert!(flat.most_of_95 <= 0.004, "{name}: {flat}");
        }
    }

    #[test]
    fn the_braces_stay_on_the_clothes_as_he_moves() {
        // Both arms up and forward, past the clips' guard, and the back bent with them.
        let up = Bend {
            arms: [
                Quat::from_rotation_z(0.9) * Quat::from_rotation_x(-0.5),
                Quat::from_rotation_z(-0.9) * Quat::from_rotation_x(-0.5),
            ],
            spine: Quat::from_rotation_x(0.35),
            ..Bend::default()
        };
        for (name, file, laid) in men() {
            let bones = Bones::of(&laid.skeleton);
            for clip in ["Brace", "Windup", "Shove", "Climb", "Walk", "Stagger"] {
                let Some(played) = laid.clip(clip) else {
                    continue;
                };
                for bend in [Bend::default(), up] {
                    let mut pose = laid.skeleton.rest_pose();
                    played.sample(played.duration * 0.5, true, &mut pose);
                    crate::people::bend_into(&laid.skeleton, &bones, &bend, &mut pose);
                    let (mut globals, mut palette) = (Vec::new(), Vec::new());
                    palette_into(&laid.skeleton, &pose, &mut globals, &mut palette);
                    let clothes: Vec<FigurePart> =
                        under(laid).iter().map(|p| posed(p, &palette)).collect();
                    let clothes = Clothes::new(&clothes.iter().collect::<Vec<_>>());
                    let was = stand(&corners(&posed(part(file, BRACES), &palette)), &clothes);
                    let now = stand(&corners(&posed(part(laid, BRACES), &palette)), &clothes);
                    let arms = if bend == up { " arms up" } else { "" };
                    println!("{name} {clip}{arms}: the file's {was}\n  laid {now}");
                    let count = corners(part(laid, BRACES)).len();
                    assert!(was.most_of_95 > 0.012, "{name} {clip}{arms}: {was}");
                    assert!(now.middle <= LIFT + 0.0005, "{name} {clip}{arms}: {now}");
                    assert!(now.most_of_95 <= 0.004, "{name} {clip}{arms}: {now}");
                    // A few corners at the straps' outer edges, where the shirt bunches as the
                    // arms come forward, have it come over them.
                    assert!(now.covered * 50 <= count, "{name} {clip}{arms}: {now}");
                    assert!(now.through <= 0.012, "{name} {clip}{arms}: {now}");
                }
            }
        }
    }

    #[test]
    fn each_strap_reaches_down_over_the_waistband() {
        for (name, file, laid) in men() {
            let trousers: Vec<Vec3> = under(laid)
                .iter()
                .filter(|p| {
                    p.material
                        .is_some_and(|m| laid.materials[m].name.ends_with(TROUSERS))
                })
                .flat_map(|p| p.vertices.iter().map(|v| Vec3::from(v.base.pos)))
                .collect();
            let top = trousers.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            let lowest = |p: &FigurePart, front: bool| {
                p.vertices
                    .iter()
                    .map(|v| Vec3::from(v.base.pos))
                    .filter(|p| (p.z > 0.03) == front)
                    .map(|p| p.y)
                    .fold(f32::MAX, f32::min)
            };
            for front in [true, false] {
                let (was, now) = (
                    lowest(part(file, BRACES), front),
                    lowest(part(laid, BRACES), front),
                );
                println!(
                    "{name} {}: the file's braces end {:.0} mm over the trousers' top, laid \
                     {:.0} mm under it",
                    if front { "front" } else { "back" },
                    (was - top) * 1e3,
                    (top - now) * 1e3
                );
                assert!(
                    was > top,
                    "{name}: the file's braces already reached the trousers"
                );
                assert!(now < top - LAP * 0.5, "{name}: the braces end at {now}");
            }
        }
    }

    /// The longest side of any triangle of a mesh, metres.
    fn longest(strap: &FigurePart) -> f32 {
        strap
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .map(|(a, b)| {
                Vec3::from(strap.vertices[a as usize].base.pos)
                    .distance(Vec3::from(strap.vertices[b as usize].base.pos))
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn the_braces_are_whole_split_and_thinned_far() {
        for (name, file, laid) in men() {
            let (was, near, far) = (
                part(file, BRACES),
                part(laid, BRACES),
                part(laid, FAR_BRACES),
            );
            println!(
                "{name}: the file's braces {} triangles, their longest side {:.0} mm; the far's \
                 {}, {:.0} mm; the near's {}, {:.0} mm",
                was.indices.len() / 3,
                longest(was) * 1e3,
                far.indices.len() / 3,
                longest(far) * 1e3,
                near.indices.len() / 3,
                longest(near) * 1e3
            );
            assert_eq!(near.material, was.material, "{name}");
            assert_eq!(far.material, was.material, "{name}");
            assert_eq!(near.indices.len(), far.indices.len() * 16, "{name}");
            // Each strap a row at a time, none run through the body from its back to its
            // shoulder: no side longer than a quad's diagonal over a ray or two passed over.
            assert!(
                longest(far) < 0.12,
                "{name}: a side {} m long",
                longest(far)
            );
            for strap in [near, far] {
                assert!(strap
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < strap.vertices.len()));
                for v in &strap.vertices {
                    let sum: f32 = v.weights.iter().sum();
                    assert!((sum - 1.0).abs() < 1e-4, "{name}: weights sum to {sum}");
                    assert!(v.base.pos.iter().all(|x| x.is_finite()));
                }
                // Every triangle faces out of the body, as the clothes under it do.
                for t in strap.indices.as_chunks::<3>().0 {
                    let [a, b, c] =
                        [0, 1, 2].map(|k| Vec3::from(strap.vertices[t[k] as usize].base.pos));
                    let out: Vec3 = t
                        .iter()
                        .map(|&i| Vec3::from(strap.vertices[i as usize].base.normal))
                        .sum();
                    assert!(
                        (b - a).cross(c - a).dot(out) > 0.0,
                        "{name}: a triangle turned"
                    );
                }
            }
            // A hand in braces wears the whole near and the thinned far.
            let look = (0..figure_look::ROUND)
                .map(FigureLook::new)
                .find(|look| look.braces)
                .expect("a hand in braces");
            let (worn_near, worn_far) = crate::people::worn_parts(laid, &look);
            let named = |worn: &[usize]| -> Vec<&str> {
                worn.iter()
                    .map(|&at| laid.parts[at].name.as_str())
                    .collect()
            };
            assert!(named(&worn_near).contains(&BRACES), "{name}");
            assert!(!named(&worn_near).contains(&FAR_BRACES), "{name}");
            assert!(named(&worn_far).contains(&FAR_BRACES), "{name}");
            assert!(!named(&worn_far).contains(&BRACES), "{name}");
        }
    }

    #[test]
    fn the_braces_are_laid_the_same_every_time() {
        let (_, file, laid) = &men()[0];
        let mut again = file.clone();
        lay_braces(&mut again);
        for name in [BRACES, FAR_BRACES] {
            let (a, b) = (part(laid, name), part(&again, name));
            assert_eq!(a.indices, b.indices);
            assert!(a
                .vertices
                .iter()
                .zip(&b.vertices)
                .all(|(x, y)| bytemuck::bytes_of(x) == bytemuck::bytes_of(y)));
        }
    }

    #[test]
    fn a_figure_without_braces_is_left_be() {
        let mut figure = crate::people::tests::small_figure();
        let before = figure.parts.len();
        assert!(!lay_braces(&mut figure));
        assert_eq!(figure.parts.len(), before);
    }
}
