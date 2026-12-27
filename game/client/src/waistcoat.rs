//! A working shirt's yoke and the waistcoat over it, laid close on chest and shoulders (ADR 0565).

use crate::straps::Clothes;
use crate::trimmings::smooth;
use crate::worn_over::{at, between, cloth, mixed, Borne};
use drawing::figure_look::FAR;
use drawing::maths::smoothstep;
use glam::{Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart};
use shoal_render::SkinnedVertex;
use std::collections::HashMap;
use std::f32::consts::PI;

/// Heights between which a waistcoat goes over from its own cut and bones to its shirt's.
const CHEST: [f32; 2] = [1.04, 1.20];
/// Metres it lies off that, and the share kept of what it stood off over that: a lining's in order.
const LAID: f32 = 0.0045;
const STOOD: f32 = 0.08;
const EASINGS: usize = 6;
/// Metres it stands off a hollow at most.
const EASED: f32 = 0.009;

/// A strap over a shoulder is the piece that is all above this; metres it goes in under its fronts.
const SHOULDER: f32 = 1.39;
const LAPS: [f32; 2] = [0.006, 0.016];
const STRAP: f32 = 0.0040;
const STRAP_LINING: f32 = 0.0028;
/// Shares of a strap at its ends that lie closer, in under what they are sewn to.
const SEWN: f32 = 0.12;
/// And at which it goes over from the bones of what it is sewn to, to the shirt's.
const BORNE_BY_PANEL: f32 = 0.35;
const FARTHEST: f32 = 0.3;
/// Metres to a hole's edges, tried in turn: the shirt is cut away in places under a strap.
const HOLES: [f32; 6] = [0.008, 0.014, 0.020, 0.028, 0.038, 0.050];
/// Of its width, kept from its inner edge: the rest lay out over the arm's bend.
const NARROWED: f32 = 0.82;

const BUTTONS: &str = "Buttons";
const SHIRT: &str = "Hand";
const BAND: &str = "HandBand";

/// The neck's middle seen from over it, and metres from it a yoke comes down on its shirt and ends.
const NECK: Vec2 = Vec2::new(0.0, 0.015);
const YOKE: [f32; 2] = [0.080, 0.098];
const YOKE_ENDS: f32 = 0.106;
const YOKE_LAID: f32 = 0.0018;

pub fn lay(figure: &mut Figure) {
    yoke(figure);
    let shirt = cloth(figure, |name| [SHIRT, "HandFront", BAND].contains(&name));
    let buttons = figure.materials.iter().position(|m| m.name == BUTTONS);
    for far in ["", FAR] {
        let name = format!("HandWaistcoat{far}");
        let (knobs, cloths): (Vec<_>, Vec<_>) = figure
            .parts
            .iter_mut()
            .filter(|part| part.name == name)
            .partition(|part| part.material == buttons);
        let mut went = Vec::new();
        for part in cloths {
            let was: Vec<Vec3> = part.vertices.iter().map(at).collect();
            let pieces = pieces(part);
            fronts(part, &pieces, &shirt);
            strapped(part, &pieces, &shirt);
            smooth(&mut part.vertices, &part.indices);
            went.extend(was.into_iter().zip(part.vertices.iter().copied()));
        }
        // Whole, with the cloth it is sewn to.
        for v in knobs.into_iter().flat_map(|part| &mut part.vertices) {
            let p = at(v);
            let off = |(was, _): &&(Vec3, SkinnedVertex)| was.distance_squared(p);
            let sewn = went.iter().min_by(|a, b| off(a).total_cmp(&off(b)));
            if let Some((was, cloth)) = sewn {
                v.base.pos = (p + at(cloth) - *was).into();
                (v.joints, v.weights) = (cloth.joints, cloth.weights);
            }
        }
    }
}

