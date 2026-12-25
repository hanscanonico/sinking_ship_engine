//! The film's own people (ADR 0369): figures no seat stands behind, posed as its reel tells.

use crate::grasp::{self, Palm, Reach};
use crate::people::{self, Bones};
use drawing::figure_look::FigureLook;
use drawing::figure_sway::Bend;
use drawing::grand_stair::Grand;
use drawing::people_fx;
use glam::{Mat3, Mat4, Quat, Vec3};
use shoal_asset::figure::{Clip, Figure, FigurePart, GpuFigure, Trs};
use shoal_render::{MaterialHandle, Renderer, SkinnedItem, SkinnedMeshHandle, SkinnedVertex, Wet};
use sim::surfaces::Surfaces;

/// One stood this frame, in the world.
#[derive(Clone, Debug)]
pub struct Acted {
    /// Which of those hired.
    pub who: usize,
    pub feet: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    /// Each over those before it.
    pub plays: Vec<Playing>,
    /// Over what those have it do: how it is never still.
    pub stirs: Bend,
    /// Of its left hand, then its right, each over those before it.
    pub reaches: [Vec<Reach>; 2],
    /// What it looks at, and how much of the way its head goes.
    pub regards: Option<(Vec3, f32)>,
    /// The ways its face goes (`film_faces.py`'s `WAYS`), 0 to 1.
    pub face: Vec<(String, f32)>,
    pub wet: f32,
    /// Her space, for its feet to find her floors; none off her.
    pub her: Option<Mat4>,
    /// None where her own cells say.
    pub inside: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct Playing {
    pub clip: String,
    pub gone: Gone,
    pub share: f32,
}

/// How far into a clip it is.
#[derive(Clone, Copy, Debug)]
pub enum Gone {
    Seconds(f32),
    /// And at its end it stays.
    Once(f32),
    /// Of ground: the clip goes as fast as its feet do.
    Metres(f32),
}

/// What the figures are, and what the frame is seen by.
pub struct Set<'a> {
    pub figures: &'a [Figure],
    pub bones: &'a [Bones],
    pub rest_heads: &'a [Quat],
    pub soles: &'a [f32],
    pub floors: Option<(&'a Surfaces, &'a Grand)>,
    /// The most a body steps up.
    pub step: f64,
    pub eye: Vec3,
    /// Of half the picture's height, for how large a figure is seen.
    pub tan: f32,
}

/// Radians: as far as a head turns on its neck.
const TURNS: f32 = 1.15;
const LIFTS: f32 = 0.55;
/// The share of a look its head makes; its eyes go the rest.
const HEADS_SHARE: f32 = 0.82;
/// Radians an eye turns at a look's full weight (`film_faces.py`'s `LOOKS`).
const EYES_ASIDE: f32 = 0.419;
const EYES_UP: f32 = 0.314;
/// Metres of half the picture past which a figure is drawn with fewer faces and its face is still.
const SMALL: f32 = 5.0;
/// Metres from the head's joint to between its eyes.
const EYES: Vec3 = Vec3::new(0.0, 0.085, 0.095);

struct Hired {
    look: FigureLook,
    which: usize,
    near: Vec<usize>,
    far: Vec<usize>,
    dress: Vec<MaterialHandle>,
    meshes: Vec<SkinnedMeshHandle>,
    masks: Vec<Mask>,
}

/// A part whose shape goes with the face: its corners are written anew as it moves.
struct Mask {
    part: usize,
    mesh: SkinnedMeshHandle,
    still: Vec<SkinnedVertex>,
    worn: Vec<f32>,
}

struct Stood {
    who: usize,
    transform: Mat4,
    offset: u32,
    small: bool,
    inside: bool,
    wet: Wet,
}

/// Where one holds a thing, in the world: its palms, left then right, and its head's joint.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub palms: [Palm; 2],
    /// Its joint, and its turn from one that stands: left +X, up +Y, ahead +Z.
    pub breast: (Vec3, Quat),
    pub head: Vec3,
    pub mouth: Vec3,
    pub breathes: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    pub inside: bool,
}

#[derive(Default)]
pub struct Extras {
    hired: Vec<Hired>,
    /// The materials made for them alone, freed with them.
    pub paints: Vec<MaterialHandle>,
    stood: Vec<Stood>,
    palette: Vec<Mat4>,
    grips: Vec<Grip>,
}

