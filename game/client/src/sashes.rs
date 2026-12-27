//! A power's band as a sash wound round the clothes, skinned as they are (ADR 0510, 0566).

use crate::straps::outward;
use drawing::seat_charge::{BAND_AT, BAND_DEEP, BAND_LOWEST};
use glam::{Mat4, Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart, Skeleton};
use shoal_render::{SkinnedVertex, Vertex};
use std::f32::consts::TAU;

/// Metres between the levels the clothes are cut at, and corners round each.
const LEVEL: f32 = 0.01;
const AROUND: usize = 72;

/// Metres past the highest and the lowest band's middle that levels are cut.
const MARGIN: f32 = BAND_DEEP * 1.8;

/// Metres a sash stands off the clothes near by, and off a far figure's, coarser than they are.
const LIFT: f32 = 0.0045;
const FAR_LIFT: f32 = 0.010;

/// Across its depth, from its lower hem to its upper: shares of the depth and of LIFT, pleated.
const PROFILE: [(f32, f32); 9] = [
    (-0.50, -0.6),
    (-0.48, 0.85),
    (-0.30, 1.20),
    (-0.10, 0.95),
    (0.04, 1.30),
    (0.18, 1.00),
    (0.34, 1.20),
    (0.48, 0.85),
    (0.50, -0.6),
];

/// Shares of its depth its pleats wander by, and metres its hems do.
const PLEATS_WANDER: f32 = 0.07;
const HEMS_WANDER: f32 = 0.0035;

/// The share of a corner's weight on its arms past which it is a sleeve, under which no sash goes.
const SLEEVE: f32 = 0.35;

/// Corners to either side it is drawn taut from: over a lapel or a spine's hollow, not a waist's.
const TAUT: usize = 5;

/// Joints and their weights, heaviest first.
type Skin = ([u32; 4], [f32; 4]);

#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec2,
    skin: Skin,
}

/// A triangle's side crossed by a level, a share from one corner of its part to another.
#[derive(Clone, Copy, Debug)]
struct End<'a> {
    at: Vec2,
    corners: [&'a SkinnedVertex; 2],
    share: f32,
}

impl End<'_> {
    fn spot(&self) -> Spot {
        let [a, b] = self.corners.map(spot);
        between(&a, &b, self.share)
    }
}

/// Where a line of cloth is met; its weights are mixed only once it is the outermost.
#[derive(Clone, Copy, Debug)]
struct Line<'a> {
    reach: f32,
    a: End<'a>,
    b: End<'a>,
    share: f32,
}

/// The outermost of the clothes at each turn about a middle, where any are met.
type Met<'a> = Vec<Option<Line<'a>>>;

