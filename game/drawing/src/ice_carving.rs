//! The berg's and its growlers' faces carved out of their models (ADR 0031): the models of
//! tools/models/icebergs.py are smooth and rounded, a few thousand faces; drawn as they are they
//! read as white plastic. Here, once at load and on the CPU, each is cut finer where it is seen
//! (above the sea and a few metres under it, finest at the waterline) and carved into: sliced
//! by fracture planes into flat facets meeting at straight ridges, crevasses cut down from its
//! top, a notch worn in by the waves at the sea, and its faces off the facets roughened. Nothing
//! is moved toward her past its shape (`IcebergPlanner::shape`); the spur's blade is left where
//! the planner put it.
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
pub(crate) const BERG_EDGE: f64 = 0.022;
pub(crate) const GROWLER_EDGE: f64 = 0.05;
pub(crate) const SEA_BAND: f64 = 0.06;
pub(crate) const SEEN_DEPTH: f64 = 0.25;
/// The most faces a berg and a growler are cut into, and the share of that left for the ridges
/// the fracture planes split along.
pub const BERG_TRIANGLES: usize = 54_000;
pub const GROWLER_TRIANGLES: usize = 2_400;
pub(crate) const CUT_ROOM: f64 = 0.12;

/// Fracture planes sliced through a berg and a growler: how many; how deep each lies under the
/// point it is struck at (a share of the height, at most); how far its face leans off the
/// surface there; and, at most, how deep under the surface (in cuts' depths) and how far from
/// that point (a share of the height) what it lays flat may lie.
pub(crate) const BERG_CUTS: usize = 56;
pub(crate) const GROWLER_CUTS: usize = 14;
pub(crate) const CUT_DEPTH: f64 = 0.05;
pub(crate) const CUT_LEAN: f64 = 0.3;
pub(crate) const CUT_MOST: f64 = 2.5;
pub(crate) const CUT_REACH: f64 = 0.35;
/// The least cosine between a plane and the surface it lays flat: a plane meeting the surface
/// steeper than that would squash or fold its faces, and is put aside.
pub(crate) const CUT_STEEPEST: f64 = 0.6;
/// How many times a plane too deep or too wide is tried at half its depth before it is put
/// aside.
pub(crate) const CUT_TRIES: usize = 4;
/// An edge crossing a plane this near (a share of its length) the corner short of it has that
/// corner laid on the plane, and one crossing this near the corner beyond is left to that
/// corner's being laid on it: no sliver is split off along a ridge.
pub(crate) const CROSS_SNAP: f64 = 0.2;
/// What stands within this share of the height of the spur's blade is left as the planner has it.
pub const KEEP: f64 = 0.12;

/// Crevasses cut down from a berg's top: how many; how deep into it (a share of its height);
/// how wide, in faces' edges; how far down they run at least and at most, as shares of its
/// height over the sea; and how long each is at most, a share of its height.
pub(crate) const CRACKS: usize = 5;
pub(crate) const CRACK_DEPTH: f64 = 0.035;
pub(crate) const CRACK_WIDTH: f64 = 3.5;
pub(crate) const CRACK_RUN_LEAST: f64 = 0.25;
pub(crate) const CRACK_RUN_MOST: f64 = 0.8;
pub(crate) const CRACK_LENGTH: f64 = 0.6;

/// The notch the waves wear at the waterline: how deep (a share of the height over the sea, at
/// most `NOTCH_MOST` metres, and never more than `NOTCH_STEEP` half-heights, so its roof and
/// floor slope gently enough not to fold); its half-height, a share of the height up to
/// `NOTCH_HALF` metres (never under a face's edge); and how far over the sea its deepest lies,
/// in half-heights.
pub(crate) const NOTCH: f64 = 0.06;
pub(crate) const NOTCH_MOST: f64 = 1.2;
pub(crate) const NOTCH_STEEP: f64 = 0.8;
pub(crate) const NOTCH_SHARE: f64 = 0.03;
pub(crate) const NOTCH_HALF: f64 = 0.9;
pub(crate) const NOTCH_UP: f64 = 0.3;

/// How many times the normals the points are carved along, and the facets roughness keeps off,
/// are spread over their neighbours.
pub(crate) const SOFTEN: usize = 6;
/// The most a point is carved in, as a share of the radius its normals turn round there.
pub(crate) const BEND: f64 = 0.25;

/// The faces roughened: how deep at most and how wide its bumps, as shares of the height.
pub(crate) const ROUGH: f64 = 0.012;
pub(crate) const ROUGH_SIZE: f64 = 0.09;