impl Extras {
    /// `dress` gives a look its figure's materials, a part each.
    pub fn hire(
        r: &mut Renderer,
        looks: Vec<FigureLook>,
        (figures, gpu): (&[Figure], &[GpuFigure]),
        mut dress: impl FnMut(&mut Renderer, &FigureLook) -> Vec<MaterialHandle>,
    ) -> Extras {
        let hired = looks.into_iter().map(|look| {
            let which = look.figure.min(figures.len() - 1);
            let figure = &figures[which];
            let (near, far) = people::worn_parts(figure, &look);
            let mut meshes: Vec<_> = gpu[which].parts.iter().map(|part| part.1).collect();
            let mut masks = Vec::new();
            for &part in &near {
                let of = &figure.parts[part];
                if of.morphs.is_empty() {
                    continue;
                }
                let still = people::faced(of, &look).unwrap_or_else(|| of.vertices.clone());
                let mesh = r.add_skinned_mesh(&still, &of.indices);
                meshes[part] = mesh;
                masks.push(Mask {
                    part,
                    mesh,
                    still,
                    worn: vec![0.0; of.morphs.len()],
                });
            }
            Hired {
                dress: dress(r, &look),
                look,
                which,
                near,
                far,
                meshes,
                masks,
            }
        });
        Extras {
            hired: hired.collect(),
            ..Extras::default()
        }
    }

    pub fn free(self, r: &mut Renderer) {
        for mask in self.hired.iter().flat_map(|hired| &hired.masks) {
            r.remove_skinned_mesh(mask.mesh);
        }
        for paint in self.paints {
            r.remove_material(paint);
        }
    }

    /// Where each has its eyes, posed so.
    pub fn eyes(&self, acted: &[Acted], set: &Set) -> Vec<Vec3> {
        let seen = |one: &Acted| {
            let posed = posed(one, self.hired.get(one.who)?, set, &[]);
            let (joint, turned) = posed.head;
            Some(posed.transform.transform_point3(joint + turned * EYES))
        };
        let eyes = acted.iter().map(|one| seen(one).unwrap_or(one.feet));
        eyes.collect()
    }

    pub fn stand(
        &mut self,
        r: &Renderer,
        acted: &[Acted],
        set: &Set,
        covered: impl Fn(Vec3) -> bool,
    ) {
        self.stood.clear();
        self.palette.clear();
        self.grips.clear();
        let mut faces = Vec::new();
        for one in acted {
            let Some(hired) = self.hired.get(one.who) else {
                continue;
            };
            let posed = posed(one, hired, set, &self.grips);
            let distance = posed.transform.w_axis.truncate().distance(set.eye);
            let small = distance * set.tan > SMALL;
            let inside = one.inside.unwrap_or_else(|| covered(one.feet));
            let at = |point: Vec3| posed.transform.transform_point3(point);
            let way = |way: Vec3| posed.transform.transform_vector3(way).normalize_or(Vec3::Y);
            let (mouth, breathes) = people_fx::mouth(posed.head.0, posed.head.1);
            let (_, body, _) = posed.transform.to_scale_rotation_translation();
            self.grips.push(Grip {
                palms: posed.palms.map(|palm| Palm {
                    at: at(palm.at),
                    turn: body * palm.turn,
                }),
                breast: (at(posed.breast.0), body * posed.breast.1),
                head: at(posed.head.0),
                mouth: at(mouth),
                breathes: way(breathes),
                up: way(Vec3::Y),
                ahead: way(Vec3::Z),
                inside,
            });
            if !small {
                faces.push((one.who, posed.looks, &one.face));
            }
            self.stood.push(Stood {
                who: one.who,
                transform: posed.transform,
                offset: self.palette.len() as u32,
                small,
                inside,
                wet: if one.wet > 0.0 {
                    Wet::all(one.wet)
                } else {
                    Wet::DRY
                },
            });
            self.palette.extend(posed.palette);
        }
        for (who, looks, face) in faces {
            let hired = &mut self.hired[who];
            let parts = &set.figures[hired.which].parts;
            for mask in &mut hired.masks {
                mask.wear(r, &parts[mask.part], |way| {
                    let told = face.iter().filter(|(name, _)| name == way);
                    let looked = looks.iter().filter(|(name, _)| *name == way);
                    told.map(|(_, by)| *by).sum::<f32>() + looked.map(|(_, by)| *by).sum::<f32>()
                });
            }
        }
    }

