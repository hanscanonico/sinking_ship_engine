//! The berg's and its growlers' faces carved out of their models (ADR 0031): the models of
//! tools/models/icebergs.py are smooth and rounded, a few thousand faces; drawn as they are they
//! read as white plastic. Here, once at load and on the CPU, each is cut finer where it is seen
//! (above the sea and a few metres under it, finest at the waterline) and carved into: chiselled
//! flat by fracture planes into facets with sharp edges, crevasses cut down from its top, a notch
//! worn in by the waves at the sea, and its faces roughened. Everything is carved inward, so the
//! drawn berg never reaches further toward her than its shape (`IcebergPlanner::shape`); the
//! spur's blade is left where the planner put it.
//!
//! Each corner carries how its surface curves, for the ice's paint (shoal_render's `Ice`, its
//! fragment stage in ice.wgsl): `CARRIER` plus a number from −1 (deep in a crack or a crease,
//! or a vein of clear blue ice) to 1 (a thin, sharp edge), in its tangent's w. Its `uv` is its
//! place in metres on the axis plane its face lies nearest, its tangent along `u` and the
//! bitangent `n × t` along `v`. Faces are drawn flat across a facet and smooth where they meet
//! at less than `CREASE_DEG`.
//!
//! Deterministic: the same model, size and stream carve the same faces. Each tuning number is a
//! share of the berg's (or growler's) height, so a trawler's berg is carved as a Titanic's.

use crate::mesh_builder::DrawVertex;
use sim::sim_rng::SimRng;
use sim::vec3::Vec3;
use std::collections::{BTreeMap, HashMap};

/// What the paint's fragment stage reads a corner's curve from: its tangent's w is this plus
/// the curve (ice.wgsl's `ICE_CARRIER`).
pub const CARRIER: f32 = 2.0;

/// How finely faces are cut: their longest edge where seen, as a share of the height, on a berg
/// and on a growler; within `SEA_BAND` of the sea half that. Faces deeper than `SEEN_DEPTH` (a
/// share of the height) under the sea are left as modelled.
pub const BERG_EDGE: f64 = 0.022;
pub const GROWLER_EDGE: f64 = 0.05;
pub const SEA_BAND: f64 = 0.06;
pub const SEEN_DEPTH: f64 = 0.25;
/// The most faces a berg and a growler are cut into.
pub const BERG_TRIANGLES: usize = 48_000;
pub const GROWLER_TRIANGLES: usize = 2_000;

/// Fracture planes chiselled into a berg and into a growler: how many, how deep each cuts under
/// the point it is struck at and how far it reaches round it (shares of the height), how far
/// its face leans off the surface there, and the most any point is cut in, in cuts' depths.
pub const BERG_CUTS: usize = 56;
pub const GROWLER_CUTS: usize = 7;
pub const CUT_DEPTH: f64 = 0.05;
pub const CUT_REACH: f64 = 0.28;
pub const CUT_LEAN: f64 = 0.4;
pub const CUT_MOST: f64 = 3.0;

/// Crevasses cut down from a berg's top: how many; how deep into it (a share of its height);
/// how wide, in faces' edges; how far down they run at least and at most, as shares of its
/// height over the sea; and how long each is at most, a share of its height.
pub const CRACKS: usize = 5;
pub const CRACK_DEPTH: f64 = 0.07;
pub const CRACK_WIDTH: f64 = 1.8;
pub const CRACK_RUN_LEAST: f64 = 0.25;
pub const CRACK_RUN_MOST: f64 = 0.8;
pub const CRACK_LENGTH: f64 = 0.6;

/// The notch the waves wear at the waterline: how deep (a share of the height over the sea, at
/// most `NOTCH_MOST` metres); its half-height, a share of the height up to `NOTCH_HALF` metres
/// (never under half a face's edge); and how far over the sea its deepest lies, in half-heights.
pub const NOTCH: f64 = 0.06;
pub const NOTCH_MOST: f64 = 1.6;
pub const NOTCH_SHARE: f64 = 0.025;
pub const NOTCH_HALF: f64 = 0.7;
pub const NOTCH_UP: f64 = 0.3;