/// Veins of clear blue ice (meltwater frozen in old crevasses) running through a berg: how
/// many, how wide in faces' edges, how long at most (a share of its height), and how blue
/// (toward −1).
pub(crate) const VEINS: usize = 3;
pub(crate) const VEIN_WIDTH: f64 = 1.4;
pub(crate) const VEIN_LENGTH: f64 = 0.7;
pub(crate) const VEIN_BLUE: f64 = 0.6;

/// A corner's curve: the sine its neighbours stand above (a crease) or below (an edge) its plane
/// at which it is −1 or 1. How blue a crevasse and a freshly cut facet are; how much bluer a
/// growler is all over (worn glassy by the waves).
pub(crate) const CURVE_FULL: f64 = 0.3;
pub(crate) const CRACK_BLUE: f64 = 0.9;
pub(crate) const FRESH_BLUE: f64 = 0.05;
pub(crate) const GROWLER_BLUE: f64 = 0.2;

/// Faces meeting at more than this are drawn with a sharp edge between them.
pub(crate) const CREASE_DEG: f64 = 25.0;

/// The paint's strengths (shoal_render's `Ice`, made by the client): the grain of the snow on
/// it in metres and how much it ruffles the light; how blue its cracks and creases go and how
/// glassy its steep, weathered faces; how high over the sea it is wet, in metres, and how dark
/// there; how much light comes through it; how much what faces up is snow; and its deep blue
/// (linear) and its fresh snow's white (linear, about 0.85 of the light back).
pub const ICE_GRAIN: f32 = 0.05;
pub const ICE_RELIEF: f32 = 1.0;
pub const ICE_BLUE: f32 = 0.85;
pub const ICE_GLAZE: f32 = 0.8;
pub const ICE_BAND: f32 = 1.0;
pub const ICE_WET: f32 = 0.6;
pub const ICE_THROUGH: f32 = 0.6;
pub const ICE_SNOW: f32 = 1.0;
pub const ICE_DEEP: [f32; 3] = [0.03, 0.22, 0.45];
pub const ICE_WHITE: [f32; 3] = [0.84, 0.87, 0.9];
/// Its roughness where neither snow nor glazed (the paint moves it each way from here).
pub const ICE_ROUGHNESS: f32 = 0.5;
/// How much its flakes sparkle in the sun (ADR 0049).
pub const ICE_SPARKLE: f32 = 1.0;
/// A growler's own (ADR 0049): it stands a metre or two out of the sea, washed by the swell, so
/// its wet band is lower (metres) and little snow lies on it.
pub const GROWLER_BAND: f32 = 0.35;
pub const GROWLER_SNOW: f32 = 0.3;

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
    let fresh = mesh.slice(carving, rng);
    let cracked = mesh.carve(carving, &fresh, rng);
    let curve = mesh.curves(carving, &cracked, &fresh, rng);
    mesh.drawn(&curve)
}

/// A fracture plane: a point it was struck at, the way it faces out of the ice, and how far
/// under that point it lies.
struct Plane {
    at: Vec3,
    facing: Vec3,
    depth: f64,
}

/// What a fracture plane may not do: lay flat anything within `keep` of the spur's blade, bring
/// anything over the sea further toward her than its `front`, lie deeper than `deepest` under
/// the surface or further than `furthest` from its point, or cut faces past the `budget`.
struct Guard {
    blade: Option<f64>,
    keep: f64,
    front: f64,
    sea: f64,
    deepest: f64,
    furthest: f64,
    budget: usize,
}

impl Guard {
    /// Whether a point may be moved from `from` to `to`.
    fn allows(&self, from: Vec3, to: Vec3) -> bool {
        let Some(reach) = self.blade else {
            return true;
        };
        let off = (from.x * from.x + (reach - from.z).powi(2)).sqrt();
        let nearer = from.y >= self.sea && to.z > self.front && to.z > from.z;
        off >= self.keep && !nearer
    }
}

/// Each point's neighbours, two a face it is a corner of, packed: point i's from `starts[i]` to
/// `starts[i + 1]` in `next`; and those faces, one a pair, in `faces`.
struct Around {
    starts: Vec<u32>,
    next: Vec<u32>,
    faces: Vec<u32>,
}

impl Around {
    fn of(&self, i: u32) -> &[u32] {
        &self.next[self.starts[i as usize] as usize..self.starts[i as usize + 1] as usize]
    }