/// The outline a sash takes round a figure's trunk at each level, in its bind pose.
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
        let middle = Vec2::new(hips.x + neck.x, hips.z + neck.z) * 0.5;
        let mut cuts: Vec<Met> = vec![vec![None; AROUND]; count];
        for &part in worn {
            cut(&figure.parts[part], &sleeves, (lowest, middle), &mut cuts);
        }
        let levels = cuts
            .into_iter()
            .map(|met| {
                let mixed = |line: Line| between(&line.a.spot(), &line.b.spot(), line.share);
                let spots = met.into_iter().map(|line| line.map(mixed)).collect();
                Some(eased(&taut(&closed(spots)?, middle)))
            })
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

    /// Its middle a share up the spine, so many times BAND_DEEP deep, over a `far` figure or not.
    pub fn sash(&self, (share, deep): (f32, f32), far: bool) -> (Vec<SkinnedVertex>, Vec<u32>) {
        let middle = self.hips + self.spine * share;
        let lift = if far { FAR_LIFT } else { LIFT };
        // Each its own: no two worn together are pleated alike.
        let own = share * 40.0;
        let rows: Vec<Vec<(Vec3, Skin)>> = PROFILE
            .iter()
            .map(|&(up, out)| {
                let height = |turn: f32| {
                    let hem = (turn * 2.0 + own).sin() + 0.6 * (turn * 5.0 + own * 1.7).sin();
                    let pleat = (turn * 3.0 + own * 2.3).sin() * (1.0 - 4.0 * up * up).max(0.0);
                    let wide = BAND_DEEP * deep;
                    middle + wide * (up + PLEATS_WANDER * pleat) + HEMS_WANDER * hem
                };
                self.row(height, lift * out)
            })
            .collect();
        let at = |row: usize, corner: usize| rows[row][corner % AROUND].0;
        let mut vertices = Vec::with_capacity(rows.len() * (AROUND + 1));
        let mut round = 0.0;
        for corner in 0..=AROUND {
            for (row, &(up, _)) in PROFILE.iter().enumerate() {
                let (pos, (joints, weights)) = rows[row][corner % AROUND];
                let (under, over) = (row.saturating_sub(1), (row + 1).min(rows.len() - 1));
                let along = at(row, corner + 1) - at(row, corner + AROUND - 1);
                let across = at(over, corner) - at(under, corner);
                let tangent = along.normalize_or(Vec3::X);
                vertices.push(SkinnedVertex {
                    base: Vertex {
                        pos: pos.into(),
                        normal: across.cross(along).normalize_or(Vec3::Z).into(),
                        tangent: [tangent.x, tangent.y, tangent.z, 1.0],
                        uv: [round, BAND_DEEP * deep * up],
                        uv1: Vertex::uv1_from([0.875, 0.5]),
                    },
                    joints,
                    weights,
                });
            }
            let half = rows.len() / 2;
            round += at(half, corner).distance(at(half, corner + 1));
        }
        let mut indices = Vec::with_capacity((rows.len() - 1) * AROUND * 6);
        for row in 0..rows.len() - 1 {
            for corner in 0..AROUND {
                let [a, b, c, d] = [
                    (row, corner),
                    (row, corner + 1),
                    (row + 1, corner),
                    (row + 1, corner + 1),
                ]
                .map(|(row, corner)| (corner * rows.len() + row) as u32);
                indices.extend_from_slice(&[a, b, c, c, b, d]);
            }
        }
        let indices = outward(&vertices, &indices);
        (vertices, indices)
    }

    fn row(&self, height: impl Fn(f32) -> f32, lift: f32) -> Vec<(Vec3, Skin)> {
        let last = self.levels.len() - 1;
        let spots: Vec<(f32, Spot)> = (0..AROUND)
            .map(|corner| {
                let height = height(corner as f32 * TAU / AROUND as f32);
                let along = ((height - self.lowest) / LEVEL).clamp(0.0, last as f32);
                let under = (along as usize).min(last.saturating_sub(1));
                let (below, above) = (&self.levels[under], &self.levels[(under + 1).min(last)]);
                let spot = between(&below[corner], &above[corner], along - under as f32);
                (height, spot)
            })
            .collect();
        (0..AROUND)
            .map(|corner| {
                let (before, after) = (
                    spots[(corner + AROUND - 1) % AROUND].1.at,
                    spots[(corner + 1) % AROUND].1.at,
                );
                let out = -(after - before).perp().normalize_or_zero();
                let (height, spot) = spots[corner];
                let at = spot.at + out * lift;
                (Vec3::new(at.x, height, at.y), spot.skin)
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

/// Where each triangle crosses each level, kept where it is the outermost.
fn cut<'a>(
    part: &'a FigurePart,
    sleeves: &[bool],
    (lowest, middle): (f32, Vec2),
    cuts: &mut [Met<'a>],
) {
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
        let corners = corners.map(|i| &part.vertices[i]);
        let heights = corners.map(|v| v.base.pos[1]);
        let (from, to) = heights
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), &y| {
                (low.min(y), high.max(y))
            });
        let first = ((from - lowest) / LEVEL).ceil().max(0.0) as usize;
        for (level, met) in cuts.iter_mut().enumerate().skip(first) {
            let height = lowest + level as f32 * LEVEL;
            if height > to {
                break;
            }
            let mut ends = (0..3).filter_map(|side| {
                let (a, b) = (side, (side + 1) % 3);
                let share = (height - heights[a]) / (heights[b] - heights[a]);
                let corners = [corners[a], corners[b]];
                let [from, to] = corners.map(|v| Vec2::new(v.base.pos[0], v.base.pos[2]));
                ((heights[a] < height) != (heights[b] < height)).then(|| End {
                    at: from.lerp(to, share),
                    corners,
                    share,
                })
            });
            if let (Some(a), Some(b)) = (ends.next(), ends.next()) {
                pass(met, middle, a, b);
            }
        }
    }
}

/// A line of cloth from `a` to `b`, at the turns it covers.
fn pass<'a>(met: &mut Met<'a>, middle: Vec2, a: End<'a>, b: End<'a>) {
    let step = TAU / AROUND as f32;
    let turns = (b.at - middle).angle_to(a.at - middle);
    let from = if turns > 0.0 { b } else { a };
    let first = (from.at - middle).to_angle() / step;
    let last = first + turns.abs() / step;
    for corner in first.ceil() as i32..=last.floor() as i32 {
        let at = corner.rem_euclid(AROUND as i32) as usize;
        let Some((share, reach)) = crossed(middle, corner as f32 * step, a.at, b.at) else {
            continue;
        };
        if met[at].is_none_or(|was| was.reach < reach) {
            met[at] = Some(Line { reach, a, b, share });
        }
    }
}

/// The share along the line from `a` to `b` a turn about `middle` meets it at, and how far out.
fn crossed(middle: Vec2, turn: f32, a: Vec2, b: Vec2) -> Option<(f32, f32)> {
    let way = Vec2::from_angle(turn);
    let along = b - a;
    let turned = way.perp_dot(along);
    let share = -way.perp_dot(a - middle) / turned;
    (turned.abs() > 1e-9 && (-1e-3..=1.001).contains(&share))
        .then(|| (share, (a + along * share).distance(middle)))
}