/// The faces roughened: how deep at most and how wide its bumps, as shares of the height.
pub const ROUGH: f64 = 0.012;
pub const ROUGH_SIZE: f64 = 0.09;

/// Veins of clear blue ice (meltwater frozen in old crevasses) running through a berg: how
/// many, how wide in faces' edges, how long at most (a share of its height), and how blue
/// (toward −1).
pub const VEINS: usize = 3;
pub const VEIN_WIDTH: f64 = 1.4;
pub const VEIN_LENGTH: f64 = 0.7;
pub const VEIN_BLUE: f64 = 0.6;

/// A corner's curve: the sine its neighbours stand above (a crease) or below (an edge) its plane
/// at which it is −1 or 1. How blue a crevasse and a freshly cut facet are; how much bluer a
/// growler is all over (worn glassy by the waves).
pub const CURVE_FULL: f64 = 0.3;
pub const CRACK_BLUE: f64 = 0.9;
pub const FRESH_BLUE: f64 = 0.05;
pub const GROWLER_BLUE: f64 = 0.2;

/// Faces meeting at more than this are drawn with a sharp edge between them.
pub const CREASE_DEG: f64 = 25.0;

/// The paint's strengths (shoal_render's `Ice`, made by the client): the grain of the snow on
/// it in metres and how much it ruffles the light; how blue its cracks and creases go and how
/// glassy its steep, weathered faces; how high over the sea it is wet, in metres, and how dark
/// there; how much light comes through it; how much what faces up is snow; and its deep blue
/// (linear) and its fresh snow's white (linear, about 0.85 of the light back).
pub const ICE_GRAIN: f32 = 0.05;
pub const ICE_RELIEF: f32 = 1.0;
pub const ICE_BLUE: f32 = 0.85;
pub const ICE_GLAZE: f32 = 0.6;
pub const ICE_BAND: f32 = 1.0;
pub const ICE_WET: f32 = 0.6;
pub const ICE_THROUGH: f32 = 0.6;
pub const ICE_SNOW: f32 = 1.0;
pub const ICE_DEEP: [f32; 3] = [0.03, 0.22, 0.45];
pub const ICE_WHITE: [f32; 3] = [0.84, 0.87, 0.9];
/// Its roughness where neither snow nor glazed (the paint moves it each way from here).
pub const ICE_ROUGHNESS: f32 = 0.5;

/// What to carve, and where.
#[derive(Clone, Copy, Debug)]
pub struct Carving {
    /// The sea's height in the model's frame.
    pub sea: f64,
    /// Its height, foot to top, and over the sea, in metres.
    pub height: f64,
    pub above: f64,
    /// Where its spur's blade stands along +z (at x = 0), left uncarved; none for a growler.
    pub blade: Option<f64>,
    /// A growler: cut more coarsely, fewer planes, no crevasses or veins, bluer.
    pub growler: bool,
}

/// A model's faces (three corners each, wound so `(b − a) × (c − a)` faces out), each corner's
/// normal, carved as `carving` says with a stream of random numbers: its drawn corners, three a
/// face, and their order.
pub fn carve(
    corners: &[Vec3],
    normals: &[Vec3],
    carving: &Carving,
    rng: &mut SimRng,
) -> (Vec<DrawVertex>, Vec<u32>) {
    let mut mesh = Welded::new(corners, normals);
    if mesh.faces.is_empty() {
        return (Vec::new(), Vec::new());
    }
    mesh.refine(carving);
    let (carved, cracked, fresh) = mesh.carve(carving, rng);
    mesh.points = carved;
    let curve = mesh.curves(carving, &cracked, &fresh, rng);
    mesh.drawn(&curve)
}

/// A mesh's corners shared between its faces: each point, its normal and its faces.
struct Welded {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    faces: Vec<[u32; 3]>,
}

