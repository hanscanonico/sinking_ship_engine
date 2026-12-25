//! A power's band as a sash drawn taut round the clothes, skinned as they are (ADR 0510).

use crate::straps::outward;
use drawing::seat_charge::{BAND_AT, BAND_DEEP, BAND_LOWEST};
use glam::{Mat4, Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart, Skeleton};
use shoal_render::{SkinnedVertex, Vertex};
use std::f32::consts::TAU;

/// Metres between the levels the clothes are cut at, and corners round each.
const LEVEL: f32 = 0.01;
const AROUND: usize = 56;

/// Metres past the highest and the lowest band's middle that levels are cut.
const MARGIN: f32 = BAND_DEEP * 1.6;

/// Metres a sash stands off the clothes: its cloth's thickness, and what a bend squeezes out.
const LIFT: f32 = 0.010;

/// Across its depth, from its lower hem to its upper: shares of the depth and of LIFT.
const PROFILE: [(f32, f32); 6] = [
    (-0.5, -0.3),
    (-0.47, 0.85),
    (-0.2, 1.0),
    (0.2, 1.0),
    (0.47, 0.85),
    (0.5, -0.3),
];

/// The share of a corner's weight on its arms past which it is a sleeve, under which no sash goes.
const SLEEVE: f32 = 0.35;

/// Joints and their weights, heaviest first.
type Skin = ([u32; 4], [f32; 4]);

#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec2,
    skin: Skin,
}

/// The outline a taut sash takes round a figure's trunk at each level, in its bind pose.
#[derive(Clone, Debug)]
pub struct Trunk {
    /// Heights of its hips and of its neck over them.
    hips: f32,
    spine: f32,
    lowest: f32,
    levels: Vec<Vec<Spot>>,
}

impl Trunk {
    /// Round these parts of the figure; none for one with no spine or nothing worn round it.
    pub fn of(figure: &Figure, worn: &[usize]) -> Option<Trunk> {
        let hips = bound_at(&figure.skeleton, "spine_01")?;
        let neck = bound_at(&figure.skeleton, "neck_01")?;
        let spine = neck.y - hips.y;
        let sleeves = sleeves_of(&figure.skeleton);
        let lowest = hips.y + BAND_LOWEST * spine - MARGIN;
        let highest = hips.y + BAND_AT * spine + MARGIN;
        let count = ((highest - lowest) / LEVEL).ceil().max(0.0) as usize + 1;
        let mut cuts: Vec<Vec<Spot>> = vec![Vec::new(); count];
        for &part in worn {
            cut(&figure.parts[part], &sleeves, lowest, &mut cuts);
        }
        let middle = Vec2::new(hips.x + neck.x, hips.z + neck.z) * 0.5;
        let levels = cuts
            .into_iter()
            .map(|spots| outline(hull(spots), middle))
            .collect::<Option<Vec<_>>>()?;
        Some(Trunk {
            hips: hips.y,
            spine,
            lowest,
            levels,
        })
    }

    pub fn spine(&self) -> f32 {
        self.spine
    }

    /// Its middle a share up the spine, so many times BAND_DEEP deep.
    pub fn sash(&self, share: f32, deep: f32) -> (Vec<SkinnedVertex>, Vec<u32>) {
        let middle = self.hips + self.spine * share;
        let rows: Vec<Vec<(Vec3, Skin)>> = PROFILE
            .iter()
            .map(|(up, out)| self.row(middle + BAND_DEEP * deep * up, LIFT * out))
            .collect();
        let at = |row: usize, corner: usize| rows[row][corner % AROUND].0;
        let mut vertices = Vec::with_capacity(rows.len() * AROUND);
        for (row, corners) in rows.iter().enumerate() {
            let (under, over) = (row.saturating_sub(1), (row + 1).min(rows.len() - 1));
            for (corner, &(pos, (joints, weights))) in corners.iter().enumerate() {
                let along = at(row, corner + 1) - at(row, corner + AROUND - 1);
                let up = at(over, corner) - at(under, corner);
                let tangent = along.normalize_or(Vec3::X);
                vertices.push(SkinnedVertex {
                    base: Vertex {
                        pos: pos.into(),
                        normal: up.cross(along).normalize_or(Vec3::Z).into(),
                        tangent: [tangent.x, tangent.y, tangent.z, 1.0],
                        uv: [0.0, 0.0],
                        uv1: [0, 0],
                    },
                    joints,
                    weights,
                });
            }
        }
        let mut indices = Vec::with_capacity((rows.len() - 1) * AROUND * 6);
        for row in 0..rows.len() - 1 {
            for corner in 0..AROUND {
                let next = (corner + 1) % AROUND;
                let [a, b, c, d] = [
                    (row, corner),
                    (row, next),
                    (row + 1, corner),
                    (row + 1, next),
                ]
                .map(|(row, corner)| (row * AROUND + corner) as u32);
                indices.extend_from_slice(&[a, b, c, c, b, d]);
            }
        }
        let indices = outward(&vertices, &indices);
        (vertices, indices)
    }