/// Its outer rings went out over the arms' bend, where a coarse sheet stands up off a fine sleeve.
fn yoke(figure: &mut Figure) {
    let shirt = cloth(figure, |name| name == SHIRT);
    for part in &mut figure.parts {
        if part.name.strip_suffix(FAR).unwrap_or(&part.name) != BAND {
            continue;
        }
        let from_neck = |v: &SkinnedVertex| Vec2::new(at(v).x, at(v).z).distance(NECK);
        let far: Vec<f32> = part.vertices.iter().map(from_neck).collect();
        let faces = part.indices.as_chunks::<3>().0.iter();
        part.indices = faces
            .filter(|t| t.iter().all(|&i| far[i as usize] < YOKE_ENDS))
            .flatten()
            .copied()
            .collect();
        for (v, far) in part.vertices.iter_mut().zip(far) {
            let p = at(v);
            let share = smoothstep(YOKE[0], YOKE[1], far);
            let Some((found, _)) = shirt.nearest(p).filter(|_| share > 0.0) else {
                continue;
            };
            let (on, n) = shirt.point(&found);
            // By a hole of the shirt's, its edge is nearest: not under this.
            if (p - on).normalize_or(n).dot(n).abs() < 0.8 {
                continue;
            }
            v.base.pos = p.lerp(on + n * YOKE_LAID, share).into();
            (v.joints, v.weights) = between((v.joints, v.weights), shirt.skin(&found), share);
        }
        smooth(&mut part.vertices, &part.indices);
    }
}

/// Which place each corner is at, and which places are a strap's.
struct Pieces {
    place: Vec<usize>,
    strap: Vec<bool>,
}

fn pieces(part: &FigurePart) -> Pieces {
    let mut places: HashMap<[i32; 3], usize> = HashMap::new();
    let mut place = Vec::with_capacity(part.vertices.len());
    for v in &part.vertices {
        let next = places.len();
        let key = v.base.pos.map(|c| (c * 1e4).round() as i32);
        place.push(*places.entry(key).or_insert(next));
    }
    let mut of: Vec<usize> = (0..places.len()).collect();
    fn root(of: &mut [usize], mut at: usize) -> usize {
        while of[at] != at {
            of[at] = of[of[at]];
            at = of[at];
        }
        at
    }
    for t in part.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| root(&mut of, place[i as usize]));
        let least = a.min(b).min(c);
        for at in [a, b, c] {
            of[at] = least;
        }
    }
    let of: Vec<usize> = (0..of.len()).map(|at| root(&mut of, at)).collect();
    let mut lowest = vec![f32::MAX; of.len()];
    for (v, &place) in part.vertices.iter().zip(&place) {
        lowest[of[place]] = lowest[of[place]].min(v.base.pos[1]);
    }
    let strap = of.iter().map(|&piece| lowest[piece] > SHOULDER).collect();
    Pieces { place, strap }
}

impl Pieces {
    fn eased(&self, part: &FigurePart, mut by: Vec<Vec3>, rounds: usize) -> Vec<Vec3> {
        for _ in 0..rounds {
            let mut sums: Vec<(Vec3, f32)> = by.iter().map(|&by| (by, 1.0)).collect();
            for t in part.indices.as_chunks::<3>().0 {
                let places = t.map(|i| self.place[i as usize]);
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    for (into, from) in [(places[a], places[b]), (places[b], places[a])] {
                        sums[into].0 += by[from];
                        sums[into].1 += 1.0;
                    }
                }
            }
            by = sums.into_iter().map(|(sum, count)| sum / count).collect();
        }
        by
    }
}

/// Cut to stand 3 to 5 cm off a chest, they lie on it.
fn fronts(part: &mut FigurePart, pieces: &Pieces, shirt: &Clothes) {
    let mut by = vec![Vec3::ZERO; pieces.strap.len()];
    for (v, &place) in part.vertices.iter().zip(&pieces.place) {
        let p = at(v);
        let share = smoothstep(CHEST[0], CHEST[1], p.y);
        if pieces.strap[place] {
            continue;
        }
        if let Some((found, far)) = shirt.nearest(p).filter(|_| share > 0.0) {
            let over = (far - LAID).max(0.0) * (1.0 - STOOD) * share;
            by[place] = (shirt.point(&found).0 - p).normalize_or_zero() * over;
        }
    }
    let by = pieces.eased(part, by, EASINGS);
    for (v, &place) in part.vertices.iter_mut().zip(&pieces.place) {
        let share = smoothstep(CHEST[0], CHEST[1], v.base.pos[1]);
        let p = at(v) + by[place];
        v.base.pos = p.into();
        let laid = share > 0.0 && !pieces.strap[place];
        let Some((found, _)) = shirt.nearest(p).filter(|_| laid) else {
            continue;
        };
        (v.joints, v.weights) = between((v.joints, v.weights), shirt.skin(&found), share);
        let (on, n) = shirt.point(&found);
        let short = LAID * share - (p - on).dot(n);
        // Eased, an edge of it still stood off by its neighbours further down.
        let over = (p.distance(on) - EASED) * share;
        let back = (on - p).normalize_or_zero() * over.max(0.0);
        v.base.pos = (p + n * short.max(0.0) + back).into();
    }
}