/// Drawn straight across where a sleeve was left out; none where hardly any cloth goes round.
fn closed(met: Vec<Option<Spot>>) -> Option<Vec<Spot>> {
    if met.iter().flatten().count() * 2 < AROUND {
        return None;
    }
    let found = |from: usize, way: usize| {
        (0..AROUND).find_map(|off| {
            let at = (from + off * way) % AROUND;
            met[at].as_ref().map(|spot| (off, spot))
        })
    };
    (0..AROUND)
        .map(|corner| {
            let (after, next) = found(corner, 1)?;
            let (before, last) = found(corner, AROUND - 1)?;
            let share = before as f32 / (before + after).max(1) as f32;
            Some(between(last, next, share))
        })
        .collect()
}

/// Over what lies hollow between corners up to TAUT away.
fn taut(spots: &[Spot], middle: Vec2) -> Vec<Spot> {
    let step = TAU / AROUND as f32;
    (0..AROUND)
        .map(|corner| {
            let mut furthest = spots[corner].at.distance(middle);
            let mut over = None;
            for before in 1..=TAUT {
                for after in 1..=TAUT {
                    let a = &spots[(corner + AROUND - before) % AROUND];
                    let b = &spots[(corner + after) % AROUND];
                    match crossed(middle, corner as f32 * step, a.at, b.at) {
                        Some((share, reach)) if reach > furthest => {
                            furthest = reach;
                            over = Some((a, b, share));
                        }
                        _ => {}
                    }
                }
            }
            over.map_or(spots[corner], |(a, b, share)| between(a, b, share))
        })
        .collect()
}

/// Its weights evened with those beside it: it stretches where cloth would crease.
fn eased(spots: &[Spot]) -> Vec<Spot> {
    (0..AROUND)
        .map(|corner| {
            let beside = between(
                &spots[(corner + AROUND - 1) % AROUND],
                &spots[(corner + 1) % AROUND],
                0.5,
            );
            Spot {
                at: spots[corner].at,
                ..between(&spots[corner], &beside, 0.4)
            }
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use drawing::figure_look::{self, FigureLook};
    use drawing::seat_charge::band_rows;

    fn trunks() -> Vec<(String, Trunk, Vec<bool>)> {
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
                (name.clone(), trunk, sleeves_of(&figure.skeleton))
            })
            .collect()
    }

    #[test]
    fn a_sash_goes_round_every_figure_and_no_wider_than_a_trunk() {
        for (name, trunk, _) in trunks() {
            for (share, deep) in band_rows(&[1.0; 11], trunk.spine()) {
                let (vertices, _) = trunk.sash((share, deep), false);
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
        for (name, trunk, sleeves) in trunks() {
            let (vertices, indices) = trunk.sash((BAND_AT, 1.0), false);
            assert_eq!(vertices.len(), PROFILE.len() * (AROUND + 1));
            assert_eq!(indices.len(), (PROFILE.len() - 1) * AROUND * 6);
            let (first, last) = (&vertices[0], &vertices[PROFILE.len() * AROUND]);
            assert_eq!(first.base.pos, last.base.pos, "{name}: open");
            for v in &vertices {
                assert!((v.weights.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{name}");
                let held = v.joints.iter().zip(&v.weights);
                let on_arms: f32 = held
                    .filter(|(&joint, _)| sleeves[joint as usize])
                    .map(|(_, weight)| weight)
                    .sum();
                assert!(on_arms < SLEEVE, "{name}: an arm drags it by {on_arms}");
            }
            let outer: Vec<_> = vertices.iter().skip(4).step_by(PROFILE.len()).collect();
            let middle =
                outer.iter().map(|v| Vec3::from(v.base.pos)).sum::<Vec3>() / outer.len() as f32;
            for v in outer {
                let out = Vec3::from(v.base.pos) - middle;
                assert!(
                    Vec3::from(v.base.normal).dot(out) > 0.0,
                    "{name}: a side turned in"
                );
            }
        }
    }

    #[test]
    fn a_sash_bridges_a_hollow_and_a_sleeves_gap_but_keeps_to_the_cloth() {
        let round = |reach: &dyn Fn(usize) -> Option<f32>| -> Vec<Option<Spot>> {
            (0..AROUND)
                .map(|corner| {
                    let way = Vec2::from_angle(corner as f32 * TAU / AROUND as f32);
                    reach(corner).map(|reach| Spot {
                        at: way * reach,
                        skin: ([0; 4], [1.0, 0.0, 0.0, 0.0]),
                    })
                })
                .collect()
        };
        let far = |spots: &[Spot], corner: usize| spots[corner].at.length();
        let hollow = round(&|corner| Some(if corner == 20 { 0.12 } else { 0.15 }));
        let spots = taut(&closed(hollow).expect("whole"), Vec2::ZERO);
        assert!((far(&spots, 20) - 0.15).abs() < 1e-3);
        assert!((far(&spots, 50) - 0.15).abs() < 1e-3, "no further off");
        let gap = round(&|corner| (!(30..36).contains(&corner)).then_some(0.15));
        let spots = closed(gap).expect("most of it");
        assert!((0.13..0.15).contains(&far(&spots, 33)));
        assert!(closed(round(&|corner| (corner < 20).then_some(0.15))).is_none());
    }
}