    fn row(&self, height: f32, lift: f32) -> Vec<(Vec3, Skin)> {
        let last = self.levels.len() - 1;
        let along = ((height - self.lowest) / LEVEL).clamp(0.0, last as f32);
        let under = (along as usize).min(last.saturating_sub(1));
        let share = along - under as f32;
        let (below, above) = (&self.levels[under], &self.levels[(under + 1).min(last)]);
        let spots: Vec<Spot> = below
            .iter()
            .zip(above)
            .map(|(a, b)| between(a, b, share))
            .collect();
        (0..AROUND)
            .map(|corner| {
                let (before, after) = (
                    spots[(corner + AROUND - 1) % AROUND].at,
                    spots[(corner + 1) % AROUND].at,
                );
                let out = -(after - before).perp().normalize_or_zero();
                let at = spots[corner].at + out * lift;
                (Vec3::new(at.x, height, at.y), spots[corner].skin)
            })
            .collect()
    }
}

fn bound_at(skeleton: &Skeleton, name: &str) -> Option<Vec3> {
    let joint = skeleton
        .joint_nodes
        .iter()
        .position(|&node| skeleton.names[node].eq_ignore_ascii_case(name))?;
    let bind: Mat4 = skeleton.inverse_bind[joint].inverse();
    Some(bind.w_axis.truncate())
}

/// For each skin joint, whether it is an upper arm or hangs from one.
fn sleeves_of(skeleton: &Skeleton) -> Vec<bool> {
    skeleton
        .joint_nodes
        .iter()
        .map(|&node| {
            let mut above = Some(node);
            while let Some(at) = above {
                if skeleton.names[at]
                    .to_ascii_lowercase()
                    .starts_with("upperarm")
                {
                    return true;
                }
                above = skeleton.parents[at];
            }
            false
        })
        .collect()
}

/// Where each triangle's sides cross each level.
fn cut(part: &FigurePart, sleeves: &[bool], lowest: f32, cuts: &mut [Vec<Spot>]) {
    let on_arms = |v: &SkinnedVertex| {
        let held = v.joints.iter().zip(&v.weights);
        held.filter(|(&joint, _)| sleeves.get(joint as usize).is_some_and(|&arm| arm))
            .map(|(_, weight)| weight)
            .sum::<f32>()
            > SLEEVE
    };
    let sleeved: Vec<bool> = part.vertices.iter().map(on_arms).collect();
    for triangle in part.indices.as_chunks::<3>().0 {
        let corners = triangle.map(|i| i as usize);
        if corners.iter().any(|&corner| sleeved[corner]) {
            continue;
        }
        for side in 0..3 {
            let ends = [corners[side], corners[(side + 1) % 3]].map(|i| &part.vertices[i]);
            let [low, high] = if ends[0].base.pos[1] <= ends[1].base.pos[1] {
                ends
            } else {
                [ends[1], ends[0]]
            };
            let (from, to) = (low.base.pos[1], high.base.pos[1]);
            let first = ((from - lowest) / LEVEL).ceil().max(0.0) as usize;
            for (level, spots) in cuts.iter_mut().enumerate().skip(first) {
                let height = lowest + level as f32 * LEVEL;
                if height > to {
                    break;
                }
                let share = (height - from) / (to - from).max(1e-6);
                spots.push(between(&spot(low), &spot(high), share));
            }
        }
    }
}

fn spot(vertex: &SkinnedVertex) -> Spot {
    Spot {
        at: Vec2::new(vertex.base.pos[0], vertex.base.pos[2]),
        skin: (vertex.joints, vertex.weights),
    }
}

