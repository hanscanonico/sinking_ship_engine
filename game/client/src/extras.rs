//! The film's own people (ADR 0369): figures no seat stands behind, posed as its reel tells.

use crate::bones::Bones;
use crate::draw_layers::layers;
use crate::farther::FARTHER;
use crate::grasp::{self, Asked, Grip, Palm, Reach};
use crate::posture::Posture;
use crate::worn_parts;
use crate::wrists;
use drawing::figure_look::{is_built, FigureLook, GILT};
use drawing::figure_sway::Bend;
use drawing::grand_stair::Grand;
use drawing::people_fx;
use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_asset::figure::{Clip, Figure, FigurePart, Trs};
use shoal_asset::gpu::GpuFigure;
use shoal_jobs::JobPool;
use shoal_render::{MaterialHandle, Renderer, SkinnedItem, SkinnedMeshHandle, SkinnedVertex, Wet};
use sim::surfaces::Surfaces;
use std::collections::{BTreeMap, BTreeSet};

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
    /// What it looks at, each over those before it.
    pub regards: Vec<Regard>,
    /// The ways its face goes (`film_faces.py`'s `WAYS`), 0 to 1.
    pub face: Vec<(String, f32)>,
    pub wet: f32,
    /// Her space, for its feet to find her floors; none off her.
    pub her: Option<Mat4>,
    /// None where her own cells say.
    pub inside: Option<bool>,
    /// Metres of half the picture's height where it stands, the least of all its shot.
    pub nearest: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regard {
    /// None is ahead, as its clips have it.
    pub at: Option<Vec3>,
    /// How much of the way there it looks.
    pub share: f32,
    /// How far its head has turned to this from what was before, and its eyes, which are sooner.
    pub head: f32,
    pub eyes: f32,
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

/// What the figures are, and what they stand on.
pub struct Set<'a> {
    pub figures: &'a [Figure],
    pub bones: &'a [Bones],
    pub floors: Option<(&'a Surfaces, &'a Grand)>,
    /// The most a body steps up.
    pub step: f64,
}

/// Radians: as far as a head turns on its neck.
const TURNS: f32 = 1.15;
const LIFTS: f32 = 0.55;
/// Radians aside past which it looks for a thing less and less, till not at all right behind it.
const BEHIND: f32 = 2.7;
/// The share of a look its head makes; its eyes go the rest.
const HEADS_SHARE: f32 = 0.82;
/// Radians an eye turns at a look's full weight (`film_faces.py`'s `LOOKS`).
const EYES_ASIDE: f32 = 0.419;
const EYES_UP: f32 = 0.314;
/// Metres from the head's joint to between its eyes.
const EYES: Vec3 = Vec3::new(0.0, 0.085, 0.095);
/// Metres from its middle past which a coat, its arms held out, is all sleeve.
const SLEEVES: f32 = 0.35;

struct Hired {
    look: FigureLook,
    which: usize,
    /// Of its figure's parts, those it wears.
    worn: Vec<usize>,
    dress: Vec<MaterialHandle>,
    /// From near by, and from as far off as each of `FARTHER`.
    seen: [Cut; SEEN],
}

const SEEN: usize = 1 + FARTHER.len();

/// What one wears, as it is drawn from so far off.
#[derive(Default)]
struct Cut {
    /// As `Hired::worn`.
    meshes: Vec<SkinnedMeshHandle>,
    masks: Vec<Mask>,
}

/// A part of its own shape, or whose shape goes with the face: its corners are then written anew.
struct Mask {
    part: usize,
    mesh: SkinnedMeshHandle,
    still: Vec<SkinnedVertex>,
    worn: Vec<f32>,
}

/// A figure's part from farther off.
type Less = (FigurePart, SkinnedMeshHandle);

struct Stood {
    who: usize,
    transform: Mat4,
    offset: u32,
    /// Which of `Hired::seen`.
    cut: usize,
    inside: bool,
    wet: Wet,
}

/// Which of `Hired::seen` one is drawn as all through a shot, by its `Acted::nearest`.
fn cut_for(nearest: f32) -> usize {
    FARTHER.iter().filter(|less| nearest > less.from).count()
}