impl Welded {
    /// Corners within a tenth of a millimetre of one another are one; faces left with no area
    /// (drawn out to the spur's blade, two corners on it) are dropped.
    fn new(corners: &[Vec3], normals: &[Vec3]) -> Welded {
        let mut at: BTreeMap<[i64; 3], u32> = BTreeMap::new();
        let mut points = Vec::new();
        let mut sums: Vec<Vec3> = Vec::new();
        let mut faces = Vec::new();
        for (face, three) in corners.as_chunks::<3>().0.iter().enumerate() {
            let mut index = [0u32; 3];
            for corner in 0..3 {
                let p = three[corner];
                let key = [p.x, p.y, p.z].map(|v| (v * 1e4).round() as i64);
                let next = points.len() as u32;
                let i = *at.entry(key).or_insert(next);
                if i == next {
                    points.push(p);
                    sums.push(Vec3::ZERO);
                }
                sums[i as usize] = sums[i as usize] + normals[face * 3 + corner];
                index[corner] = i;
            }
            let [a, b, c] = index.map(|i| points[i as usize]);
            if index[0] != index[1]
                && index[1] != index[2]
                && index[0] != index[2]
                && (b - a).cross(c - a).length_squared() > 1e-14
            {
                faces.push(index);
            }
        }
        let normals = sums.into_iter().map(unit).collect();

        Welded {
            points,
            normals,
            faces,
        }
    }

    /// Cuts every face seen finer, splitting its edges longer than the carving's at their
    /// middles; an edge split is split for both its faces, so no crack opens between them.
    /// Longest edges first, as many as the budget holds.
    fn refine(&mut self, carving: &Carving) {
        let (share, budget) = if carving.growler {
            (GROWLER_EDGE, GROWLER_TRIANGLES)
        } else {
            (BERG_EDGE, BERG_TRIANGLES)
        };
        let far = share * carving.height;
        let band = SEA_BAND * carving.height;
        let deep = carving.sea - SEEN_DEPTH * carving.height;
        for _pass in 0..8 {
            // Each edge and how many faces share it.
            let mut sides: Vec<(u32, u32)> = self
                .faces
                .iter()
                .flat_map(|f| [edge(f[0], f[1]), edge(f[1], f[2]), edge(f[2], f[0])])
                .collect();
            sides.sort_unstable();
            let edges = sides
                .chunk_by(|x, y| x == y)
                .map(|run| (run[0], run.len() as u32));
            let mut long: Vec<(f64, (u32, u32), u32)> = edges
                .filter_map(|((a, b), shared)| {
                    let (pa, pb) = (self.points[a as usize], self.points[b as usize]);
                    if pa.y.max(pb.y) < deep {
                        return None;
                    }
                    let near =
                        (pa.y.min(pb.y) - band..pa.y.max(pb.y) + band).contains(&carving.sea);
                    let most = if near { far * 0.5 } else { far };
                    let length = pa.distance_to(pb);
                    (length > most).then_some((length, (a, b), shared))
                })
                .collect();
            if long.is_empty() {
                return;
            }
            long.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
            let mut room = budget.saturating_sub(self.faces.len());
            let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
            for (_, (a, b), shared) in long {
                if shared as usize > room {
                    break;
                }
                room -= shared as usize;
                let (pa, pb) = (self.points[a as usize], self.points[b as usize]);
                let n = unit(self.normals[a as usize] + self.normals[b as usize]);
                middles.insert((a, b), self.points.len() as u32);
                self.points.push(pa.lerp(pb, 0.5));
                self.normals.push(n);
            }
            if middles.is_empty() {
                return;
            }
            let faces = std::mem::take(&mut self.faces);
            for face in faces {
                self.split(face, &middles);
            }
        }
    }