fn between(a: &Spot, b: &Spot, share: f32) -> Spot {
    let share = share.clamp(0.0, 1.0);
    let mut held: Vec<(u32, f32)> = Vec::with_capacity(8);
    for (skin, part) in [(a.skin, 1.0 - share), (b.skin, share)] {
        for (joint, weight) in skin.0.into_iter().zip(skin.1) {
            let weight = weight * part;
            if weight <= 0.0 {
                continue;
            }
            match held.iter_mut().find(|(of, _)| *of == joint) {
                Some((_, sum)) => *sum += weight,
                None => held.push((joint, weight)),
            }
        }
    }
    held.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    held.truncate(4);
    let whole = held.iter().map(|(_, weight)| weight).sum::<f32>().max(1e-6);
    let mut skin: Skin = ([0; 4], [0.0; 4]);
    for (at, (joint, weight)) in held.into_iter().enumerate() {
        skin.0[at] = joint;
        skin.1[at] = weight / whole;
    }
    Spot {
        at: a.at.lerp(b.at, share),
        skin,
    }
}

/// The convex outline of the spots, turning from +x toward +y.
fn hull(mut spots: Vec<Spot>) -> Vec<Spot> {
    spots.sort_by(|a, b| a.at.x.total_cmp(&b.at.x).then(a.at.y.total_cmp(&b.at.y)));
    let mut around: Vec<Spot> = Vec::new();
    let mut half = |spots: &mut dyn Iterator<Item = &Spot>| {
        let from = around.len();
        for spot in spots {
            while around.len() >= from + 2 {
                let [a, b] = [around[around.len() - 2].at, around[around.len() - 1].at];
                if (b - a).perp_dot(spot.at - b) > 1e-9 {
                    break;
                }
                around.pop();
            }
            around.push(*spot);
        }
        around.pop();
    };
    half(&mut spots.iter());
    half(&mut spots.iter().rev());
    around
}

/// The hull met by even turns about a middle; none where it does not go round it.
fn outline(hull: Vec<Spot>, middle: Vec2) -> Option<Vec<Spot>> {
    (0..AROUND)
        .map(|corner| {
            let way = Vec2::from_angle(corner as f32 * TAU / AROUND as f32);
            (0..hull.len()).find_map(|side| {
                let (a, b) = (&hull[side], &hull[(side + 1) % hull.len()]);
                let (from, along) = (a.at - middle, b.at - a.at);
                let turned = way.perp_dot(along);
                if turned.abs() < 1e-9 {
                    return None;
                }
                let share = -way.perp_dot(from) / turned;
                let reach = from.perp_dot(along) / turned;
                ((-1e-4..=1.0001).contains(&share) && reach > 0.0).then(|| between(a, b, share))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawing::figure_look::{self, FigureLook};
    use drawing::seat_charge::band_rows;

    fn trunks() -> Vec<(String, Trunk)> {
        let figures = crate::people::tests::filed_figures();
        assert_eq!(figures.len(), figure_look::FIGURES.len());
        figures
            .iter()
            .enumerate()
            .map(|(at, (name, figure))| {
                let look = (0..200).map(FigureLook::new).find(|look| look.figure == at);
                let look = look.unwrap_or_else(|| panic!("{name}: nobody's"));
                let (worn, _) = crate::people::worn_parts(figure, &look);
                let trunk = Trunk::of(figure, &worn).unwrap_or_else(|| panic!("{name}: no trunk"));
                (name.clone(), trunk)
            })
            .collect()
    }

    #[test]
    fn a_sash_goes_round_every_figure_and_no_wider_than_a_trunk() {
        for (name, trunk) in trunks() {
            for (share, deep) in band_rows(&[1.0; 11], trunk.spine()) {
                let (vertices, _) = trunk.sash(share, deep);
                let across = |axis: usize| {
                    let along = vertices.iter().map(|v| v.base.pos[axis]);
                    along.clone().fold(f32::MIN, f32::max) - along.fold(f32::MAX, f32::min)
                };
                assert!(
                    (0.2..0.52).contains(&across(0)) && (0.15..0.45).contains(&across(2)),
                    "{name} at {share}: {} m by {} m",
                    across(0),
                    across(2)
                );
            }
        }
    }

    #[test]
    fn a_sash_is_worn_by_the_spine_faces_out_and_is_closed() {
        for (name, trunk) in trunks() {
            let (vertices, indices) = trunk.sash(BAND_AT, 1.0);
            assert_eq!(vertices.len(), PROFILE.len() * AROUND);
            assert_eq!(indices.len(), (PROFILE.len() - 1) * AROUND * 6);
            for v in &vertices {
                assert!((v.weights.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{name}");
            }
            let outer = &vertices[2 * AROUND..3 * AROUND];
            let middle = outer.iter().map(|v| Vec3::from(v.base.pos)).sum::<Vec3>() / AROUND as f32;
            for v in outer {
                let out = Vec3::from(v.base.pos) - middle;
                assert!(
                    Vec3::from(v.base.normal).dot(out) > 0.0,
                    "{name}: a side turned in"
                );
            }
        }
    }
}
