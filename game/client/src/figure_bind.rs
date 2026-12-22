//! A figure bound as its clothes were fitted, arms half down, not as its file rests (ADR 0333).

use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};
use shoal_asset::figure::{Channel, Clip, Figure, Skeleton, Trs};

/// Radians about each bone's own axes from MakeHuman's stance to the file's rest, arms out.
const RAISED: [(&str, [f32; 3]); 10] = [
    ("clavicle_l", [0.0, 0.0, 0.261_799_4]),
    ("clavicle_r", [0.0, 0.0, -0.261_799_4]),
    ("upperarm_l", [0.0, 0.0, 0.558_505_36]),
    ("upperarm_r", [0.0, 0.0, -0.558_505_36]),
    ("lowerarm_l", [-0.610_865_24, 0.0, 0.0]),
    ("lowerarm_r", [-0.610_865_24, 0.0, 0.0]),
    ("thigh_l", [0.052_359_88, 0.0, 0.095_993_11]),
    ("thigh_r", [0.052_359_88, 0.0, -0.095_993_11]),
    ("foot_l", [0.0, 0.095_993_11, -0.052_359_88]),
    ("foot_r", [0.0, -0.095_993_11, 0.052_359_88]),
];

/// After all that is laid on the clothes, which is measured with the arms out.
pub fn settle(figure: &mut Figure) {
    bind(figure);
    for side in ["l", "r"] {
        lower_shoulder(figure, side);
    }
}

fn raised(name: &str) -> Option<Quat> {
    let (_, [x, y, z]) = RAISED.iter().find(|(bone, _)| *bone == name)?;
    Some(Quat::from_euler(EulerRot::ZYX, *z, *y, *x))
}

fn globals(skeleton: &Skeleton, pose: &[Trs]) -> Vec<Mat4> {
    let mut all: Vec<Mat4> = Vec::with_capacity(pose.len());
    for (trs, parent) in pose.iter().zip(&skeleton.parents) {
        let local = trs.matrix();
        all.push(parent.map_or(local, |p| all[p] * local));
    }
    all
}

/// Corners put where the stance has them and bound there: at the file's rest nothing moves.
fn bind(figure: &mut Figure) {
    let skeleton = &mut figure.skeleton;
    let mut stance = skeleton.rest.clone();
    for (trs, name) in stance.iter_mut().zip(&skeleton.names) {
        if let Some(raise) = raised(name) {
            trs.r *= raise.inverse();
        }
    }
    let stance = globals(skeleton, &stance);
    let rest = globals(skeleton, &skeleton.rest);
    let mut from_stance = Vec::with_capacity(skeleton.joint_nodes.len());
    for (&node, bind) in skeleton.joint_nodes.iter().zip(&mut skeleton.inverse_bind) {
        let fitted = stance[node].inverse() * (rest[node] * *bind);
        from_stance.push(rest[node] * fitted);
        *bind = fitted;
    }
    for part in &mut figure.parts {
        let turns: Vec<Mat3> = part
            .vertices
            .iter_mut()
            .map(|v| {
                let mut there = Mat4::ZERO;
                for (&joint, &weight) in v.joints.iter().zip(&v.weights) {
                    there += from_stance[joint as usize] * weight;
                }
                let back = there.inverse();
                let turn = Mat3::from_mat4(back);
                let base = &mut v.base;
                base.pos = back.transform_point3(base.pos.into()).into();
                base.normal = (turn * Vec3::from(base.normal)).normalize_or_zero().into();
                let along = turn * Vec3::from_slice(&base.tangent[..3]);
                base.tangent[..3].copy_from_slice(&along.normalize_or_zero().to_array());
                turn
            })
            .collect();
        for morph in &mut part.morphs {
            let moved = morph.positions.iter_mut().zip(&morph.vertices);
            for (delta, &at) in moved.chain(morph.normals.iter_mut().zip(&morph.vertices)) {
                *delta = (turns[at as usize] * Vec3::from(*delta)).into();
            }
        }
    }
}