    /// A face split at the middles of those of its edges that are: into two, three or four.
    fn split(&mut self, [a, b, c]: [u32; 3], middles: &HashMap<(u32, u32), u32>) {
        let m = |p: u32, q: u32| middles.get(&edge(p, q)).copied();
        // Turned so the split edges come first, the winding kept.
        let turns = [[a, b, c], [b, c, a], [c, a, b]];
        let split: Vec<bool> = turns.iter().map(|t| m(t[0], t[1]).is_some()).collect();
        match split.iter().filter(|&&s| s).count() {
            0 => self.faces.push([a, b, c]),
            1 => {
                let k = split.iter().position(|&s| s).unwrap_or(0);
                let [p, q, r] = turns[k];
                let x = m(p, q).unwrap_or(p);
                self.faces.push([p, x, r]);
                self.faces.push([x, q, r]);
            }
            2 => {
                // The edge left whole is r → p; p → q and q → r are split.
                let k = (0..3)
                    .find(|&k| split[k] && split[(k + 1) % 3])
                    .unwrap_or(0);
                let [p, q, r] = turns[k];
                let (x, y) = (m(p, q).unwrap_or(p), m(q, r).unwrap_or(q));
                self.faces.push([x, q, y]);
                // The quad p, x, y, r across its shorter diagonal.
                let point = |i: u32| self.points[i as usize];
                if point(p).distance_to(point(y)) <= point(x).distance_to(point(r)) {
                    self.faces.push([p, x, y]);
                    self.faces.push([p, y, r]);
                } else {
                    self.faces.push([p, x, r]);
                    self.faces.push([x, y, r]);
                }
            }
            _ => {
                let (x, y, z) = (
                    m(a, b).unwrap_or(a),
                    m(b, c).unwrap_or(b),
                    m(c, a).unwrap_or(c),
                );
                self.faces.push([a, x, z]);
                self.faces.push([x, b, y]);
                self.faces.push([z, y, c]);
                self.faces.push([x, y, z]);
            }
        }
    }

