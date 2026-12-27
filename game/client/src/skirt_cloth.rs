//! Where a posed skirt's cloth is, so her own hands hang outside it (ADR 0565).

use crate::bones::Bones;
use crate::clothes::Clothes;
use drawing::figure_look::SKIRT;
use drawing::maths::smoothstep;
use glam::{Mat4, Quat, Vec3};
use shoal_asset::figure::{Figure, Skeleton, Trs};
use std::f32::consts::TAU;

const ROUND: usize = 16;
const ROWS: usize = 9;
/// Rays to a column: the furthest is taken, over the folds between.
const RAYS: usize = 5;
/// Metres in from the cloth's edges the first row and the last are.
const EDGE: f32 = 0.012;

/// Metres a finger's joint and a wrist's are kept off the cloth.
const FINGER: f32 = 0.013;
const WRIST: f32 = 0.034;
/// Metres down from her belt over which the cloth begins to count.
const WAIST: f32 = 0.05;
/// Metres past which a hand is not in the cloth's side but across her: less and less moved.
const MOST: [f32; 2] = [0.14, 0.22];
/// Shares of its move at which its elbow goes out with a hand.
const ELBOW: f32 = 0.6;

struct Node {
    at: Vec3,
    joints: [u32; 4],
    weights: [f32; 4],
}

/// Of a figure as it is bound: `ROWS` down each of `ROUND` columns.
pub struct SkirtCloth {
    nodes: Vec<Node>,
}

impl SkirtCloth {
    pub fn of(figure: &Figure) -> Option<SkirtCloth> {
        let part = figure.parts.iter().find(|part| part.name == SKIRT)?;
        let at = part.vertices.iter().map(|v| Vec3::from(v.base.pos));
        let low = at.clone().reduce(Vec3::min)?;
        let high = at.reduce(Vec3::max)?;
        let middle = (low + high) * 0.5;
        let cloth = Clothes::new(&[part]);
        let mut nodes = Vec::with_capacity(ROUND * ROWS);
        for column in 0..ROUND {
            for row in 0..ROWS {
                let y =
                    high.y - EDGE - (high.y - low.y - 2.0 * EDGE) * row as f32 / (ROWS - 1) as f32;
                let rays = (0..RAYS).filter_map(|ray| {
                    let off = (ray as f32 + 0.5) / RAYS as f32 - 0.5;
                    let (s, c) = (TAU * (column as f32 + off) / ROUND as f32).sin_cos();
                    let way = Vec3::new(s, 0.0, c);
                    let to = middle.with_y(y);
                    let found = cloth.cast(to + way, -way, 1.0, Some(true))?;
                    let far = (cloth.point(&found).0 - to).dot(way);
                    Some((far, cloth.skin(&found)))
                });
                let (far, (joints, weights)) = rays.max_by(|a, b| a.0.total_cmp(&b.0))?;
                let (s, c) = (TAU * column as f32 / ROUND as f32).sin_cos();
                nodes.push(Node {
                    at: middle.with_y(y) + Vec3::new(s, 0.0, c) * far,
                    joints,
                    weights,
                });
            }
        }
        Some(SkirtCloth { nodes })
    }

    fn posed(&self, palette: &[Mat4]) -> Hung {
        let at = self.nodes.iter().map(|node| {
            let bones = node.joints.iter().zip(&node.weights);
            bones
                .map(|(&joint, &weight)| palette[joint as usize].transform_point3(node.at) * weight)
                .sum::<Vec3>()
        });
        let at: Vec<Vec3> = at.collect();
        let mean = |row: usize| at.iter().skip(row).step_by(ROWS).sum::<Vec3>() / ROUND as f32;
        let (top, hem) = (mean(0), mean(ROWS - 1));
        Hung {
            down: (hem - top).normalize_or(Vec3::NEG_Y),
            at,
        }
    }
}

struct Hung {
    at: Vec<Vec3>,
    down: Vec3,
}

impl Hung {
    /// The way across her that has `point` out of the cloth by `off`; none past its edges.
    fn out(&self, point: Vec3, off: f32) -> Vec3 {
        let height = point.dot(self.down);
        let top = self.at.iter().step_by(ROWS);
        let under = top.map(|top| height - top.dot(self.down));
        let under = under.fold(f32::MAX, f32::min);
        let mut ring = [Vec3::ZERO; ROUND];
        for (across, column) in ring.iter_mut().zip(self.at.chunks(ROWS)) {
            let crossed = column.windows(2).find_map(|ends| {
                let [high, low] = [ends[0], ends[1]].map(|end| end.dot(self.down));
                let share = (height - high) / (low - high).max(1e-5);
                (0.0..=1.0)
                    .contains(&share)
                    .then(|| ends[0].lerp(ends[1], share))
            });
            let Some(crossed) = crossed else {
                return Vec3::ZERO;
            };
            *across = crossed;
        }
        let middle = ring.iter().sum::<Vec3>() / ROUND as f32;
        let from = point - middle;
        let from = from - self.down * from.dot(self.down);
        let Some(way) = from.try_normalize() else {
            return Vec3::ZERO;
        };
        let side = self.down.cross(way);
        let mut cloth = 0.0f32;
        for at in 0..ROUND {
            let [a, b] = [ring[at] - middle, ring[(at + 1) % ROUND] - middle];
            let (aside, beside) = (a.dot(side), b.dot(side));
            if aside.signum() != beside.signum() {
                let share = aside / (aside - beside);
                cloth = cloth.max(a.lerp(b, share).dot(way));
            }
        }
        let past = cloth + off - from.length();
        let there = smoothstep(0.0, WAIST, under) * smoothstep(MOST[1], MOST[0], past);
        way * past.max(0.0) * there
    }
}

