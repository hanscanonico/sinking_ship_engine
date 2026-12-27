//! A figure's clothes as one surface, and what is borne by its joints on it.

use glam::Vec3;
use shoal_asset::figure::{Figure, FigurePart};
use shoal_render::SkinnedVertex;
use std::collections::HashMap;

pub(crate) const CELL: f32 = 0.02;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Corner {
    pos: Vec3,
    normal: Vec3,
    joints: [u32; 4],
    weights: [f32; 4],
}

/// A point on the clothes, by triangle and barycentric shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub triangle: usize,
    pub shares: [f32; 3],
}

/// One soup of triangles sorted into cells.
pub struct Clothes {
    corners: Vec<Corner>,
    triangles: Vec<[u32; 3]>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

pub(crate) fn cell_of(p: Vec3) -> [i32; 3] {
    let c = (p / CELL).floor();
    [c.x as i32, c.y as i32, c.z as i32]
}

impl Clothes {
    /// As the parts stand: in the bind pose, or posed when they are.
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

    /// `outside`: only faces seen from outside if true, from within if false, any if none.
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

    /// `cast(from, way, length, None).is_some()`, cell by cell along the ray: ten times as quick.
    pub fn meets(&self, from: Vec3, way: Vec3, length: f32) -> bool {
        let mut cell = cell_of(from);
        let along = |axis: usize| way[axis] > 0.0;
        // Metres along the ray to its next cell on each axis, and from one to the one after.
        let mut next: [f32; 3] = std::array::from_fn(|axis| {
            let edge = (cell[axis] + i32::from(along(axis))) as f32 * CELL;
            let metres = (edge - from[axis]) / way[axis];
            if way[axis] == 0.0 {
                f32::INFINITY
            } else {
                metres
            }
        });
        loop {
            let held = self.cells.get(&cell).into_iter().flatten();
            for &at in held {
                let [a, b, c] = self.triangles[at as usize].map(|i| self.corners[i as usize].pos);
                let met = ray_triangle(from, way, a, b, c);
                if met.is_some_and(|(t, ..)| (0.0..=length).contains(&t)) {
                    return true;
                }
            }
            let soonest = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]));
            let Some(axis) = soonest.filter(|&axis| next[axis] <= length) else {
                return false;
            };
            cell[axis] += if along(axis) { 1 } else { -1 };
            next[axis] += CELL / way[axis].abs();
        }
    }

    pub fn outside(&self, found: &Found, way: Vec3) -> bool {
        self.point(found).1.dot(way) < 0.0
    }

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

    /// Position and normal: the corners' blended, or the face's where those cancel.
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

    /// Corners' joints weighed by weight and share, the four heaviest kept, made to sum to one.
    pub fn skin(&self, found: &Found) -> ([u32; 4], [f32; 4]) {
        let mut sum: Vec<(u32, f32)> = Vec::with_capacity(12);
        for (corner, share) in self.corners_of(found.triangle).iter().zip(found.shares) {
            for (&joint, &weight) in corner.joints.iter().zip(&corner.weights) {
                add(&mut sum, joint, weight * share.max(0.0));
            }
        }
        if sum.is_empty() {
            let first = self.corners_of(found.triangle)[0];
            return (first.joints, first.weights);
        }
        heaviest(sum)
    }
}

/// Either face: distance along, second and third corners' shares (Möller and Trumbore's).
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

/// Ericson's closest point on a triangle, as corner shares.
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

pub(crate) type Borne = ([u32; 4], [f32; 4]);

pub(crate) fn cloth(figure: &Figure, takes: impl Fn(&str) -> bool) -> Clothes {
    let parts = figure.parts.iter().filter(|part| takes(&part.name));
    Clothes::new(&parts.collect::<Vec<_>>())
}

pub(crate) fn at(v: &SkinnedVertex) -> Vec3 {
    Vec3::from(v.base.pos)
}

/// `share` of the way from one's bones to the other's, the four heaviest kept.
pub(crate) fn between(one: Borne, other: Borne, share: f32) -> Borne {
    let mut sum: Vec<(u32, f32)> = Vec::with_capacity(8);
    for ((joints, weights), share) in [(one, 1.0 - share), (other, share)] {
        for (joint, weight) in joints.into_iter().zip(weights) {
            add(&mut sum, joint, weight * share);
        }
    }
    heaviest(sum)
}

/// All of them alike.
pub(crate) fn mixed(all: impl Iterator<Item = Borne>) -> Option<Borne> {
    let mut sum = Vec::new();
    for (joints, weights) in all {
        for (joint, weight) in joints.into_iter().zip(weights) {
            add(&mut sum, joint, weight);
        }
    }
    (!sum.is_empty()).then(|| heaviest(sum))
}

pub(crate) fn add(sum: &mut Vec<(u32, f32)>, joint: u32, weight: f32) {
    if weight <= 0.0 {
        return;
    }
    match sum.iter_mut().find(|(j, _)| *j == joint) {
        Some((_, w)) => *w += weight,
        None => sum.push((joint, weight)),
    }
}

/// Of at least one: the four heaviest, made to sum to one.
pub(crate) fn heaviest(mut sum: Vec<(u32, f32)>) -> Borne {
    sum.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    sum.truncate(4);
    let total: f32 = sum.iter().map(|(_, w)| w).sum();
    let mut borne = ([0; 4], [0.0; 4]);
    for (at, (joint, weight)) in sum.into_iter().enumerate() {
        borne.0[at] = joint;
        borne.1[at] = weight / total;
    }
    borne
}

pub(crate) fn bounds<'a>(vertices: impl Iterator<Item = &'a SkinnedVertex>) -> (Vec3, Vec3) {
    vertices.fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), v| {
            let p = Vec3::from(v.base.pos);
            (low.min(p), high.max(p))
        },
    )
}
