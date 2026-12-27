//! What one garment lies on or goes in under bears it, so none parts from the other (ADR 0565).

use crate::straps::Clothes;
use drawing::figure_look::{self, BELTED, FAR};
use drawing::maths::smoothstep;
use glam::Vec3;
use shoal_asset::figure::{Figure, FigurePart};
use shoal_render::SkinnedVertex;

pub(crate) type Borne = ([u32; 4], [f32; 4]);

/// Metres up her at which a skirt is fastened, its top, and where it hangs by its own bones alone.
const WAIST: f32 = 1.0;
const HIPS: f32 = 0.87;
/// Over it her blouse is borne by the back's own bones again.
const OVER_WAIST: [f32; 2] = [1.01, 1.08];
/// Metres of one step of the waist's bones, and how far either side of it they are asked.
const STEP: f32 = 0.01;
const ABOUT: f32 = 0.012;
/// Metres a skirt's top stands off her blouse, and her blouse's tail within the skirt.
const FASTENED: f32 = 0.002;
const TUCKED_IN: f32 = 0.005;
/// Metres out from her middle past which it is sleeve.
const SLEEVE: f32 = 0.3;

const SUITS: [&str; 2] = ["Suit", "Jacket"];
const FRONTS: [&str; 3] = ["Front", "Open", "Waistcoat"];
/// Borne by a neck that turns, their feet spread wide on his shoulders.
const COLLARS: [&str; 2] = ["Collar", "Tie"];
/// Metres out from a front a coat is looked for over it, and up from a collar.
const COAT_REACH: f32 = 0.05;
const COAT_OVER: f32 = 0.035;
/// Metres in under a coat's edge at which it bears what it hides, and past which that is cut.
const GOES_UNDER: f32 = 0.018;
const NEVER_SEEN: f32 = 0.035;
/// The middle of his chest and neck, the height aside.
const HEART: Vec3 = Vec3::new(0.0, 0.0, 0.03);
/// Metres what a coat hides lies within it.
const WITHIN: f32 = 0.005;

/// Before all that is laid on the clothes.
pub fn fit(figure: &mut Figure) {
    waist(figure);
    crate::waistcoat::lay(figure);
    starch(figure);
}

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