/// Every move keeps its arm's turn in the world and lets down the collarbone the rest held up.
fn lower_shoulder(figure: &mut Figure, side: &str) {
    let skeleton = &figure.skeleton;
    let node = |bone: &str| {
        let name = format!("{bone}_{side}");
        skeleton.names.iter().position(|n| *n == name)
    };
    let (Some(collar), Some(arm)) = (node("clavicle"), node("upperarm")) else {
        return;
    };
    let Some(raise) = raised(&skeleton.names[collar]) else {
        return;
    };
    let rest = skeleton.rest[collar].r;
    let down = rest * raise.inverse() * rest.inverse();
    let mut pose = skeleton.rest_pose();
    for clip in &mut figure.clips {
        let (Some(collars), Some(arms)) = (turns_of(clip, collar), turns_of(clip, arm)) else {
            continue;
        };
        let held: Vec<Quat> = clip.tracks[arms]
            .times
            .iter()
            .map(|&t| {
                clip.sample(t, false, &mut pose);
                pose[collar].r
            })
            .collect();
        for (value, held) in clip.tracks[arms].values.iter_mut().zip(held) {
            let kept = (down * held).inverse() * held * Quat::from_vec4(*value);
            *value = kept.normalize().into();
        }
        for value in &mut clip.tracks[collars].values {
            *value = (down * Quat::from_vec4(*value)).normalize().into();
        }
    }
}

fn turns_of(clip: &Clip, node: usize) -> Option<usize> {
    clip.tracks
        .iter()
        .position(|t| t.node == node && t.channel == Channel::Rotation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::{figure_paths, readied_unbound};

    fn skinned(figure: &Figure, pose: &[Trs]) -> Vec<Vec<Vec3>> {
        let mut palette = Vec::new();
        figure.skeleton.palette(pose, &mut palette);
        let place = |v: &shoal_render::SkinnedVertex| {
            let p = Vec3::from(v.base.pos);
            let moved = v.joints.iter().zip(&v.weights);
            moved
                .map(|(&j, &w)| palette[j as usize].transform_point3(p) * w)
                .sum::<Vec3>()
        };
        figure
            .parts
            .iter()
            .map(|part| part.vertices.iter().map(place).collect())
            .collect()
    }

    #[test]
    fn at_the_files_rest_a_settled_figure_stands_as_it_did() {
        for figure in readied_unbound() {
            let mut settled = figure.clone();
            settle(&mut settled);
            let before = skinned(&figure, &figure.skeleton.rest);
            let after = skinned(&settled, &settled.skeleton.rest);
            let mut furthest = 0.0f32;
            for (a, b) in before.iter().flatten().zip(after.iter().flatten()) {
                furthest = furthest.max(a.distance(*b));
            }
            assert!(furthest < 1e-4, "a corner moved {furthest} m");
        }
    }

    #[test]
    fn a_settled_figures_moves_turn_its_arms_as_before_from_lower_shoulders() {
        assert_eq!(readied_unbound().len(), figure_paths().len());
        for figure in readied_unbound() {
            let mut settled = figure.clone();
            settle(&mut settled);
            assert!(!figure.clips.is_empty());
            for (was, now) in figure.clips.iter().zip(&settled.clips) {
                for k in 0..5 {
                    let t = was.duration * k as f32 / 4.0;
                    let posed = |figure: &Figure, clip: &Clip| {
                        let mut pose = figure.skeleton.rest_pose();
                        clip.sample(t, false, &mut pose);
                        globals(&figure.skeleton, &pose)
                    };
                    let (a, b) = (posed(&figure, was), posed(&settled, now));
                    for name in ["upperarm_l", "upperarm_r", "hand_l", "hand_r"] {
                        let names = &figure.skeleton.names;
                        let at = names.iter().position(|n| n == name).expect(name);
                        let (qa, qb) = (
                            a[at].to_scale_rotation_translation().1,
                            b[at].to_scale_rotation_translation().1,
                        );
                        assert!(qa.angle_between(qb) < 0.02, "{} {name} turned", was.name);
                        let moved = a[at].w_axis.distance(b[at].w_axis);
                        assert!((0.02..0.06).contains(&moved), "{} {name} {moved}", was.name);
                    }
                }
            }
        }
    }
}