    /// Every point carved in along its normal: under the fracture planes chiselled into it, down
    /// its crevasses, into the notch at the sea and its roughness. The carved points, and how
    /// deep each lies in a crevasse (0…1) and whether it is on a freshly cut facet (0…1).
    fn carve(&self, carving: &Carving, rng: &mut SimRng) -> (Vec<Vec3>, Vec<f64>, Vec<f64>) {
        let h = carving.height;
        let (least, most) = self.bounds();
        // Fracture planes, each struck at a point of a face seen (by area), leaning off it.
        let seen: Vec<(Vec3, Vec3, f64)> = self
            .faces
            .iter()
            .filter_map(|&[a, b, c]| {
                let [pa, pb, pc] = [a, b, c].map(|i| self.points[i as usize]);
                let across = (pb - pa).cross(pc - pa);
                let middle = (pa + pb + pc) / 3.0;
                (middle.y > carving.sea - 0.15 * h).then(|| (middle, unit(across), across.length()))
            })
            .collect();
        let total: f64 = seen.iter().map(|s| s.2).sum();
        let count = if carving.growler {
            GROWLER_CUTS
        } else {
            BERG_CUTS
        };
        let mut cuts = Vec::with_capacity(count);
        for _ in 0..count {
            if total <= 0.0 {
                break;
            }
            let mut pick = rng.randf() * total;
            let mut struck = seen[seen.len() - 1];
            for s in &seen {
                if pick < s.2 {
                    struck = *s;
                    break;
                }
                pick -= s.2;
            }
            let lean = random_unit(rng) * CUT_LEAN;
            let facing = unit(struck.1 + lean);
            let depth = rng.randf_range(0.25, 1.0) * CUT_DEPTH * h;
            let reach = rng.randf_range(0.6, 1.3) * CUT_REACH * h;
            cuts.push((struck.0, facing, depth, reach));
        }

        let edge_length = if carving.growler {
            GROWLER_EDGE
        } else {
            BERG_EDGE
        } * h;
        // Crevasses: upright planes through it, down from its top.
        let mut cracks = Vec::new();
        if !carving.growler {
            for _ in 0..CRACKS {
                let at = Vec3::new(
                    rng.randf_range(least.x, most.x) * 0.6,
                    carving.sea,
                    rng.randf_range(least.z, most.z) * 0.6,
                );
                let turn = rng.randf_range(0.0, std::f64::consts::TAU);
                let tilt = rng.randf_range(-0.25, 0.25);
                let facing = unit(Vec3::new(turn.cos(), tilt, turn.sin()));
                let width = rng.randf_range(0.8, 1.2) * CRACK_WIDTH * edge_length;
                let depth = rng.randf_range(0.5, 1.0) * CRACK_DEPTH * h;
                let run = rng.randf_range(CRACK_RUN_LEAST, CRACK_RUN_MOST) * carving.above;
                let length = rng.randf_range(0.5, 1.0) * CRACK_LENGTH * h;
                cracks.push((
                    at,
                    facing,
                    width,
                    depth,
                    carving.sea + carving.above - run,
                    length,
                ));
            }
        }
        let notch = (NOTCH * carving.above).min(NOTCH_MOST);
        let half = (NOTCH_SHARE * h).min(NOTCH_HALF).max(edge_length * 0.5);
        let notch_at = carving.sea + NOTCH_UP * half;
        let rough_seed = rng.randi();
        let keep = 0.12 * h;

        let mut carved = Vec::with_capacity(self.points.len());
        let mut cracked = vec![0.0f64; self.points.len()];
        let mut fresh = vec![0.0f64; self.points.len()];
        for (i, (&p, &n)) in self.points.iter().zip(&self.normals).enumerate() {
            let mut cut: f64 = 0.0;
            for &(at, facing, depth, reach) in &cuts {
                let over = facing.dot(p - at) + depth;
                let along = facing.dot(n);
                if over > 0.0 && along > 0.25 && p.distance_squared_to(at) < reach * reach {
                    cut = cut.max(over / along);
                }
            }
            let cut = cut.min(CUT_MOST * CUT_DEPTH * h);
            fresh[i] = smooth(0.0, 0.2 * CUT_DEPTH * h, cut);
            let mut crack: f64 = 0.0;
            for &(at, facing, width, depth, bottom, length) in &cracks {
                let off = facing.dot(p - at).abs();
                let flat = (p - at).with_y(0.0);
                let along = (flat - facing.with_y(0.0) * facing.dot(flat)).length();
                if off < width && along < length {
                    let down = smooth(bottom, bottom + 0.15 * carving.above, p.y);
                    let k = 1.0 - off / width;
                    let ends = 1.0 - smooth(0.6 * length, length, along);
                    crack = crack.max(depth * k * k * down * ends);
                    cracked[i] = cracked[i].max(k * down * ends);
                }
            }
            let upright = 1.0 - smooth(0.5, 0.9, n.y.abs());
            let worn = notch * upright * (-((p.y - notch_at) / half).powi(2)).exp();
            let r = p / (ROUGH_SIZE * h);
            let bumps = 0.65 * value_noise(r, rough_seed)
                + 0.35 * value_noise(r * 2.3, rough_seed ^ 0x5bd1);
            let mut inward = cut + crack + worn + ROUGH * h * bumps * (1.0 - fresh[i]);
            // The spur's blade, and what stands near it, as the planner has them; nothing
            // carved toward her.
            if let Some(reach) = carving.blade {
                let off = (p.x * p.x + (reach - p.z).powi(2)).sqrt();
                inward *= smooth(0.4 * keep, keep, off);
            }
            let mut q = p - n * inward;
            if carving.blade.is_some() && p.z > 0.0 {
                q.z = q.z.min(p.z);
            }
            carved.push(q);
        }

        (carved, cracked, fresh)
    }