/// Skirt, belt and blouse go as one ring at her waist: at a height the same bones all round it.
fn waist(figure: &mut Figure) {
    let is = |part: &FigurePart, name: &str| {
        let near = part.name.strip_suffix(FAR).unwrap_or(&part.name);
        near.strip_suffix(BELTED).unwrap_or(near) == name
    };
    let blouse = cloth(figure, |name| name == figure_look::BLOUSE);
    let Some(near) = figure
        .parts
        .iter()
        .find(|part| part.name == figure_look::BLOUSE)
    else {
        return;
    };
    let joint = |name: &str| {
        let skeleton = &figure.skeleton;
        let node = skeleton.names.iter().position(|bone| bone == name)?;
        let nodes = &mut skeleton.joint_nodes.iter();
        nodes.position(|&at| at == node).map(|at| at as u32)
    };
    let Some(pelvis) = joint("pelvis") else {
        return;
    };
    let thighs = [joint("thigh_l"), joint("thigh_r")];
    let steps = ((OVER_WAIST[1] - HIPS) / STEP) as usize + 1;
    let ring = |y: f32| {
        let mut sum = Vec::new();
        for v in &near.vertices {
            if (at(v).y - y).abs() > ABOUT || at(v).x.abs() > SLEEVE {
                continue;
            }
            for (&joint, &weight) in v.joints.iter().zip(&v.weights) {
                let by = if thighs.contains(&Some(joint)) {
                    pelvis
                } else {
                    joint
                };
                add(&mut sum, by, weight);
            }
        }
        (!sum.is_empty()).then(|| heaviest(sum))
    };
    let rings: Vec<Option<Borne>> = (0..steps).map(|k| ring(HIPS + k as f32 * STEP)).collect();
    let Some(lowest) = rings.iter().flatten().next().copied() else {
        return;
    };
    let bones = |y: f32| {
        let k = ((y - HIPS) / STEP).clamp(0.0, (steps - 1) as f32);
        let [low, high] = [k.floor(), k.ceil()].map(|k| rings[k as usize].unwrap_or(lowest));
        between(low, high, k.fract())
    };
    let top = figure
        .parts
        .iter()
        .filter(|part| part.name == figure_look::SKIRT)
        .flat_map(|part| &part.vertices)
        .map(at)
        .filter(|p| p.y > WAIST - ABOUT);
    let (low, high) = top.fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), p| (low.min(p), high.max(p)),
    );
    let middle = (low + high) * 0.5;
    let from_middle = |p: Vec3| {
        let off = (p - middle).with_y(0.0);
        (off.normalize_or(Vec3::Z), off.length())
    };
    let round = |on: &Clothes, way: Vec3, y: f32| {
        let to = middle.with_y(y);
        let found = on.cast(to + way * 0.5, -way, 0.5, Some(true))?;
        Some((on.point(&found).0 - to).dot(way))
    };
    for part in figure
        .parts
        .iter_mut()
        .filter(|p| is(p, figure_look::SKIRT))
    {
        for v in &mut part.vertices {
            let p = at(v);
            let (way, far) = from_middle(p);
            let share = smoothstep(HIPS, WAIST, p.y);
            let borne = between((v.joints, v.weights), bones(p.y), share);
            (v.joints, v.weights) = borne;
            if let Some(waist) = round(&blouse, way, WAIST).filter(|_| p.y > WAIST - ABOUT) {
                v.base.pos = (p + way * (waist + FASTENED - far)).into();
            }
        }
    }
    let skirt = cloth(figure, |name| name == figure_look::SKIRT);
    for part in figure
        .parts
        .iter_mut()
        .filter(|p| is(p, figure_look::BLOUSE))
    {
        for v in &mut part.vertices {
            let p = at(v);
            if p.x.abs() > SLEEVE || p.y > OVER_WAIST[1] {
                continue;
            }
            let share = 1.0 - smoothstep(OVER_WAIST[0], OVER_WAIST[1], p.y);
            (v.joints, v.weights) = between((v.joints, v.weights), bones(p.y), share);
            let (way, far) = from_middle(p);
            let held = round(&skirt, way, p.y).map(|skirt| skirt - TUCKED_IN);
            if let Some(held) = held.filter(|&held| far > held && p.y < WAIST) {
                v.base.pos = (p + way * (held - far)).into();
            }
        }
    }
}

/// A shirt's front, a collar and a tie go with the coat where it hides them, and end in under it.
fn starch(figure: &mut Figure) {
    for suit in SUITS {
        for worn in ["", BELTED] {
            let coat = format!("{suit}{worn}");
            let cover = cloth(figure, |name| name == coat);
            for part in &mut figure.parts {
                let near = part.name.strip_suffix(FAR).unwrap_or(&part.name);
                let piece = near.strip_prefix(suit).and_then(|p| p.strip_suffix(worn));
                match piece {
                    Some(piece) if FRONTS.contains(&piece) => hidden(part, &cover),
                    Some(piece) if COLLARS.contains(&piece) => buried(part, &cover),
                    _ => {}
                }
            }
        }
    }
}

/// What of a collar has the coat over it is out of sight, but for the row that goes in under it.
fn buried(part: &mut FigurePart, coat: &Clothes) {
    let over: Vec<Option<(Vec3, Borne)>> = part
        .vertices
        .iter()
        .map(|v| {
            let from = at(v) - Vec3::Y * WITHIN;
            let found = coat.cast(from, Vec3::Y, COAT_OVER, Some(false))?;
            Some((coat.point(&found).0, coat.skin(&found)))
        })
        .collect();
    let left = part.indices.as_chunks::<3>().0.iter();
    part.indices = left
        .filter(|t| t.iter().any(|&i| over[i as usize].is_none()))
        .flatten()
        .copied()
        .collect();
    for (v, over) in part.vertices.iter_mut().zip(over) {
        if let Some((over, borne)) = over {
            v.base.pos[1] = v.base.pos[1].min(over.y - WITHIN);
            (v.joints, v.weights) = borne;
        }
    }
}

/// Its normal, a lining's turned about.
fn out_of_him(v: &SkinnedVertex) -> Vec3 {
    let n = Vec3::from(v.base.normal).normalize_or(Vec3::Z);
    let out = (at(v) - HEART).with_y(0.0);
    if n.dot(out) < 0.0 {
        -n
    } else {
        n
    }
}