/// A part's faces but for an officer's rings, where the man who wears it is none.
fn without_rank(figure: &Figure, part: &FigurePart, look: &FigureLook) -> Option<Vec<u32>> {
    let is_ranked = look.costume.is_none_or(|costume| costume.gilt);
    let made_of = &figure.materials[part.material?].name;
    if is_ranked || made_of != GILT {
        return None;
    }
    let on_sleeve = |at: &u32| part.vertices[*at as usize].base.pos[0].abs() > SLEEVES;
    let faces = part.indices.as_chunks::<3>().0.iter();
    let left: Vec<u32> = faces
        .filter(|face| !face.iter().any(on_sleeve))
        .flatten()
        .copied()
        .collect();
    (left.len() < part.indices.len()).then_some(left)
}

/// What the film's people wear, worked out on any thread for `Extras::hire` to upload.
#[derive(Default)]
pub struct Fitted {
    /// As `Extras::less`.
    less: BTreeMap<(usize, usize), [FigurePart; FARTHER.len()]>,
    people: Vec<FittedOne>,
}

struct FittedOne {
    look: FigureLook,
    which: usize,
    worn: Vec<usize>,
    /// As `Hired::seen`, one to each of `worn`: none is the figure's own part as it is.
    seen: [Vec<Option<Shape>>; SEEN],
}

/// A `Mask` with no mesh yet.
struct Shape {
    still: Vec<SkinnedVertex>,
    /// Its faces, where some of the part's are left out.
    left: Option<Vec<u32>>,
}

impl Fitted {
    pub fn of(figures: &[Figure], looks: &[FigureLook], pool: &JobPool) -> Fitted {
        let which = |look: &FigureLook| look.figure.min(figures.len() - 1);
        let wears = |look: &FigureLook| worn_parts::worn_parts(&figures[which(look)], look).0;
        let asked: BTreeSet<(usize, usize)> = (looks.iter())
            .flat_map(|look| wears(look).into_iter().map(|part| (which(look), part)))
            .collect();
        let asked: Vec<_> = asked.into_iter().collect();
        let made = pool.par_map(&asked, 1, |&(which, part)| {
            FARTHER.map(|less| less.worn(&figures[which].parts[part]))
        });
        let less: BTreeMap<_, _> = asked.into_iter().zip(made).collect();
        let people = pool.par_map(looks, 1, |look| {
            let (which, worn) = (which(look), wears(look));
            let figure = &figures[which];
            let seen = std::array::from_fn(|cut| {
                let speaks = cut == 0 || FARTHER[cut - 1].speaks;
                let shape = |&part: &usize| {
                    let of = match cut {
                        0 => &figure.parts[part],
                        _ => &less[&(which, part)][cut - 1],
                    };
                    let still = worn_parts::faced(of, look);
                    let left = without_rank(figure, of, look);
                    let moves = speaks && of.morphs.iter().any(|way| !is_built(&way.name));
                    let own = still.is_some() || left.is_some() || moves;
                    own.then(|| Shape {
                        still: still.unwrap_or_else(|| of.vertices.clone()),
                        left,
                    })
                };
                worn.iter().map(shape).collect()
            });
            FittedOne {
                look: look.clone(),
                which,
                worn,
                seen,
            }
        });
        Fitted { less, people }
    }
}