    /// Each point's curve, −1 (deep in a crease, a crevasse or a vein) to 1 (a sharp edge): how
    /// far its neighbours stand above or below its plane, spread a little over its neighbours.
    fn curves(
        &self,
        carving: &Carving,
        cracked: &[f64],
        fresh: &[f64],
        rng: &mut SimRng,
    ) -> Vec<f64> {
        let normals = self.face_normals_at_points();
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); self.points.len()];
        for &[a, b, c] in &self.faces {
            for (p, q) in [(a, b), (b, c), (c, a)] {
                around[p as usize].push(q);
                around[q as usize].push(p);
            }
        }
        for list in &mut around {
            list.sort_unstable();
            list.dedup();
        }
        let mut curve: Vec<f64> = (0..self.points.len())
            .map(|i| {
                let p = self.points[i];
                let n = normals[i];
                let list = &around[i];
                if list.is_empty() {
                    return 0.0;
                }
                let rise: f64 = list
                    .iter()
                    .map(|&j| {
                        let e = self.points[j as usize] - p;
                        n.dot(e) / e.length().max(1e-9)
                    })
                    .sum::<f64>()
                    / list.len() as f64;
                (-rise / CURVE_FULL).clamp(-1.0, 1.0)
            })
            .collect();
        for _ in 0..2 {
            curve = (0..curve.len())
                .map(|i| {
                    let list = &around[i];
                    if list.is_empty() {
                        return curve[i];
                    }
                    let mean =
                        list.iter().map(|&j| curve[j as usize]).sum::<f64>() / list.len() as f64;
                    0.5 * curve[i] + 0.5 * mean
                })
                .collect();
        }

        let (least, most) = self.bounds();
        let edge_length = BERG_EDGE * carving.height;
        let mut veins = Vec::new();
        if !carving.growler {
            for _ in 0..VEINS {
                let at = Vec3::new(
                    rng.randf_range(least.x, most.x),
                    rng.randf_range(carving.sea, most.y),
                    rng.randf_range(least.z, most.z),
                );
                let turn = rng.randf_range(0.0, std::f64::consts::TAU);
                let tilt = rng.randf_range(-0.6, 0.6);
                let facing = unit(Vec3::new(turn.cos(), tilt, turn.sin()));
                let width = rng.randf_range(0.6, 1.4) * VEIN_WIDTH * edge_length;
                let length = rng.randf_range(0.5, 1.0) * VEIN_LENGTH * carving.height;
                veins.push((at, facing, width, length));
            }
        }
        for (i, c) in curve.iter_mut().enumerate() {
            let p = self.points[i];
            let vein = veins
                .iter()
                .fold(0.0f64, |v, &(at, facing, width, length)| {
                    let off = facing.dot(p - at);
                    let along = (p - at - facing * off).length();
                    let ends = 1.0 - smooth(0.5 * length, length, along);
                    v.max((1.0 - smooth(0.3 * width, width, off.abs())) * ends)
                });
            let bias = if carving.growler { GROWLER_BLUE } else { 0.0 };
            *c = (*c - CRACK_BLUE * cracked[i] - FRESH_BLUE * fresh[i] - VEIN_BLUE * vein - bias)
                .clamp(-1.0, 1.0);
        }

        curve
    }

    /// Each point's normal from its faces about it, each by its area.
    fn face_normals_at_points(&self) -> Vec<Vec3> {
        let mut sums = vec![Vec3::ZERO; self.points.len()];
        for &[a, b, c] in &self.faces {
            let across = self.across(a, b, c);
            for i in [a, b, c] {
                sums[i as usize] = sums[i as usize] + across;
            }
        }
        sums.into_iter().map(unit).collect()
    }

    fn across(&self, a: u32, b: u32, c: u32) -> Vec3 {
        let [pa, pb, pc] = [a, b, c].map(|i| self.points[i as usize]);
        (pb - pa).cross(pc - pa)
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        self.points
            .iter()
            .fold((Vec3::INF, -Vec3::INF), |(l, m), &p| (l.min(p), m.max(p)))
    }

    /// The faces drawn: three corners each, each corner's normal its face's and those about it
    /// meeting it at less than `CREASE_DEG`, laid out on the axis plane its face lies nearest.
    fn drawn(&self, curve: &[f64]) -> (Vec<DrawVertex>, Vec<u32>) {
        let crease = CREASE_DEG.to_radians().cos();
        let flats: Vec<Vec3> = self
            .faces
            .iter()
            .map(|&[a, b, c]| self.across(a, b, c))
            .collect();
        let mut touching: Vec<Vec<u32>> = vec![Vec::new(); self.points.len()];
        for (f, face) in self.faces.iter().enumerate() {
            for &i in face {
                touching[i as usize].push(f as u32);
            }
        }
        let mut vertices = Vec::with_capacity(self.faces.len() * 3);
        for (f, face) in self.faces.iter().enumerate() {
            let flat = unit(flats[f]);
            let (x, y, z) = (flat.x.abs(), flat.y.abs(), flat.z.abs());
            let (axis, along) = if x >= y && x >= z {
                (
                    Vec3::new(flat.x.signum(), 0.0, 0.0),
                    Vec3::new(0.0, 0.0, 1.0),
                )
            } else if y >= z {
                (
                    Vec3::new(0.0, flat.y.signum(), 0.0),
                    Vec3::new(1.0, 0.0, 0.0),
                )
            } else {
                (
                    Vec3::new(0.0, 0.0, flat.z.signum()),
                    Vec3::new(1.0, 0.0, 0.0),
                )
            };
            let up = axis.cross(along);
            for &i in face {
                let normal = unit(
                    touching[i as usize]
                        .iter()
                        .map(|&g| flats[g as usize])
                        .filter(|&g| unit(g).dot(flat) > crease)
                        .fold(Vec3::ZERO, |s, g| s + g),
                );
                let p = self.points[i as usize];
                vertices.push(DrawVertex {
                    pos: [p.x as f32, p.y as f32, p.z as f32],
                    normal: [normal.x as f32, normal.y as f32, normal.z as f32],
                    tangent: [
                        along.x as f32,
                        along.y as f32,
                        along.z as f32,
                        CARRIER + curve[i as usize] as f32,
                    ],
                    uv: [p.dot(along) as f32, p.dot(up) as f32],
                });
            }
        }

        let order = (0..vertices.len() as u32).collect();
        (vertices, order)
    }
}