/// Each arm let out from the shoulder till its hand is outside her skirt; `held` is what stops it.
pub fn hands_out(
    (skeleton, bones, skirt): (&Skeleton, &Bones, &SkirtCloth),
    held: impl Fn(Vec3) -> Vec3,
    pose: &mut [Trs],
    globals: &mut Vec<Mat4>,
) {
    let mut palette = Vec::new();
    crate::bones::palette_into(skeleton, pose, globals, &mut palette);
    let hung = skirt.posed(&palette);
    for side in 0..2 {
        let Some([upper, fore, hand]) = bones.arm(side) else {
            continue;
        };
        let at = |node: usize| globals[node].w_axis.truncate();
        let (shoulder, elbow, wrist) = (at(upper), at(fore), at(hand));
        let fingers = bones.fingers(side).iter().map(|&finger| (finger, FINGER));
        let by = fingers
            .chain([(hand, WRIST)])
            .map(|(node, off)| hung.out(at(node), off))
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .unwrap_or(Vec3::ZERO);
        let by = by + held(wrist + by);
        if by.length_squared() < 1e-8 {
            continue;
        }
        let hint = elbow + by * ELBOW;
        let (first, second) = drawing::arm_reach::reach(shoulder, elbow, wrist, wrist + by, hint);
        let kept: Quat = (second * first).inverse();
        for (node, turn) in [(upper, first), (fore, second), (hand, kept)] {
            crate::bones::turn_at(skeleton, pose, node, turn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::tests::filed_figures;

    /// Fingers' joints within her skirt as it is posed.
    fn sunk(figure: &Figure, bones: &Bones, pose: &[Trs]) -> usize {
        let (mut globals, mut palette) = (Vec::new(), Vec::new());
        crate::bones::palette_into(&figure.skeleton, pose, &mut globals, &mut palette);
        let part = figure.parts.iter().find(|part| part.name == SKIRT);
        let mut part = part.expect("a skirt").clone();
        for v in &mut part.vertices {
            let borne = v.joints.iter().zip(&v.weights);
            let at = Vec3::from(v.base.pos);
            let to = borne.map(|(&j, &w)| palette[j as usize].transform_point3(at) * w);
            v.base.pos = to.sum::<Vec3>().into();
        }
        let cloth = Clothes::new(&[&part]);
        let mean = part.vertices.iter().map(|v| Vec3::from(v.base.pos));
        let mean = mean.sum::<Vec3>() / part.vertices.len() as f32;
        let fingers = (0..2).flat_map(|side| bones.fingers(side));
        let within = fingers.filter(|&&finger| {
            let at = globals[finger].w_axis.truncate();
            let out = (at - mean).with_y(0.0).normalize_or(Vec3::X);
            cloth.cast(at, out, 0.3, None).is_some()
        });
        within.count()
    }

    #[test]
    fn her_hands_hang_outside_her_skirt() {
        for (name, figure) in filed_figures() {
            let mut figure = figure.clone();
            crate::worn_over::fit(&mut figure);
            crate::figure_bind::settle(&mut figure);
            let Some(skirt) = SkirtCloth::of(&figure) else {
                continue;
            };
            let bones = Bones::of(&figure.skeleton);
            for clip in ["Idle", "Walk", "Run", "Brace", "Stagger"] {
                let moves = figure.clip(clip).expect(clip);
                let (mut before, mut after) = (0, 0);
                for step in 0..8 {
                    let mut pose = figure.skeleton.rest.clone();
                    moves.sample(moves.duration * step as f32 / 8.0, true, &mut pose);
                    before += sunk(&figure, &bones, &pose);
                    let whom = (&figure.skeleton, &bones, &skirt);
                    hands_out(whom, |_| Vec3::ZERO, &mut pose, &mut Vec::new());
                    after += sunk(&figure, &bones, &pose);
                }
                assert!(clip != "Idle" || before > 0, "{name}: nothing to mend");
                assert_eq!(after, 0, "{name} {clip}: joints in her skirt");
            }
        }
    }
}
