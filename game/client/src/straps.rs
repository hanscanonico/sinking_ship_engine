//! Braces cast anew on the clothes under them: the file's float off the cloth (ADR 0032).

use crate::clothes::{Clothes, Found};
use glam::{Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart};
use shoal_render::SkinnedVertex;
use std::collections::HashMap;

const BRACES: &str = "Braces";
const FAR_BRACES: &str = "Braces_LOD1";

/// The parts braces are worn over.
pub const UNDER: [&str; 3] = ["Hand", "HandFront", "HandBand"];

/// Metres off the clothes: about a strap's thickness.
pub const LIFT: f32 = 0.0025;

/// More for the far figure, whose shirt is thinned too.
pub const FAR_LIFT: f32 = 0.004;

/// Each split quarters a near quad: 3 cm by 34 mm into sixteen of 8 mm after two.
pub const SPLITS: usize = 2;

/// Metres below the trousers' top a strap reaches: over the waistband.
pub const LAP: f32 = 0.015;

/// Metres a split corner follows a fold down; over a deeper drop a taut strap bridges it.
pub const DIP: f32 = 0.006;

/// `dress.py`'s path, figure space (+Y up, +Z ahead, +X left), metres: front, shoulder, back.
pub const WAIST: f32 = 1.045;
pub const CHEST: f32 = 1.30;
const FRONT_X: f32 = 0.070;
const FRONT_OUT: f32 = 0.022;
const SHOULDER_X: f32 = 0.092;
const SHOULDER_OUT: f32 = 0.004;
const BACK_IN: f32 = 0.062;

/// Steps over the shoulder, a half turn.
const OVER: usize = 18;

pub const WIDTH: f32 = 0.034;

/// Most spacing of a strap's rows, metres.
pub const ROW: f32 = 0.03;

/// How far across from a strap's end the trousers' top under it is looked for.
const WAIST_REACH: f32 = 0.025;

/// Most a middle may stand from the last per step since, metres: a step is 3 cm.
const MOST_STEP: f32 = 0.045;

const FAR_OFF: f32 = 1.0;

/// How far either side of a corner, along its normal, the clothes are looked for.
const REACH: f32 = 0.045;

/// Trousers' materials end so ("Hand.Trousers").
const TROUSERS: &str = ".Trousers";

/// Whether the figure had braces and clothes to make them on.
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

#[derive(Clone, Copy, Debug)]
struct Middle {
    at: Vec3,
    normal: Vec3,
}

/// Rows of two corners and their quads, each corner like `like`, its cloth laid out in metres.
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

/// One strap's middles (side -1 its right, 1 its left), front waistband to back.
fn path(clothes: &Clothes, waist: &[Vec3], side: f32) -> Vec<Middle> {
    // A ray that slipped past the clothes to a piece deep within lands too far: passed over.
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

fn rays(clothes: &Clothes, waist: &[Vec3], side: f32) -> Vec<Option<(Middle, Found)>> {
    // A ray meeting the clothes first from within came in through a gap at the neck: passed over.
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

/// Each corner cast along its normal onto the outermost clothes, else the nearest, lifted off.
pub fn lay(vertices: &[SkinnedVertex], clothes: &Clothes, lift: f32) -> Vec<SkinnedVertex> {
    vertices
        .iter()
        .map(|vertex| match under(vertex, clothes) {
            Some(found) => laid_on(vertex, clothes, &found, lift),
            None => *vertex,
        })
        .collect()
}

/// As a taut strap lies: into a fold at most [`DIP`] deep, left on the line over a deeper one.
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

/// Cast along its normal within [`REACH`] onto the outermost clothes, else the nearest point.
fn under(vertex: &SkinnedVertex, clothes: &Clothes) -> Option<Found> {
    let at = Vec3::from(vertex.base.pos);
    let out = Vec3::from(vertex.base.normal).normalize_or(Vec3::Z);
    clothes
        .cast(at + out * REACH, -out, REACH * 2.0, Some(true))
        .or_else(|| clothes.nearest(at).map(|(found, _)| found))
}

/// Along the clothes' normal there, turned to the corner's side.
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

/// Each triangle wound the way its corners' normals face, so none is a back face from outside.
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

/// Each triangle split in four at its sides' middles.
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
    use crate::bones::Bones;
    use crate::posture::Posture;
    use drawing::figure_look::{self, FigureLook};
    use drawing::figure_sway::Bend;
    use glam::{Mat4, Quat};
    use std::sync::OnceLock;

    /// The men's figures by file name: as filed, and with braces laid.
    fn men() -> &'static [(&'static str, &'static Figure, Figure)] {
        static MEN: OnceLock<Vec<(&'static str, &'static Figure, Figure)>> = OnceLock::new();
        MEN.get_or_init(|| {
            crate::people::tests::filed_figures()
                .iter()
                .enumerate()
                .filter(|(at, _)| !figure_look::woman_of(*at))
                .map(|(_, (name, figure))| {
                    let mut laid = figure.clone();
                    assert!(lay_braces(&mut laid), "{name}: no braces laid");
                    (name.as_str(), figure, laid)
                })
                .collect()
        })
    }

    #[test]
    fn a_ray_meets_what_a_cast_finds() {
        let body = part(men()[0].1, "Body");
        let flesh = Clothes::new(&[body]);
        let mut met = [0, 0];
        for (at, v) in body.vertices.iter().enumerate().step_by(7) {
            let turn = at as f32 * 2.399_963;
            let up = (at as f32 * 0.618_034).fract() * 2.0 - 1.0;
            let round = (1.0 - up * up).sqrt();
            let way = Vec3::new(turn.cos() * round, up, turn.sin() * round);
            for way in [way, Vec3::X, Vec3::NEG_Y] {
                let from = Vec3::from(v.base.pos) + way * 0.0007;
                let found = flesh.cast(from, way, 0.1, None).is_some();
                assert_eq!(flesh.meets(from, way, 0.1), found, "{from} {way}");
                met[usize::from(found)] += 1;
            }
        }
        assert!(met.iter().all(|&rays| rays > 200), "{met:?}");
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

    /// As the skinned shader moves them.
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

    /// Metres off the clothes (middle, 95th hundredth, most), and the most cloth come through.
    #[derive(Clone, Copy, Debug)]
    struct Stand {
        middle: f32,
        most_of_95: f32,
        most: f32,
        through: f32,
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
            // Any clothes over the point (their inside), out to a centimetre.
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
                    let mut posture = Posture::of(&laid.skeleton, &bones, pose);
                    posture.bend(&bend);
                    let palette = posture.palette();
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
                    // The shirt bunches over a few outer corners as the arms come forward.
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
            // None through the body: no side over a quad's diagonal across a ray or two passed.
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
            let (worn_near, worn_far) = crate::worn_parts::worn_parts(laid, &look);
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
        let mut again = Figure::clone(file);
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