fn edge(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn unit(v: Vec3) -> Vec3 {
    if v.length_squared() > 1e-24 {
        v.normalized()
    } else {
        Vec3::UP
    }
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A direction picked evenly over the sphere.
fn random_unit(rng: &mut SimRng) -> Vec3 {
    let y = rng.randf_range(-1.0, 1.0);
    let turn = rng.randf_range(0.0, std::f64::consts::TAU);
    let across = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(across * turn.cos(), y, across * turn.sin())
}

/// 0…1 at a lattice point.
fn lattice(x: i64, y: i64, z: i64, seed: u32) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
        ^ seed as u64;
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 32;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Value noise, 0…1, smooth between lattice points a unit apart.
fn value_noise(p: Vec3, seed: u32) -> f64 {
    let c = [p.x.floor(), p.y.floor(), p.z.floor()];
    let f = [p.x - c[0], p.y - c[1], p.z - c[2]].map(|t| t * t * (3.0 - 2.0 * t));
    let [x, y, z] = c.map(|v| v as i64);
    let mut sum = 0.0;
    for corner in 0..8 {
        let (dx, dy, dz) = (corner & 1, (corner >> 1) & 1, (corner >> 2) & 1);
        let w = [(dx, f[0]), (dy, f[1]), (dz, f[2])]
            .iter()
            .map(|&(d, t)| if d == 1 { t } else { 1.0 - t })
            .product::<f64>();
        sum += w * lattice(x + dx as i64, y + dy as i64, z + dz as i64, seed);
    }
    sum
}