    fn faces_of(&self, i: u32) -> &[u32] {
        &self.faces[self.starts[i as usize] as usize / 2..self.starts[i as usize + 1] as usize / 2]
    }
}

/// Which points a fracture plane being tried has found beyond it, and which it lays on it from
/// short of it: marked with the try's number, so nothing is cleared between tries.
#[derive(Default)]
struct Marks {
    at: u32,
    beyond: Vec<u32>,
    snapped: Vec<u32>,
}

impl Marks {
    /// A new try, over so many points.
    fn next(&mut self, points: usize) {
        self.at += 1;
        self.beyond.resize(points, 0);
        self.snapped.resize(points, 0);
    }

    fn beyond(&self, i: u32) -> bool {
        self.beyond[i as usize] == self.at
    }

    fn set_beyond(&mut self, i: u32) {
        self.beyond[i as usize] = self.at;
    }

    fn snapped(&self, i: u32) -> bool {
        self.snapped[i as usize] == self.at
    }

    fn set_snapped(&mut self, i: u32) {
        self.snapped[i as usize] = self.at;
    }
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
    /// Longest edges first, as many as the budget (less `CUT_ROOM`) holds.
    fn refine(&mut self, carving: &Carving) {
        let (share, most) = if carving.growler {
            (GROWLER_EDGE, GROWLER_TRIANGLES)
        } else {
            (BERG_EDGE, BERG_TRIANGLES)
        };
        // What is left of the budget is for the ridges the fracture planes split along.
        let budget = (most as f64 * (1.0 - CUT_ROOM)) as usize;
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
                let pieces = self.pieces(face, &middles);
                self.faces.extend(pieces);
            }
        }
    }

    /// A face split at the points given on those of its edges that are: into two, three or
    /// four (or itself, whole).
    fn pieces(&self, [a, b, c]: [u32; 3], middles: &HashMap<(u32, u32), u32>) -> Vec<[u32; 3]> {
        let m = |p: u32, q: u32| middles.get(&edge(p, q)).copied();
        // Turned so the split edges come first, the winding kept.
        let turns = [[a, b, c], [b, c, a], [c, a, b]];
        let split: Vec<bool> = turns.iter().map(|t| m(t[0], t[1]).is_some()).collect();
        match split.iter().filter(|&&s| s).count() {
            0 => vec![[a, b, c]],
            1 => {
                let k = split.iter().position(|&s| s).unwrap_or(0);
                let [p, q, r] = turns[k];
                let x = m(p, q).unwrap_or(p);
                vec![[p, x, r], [x, q, r]]
            }
            2 => {
                // The edge left whole is r → p; p → q and q → r are split.
                let k = (0..3)
                    .find(|&k| split[k] && split[(k + 1) % 3])
                    .unwrap_or(0);
                let [p, q, r] = turns[k];
                let (x, y) = (m(p, q).unwrap_or(p), m(q, r).unwrap_or(q));
                // The quad p, x, y, r across its shorter diagonal.
                let point = |i: u32| self.points[i as usize];
                if point(p).distance_to(point(y)) <= point(x).distance_to(point(r)) {
                    vec![[x, q, y], [p, x, y], [p, y, r]]
                } else {
                    vec![[x, q, y], [p, x, r], [x, y, r]]
                }
            }
            _ => {
                let (x, y, z) = (
                    m(a, b).unwrap_or(a),
                    m(b, c).unwrap_or(b),
                    m(c, a).unwrap_or(c),
                );
                vec![[a, x, z], [x, b, y], [z, y, c], [x, y, z]]
            }
        }
    }

    /// Fracture planes sliced through it, each struck at a point of a face seen (picked by area)
    /// and leaning off it, a random depth under it: everything of the surface beyond the plane
    /// and joined to that point is laid flat on it, the edges crossing the plane first split
    /// where they cross it, so each facet is flat and meets the surface round it along a
    /// straight ridge. Nothing falls off at a radius, so no rim is left stepped. A plane is put
    /// aside, and another struck, if what it would lay flat reaches the spur's blade, would come
    /// nearer her, overhangs the plane, lies deeper than `CUT_MOST` cuts' depths or further than
    /// `CUT_REACH` round its point, or would cut more faces than the budget holds. Whether each
    /// point lies on a facet (1) or not (0).
    fn slice(&mut self, carving: &Carving, rng: &mut SimRng) -> Vec<f64> {
        let h = carving.height;
        let (count, budget) = if carving.growler {
            (GROWLER_CUTS, GROWLER_TRIANGLES)
        } else {
            (BERG_CUTS, BERG_TRIANGLES)
        };
        let guard = Guard {
            blade: carving.blade,
            keep: KEEP * h,
            front: self.front(carving),
            sea: carving.sea,
            deepest: CUT_MOST * CUT_DEPTH * h,
            furthest: CUT_REACH * h,
            budget,
        };
        let mut fresh = vec![0.0; self.points.len()];
        let mut marks = Marks::default();
        let mut seen = self.seen(carving);
        let mut around = self.around();
        let mut made = 0;
        for _ in 0..count * 10 {
            if made == count || seen.is_empty() {
                break;
            }
            let total = seen[seen.len() - 1].1;
            let pick = rng.randf() * total;
            let face = seen[seen.partition_point(|s| s.1 <= pick).min(seen.len() - 1)].0;
            let [a, b, c] = self.faces[face].map(|i| self.points[i as usize]);
            let at = (a + b + c) / 3.0;
            let facing = unit(unit((b - a).cross(c - a)) + random_unit(rng) * CUT_LEAN);
            let mut depth = rng.randf_range(0.25, 1.0) * CUT_DEPTH * h;
            // Too deep or too wide, it is tried shallower before it is put aside.
            for _ in 0..CUT_TRIES {
                let plane = Plane { at, facing, depth };
                if self.slice_one(&plane, face, &guard, &around, &mut fresh, &mut marks) {
                    made += 1;
                    seen = self.seen(carving);
                    around = self.around();
                    break;
                }
                depth *= 0.5;
            }
        }

        fresh
    }

    /// One plane sliced through it from a face (`slice`); whether it was.
    fn slice_one(
        &mut self,
        plane: &Plane,
        face: usize,
        guard: &Guard,
        around: &Around,
        fresh: &mut Vec<f64>,
        marks: &mut Marks,
    ) -> bool {
        let over = |i: u32| plane.facing.dot(self.points[i as usize] - plane.at) + plane.depth;
        let start = self.faces[face]
            .into_iter()
            .max_by(|&x, &y| over(x).total_cmp(&over(y)))
            .unwrap_or(0);
        if over(start) <= 0.0 {
            return false;
        }
        // What lies beyond the plane joined to where it was struck.
        marks.next(self.points.len());
        let mut cap = vec![start];
        marks.set_beyond(start);
        let mut next = 0;
        while next < cap.len() {
            let i = cap[next];
            next += 1;
            let p = self.points[i as usize];
            let deep = over(i) > guard.deepest;
            let far = p.distance_to(plane.at) > guard.furthest;
            let overhung = self.normals[i as usize].dot(plane.facing) < CUT_STEEPEST;
            let laid = p - plane.facing * over(i);
            if deep
                || far
                || overhung
                || !guard.allows(p, laid)
                || cap.len() > self.points.len() / 4
            {
                return false;
            }
            for &j in around.of(i) {
                if !marks.beyond(j) && over(j) > 0.0 {
                    marks.set_beyond(j);
                    cap.push(j);
                }
            }
        }
        // What it lays flat must be one patch without a hole (its points less its edges plus its
        // faces is 1): a ring round a hollow laid flat would leave the hollow a dish in it.
        let mut touched: Vec<u32> = cap
            .iter()
            .flat_map(|&i| around.faces_of(i))
            .copied()
            .collect();
        touched.sort_unstable();
        touched.dedup();
        let mut faces = 0i64;
        let mut sides = Vec::new();
        for &f in &touched {
            let [a, b, c] = self.faces[f as usize];
            let [ia, ib, ic] = [a, b, c].map(|i| marks.beyond(i));
            faces += i64::from(ia && ib && ic);
            for (p, q, inside) in [(a, b, ia && ib), (b, c, ib && ic), (c, a, ic && ia)] {
                if inside {
                    sides.push(edge(p, q));
                }
            }
        }
        sides.sort_unstable();
        sides.dedup();
        if cap.len() as i64 - sides.len() as i64 + faces != 1 {
            return false;
        }
        // Where its edges cross the plane: a point just short of it is laid on it, an edge
        // crossing near its middle split there, one crossing next to the corner beyond left to
        // that corner's being laid flat; so no sliver of a face is left along the ridge.
        let mut snapped = Vec::new();
        for &a in &cap {
            for &b in around.of(a) {
                let (oa, ob) = (over(a), over(b));
                if marks.beyond(b) || ob >= 0.0 || marks.snapped(b) {
                    continue;
                }
                let t = oa / (oa - ob);
                let p = self.points[b as usize];
                if t > 1.0 - CROSS_SNAP && guard.allows(p, p - plane.facing * ob) {
                    marks.set_snapped(b);
                    snapped.push(b);
                }
            }
        }
        let mut crossings: Vec<(u32, u32, f64)> = Vec::new();
        for &a in &cap {
            for &b in around.of(a) {
                let (oa, ob) = (over(a), over(b));
                if marks.beyond(b) || ob >= 0.0 || marks.snapped(b) {
                    continue;
                }
                let t = oa / (oa - ob);
                if t >= CROSS_SNAP {
                    crossings.push((a, b, t));
                }
            }
        }
        crossings.sort_by_key(|x| edge(x.0, x.1));
        crossings.dedup_by(|x, y| edge(x.0, x.1) == edge(y.0, y.1));
        if self.faces.len() + 2 * crossings.len() > guard.budget {
            return false;
        }

        let laid: Vec<(u32, f64)> = cap.iter().chain(&snapped).map(|&i| (i, over(i))).collect();
        let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
        for &(a, b, t) in &crossings {
            let (pa, pb) = (self.points[a as usize], self.points[b as usize]);
            middles.insert(edge(a, b), self.points.len() as u32);
            self.points.push(pa.lerp(pb, t));
            self.normals.push(unit(
                self.normals[a as usize].lerp(self.normals[b as usize], t),
            ));
            fresh.push(1.0);
        }
        // Only the faces along the crossing edges are split, each in its place.
        let mut split: Vec<u32> = crossings
            .iter()
            .flat_map(|&(a, _, _)| around.faces_of(a))
            .copied()
            .collect();
        split.sort_unstable();
        split.dedup();
        for f in split {
            let pieces = self.pieces(self.faces[f as usize], &middles);
            self.faces[f as usize] = pieces[0];
            self.faces.extend_from_slice(&pieces[1..]);
        }
        for (i, over) in laid {
            let i = i as usize;
            self.points[i] = self.points[i] - plane.facing * over;
            fresh[i] = 1.0;
        }
        for &i in &cap {
            self.normals[i as usize] = plane.facing;
        }

        true
    }

    /// Each face seen (its middle over `SEEN_DEPTH`'s share of the cuts' height under the sea),
    /// with the sum of the areas of those up to it.
    fn seen(&self, carving: &Carving) -> Vec<(usize, f64)> {
        let mut sum = 0.0;
        self.faces
            .iter()
            .enumerate()
            .filter_map(|(f, &[a, b, c])| {
                let [pa, pb, pc] = [a, b, c].map(|i| self.points[i as usize]);
                let middle = (pa + pb + pc) / 3.0;
                if middle.y <= carving.sea - 0.15 * carving.height {
                    return None;
                }
                sum += (pb - pa).cross(pc - pa).length();
                Some((f, sum))
            })
            .collect()
    }

    /// The furthest toward her its body over the sea stands, its spur's blade apart.
    fn front(&self, carving: &Carving) -> f64 {
        let Some(reach) = carving.blade else {
            return f64::INFINITY;
        };
        self.points
            .iter()
            .filter(|p| p.y >= carving.sea && p.z < reach - 1e-6)
            .fold(f64::NEG_INFINITY, |m, p| m.max(p.z))
    }

    /// Each point's neighbours along its faces' edges.
    fn around(&self) -> Around {
        let mut starts = vec![0u32; self.points.len() + 1];
        for face in &self.faces {
            for &i in face {
                starts[i as usize + 1] += 2;
            }
        }
        for i in 0..self.points.len() {
            starts[i + 1] += starts[i];
        }
        let mut filled = starts.clone();
        let mut next = vec![0u32; starts[self.points.len()] as usize];
        let mut faces = vec![0u32; next.len() / 2];
        for (f, &[a, b, c]) in self.faces.iter().enumerate() {
            for (p, q, r) in [(a, b, c), (b, c, a), (c, a, b)] {
                let at = &mut filled[p as usize];
                next[*at as usize] = q;
                next[*at as usize + 1] = r;
                faces[*at as usize / 2] = f as u32;
                *at += 2;
            }
        }

        Around {
            starts,
            next,
            faces,
        }
    }

    /// Every point carved in along its normal: down its crevasses, into the notch at the sea
    /// and roughened off its facets (`fresh`, which `slice` leaves flat). How deep each lies in
    /// a crevasse (0…1).
    fn carve(&mut self, carving: &Carving, fresh: &[f64], rng: &mut SimRng) -> Vec<f64> {
        let h = carving.height;
        let (least, most) = self.bounds();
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
        let half = (NOTCH_SHARE * h).min(NOTCH_HALF).max(edge_length);
        let notch = (NOTCH * carving.above)
            .min(NOTCH_MOST)
            .min(NOTCH_STEEP * half);
        let notch_at = carving.sea + NOTCH_UP * half;
        let rough_seed = rng.randi();
        let keep = KEEP * h;
        // Carved along its normals spread over their neighbours, so neighbours move together
        // and no face folds over; roughened only away from its facets, fading in round them.
        let around = self.around();
        let mut soft = self.normals.clone();
        let mut flat = fresh.to_vec();
        for _ in 0..SOFTEN {
            soft = (0..soft.len() as u32)
                .map(|i| {
                    let sum = around
                        .of(i)
                        .iter()
                        .fold(soft[i as usize], |s, &j| s + soft[j as usize]);
                    unit(sum)
                })
                .collect();
            flat = (0..flat.len() as u32)
                .map(|i| {
                    let list = around.of(i);
                    let sum: f64 = list.iter().map(|&j| flat[j as usize]).sum();
                    (flat[i as usize] + sum) / (1 + list.len()) as f64
                })
                .collect();
        }

        let mut cracked = vec![0.0f64; self.points.len()];
        let mut inwards = vec![0.0f64; self.points.len()];
        for (i, (p, &n)) in self.points.iter().zip(&soft).enumerate() {
            let mut crack: f64 = 0.0;
            for &(at, facing, width, depth, bottom, length) in &cracks {
                let off = facing.dot(*p - at).abs();
                let flat = (*p - at).with_y(0.0);
                let along = (flat - facing.with_y(0.0) * facing.dot(flat)).length();
                if off < width && along < length {
                    let down = smooth(bottom, bottom + 0.15 * carving.above, p.y);
                    let k = 1.0 - off / width;
                    let ends = 1.0 - smooth(0.6 * length, length, along);
                    crack = crack.max(depth * smooth(0.0, 1.0, k) * down * ends);
                    cracked[i] = cracked[i].max(k * down * ends);
                }
            }
            let upright = 1.0 - smooth(0.5, 0.9, n.y.abs());
            let worn = notch * upright * (-((p.y - notch_at) / half).powi(2)).exp();
            let r = *p / (ROUGH_SIZE * h);
            let bumps = 0.65 * value_noise(r, rough_seed)
                + 0.35 * value_noise(r * 2.3, rough_seed ^ 0x5bd1);
            let off_facets = 1.0 - (2.0 * flat[i]).min(1.0);
            let mut inward = crack + worn + ROUGH * h * bumps * off_facets;
            // The spur's blade, and what stands near it, as the planner has them.
            if let Some(reach) = carving.blade {
                let off = (p.x * p.x + (reach - p.z).powi(2)).sqrt();
                inward *= smooth(0.4 * keep, keep, off);
            }
            inwards[i] = inward;
        }

        // Never carved in further than `BEND` of the radius its normals turn round there: carved
        // in past it, an offset surface folds over itself (as round a crevasse's end at a
        // summit); the most spread over neighbours, so it changes gently from point to point.
        let mut most: Vec<f64> = (0..self.points.len() as u32)
            .map(|i| {
                let (p, n) = (self.points[i as usize], soft[i as usize]);
                let turn = around.of(i).iter().fold(0.0f64, |turn, &j| {
                    let apart = p.distance_to(self.points[j as usize]).max(1e-9);
                    turn.max(n.distance_to(soft[j as usize]) / apart)
                });
                inwards[i as usize].min(BEND / turn.max(1e-9))
            })
            .collect();
        for _ in 0..3 {
            most = (0..most.len() as u32)
                .map(|i| {
                    let list = around.of(i);
                    let sum: f64 = list.iter().map(|&j| most[j as usize]).sum();
                    most[i as usize].min((most[i as usize] + sum) / (1 + list.len()) as f64)
                })
                .collect();
        }
        for (i, p) in self.points.iter_mut().enumerate() {
            let mut q = *p - soft[i] * inwards[i].min(most[i]);
            // Nothing carved toward her.
            if carving.blade.is_some() {
                q.z = q.z.min(p.z.max(0.0));
            }
            *p = q;
        }

        cracked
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