    pub fn draw(&self, items: &mut Vec<SkinnedItem>, palette: &mut Vec<Mat4>) {
        let first = palette.len() as u32;
        palette.extend_from_slice(&self.palette);
        for stood in &self.stood {
            let hired = &self.hired[stood.who];
            let parts = if stood.small { &hired.far } else { &hired.near };
            items.extend(parts.iter().map(|&part| SkinnedItem {
                mesh: hired.meshes[part],
                material: hired.dress[part],
                transform: stood.transform,
                palette_offset: first + stood.offset,
                layers: people::layers(stood.inside),
                wet: stood.wet,
            }));
        }
    }

    pub fn grips(&self) -> &[Grip] {
        &self.grips
    }
}

struct Posed {
    transform: Mat4,
    palette: Vec<Mat4>,
    /// Its head's joint, and its turn from rest, in the figure's own space.
    head: (Vec3, Quat),
    breast: (Vec3, Quat),
    palms: [Palm; 2],
    /// What its eyes make up of the look.
    looks: [(&'static str, f32); 4],
}

/// A figure looks along its own +Z.
fn stood(up: Vec3, ahead: Vec3) -> Quat {
    let up = up.normalize_or(Vec3::Y);
    let ahead = (ahead - up * ahead.dot(up)).normalize_or(up.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(up.cross(ahead), up, ahead))
}

/// `stood` those before it: a hand may hold one of theirs.
fn posed(one: &Acted, hired: &Hired, set: &Set, stood_before: &[Grip]) -> Posed {
    let figure = &set.figures[hired.which];
    let bones = &set.bones[hired.which];
    let skeleton = &figure.skeleton;
    let scale = hired.look.height;
    let turn = stood(one.up, one.ahead);
    let mut feet = one.feet;
    let hers = one
        .her
        .zip(set.floors)
        .map(|(her, floors)| (her, her.inverse(), floors));
    if let Some((her, back, (surfaces, _))) = hers {
        let mut at = back.transform_point3(feet);
        if let Some(floor) = floor_at(surfaces, at, set.step) {
            at.y = floor;
            feet = her.transform_point3(at);
        }
    }
    let transform = Mat4::from_scale_rotation_translation(Vec3::splat(scale), turn, feet);

    let mut pose = skeleton.rest.clone();
    let mut taken = Vec::new();
    for play in one.plays.iter().filter(|play| play.share > 0.0) {
        let Some(clip) = figure.clip(&play.clip) else {
            continue;
        };
        let (seconds, round) = match play.gone {
            Gone::Seconds(seconds) => (seconds, true),
            Gone::Once(seconds) => (seconds, false),
            Gone::Metres(metres) => {
                let speed = stride(figure, bones, clip) * scale;
                (metres / speed.max(0.1), true)
            }
        };
        taken.clone_from(&skeleton.rest);
        clip.sample(seconds, round, &mut taken);
        for (into, from) in pose.iter_mut().zip(&taken) {
            *into = into.lerp(from, play.share.min(1.0));
        }
    }

    let mut globals = Vec::new();
    people::globals_into(skeleton, &pose, &mut globals);
    let rest = set.rest_heads[hired.which];
    let head = |globals: &[Mat4]| match bones.head() {
        Some(head) => {
            let (_, turned, at) = globals[head].to_scale_rotation_translation();
            (at, (turned * rest.inverse()).normalize())
        }
        None => (Vec3::Y * 1.55, Quat::IDENTITY),
    };
    let mut looks = [
        ("LookLeft", 0.0),
        ("LookRight", 0.0),
        ("LookUp", 0.0),
        ("LookDown", 0.0),
    ];
    let mut bend = one.stirs;
    if let Some((at, share)) = one.regards {
        let (joint, now) = head(&globals);
        let to = transform.inverse().transform_point3(at) - joint;
        let [aside, up] = turned(now * Vec3::Z, to.normalize_or(Vec3::Z));
        let (aside, up) = (aside * share, up * share);
        let goes = [
            (aside * HEADS_SHARE).clamp(-TURNS, TURNS),
            (up * HEADS_SHARE).clamp(-LIFTS, LIFTS),
        ];
        let across = (now * Vec3::Z).cross(Vec3::Y).normalize_or(Vec3::NEG_X);
        let looked = Quat::from_rotation_y(goes[0]) * Quat::from_axis_angle(across, goes[1]);
        bend.head = looked * bend.head;
        let left = ((aside - goes[0]) / EYES_ASIDE).clamp(-1.0, 1.0);
        let over = ((up - goes[1]) / EYES_UP).clamp(-1.0, 1.0);
        looks = [
            ("LookLeft", left.max(0.0)),
            ("LookRight", (-left).max(0.0)),
            ("LookUp", over.max(0.0)),
            ("LookDown", (-over).max(0.0)),
        ];
    }
    people::bend_into(skeleton, bones, &bend, &mut pose);
    let planted = |pose: &mut [Trs], globals: &mut Vec<Mat4>| {
        let Some((_, back, (surfaces, stairs))) = hers else {
            return;
        };
        let on_her = back * transform;
        let feet = drawing::axes::to_sim(back.transform_point3(feet));
        let floor = |foot: Vec3| {
            let foot = drawing::axes::to_sim(foot);
            let height = drawing::foot_floor::under(surfaces, stairs, feet, foot, set.step);
            height.map(|y| y as f32)
        };
        people::plant_feet(
            skeleton,
            bones,
            (on_her, back.transform_vector3(one.ahead)),
            (set.soles[hired.which], |ankles, _| ankles),
            floor,
            pose,
            globals,
        );
    };
    planted(&mut pose, &mut globals);
    people::globals_into(skeleton, &pose, &mut globals);
    grasp::bring(
        (figure, bones),
        (transform, head(&globals)),
        &one.reaches,
        stood_before,
        &mut pose,
    );
    let hung = (transform, false);
    people::hang_skirt(skeleton, bones, hung, planted, &mut pose, &mut globals);
    let mut palette = Vec::new();
    people::palette_into(skeleton, &pose, &mut globals, &mut palette);
    Posed {
        transform,
        palette,
        head: head(&globals),
        breast: bones
            .breast(&globals)
            .unwrap_or((Vec3::Y * 1.3, Quat::IDENTITY)),
        palms: grasp::palms(bones, &globals),
        looks,
    }
}

/// Radians from one way to another in a figure's own space: to its left, and up.
fn turned(from: Vec3, to: Vec3) -> [f32; 2] {
    use std::f32::consts::{PI, TAU};
    let aside = to.x.atan2(to.z) - from.x.atan2(from.z);
    let up = to.y.clamp(-1.0, 1.0).asin() - from.y.clamp(-1.0, 1.0).asin();
    [(aside + PI).rem_euclid(TAU) - PI, up]
}

/// Her floor under a body, a stair's own slope on one.
fn floor_at(surfaces: &Surfaces, at: Vec3, step: f64) -> Option<f32> {
    let over = drawing::axes::to_sim(at + Vec3::Y * step as f32);
    let floor = surfaces.landing(over, Surfaces::NONE);
    let height = match surfaces.ramp(floor) {
        Some(ramp) => ramp.height_at(over.x, over.z) as f32,
        None if floor == Surfaces::NONE => return None,
        None => surfaces.height_at(floor, over) as f32,
    };
    // A deck far under it is not what it stands on.
    ((height - at.y).abs() <= step as f32 * 1.5).then_some(height)
}

/// Metres a second its feet go back under it, in the figure's own metres.
fn stride(figure: &Figure, bones: &Bones, clip: &Clip) -> f32 {
    const SAMPLES: usize = 48;
    let feet = bones.feet();
    let (mut pose, mut globals) = (Vec::new(), Vec::new());
    let mut at = |share: usize| {
        pose.clone_from(&figure.skeleton.rest);
        let seconds = clip.duration * share as f32 / SAMPLES as f32;
        clip.sample(seconds, true, &mut pose);
        people::globals_into(&figure.skeleton, &pose, &mut globals);
        feet.map(|foot| foot.map_or(Vec3::ZERO, |foot| globals[foot].w_axis.truncate()))
    };
    let mut gone = 0.0;
    let mut before = at(0);
    for share in 1..=SAMPLES {
        let now = at(share);
        // The lower foot is the one the ground holds.
        let planted = usize::from(now[1].y + before[1].y < now[0].y + before[0].y);
        gone += before[planted].z - now[planted].z;
        before = now;
    }
    (gone / clip.duration.max(1e-3)).abs()
}

impl Mask {
    fn wear(&mut self, r: &Renderer, part: &FigurePart, way: impl Fn(&str) -> f32) {
        let worn: Vec<f32> = part.morphs.iter().map(|morph| way(&morph.name)).collect();
        let near = |(a, b): (&f32, &f32)| (a - b).abs() < 1e-3;
        if worn.iter().zip(&self.worn).all(near) {
            return;
        }
        let mut vertices = self.still.clone();
        for (morph, &by) in part.morphs.iter().zip(&worn) {
            if by.abs() < 1e-4 {
                continue;
            }
            for (at, &vertex) in morph.vertices.iter().enumerate() {
                let base = &mut vertices[vertex as usize].base;
                base.pos = (Vec3::from(base.pos) + Vec3::from(morph.positions[at]) * by).into();
                if let Some(normal) = morph.normals.get(at) {
                    let normal = Vec3::from(base.normal) + Vec3::from(*normal) * by;
                    base.normal = normal.normalize_or(Vec3::Y).into();
                }
            }
        }
        r.move_skinned_mesh(self.mesh, &vertices);
        self.worn = worn;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_stands_the_way_up_it_is_told_and_faces_ahead() {
        let ahead = Vec3::new(3.0, 0.4, 1.0);
        let up = Vec3::new(0.1, 1.0, 0.0).normalize();
        let turn = stood(up, ahead);
        assert!((turn * Vec3::Y).distance(up) < 1e-5);
        assert!((turn * Vec3::Z).dot(ahead.normalize()) > 0.95);
        assert!((turn * Vec3::Z).dot(up).abs() < 1e-5);
    }

    #[test]
    fn a_look_aside_is_to_its_left_and_the_short_way_round() {
        let [aside, up] = turned(Vec3::Z, Vec3::X);
        assert!((aside - std::f32::consts::FRAC_PI_2).abs() < 1e-5 && up.abs() < 1e-5);
        let behind = turned(
            Vec3::new(0.1, 0.0, -1.0).normalize(),
            Vec3::new(-0.1, 0.0, -1.0).normalize(),
        );
        assert!(behind[0].abs() < 0.3, "{behind:?}");
    }

    #[test]
    fn every_figure_goes_as_far_as_its_feet_and_has_the_films_moves_and_faces() {
        let reel = crate::intro::reel::Reel::load().expect("the reel");
        let extras = reel.shots.iter().flat_map(|shot| &shot.extras);
        let asked: std::collections::BTreeSet<&str> = extras
            .flat_map(|extra| {
                let plays = extra.plays.iter().map(|played| played.clip.as_str());
                plays.chain(extra.walks.iter().map(|walk| walk.how.as_str()))
            })
            .collect();
        assert!(asked.contains("Sit"), "{asked:?}");
        let figures = people::readied_figures();
        for figure in figures.iter() {
            let bones = Bones::of(&figure.skeleton);
            let speed = |clip: &str| {
                let clip = figure.clip(clip).unwrap_or_else(|| panic!("no {clip}"));
                stride(figure, &bones, clip)
            };
            let (walk, formal, run, sprint) = (
                speed("Walk"),
                speed("Formal"),
                speed("Run"),
                speed("Sprint"),
            );
            assert!((0.6..2.2).contains(&walk), "walk {walk}");
            assert!((0.5..2.2).contains(&formal), "formal {formal}");
            assert!(run > walk && sprint > run, "{walk} {run} {sprint}");
            for clip in &asked {
                assert!(figure.clip(clip).is_some(), "no {clip}");
            }
            let names = figure.morph_names();
            for way in ["MouthOpen", "EyesWide", "EyesShut", "BrowsUp", "LookLeft"] {
                assert!(names.contains(&way), "no {way}");
            }
        }
    }
}