/// Each strap over its shoulder again, from in under a front, as that now lies, to under the back.
fn strapped(part: &mut FigurePart, pieces: &Pieces, shirt: &Clothes) {
    let mut ups = vec![0.0f32; pieces.strap.len()];
    for (v, &place) in part.vertices.iter().zip(&pieces.place) {
        ups[place] += v.base.normal[1];
    }
    let strap = |place: usize| pieces.strap[place];
    let mut panels = part.clone();
    let faces = part.indices.as_chunks::<3>().0.iter();
    panels.indices = faces
        .filter(|t| !strap(pieces.place[t[0] as usize]))
        .flatten()
        .copied()
        .collect();
    let panels = Clothes::new(&[&panels]);
    for side in [-1.0f32, 1.0] {
        let mut across = [f32::MAX, f32::MIN];
        let mut deep = [f32::MAX, f32::MIN];
        for (v, &place) in part.vertices.iter().zip(&pieces.place) {
            let p = at(v);
            if strap(place) && p.x * side > 0.0 {
                across = [across[0].min(p.x), across[1].max(p.x)];
                deep = [deep[0].min(p.z), deep[1].max(p.z)];
            }
        }
        // How far back, or ahead, a front's or the back's top lies a lap down from its edge.
        let ends = [-1.0f32, 1.0].map(|ahead| {
            let top: Vec<Vec3> = part
                .vertices
                .iter()
                .zip(&pieces.place)
                .filter(|&(_, &place)| !strap(place))
                .map(|(v, _)| at(v))
                .filter(|p| (across[0]..across[1]).contains(&p.x) && (p.z - NECK.y) * ahead > 0.0)
                .collect();
            let high = top.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            let lap = high - LAPS[1]..high - LAPS[0];
            let lapped: Vec<f32> = top
                .iter()
                .filter(|p| lap.contains(&p.y))
                .map(|p| p.z)
                .collect();
            let count = lapped.len() as f32;
            (count > 0.0).then(|| lapped.iter().sum::<f32>() / count)
        });
        let [Some(back), Some(front)] = ends else {
            continue;
        };
        for (v, &place) in part.vertices.iter_mut().zip(&pieces.place) {
            let p = at(v);
            if !strap(place) || p.x * side <= 0.0 {
                continue;
            }
            let along = (p.z - deep[0]) / (deep[1] - deep[0]).max(1e-3);
            let inner = across.map(f32::abs).into_iter().fold(f32::MAX, f32::min);
            let x = (inner + (p.x.abs() - inner) * NARROWED) * side;
            let from = Vec3::new(x, SHOULDER + FARTHEST, back + (front - back) * along);
            let Some((on, n, skin)) = under(shirt, from) else {
                continue;
            };
            let sewn = smoothstep(0.0, SEWN, along.min(1.0 - along));
            let off = if ups[place] < 0.0 {
                STRAP_LINING
            } else {
                STRAP
            };
            let p = on + n * off * (0.4 + 0.6 * sewn);
            v.base.pos = p.into();
            let bends = smoothstep(0.0, BORNE_BY_PANEL, along.min(1.0 - along));
            let panel = panels.nearest(p).map_or(skin, |(f, _)| panels.skin(&f));
            (v.joints, v.weights) = between(panel, skin, bends);
        }
    }
}

/// The shirt straight under `from`: over a hole cut in it, what it is all round that.
fn under(shirt: &Clothes, from: Vec3) -> Option<(Vec3, Vec3, Borne)> {
    let down = |by: Vec3| shirt.cast(from + by, Vec3::NEG_Y, 2.0 * FARTHEST, Some(true));
    if let Some(found) = down(Vec3::ZERO) {
        let (on, n) = shirt.point(&found);
        return Some((on, n, shirt.skin(&found)));
    }
    HOLES.iter().find_map(|&wide| {
        // Only by both its sides, or a slope would lift it.
        let across = (0..4).filter_map(|turn| {
            let (s, c) = (PI * turn as f32 / 4.0).sin_cos();
            let by = Vec3::new(c, 0.0, s) * wide;
            Some([down(by)?, down(-by)?])
        });
        let round: Vec<_> = across.flatten().collect();
        let (mut high, mut n) = (0.0, Vec3::ZERO);
        for found in &round {
            let (at, out) = shirt.point(found);
            high += at.y / round.len() as f32;
            n += out;
        }
        let skin = mixed(round.iter().map(|found| shirt.skin(found)))?;
        Some((from.with_y(high), n.normalize_or(Vec3::Y), skin))
    })
}