fn hidden(part: &mut FigurePart, coat: &Clothes) {
    let over: Vec<Option<Vec3>> = part
        .vertices
        .iter()
        .map(|v| {
            let n = out_of_him(v);
            let found = coat.cast(at(v) - n * WITHIN, n, COAT_REACH, Some(false))?;
            Some(coat.point(&found).0)
        })
        .collect();
    let seen: Vec<Vec3> = part
        .vertices
        .iter()
        .zip(&over)
        .filter(|(_, over)| over.is_none())
        .map(|(v, _)| at(v))
        .collect();
    let deep: Vec<f32> = part
        .vertices
        .iter()
        .zip(&over)
        .map(|(v, over)| match over {
            None => 0.0,
            Some(_) => seen
                .iter()
                .map(|seen| seen.distance_squared(at(v)))
                .fold(f32::MAX, f32::min)
                .sqrt(),
        })
        .collect();
    let left = part.indices.as_chunks::<3>().0.iter();
    part.indices = left
        .filter(|t| t.iter().any(|&i| deep[i as usize] < NEVER_SEEN))
        .flatten()
        .copied()
        .collect();
    for ((v, over), deep) in part.vertices.iter_mut().zip(over).zip(deep) {
        let Some(over) = over else { continue };
        let share = smoothstep(0.0, GOES_UNDER, deep);
        if let Some((found, _)) = coat.nearest(over) {
            (v.joints, v.weights) = between((v.joints, v.weights), coat.skin(&found), share);
        }
        let n = out_of_him(v);
        let room = (over - at(v)).dot(n);
        let by = (WITHIN - room).max(0.0) * share;
        v.base.pos = (at(v) - n * by).into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::{tests::filed_figures, Bones, Posture};
    use drawing::figure_move::FigureMove;
    use drawing::figure_sway::Bend;
    use glam::Quat;

    fn fitted() -> Vec<Figure> {
        let mut figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
        for figure in &mut figures {
            fit(figure);
            crate::figure_bind::settle(figure);
        }
        figures
    }

    /// Caught four times in each of a match's moves, then thrown back as far as a blow goes.
    fn poses(figure: &Figure) -> Vec<(String, Vec<glam::Mat4>)> {
        let mut caught = Vec::new();
        let bones = Bones::of(&figure.skeleton);
        for (name, thrown) in FigureMove::ALL
            .iter()
            .map(|it| (it.name(), [0.0, 0.0]))
            .chain([("Stagger", [10.0, 25.0]), ("Idle", [28.0, 40.0])])
        {
            let Some(clip) = figure.clip(name) else {
                continue;
            };
            for step in 0..4 {
                let mut pose = figure.skeleton.rest.clone();
                clip.sample(clip.duration * step as f32 / 4.0, true, &mut pose);
                let [spine, head] = thrown.map(|by: f32| Quat::from_rotation_x(-by.to_radians()));
                let bend = Bend {
                    spine,
                    head,
                    ..Bend::default()
                };
                let mut posture = Posture::of(&figure.skeleton, &bones, pose);
                posture.bend(&bend);
                caught.push((format!("{name} {step} {thrown:?}"), posture.palette()));
            }
        }
        caught
    }

    fn posed(part: &FigurePart, palette: &[glam::Mat4]) -> FigurePart {
        let mut part = part.clone();
        for v in &mut part.vertices {
            let mut to = glam::Mat4::ZERO;
            for (&joint, &weight) in v.joints.iter().zip(&v.weights) {
                to += palette[joint as usize] * weight;
            }
            v.base.pos = to.transform_point3(at(v)).into();
            let n = to.transform_vector3(Vec3::from(v.base.normal));
            v.base.normal = n.normalize_or_zero().into();
        }
        part
    }

    fn named<'a>(figure: &'a Figure, names: &[&str]) -> Vec<&'a FigurePart> {
        let parts = figure.parts.iter();
        parts.filter(|p| names.contains(&p.name.as_str())).collect()
    }

    fn stood(parts: &[&FigurePart], palette: &[glam::Mat4]) -> Clothes {
        let parts: Vec<FigurePart> = parts.iter().map(|part| posed(part, palette)).collect();
        Clothes::new(&parts.iter().collect::<Vec<_>>())
    }

    /// Faces of `over`'s outside, out on the shoulders and the back, that `under` lies on in a pose.
    fn bared(figure: &Figure, under: &[&str], over: &str) -> Vec<(String, usize)> {
        let coat = named(figure, &[over]);
        let whole = Clothes::new(&coat);
        let shoulders = |p: Vec3| {
            let from_neck = glam::Vec2::new(p.x, p.z - 0.015).length();
            p.y > 1.30 && p.z < 0.05 && p.x.abs() < SLEEVE && from_neck > 0.095
        };
        let mut outer = Vec::new();
        for (which, part) in coat.iter().enumerate() {
            for t in part.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| at(&part.vertices[i as usize]));
                let n = (b - a).cross(c - a).normalize_or_zero();
                let middle = (a + b + c) / 3.0;
                let clear = whole.cast(middle + n * 1e-3, n, 0.1, None).is_none();
                // A coat's own collar looks in at the shirt's.
                let looks_out = n.y > 0.5 || n.dot((middle - HEART).with_y(0.0)) > 0.0;
                if clear && looks_out && shoulders(middle) {
                    outer.push((which, *t));
                }
            }
        }
        assert!(outer.len() > 100, "{over} has shoulders");
        let mut found = Vec::new();
        for (pose, palette) in poses(figure) {
            let shirt = stood(&named(figure, under), &palette);
            let coat: Vec<FigurePart> = coat.iter().map(|part| posed(part, &palette)).collect();
            let bare = outer.iter().filter(|(which, t)| {
                let [a, b, c] = t.map(|i| at(&coat[*which].vertices[i as usize]));
                let n = (b - a).cross(c - a).normalize_or_zero();
                shirt.cast((a + b + c) / 3.0, n, 0.015, None).is_some()
            });
            found.push((pose, bare.count()));
        }
        found
    }

    #[test]
    fn no_shirt_comes_through_a_coat() {
        for figure in fitted().iter().filter(|f| !named(f, &["Suit"]).is_empty()) {
            for suit in SUITS {
                let under = ["Front", "Collar", "Tie"].map(|piece| format!("{suit}{piece}"));
                let under: Vec<&str> = under.iter().map(String::as_str).collect();
                for (pose, bare) in bared(figure, &under, suit) {
                    assert!(bare <= 2, "{suit} {pose}: shirt on {bare} faces");
                }
            }
        }
    }

    /// Metres the furthest of `part`'s corners that `takes` are from `on`, in each pose.
    fn stands_off(
        figure: &Figure,
        part: &str,
        takes: impl Fn(Vec3) -> bool,
        on: &[&str],
    ) -> Vec<(String, f32)> {
        let part = named(figure, &[part])[0];
        let still = Clothes::new(&named(figure, on));
        // Over a hole cut in it, the nearest is that hole's edge: no measure of how it lies.
        let beneath = |p: Vec3| {
            still.nearest(p).is_none_or(|(found, _)| {
                let (on, n) = still.point(&found);
                (p - on).normalize_or(n).dot(n).abs() > 0.8
            })
        };
        let taken: Vec<usize> = (0..part.vertices.len())
            .filter(|&v| takes(at(&part.vertices[v])) && beneath(at(&part.vertices[v])))
            .collect();
        assert!(taken.len() > 10, "{} has corners there", part.name);
        let far = |(pose, palette): (String, Vec<glam::Mat4>)| {
            let on = stood(&named(figure, on), &palette);
            let part = posed(part, &palette);
            let off = |&v: &usize| on.nearest(at(&part.vertices[v])).map_or(0.08, |n| n.1);
            (pose, taken.iter().map(off).fold(0.0, f32::max))
        };
        poses(figure).into_iter().map(far).collect()
    }

    #[test]
    fn a_skirts_top_is_round_her_blouse_however_she_bends() {
        for figure in fitted().iter().filter(|f| !named(f, &["Skirt"]).is_empty()) {
            let top = |p: Vec3| p.y > WAIST - 0.005;
            for (pose, off) in stands_off(figure, "Skirt", top, &["Blouse"]) {
                assert!(off < 0.007, "{pose}: {off} m off");
            }
        }
    }

    #[test]
    fn a_waistcoat_lies_on_the_shoulders_however_he_bends() {
        for figure in fitted().iter().filter(|f| !named(f, &["Suit"]).is_empty()) {
            let chest = |p: Vec3| p.y > 1.25;
            let shirt = ["Hand", "HandFront", "HandBand"];
            for (pose, off) in stands_off(figure, "HandWaistcoat", chest, &shirt) {
                assert!(off < 0.030, "{pose}: {off} m off");
            }
        }
    }
}