#[derive(Default)]
pub struct Extras {
    hired: Vec<Hired>,
    /// By figure and part, each at `FARTHER`'s.
    less: BTreeMap<(usize, usize), [Less; FARTHER.len()]>,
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
        fitted: Fitted,
        (figures, gpu): (&[Figure], &[GpuFigure]),
        mut dress: impl FnMut(&mut Renderer, &FigureLook) -> Vec<MaterialHandle>,
    ) -> Extras {
        let mut held = |part: FigurePart| {
            let mesh = r.add_skinned_mesh(&part.vertices, &part.indices);
            (part, mesh)
        };
        let less = fitted.less.into_iter();
        let less: BTreeMap<_, _> = less.map(|(of, parts)| (of, parts.map(&mut held))).collect();
        let hired = fitted.people.into_iter().map(|one| {
            let FittedOne {
                look,
                which,
                worn,
                mut seen,
            } = one;
            let seen = std::array::from_fn(|cut| {
                let mut own = Cut::default();
                for (&part, shape) in worn.iter().zip(std::mem::take(&mut seen[cut])) {
                    let (of, shared) = match cut {
                        0 => (&figures[which].parts[part], gpu[which].parts[part].1),
                        _ => {
                            let (of, shared) = &less[&(which, part)][cut - 1];
                            (of, *shared)
                        }
                    };
                    let Some(Shape { still, left }) = shape else {
                        own.meshes.push(shared);
                        continue;
                    };
                    let mesh = r.add_skinned_mesh(&still, left.as_ref().unwrap_or(&of.indices));
                    own.meshes.push(mesh);
                    own.masks.push(Mask {
                        part,
                        mesh,
                        still,
                        worn: vec![0.0; of.morphs.len()],
                    });
                }
                own
            });
            Hired {
                dress: dress(r, &look),
                look,
                which,
                worn,
                seen,
            }
        });
        Extras {
            hired: hired.collect(),
            less,
            ..Extras::default()
        }
    }

    pub fn free(self, r: &mut Renderer) {
        let cuts = self.hired.iter().flat_map(|hired| &hired.seen);
        let own = cuts.flat_map(|cut| cut.masks.iter().map(|mask| mask.mesh));
        let shared = self.less.values().flatten().map(|(_, mesh)| *mesh);
        for mesh in own.chain(shared) {
            r.remove_skinned_mesh(mesh);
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
            let inside = one.inside.unwrap_or_else(|| covered(one.feet));
            let grip = posed.grip(inside);
            let cut = cut_for(one.nearest);
            self.grips.push(grip);
            if cut == 0 || FARTHER[cut - 1].speaks {
                faces.push(((one.who, cut), posed.looks, &one.face));
            }
            self.stood.push(Stood {
                who: one.who,
                transform: posed.transform,
                offset: self.palette.len() as u32,
                cut,
                inside,
                wet: if one.wet > 0.0 {
                    Wet::all(one.wet)
                } else {
                    Wet::DRY
                },
            });
            self.palette.extend(posed.palette);
        }
        for ((who, cut), looks, face) in faces {
            let hired = &mut self.hired[who];
            for mask in &mut hired.seen[cut].masks {
                let of = match cut {
                    0 => &set.figures[hired.which].parts[mask.part],
                    _ => &self.less[&(hired.which, mask.part)][cut - 1].0,
                };
                mask.wear(r, of, |way| {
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
            let worn = hired.worn.iter().zip(&hired.seen[stood.cut].meshes);
            items.extend(worn.map(|(&part, &mesh)| SkinnedItem {
                mesh,
                material: hired.dress[part],
                transform: stood.transform,
                palette_offset: first + stood.offset,
                layers: layers(stood.inside),
                wet: stood.wet,
            }));
        }
    }

    pub fn grips(&self) -> &[Grip] {
        &self.grips
    }

    /// Of each that `stand` stood, how far its palms are from where told; none for one on its way.
    pub fn astray(&self, acted: &[Acted], set: &Set) -> Vec<[Option<Astray>; 2]> {
        let hired = |one: &Acted| self.hired.get(one.who);
        let stood = acted.iter().filter_map(|one| Some((one, hired(one)?)));
        let astray = stood
            .zip(&self.grips)
            .enumerate()
            .map(|(n, ((one, hired), is))| {
                let told = posed_by(one, hired, set, &self.grips[..n], grasp::bend).grip(true);
                [0, 1].map(|side| {
                    let held = one.reaches[side].last()?.share >= 1.0;
                    let [is, told] = [is.palms[side], told.palms[side]];
                    let looks = |palm: Palm| palm.turn * Vec3::Z;
                    held.then(|| Astray {
                        degrees: looks(is).angle_between(looks(told)).to_degrees(),
                        metres: is.at.distance(told.at),
                    })
                })
            });
        astray.collect()
    }
}

/// How far a palm ends from where its hold is told, by an arm that can do no more.
#[derive(Clone, Copy, Debug)]
pub struct Astray {
    pub degrees: f32,
    pub metres: f32,
}

struct Posed {
    transform: Mat4,
    palette: Vec<Mat4>,
    /// Its head's joint, and its turn from rest, in the figure's own space.
    head: (Vec3, Quat),
    breast: (Vec3, Quat),
    palms: [Palm; 2],
    arms: [[Vec3; 3]; 2],
    /// What its eyes make up of the look.
    looks: [(&'static str, f32); 4],
}

impl Posed {
    fn grip(&self, inside: bool) -> Grip {
        let at = |point: Vec3| self.transform.transform_point3(point);
        let way = |way: Vec3| self.transform.transform_vector3(way).normalize_or(Vec3::Y);
        let (mouth, breathes) = people_fx::mouth(self.head.0, self.head.1);
        let (_, body, _) = self.transform.to_scale_rotation_translation();
        Grip {
            palms: self.palms.map(|palm| Palm {
                at: at(palm.at),
                turn: body * palm.turn,
            }),
            arms: self.arms.map(|arm| arm.map(at)),
            breast: (at(self.breast.0), body * self.breast.1),
            head: at(self.head.0),
            mouth: at(mouth),
            looks: body * self.head.1,
            breathes: way(breathes),
            up: way(Vec3::Y),
            ahead: way(Vec3::Z),
            inside,
        }
    }
}

/// Between two turns by the way its rest lies: the short way leaps as they come half a turn apart.
fn mixed(rest: Quat, into: Quat, from: Quat, share: f32) -> Quat {
    let near = |turn: Quat| Vec4::from(if rest.dot(turn) < 0.0 { -turn } else { turn });
    let between = near(into).lerp(near(from), share);
    Quat::from_vec4(between.normalize_or(rest.into()))
}

/// `stood` those before it: a hand may hold one of theirs.
fn posed(one: &Acted, hired: &Hired, set: &Set, stood_before: &[Grip]) -> Posed {
    posed_by(one, hired, set, stood_before, wrists::ease)
}

fn posed_by(
    one: &Acted,
    hired: &Hired,
    set: &Set,
    stood_before: &[Grip],
    bends: impl Fn((&Figure, &Bones), &Asked, &mut [Trs]),
) -> Posed {
    let figure = &set.figures[hired.which];
    let bones = &set.bones[hired.which];
    let skeleton = &figure.skeleton;
    let scale = hired.look.height;
    let turn = crate::grasp::facing(one.up, one.ahead);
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
        let share = play.share.min(1.0);
        for ((into, from), rest) in pose.iter_mut().zip(&taken).zip(&skeleton.rest) {
            let turned = mixed(rest.r, into.r, from.r, share);
            *into = into.lerp(from, share);
            into.r = turned;
        }
    }

    let mut posture = Posture::of(skeleton, bones, pose);
    let head = |globals: &[Mat4]| {
        let none = (Vec3::Y * 1.55, Quat::IDENTITY);
        bones.head(globals).unwrap_or(none)
    };
    let mut looks = [
        ("LookLeft", 0.0),
        ("LookRight", 0.0),
        ("LookUp", 0.0),
        ("LookDown", 0.0),
    ];
    let mut bend = one.stirs;
    if !one.regards.is_empty() {
        let (joint, now) = head(posture.globals());
        let back = transform.inverse();
        let [goes, [left, over]] = looked(&one.regards, |at| {
            aimed(now * Vec3::Z, back.transform_point3(at) - joint)
        });
        let across = (now * Vec3::Z).cross(Vec3::Y).normalize_or(Vec3::NEG_X);
        let turns = Quat::from_rotation_y(goes[0]) * Quat::from_axis_angle(across, goes[1]);
        bend.head = turns * bend.head;
        looks = [
            ("LookLeft", left.max(0.0)),
            ("LookRight", (-left).max(0.0)),
            ("LookUp", over.max(0.0)),
            ("LookDown", (-over).max(0.0)),
        ];
    }
    posture.bend(&bend);
    let planted = |posture: &mut Posture| {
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
        let ahead = back.transform_vector3(one.ahead);
        posture.plant_feet(on_her, ahead, floor, |ankles, _| ankles);
    };
    planted(&mut posture);
    let placed = (transform, head(posture.globals()));
    grasp::bring_by(
        (figure, bones),
        placed,
        (&one.reaches, stood_before),
        &mut posture.pose,
        bends,
    );
    posture.hang_skirt(transform, false, planted);
    let palette = posture.palette();
    let globals = posture.globals();
    Posed {
        transform,
        palette,
        head: head(globals),
        breast: bones
            .breast(globals)
            .unwrap_or((Vec3::Y * 1.3, Quat::IDENTITY)),
        palms: grasp::palms(bones, globals),
        arms: grasp::arms(bones, globals),
        looks,
    }
}

/// Radians its head goes, to its left and up, and what its eyes make up of the rest, -1 to 1.
fn looked(regards: &[Regard], toward: impl Fn(Vec3) -> [f32; 2]) -> [[f32; 2]; 2] {
    let (mut goes, mut gaze) = ([0.0; 2], [0.0; 2]);
    for look in regards {
        let to = look.at.map_or([0.0; 2], &toward).map(|by| by * look.share);
        for (way, most) in [TURNS, LIFTS].into_iter().enumerate() {
            // On its neck, not by the point it looks at: that went by its ear in one frame.
            goes[way] += ((to[way] * HEADS_SHARE).clamp(-most, most) - goes[way]) * look.head;
            gaze[way] += (to[way] - gaze[way]) * look.eyes;
        }
    }
    let eyes = [
        (gaze[0] - goes[0]) / EYES_ASIDE,
        (gaze[1] - goes[1]) / EYES_UP,
    ];
    [goes, eyes.map(|by| by.clamp(-1.0, 1.0))]
}

/// Radians from `ahead`, its head's, till its eyes are on what lies `to` of the joint it turns on.
fn aimed(ahead: Vec3, to: Vec3) -> [f32; 2] {
    let [aside, up] = turned(ahead, to.normalize_or(Vec3::Z));
    // Its eyes are over that joint: by the joint's own line, one a hand's breadth off is looked over.
    [aside, up - (EYES.y / to.length().max(2.0 * EYES.y)).asin()]
}

/// Radians from one way to another in a figure's own space: to its left, and up.
fn turned(from: Vec3, to: Vec3) -> [f32; 2] {
    use std::f32::consts::{PI, TAU};
    let aside = to.x.atan2(to.z) - from.x.atan2(from.z);
    let aside = (aside + PI).rem_euclid(TAU) - PI;
    let up = to.y.clamp(-1.0, 1.0).asin() - from.y.clamp(-1.0, 1.0).asin();
    // What goes by right behind it is lost from one side before it is found on the other.
    let lost = ((aside.abs() - BEHIND) / (PI - BEHIND)).clamp(0.0, 1.0);
    [aside * (1.0 - lost), up * (1.0 - lost)]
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
        crate::bones::globals_into(&figure.skeleton, &pose, &mut globals);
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
    use crate::intro::cast::Extra;
    use crate::intro::reel::{Reel, Shot};
    use crate::intro::spaces::{Hers, MOST_BOATS};

    /// Frames a second of the film.
    const FILMED: f64 = 30.0;

    #[test]
    fn a_figure_stands_the_way_up_it_is_told_and_faces_ahead() {
        let ahead = Vec3::new(3.0, 0.4, 1.0);
        let up = Vec3::new(0.1, 1.0, 0.0).normalize();
        let turn = crate::grasp::facing(up, ahead);
        assert!((turn * Vec3::Y).distance(up) < 1e-5);
        assert!((turn * Vec3::Z).dot(ahead.normalize()) > 0.95);
        assert!((turn * Vec3::Z).dot(up).abs() < 1e-5);
    }

    #[test]
    fn only_an_officer_has_rings_round_his_sleeves() {
        let reel = Reel::load().expect("the reel");
        let figures = crate::people::readied_figures();
        let loses = |who: &str| {
            let look = reel.people[who].look();
            let figure = &figures[look.figure.min(figures.len() - 1)];
            let mut parts = figure.parts.iter();
            parts.any(|part| without_rank(figure, part, &look).is_some())
        };
        assert!(loses("fleet"), "a lookout keeps an officer's rings");
        assert!(!loses("murdoch"), "an officer loses his");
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
        let past = |x: f32| turned(Vec3::Z, Vec3::new(x, 0.0, -1.0).normalize())[0];
        assert!((past(0.01) - past(-0.01)).abs() < 0.2, "{}", past(0.01));
    }

    #[test]
    fn who_is_a_hands_breadth_off_is_looked_in_the_eyes_and_not_over() {
        for (to, tips) in [
            (Vec3::new(0.0, 0.0, 0.25), 0.0),
            (Vec3::new(0.0, -0.06, 0.3), 0.3),
            (Vec3::new(0.0, 0.2, 4.0), -0.2),
        ] {
            let head = Quat::from_rotation_x(tips);
            let [_, up] = aimed(head * Vec3::Z, to);
            let head = Quat::from_rotation_x(-up) * head;
            let (eyes, line) = (head * EYES, head * Vec3::Z);
            let off = (to - eyes).cross(line).length();
            assert!(off < 2e-3, "{off} m by at {to}");
        }
    }

    #[test]
    fn a_limb_goes_between_two_moves_without_a_leap_when_they_are_half_a_turn_apart() {
        let rest = Quat::from_rotation_z(0.3);
        let at = |frame: u8| {
            let share = f32::from(frame) / 30.0;
            // One goes on as the other comes in: they are half a turn apart on the way.
            let into = rest * Quat::from_rotation_x(1.2 + share * 0.9);
            mixed(rest, into, rest * Quat::from_rotation_x(-1.6), share)
        };
        let steps = (0..30).map(|frame| at(frame).angle_between(at(frame + 1)));
        let most = steps.fold(0.0, f32::max);
        assert!((0.1..0.3).contains(&most), "{most}");
        assert!(at(30).angle_between(rest * Quat::from_rotation_x(-1.6)) < 1e-3);
    }

    #[test]
    fn a_head_goes_from_one_side_to_the_other_on_its_neck_with_its_eyes_before_it() {
        let look = |at: [f32; 3], head: f32, eyes: f32| Regard {
            at: Some(at.into()),
            share: 1.0,
            head,
            eyes,
        };
        // A near thing to its right, then one ten times as far to its left.
        let goes = |head: f32, eyes: f32| {
            let looks = [
                look([-20.0, 0.0, 3.0], 1.0, 1.0),
                look([300.0, 0.0, 90.0], head, eyes),
            ];
            looked(&looks, |at| turned(Vec3::Z, at.normalize()))
        };
        for step in 0..10u8 {
            let [was, is] = [step, step + 1].map(|step| goes(f32::from(step) / 10.0, 1.0)[0][0]);
            assert!((0.15..0.25).contains(&(is - was)), "{was} to {is}");
        }
        assert_eq!(goes(0.0, 1.0)[1][0], 1.0);
        assert!(goes(1.0, 1.0)[1][0] < 0.6);
    }

    /// Each frame of a shot's people, posed off her floors: where each holds and looks.
    fn played(reel: &Reel, shot: &Shot, set: &Set, mut seen: impl FnMut(f64, usize, &Grip)) {
        let whole = Mat4::IDENTITY;
        let hers = Hers {
            her: whole,
            pieces: [whole; 3],
            boats: [whole; MOST_BOATS],
        };
        let hired = |who: &str| {
            let look = reel.people[who].look();
            Hired {
                which: look.figure.min(set.figures.len() - 1),
                look,
                worn: Vec::new(),
                dress: Vec::new(),
                seen: Default::default(),
            }
        };
        let who = shot.extras.iter().map(|extra| hired(&extra.who)).collect();
        let people = Extras {
            hired: who,
            ..Extras::default()
        };
        for frame in 0..(shot.seconds * FILMED).round() as u32 {
            let seconds = f64::from(frame) / FILMED;
            let props = shot.props.iter();
            let props: Vec<Mat4> = props
                .map(|prop| prop.stands((shot.on, shot.steams), &hers, seconds))
                .collect();
            let space = |extra: &Extra| hers.space(shot.on, extra.piece, extra.rides);
            let acted = |eyes: &[Vec3]| -> Vec<Acted> {
                let all = shot.extras.iter().enumerate();
                all.map(|(index, extra)| {
                    let (space, another) = (space(extra), |other: usize| eyes.get(other).copied());
                    extra.acted((index, index), seconds, (space, space), &props, another)
                })
                .collect()
            };
            let guessed = shot.extras.iter().map(|extra| {
                let (on, her) = space(extra);
                extra.eyes(seconds, on, her)
            });
            let eyes = people.eyes(&acted(&guessed.collect::<Vec<_>>()), set);
            let mut grips = Vec::new();
            for (index, one) in acted(&eyes).iter().enumerate() {
                grips.push(posed(one, &people.hired[index], set, &grips).grip(true));
                seen(seconds, index, &grips[index]);
            }
        }
    }

    #[test]
    #[ignore = "a report: which of the film's people move faster than people do"]
    fn the_films_people_too_fast() {
        let reel = Reel::load().expect("the reel");
        let figures = crate::people::readied_figures();
        let bones: Vec<Bones> = figures.iter().map(|f| Bones::of(&f.skeleton)).collect();
        let set = Set {
            figures: &figures,
            bones: &bones,
            floors: None,
            step: 0.5,
        };
        for gait in [
            "Walk", "Formal", "Wade", "Run", "Flee", "Sprint", "Scramble",
        ] {
            let own = figures.iter().zip(&bones).map(|(figure, bones)| {
                let clip = figure.clip(gait).expect("a gait");
                let speed = stride(figure, bones, clip);
                format!("{speed:.2} m/s, {:.2} m a round", speed * clip.duration)
            });
            println!("OWN {gait}: {}", own.collect::<Vec<_>>().join("; "));
        }
        let mut found = Vec::new();
        for shot in &reel.shots {
            for extra in &shot.extras {
                let look = reel.people[&extra.who].look();
                let which = look.figure.min(figures.len() - 1);
                let mut at = Vec3::from(extra.at);
                for walk in extra.walks.iter().filter(|walk| !walk.slides) {
                    let through = walk.through.iter().chain([&walk.to]);
                    let (gone, to) = through.fold((0.0, at), |(gone, at), to| {
                        (gone + at.distance((*to).into()), (*to).into())
                    });
                    at = to;
                    let clip = figures[which].clip(&walk.how).expect("a gait");
                    let own = stride(&figures[which], &bones[which], clip) * look.height;
                    let told = gone / walk.seconds as f32;
                    println!(
                        "GAIT {:.2} {} {}: {} {told:.2} of {own:.2} m/s",
                        told / own,
                        shot.name,
                        extra.who,
                        walk.how
                    );
                }
            }
            let mut before: Vec<Option<Grip>> = vec![None; shot.extras.len()];
            played(&reel, shot, &set, |seconds, index, grip| {
                if let Some(was) = before[index].replace(*grip) {
                    let rate = FILMED as f32;
                    let about = |grip: &Grip, hand: usize| grip.palms[hand].at - grip.breast.0;
                    let fast = [
                        ("head", was.looks.angle_between(grip.looks) * rate / 9.0),
                        ("left", about(&was, 0).distance(about(grip, 0)) * rate / 5.0),
                        (
                            "right",
                            about(&was, 1).distance(about(grip, 1)) * rate / 5.0,
                        ),
                        ("body", was.breast.0.distance(grip.breast.0) * rate / 9.0),
                    ];
                    let who = &shot.extras[index].who;
                    for (what, times) in fast.into_iter().filter(|(_, times)| *times > 1.0) {
                        found.push((
                            times,
                            format!("{} {index} {who}: {what}", shot.name),
                            seconds,
                        ));
                    }
                }
            });
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (times, what, seconds) in &found {
            println!("FAST {times:.2} at {seconds:.2} {what}");
        }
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
        let figures = crate::people::readied_figures();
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
