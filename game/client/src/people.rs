//! The seats as people (C5's SeatFigures, its client glue): the baked figures of `assets/figures`
//! dressed, posed (`figure_sway`) and drawn skinned, thinned with distance (`figure_detail`); the
//! seat looked out of draws only its arms. Braces ADR 0032, shading ADR 0039, wakes ADR 0030.

use crate::arms::Arms;
use crate::figure_shading;
use crate::match_loop::{Between, Seen};
use crate::view;
use drawing::brawl_marks::{Braced, BrawlMarks};
use drawing::figure_detail::{self, Detail, Eye};
use drawing::figure_look::{self, FigureLook};
use drawing::figure_move::FigureMove;
use drawing::figure_sway::{self, Around, Bend};
use drawing::people_fx::{self, Body, Own, PeopleFx, State, Wake};
use drawing::seat_figure::FigureClips;
use drawing::seat_figures::{Footing, PosedParts, SeatFigures};
use drawing::seat_place;
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Mat4, Quat, Vec2, Vec3};
use shoal_asset::bake::{
    self, default_cache_dir, load_or_bake_figures, BakeOptions, FigureLibrary, ImageSource, TexRole,
};
use shoal_asset::figure::{Figure, GpuFigure, Skeleton, Trs};
use shoal_jobs::JobPool;
use shoal_render::Wave;
use shoal_render::{
    Camera, MaterialHandle, Renderer, Shading, SkinnedItem, SkinnedMeshHandle, SkinnedVertex,
    LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::match_config::MatchConfig;
use sim::match_state::MatchState;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::shape_stock::ShapeStock;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::Surfaces;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// How high a figure's collar stands over its feet where its file has no neck to read it off.
const COLLAR: f32 = 1.45;

/// The longest step a frame is taken to be, seconds: a stall is not a leap.
const LONGEST_STEP: f32 = 0.25;

/// How high over its feet a seat's head is looked at by the others, metres.
const HEAD: f32 = 1.6;

/// How far over its head's joint a figure's crown is, along its head, metres.
const CROWN: f32 = 0.2;

/// Metres a second a figure stood back from a wall comes forward again once nothing holds it.
const BACK_EASE: f32 = 2.0;

/// How many shares of a Swim or Tread clip a hand's height is read at, for its stroke's beat.
const BEAT_SAMPLES: usize = 48;

/// How far apart a figure's hands are taken to be where its file has none to read, metres.
const SHOULDERS: f32 = 0.35;

/// A figure's parts its breath, strokes and charge streaks come from, in its own space as last
/// posed: collar, head and its turn, hands, upper arms, chest and hips.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Marks {
    neck: Vec3,
    head: Vec3,
    head_turn: Quat,
    hands: [Vec3; 2],
    shoulders: [Vec3; 2],
    chest: Vec3,
    hips: Vec3,
}

/// A posed figure's marks, from each node's place in it; any it lacks guessed from its neck.
fn marks_of(globals: &[Mat4], bones: &Bones, rest_head: Quat) -> Marks {
    let at = |node: Option<usize>| {
        node.and_then(|n| globals.get(n))
            .map(|m| m.w_axis.truncate())
    };
    let neck = at(bones.neck).unwrap_or(Vec3::Y * COLLAR);
    let (head, head_turn) = match bones.head.and_then(|n| globals.get(n)) {
        Some(m) => (
            m.w_axis.truncate(),
            (m.to_scale_rotation_translation().1 * rest_head.inverse()).normalize(),
        ),
        None => (neck + Vec3::Y * 0.15, Quat::IDENTITY),
    };
    let side = [Vec3::X * SHOULDERS, Vec3::NEG_X * SHOULDERS];
    let hands = [0, 1].map(|hand| at(bones.hands[hand]).unwrap_or(neck + side[hand]));
    let shoulders = [0, 1].map(|arm| at(bones.arms[arm]).unwrap_or(neck + side[arm]));
    let chest = at(bones.spine.last().copied()).unwrap_or(neck - Vec3::Y * 0.2);
    let hips = at(bones.spine.first().copied()).unwrap_or(neck - Vec3::Y * 0.5);
    Marks {
        neck,
        head,
        head_turn,
        hands,
        shoulders,
        chest,
        hips,
    }
}

/// Where each hand's stroke falls in a figure's Swim and Tread clips (`people_fx::beat`), as
/// shares of the clip. A figure without the clip, its neck or its hands strokes left at the
/// start and right halfway.
fn beats_of(figure: &Figure, bones: &Bones) -> [[f32; 2]; 2] {
    let mut beats = [[0.0, 0.5]; 2];
    let (Some(neck), [Some(left), Some(right)]) = (bones.neck, bones.hands) else {
        return beats;
    };
    let mut pose = Vec::new();
    let mut globals = Vec::new();
    let mut posed = |clip: &shoal_asset::figure::Clip, t: f32, globals: &mut Vec<Mat4>| {
        pose.clear();
        pose.extend_from_slice(&figure.skeleton.rest);
        clip.sample(t, true, &mut pose);
        globals_into(&figure.skeleton, &pose, globals);
    };
    for (at, figure_move) in [FigureMove::Swim, FigureMove::Tread]
        .into_iter()
        .enumerate()
    {
        let Some(clip) = figure.clip(figure_move.name()) else {
            continue;
        };
        posed(clip, clip.duration * 0.5, &mut globals);
        let collar = globals[neck].w_axis.y;
        let mut heights = [Vec::new(), Vec::new()];
        for sample in 0..BEAT_SAMPLES {
            posed(
                clip,
                clip.duration * sample as f32 / BEAT_SAMPLES as f32,
                &mut globals,
            );
            for (hand, node) in [left, right].into_iter().enumerate() {
                heights[hand].push(globals[node].w_axis.y - collar);
            }
        }
        beats[at] = [people_fx::beat(&heights[0]), people_fx::beat(&heights[1])];
    }
    beats
}

/// What of a figure's file the mixer needs: each move's clip's length, and its collar.
fn clips_of(figure: &Figure) -> FigureClips {
    let neck = figure
        .skeleton
        .names
        .iter()
        .find(|name| name.to_lowercase().contains("neck"))
        .cloned();
    let mut lengths = [None; FigureMove::COUNT];
    let mut collars = [COLLAR; FigureMove::COUNT];
    for (index, figure_move) in FigureMove::ALL.iter().enumerate() {
        let Some(clip) = figure.clip(figure_move.name()) else {
            continue;
        };
        lengths[index] = Some(clip.duration);
        if let Some(neck) = &neck {
            let mut pose = figure.skeleton.rest_pose();
            clip.sample(clip.duration * 0.5, true, &mut pose);
            if let Some(at) = figure.skeleton.global_of(&pose, neck) {
                collars[index] = at.w_axis.y;
            }
        }
    }
    FigureClips { lengths, collars }
}

/// The figures and their textures as the asset cache has them, baked first where it has not.
fn figure_library() -> FigureLibrary {
    let read = load_or_bake_figures(
        &figure_paths(),
        &default_cache_dir(),
        BakeOptions::default(),
    );
    read.unwrap_or_else(|e| crate::crash::fatal(&format!("the people's figures: {e:?}")))
        .0
}

/// The people's figures readied (their braces laid, their skin thinned, their hair combed),
/// once for the process: every match's people are made of them, each readied on a thread of
/// its own. Another asker waits for the first. Their textures are not kept.
pub fn readied_figures() -> Arc<Vec<Figure>> {
    static FIGURES: OnceLock<Arc<Vec<Figure>>> = OnceLock::new();
    Arc::clone(FIGURES.get_or_init(|| {
        let made = std::time::Instant::now();
        let mut figures: Vec<Figure> = figure_library()
            .figures
            .into_iter()
            .map(|baked| baked.figure)
            .collect();
        std::thread::scope(|scope| {
            for figure in &mut figures {
                scope.spawn(|| {
                    crate::straps::lay_braces(figure);
                    figure_shading::ready(figure);
                });
            }
        });
        log::info!(
            "the people's {} figures read and readied in {:?}",
            figures.len(),
            made.elapsed()
        );
        Arc::new(figures)
    }))
}

/// The people's figures begun on a thread of their own, ahead of the first match's people
/// (`People::new`), which waits for what is left of them.
pub fn ready_figures_ahead() {
    let spawned = std::thread::Builder::new()
        .name("the people's figures".into())
        .spawn(|| drop(readied_figures()));
    if let Err(why) = spawned {
        log::warn!("the people's figures are left to the first match: {why}");
    }
}

/// The figures' files, `assets/figures` ([`crate::asset_path`]), in `figure_look::FIGURES`'s
/// order.
pub fn figure_paths() -> Vec<std::path::PathBuf> {
    let root = crate::asset_path("figures");
    figure_look::FIGURES
        .iter()
        .map(|name| root.join(format!("{name}.glb")))
        .collect()
}

/// The layers a figure is drawn on: her indoor ones inside her, kept from the sea.
pub fn layers(inside: bool) -> u32 {
    if inside {
        LAYER_INSIDE | LAYER_NO_SEA
    } else {
        LAYER_OPEN_AIR
    }
}

/// One seat as it stands this frame.
#[derive(Clone, Debug)]
pub struct Stand {
    pub seat: usize,
    /// The piece of hers it stands on, placed in the world.
    pub piece: Mat4,
    /// Its feet in the piece's space, and its turn there (`seat_place::stands`).
    pub feet: Vec3,
    pub stands: Quat,
    pub entry: Arc<Snapshot>,
    /// How deep the sea stands over a swimmer's feet (`seat_place::sea_over`), its swell
    /// with it in the open.
    pub sea: f32,
    pub inside: bool,
    /// The world's up in the piece's space.
    pub up: Vec3,
    /// Whether her walls hold its head back (`Walls`): on its feet, on her decks, on her
    /// first piece.
    pub held: bool,
}

/// Her walls as the figures' heads are held off them: the whole ship's surfaces, on her
/// decks' frame, under her pose.
pub struct Walls<'a> {
    pub surfaces: &'a Surfaces,
    pub pose: &'a ShipPose,
}

/// A seat as the others see it: where its head is in the world, and whether a shove of its is
/// coming (winding up, charged, or loosed). The seat looked out of is one, though not drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    pub seat: usize,
    pub at: Vec3,
    pub shoving: bool,
}

/// The bones of a figure its sway bends (`figure_sway::Bend`), by node: its spine's, parents
/// first; its neck and head; its upper arms and thighs, left and right. Any it lacks is left be.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bones {
    spine: Vec<usize>,
    neck: Option<usize>,
    head: Option<usize>,
    arms: [Option<usize>; 2],
    legs: [Option<usize>; 2],
    /// Its hands, left and right: where a swimmer's strokes splash.
    hands: [Option<usize>; 2],
    /// A woman's skirt (`skirt_hang`): each of its bones and the bone at its hem, round her
    /// from her front, and her legs, the left's thigh, calf and foot, then the right's; none
    /// on a figure without them.
    skirt: Option<Skirt>,
}

/// A skirt's bones, each with its hem's, and the legs it hangs round (`Bones::skirt`).
type Skirt = (Vec<(usize, usize)>, [usize; 6]);

impl Bones {
    pub fn of(skeleton: &Skeleton) -> Bones {
        let node = |name: &str| {
            skeleton
                .names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
        };
        Bones {
            spine: ["spine_01", "spine_02", "spine_03"]
                .iter()
                .filter_map(|name| node(name))
                .collect(),
            neck: node("neck_01"),
            head: node("head"),
            arms: [node("upperarm_l"), node("upperarm_r")],
            legs: [node("thigh_l"), node("thigh_r")],
            hands: [node("hand_l"), node("hand_r")],
            skirt: skirt_of(&node),
        }
    }
}

/// A figure's skirt as Unity's `SkirtHang.Of` finds it: `skirt_00` on, each with its hem bone,
/// at least three, and both legs' thigh, calf and foot.
fn skirt_of(node: &dyn Fn(&str) -> Option<usize>) -> Option<Skirt> {
    use drawing::skirt_hang::{HEM, PREFIX};
    let mut bones = Vec::new();
    while let Some(bone) = node(&format!("{PREFIX}{:02}", bones.len())) {
        let hem = node(&format!("{PREFIX}{:02}{HEM}", bones.len()))?;
        bones.push((bone, hem));
    }
    let names = ["thigh_l", "calf_l", "foot_l", "thigh_r", "calf_r", "foot_r"];
    let mut legs = [0; 6];
    for (leg, name) in legs.iter_mut().zip(names) {
        *leg = node(name)?;
    }
    (bones.len() >= 3).then_some((bones, legs))
}

/// A seat's figure as drawn this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub seat: usize,
    pub detail: Detail,
    pub transform: Mat4,
    pub palette_offset: u32,
    pub inside: bool,
}

/// The seats' figures, posed on the CPU each frame: no GPU in it.
pub struct Crowd {
    /// Shared with the process's readied figures (`readied_figures`): never a copy a match.
    figures: Arc<Vec<Figure>>,
    bones: Vec<Bones>,
    looks: Vec<FigureLook>,
    seats: SeatFigures,
    /// Each seat's parts of its figure, by index: whole (near) and thinned (far).
    near: Vec<Vec<usize>>,
    far: Vec<Vec<usize>>,
    details: Vec<Detail>,
    /// Each seat's last pose, as its joints' palette.
    palettes: Vec<Vec<Mat4>>,
    frame: u64,
    standing: Vec<bool>,
    placed: Vec<Placed>,
    palette: Vec<Mat4>,
    posed: usize,
    /// Each seat's head this frame, by seat, and those with a shove coming.
    heads: Vec<Option<Vec3>>,
    shoving: Vec<(usize, Vec3)>,
    rules: BrawlRules,
    /// Each figure's head bone's turn at rest, and its strokes' beats (`beats_of`).
    rest_heads: Vec<Quat>,
    beats: Vec<[[f32; 2]; 2]>,
    /// Each seat's marks as last posed.
    marks: Vec<Option<Marks>>,
    /// How far each seat's figure stands back from a wall its head would pass, in its piece's
    /// space (`Crowd::back`).
    backed: Vec<Vec3>,
    /// Each seat's holder this frame (world): its feet, its ahead +X, up +Y, its right +Z;
    /// what its charge's sparks and lines fly in (`seat_charge`).
    holders: Vec<Mat4>,
    /// Each seat's bands this frame (world): one round its chest for each kind of bonus it
    /// holds, in the order of `SeatCharge::bands`.
    bands: Vec<Vec<Mat4>>,
    /// The figures drawn near the eye this frame, for their water and breath.
    bodies: Vec<Body>,
}

/// How far over the deck a scuff lies, metres: clear of the planks' own depth.
const SCUFF_LIFT: f32 = 0.01;

/// The turn a card lying in the plane of `normal` is given for its picture's top to run toward
/// `top` (in that plane): as the renderer lays a lying card (its x along normal × z, its y
/// along normal × x, both turned by the rotation; the picture's top row toward its +y).
fn lying_turn(normal: Vec3, top: Vec3) -> f32 {
    let mut t = normal.cross(Vec3::Z);
    if t.length_squared() < 1e-6 {
        t = normal.cross(Vec3::X);
    }
    let t = t.normalize();
    let b = normal.cross(t);
    (-top.dot(t)).atan2(top.dot(b))
}

/// The band's mesh (`seat_charge::band_mesh`), every point on the one joint that places it.
fn band_mesh(r: &mut Renderer) -> SkinnedMeshHandle {
    let (points, normals, faces) = drawing::seat_charge::band_mesh();
    let vertices: Vec<SkinnedVertex> = points
        .iter()
        .zip(&normals)
        .map(|(point, normal)| SkinnedVertex {
            base: shoal_render::Vertex {
                pos: point.to_array(),
                normal: normal.to_array(),
                tangent: [1.0, 0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
                uv1: [0, 0],
            },
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        })
        .collect();
    r.add_skinned_mesh(&vertices, &faces)
}

/// A charge's sparks and speed lines, flying in the space of a holder (world), as sprites:
/// each a streak along its flight, glowing in its colour (its emissive colour a share of white
/// on the screen: a spark at its hottest a little under white).
pub fn charge_sprites(
    charge: &drawing::seat_charge::SeatCharge,
    holder: Mat4,
    inside: bool,
    out: &mut Vec<Sprite>,
) {
    use drawing::seat_charge::{SHRINKING, SPARKS_BRIGHT, SWELLING};
    let flying = [
        (
            &charge.sparks,
            &SHRINKING,
            charge.sparks_scale,
            charge.sparks_colour,
        ),
        (
            &charge.lines,
            &SWELLING,
            charge.lines_scale,
            charge.lines_colour,
        ),
    ];
    for (particles, curve, scale, colour) in flying {
        let colour = (colour.truncate() / SPARKS_BRIGHT).extend(1.0);
        for particle in particles {
            let size = particle.size(curve);
            if size <= 0.0 {
                continue;
            }
            let way = holder
                .transform_vector3(particle.velocity)
                .normalize_or_zero();
            let length = particle.streak(scale).max(size);
            out.push(Sprite {
                at: holder.transform_point3(particle.position),
                size,
                rotation: 0.0,
                colour,
                fade: 1.0,
                look: SpriteLook::Spark,
                stretch: (way != Vec3::ZERO).then_some(way * length),
                lying: None,
                frame: None,
                inside,
            });
        }
    }
}

/// The parts of a figure a look wears near (its whole meshes) and far: each thinned mesh
/// (PART_LOD1) of a part it wears, and each part it wears that has none as it is — a cap, a
/// hat (SeatFigure's LODGroup). The braces' thinned mesh is made at load (`straps`).
pub(crate) fn worn_parts(figure: &Figure, look: &FigureLook) -> (Vec<usize>, Vec<usize>) {
    let names: Vec<&str> = figure.parts.iter().map(|p| p.name.as_str()).collect();
    let mut near = Vec::new();
    let mut far = Vec::new();
    for (index, name) in names.iter().enumerate() {
        match name.strip_suffix(figure_look::FAR) {
            Some(part) => {
                if look.wears(part) {
                    far.push(index);
                }
            }
            None => {
                if !look.wears(name) {
                    continue;
                }
                near.push(index);
                let thinned = format!("{name}{}", figure_look::FAR);
                if !names.contains(&thinned.as_str()) {
                    far.push(index);
                }
            }
        }
    }
    (near, far)
}

impl Crowd {
    pub fn new(figures: impl Into<Arc<Vec<Figure>>>, seats: usize, rules: BrawlRules) -> Crowd {
        let figures: Arc<Vec<Figure>> = figures.into();
        assert!(!figures.is_empty(), "no figures");
        let clips = figures.iter().map(clips_of).collect();
        let looks: Vec<FigureLook> = (0..seats as i32).map(FigureLook::new).collect();
        let (near, far) = looks
            .iter()
            .map(|look| worn_parts(&figures[look.figure.min(figures.len() - 1)], look))
            .unzip();
        let bones: Vec<Bones> = figures.iter().map(|f| Bones::of(&f.skeleton)).collect();
        let mut globals = Vec::new();
        let rest_heads = figures
            .iter()
            .zip(&bones)
            .map(|(figure, bones)| {
                globals_into(&figure.skeleton, &figure.skeleton.rest, &mut globals);
                bones
                    .head
                    .and_then(|head| globals.get(head))
                    .map_or(Quat::IDENTITY, |m| m.to_scale_rotation_translation().1)
            })
            .collect();
        let beats = figures
            .iter()
            .zip(&bones)
            .map(|(figure, bones)| beats_of(figure, bones))
            .collect();
        Crowd {
            seats: SeatFigures::new(clips, seats, rules.clone()),
            rules,
            rest_heads,
            beats,
            marks: vec![None; seats],
            backed: vec![Vec3::ZERO; seats],
            holders: vec![Mat4::IDENTITY; seats],
            bands: vec![Vec::new(); seats],
            bodies: Vec::new(),
            bones,
            figures,
            looks,
            near,
            far,
            details: vec![Detail::Gone; seats],
            palettes: vec![Vec::new(); seats],
            frame: 0,
            standing: vec![false; seats],
            placed: Vec::new(),
            palette: Vec::new(),
            posed: 0,
            heads: vec![None; seats],
            shoving: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.looks.len()
    }

    pub fn figures(&self) -> &[Figure] {
        &self.figures
    }

    pub fn look(&self, seat: usize) -> &FigureLook {
        &self.looks[seat]
    }

    /// Which of the figures a seat is.
    pub fn figure_of(&self, seat: usize) -> usize {
        self.looks[seat].figure.min(self.figures.len() - 1)
    }

    /// A seat's parts drawn at a detail, as indices into its figure's parts.
    pub fn parts(&self, seat: usize, detail: Detail) -> &[usize] {
        if detail.thinned() {
            &self.far[seat]
        } else {
            &self.near[seat]
        }
    }

    /// The figures drawn this frame, and the palette their offsets index.
    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }

    pub fn palette(&self) -> &[Mat4] {
        &self.palette
    }

    /// The figures drawn near the eye this frame, as their water and breath need them.
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    /// How many figures were posed anew this frame.
    pub fn posed(&self) -> usize {
        self.posed
    }

    /// How many triangles the figures drawn this frame are.
    pub fn triangles(&self) -> usize {
        self.placed
            .iter()
            .map(|placed| {
                let figure = &self.figures[self.figure_of(placed.seat)];
                self.parts(placed.seat, placed.detail)
                    .iter()
                    .map(|&part| figure.parts[part].indices.len() / 3)
                    .sum::<usize>()
            })
            .sum()
    }

    /// Stands each seat given (every other is not drawn), moves its figure on so many seconds,
    /// and poses those the eye sees (every one at its whole detail without one); each looks
    /// about among the heads given (`Head`): [`Crowd::pose_on`] on this thread alone.
    #[cfg(test)]
    pub fn pose(&mut self, stands: &[Stand], heads: &[Head], eye: Option<&Eye>, seconds: f32) {
        self.pose_on(stands, heads, eye, seconds, None, None);
    }

    /// How far a seat's figure, stood by a transform in its piece, stands back this frame to
    /// keep its crown as last posed this side of her walls (`eye_hold::crown_held`): at once
    /// when held, coming forward again at BACK_EASE.
    fn back(&mut self, stand: &Stand, figure: Mat4, walls: Option<&Walls>, seconds: f32) -> Vec3 {
        let wanted = match (walls, self.marks[stand.seat]) {
            (Some(walls), Some(marks)) if stand.held => {
                let crown = marks.head + marks.head_turn * (Vec3::Y * CROWN);
                let to = drawing::axes::to_sim;
                drawing::axes::point(drawing::eye_hold::crown_held(
                    walls.surfaces,
                    walls.pose,
                    to(stand.feet),
                    to(figure.transform_point3(crown)),
                ))
            }
            _ => Vec3::ZERO,
        };
        let was = self.backed[stand.seat];
        let ease = BACK_EASE * seconds;
        let back =
            if wanted.length_squared() >= was.length_squared() || was.distance(wanted) <= ease {
                wanted
            } else {
                was + (wanted - was).normalize() * ease
            };
        self.backed[stand.seat] = back;
        back
    }

    /// Stands each seat given (every other is not drawn), moves its figure on so many seconds and
    /// poses those the eye sees. With a `pool`, figures are posed side by side on it (ADR 0044):
    /// each pose is its own, so the crowd is posed the same either way.
    pub fn pose_on(
        &mut self,
        stands: &[Stand],
        heads: &[Head],
        eye: Option<&Eye>,
        seconds: f32,
        pool: Option<&JobPool>,
        walls: Option<&Walls>,
    ) {
        self.frame += 1;
        self.heads.fill(None);
        self.shoving.clear();
        for head in heads {
            if let Some(at) = self.heads.get_mut(head.seat) {
                *at = Some(head.at);
            }
            if head.shoving {
                self.shoving.push((head.seat, head.at));
            }
        }
        self.placed.clear();
        self.palette.clear();
        self.bodies.clear();
        self.posed = 0;
        self.standing.fill(false);
        for stand in stands {
            self.standing[stand.seat] = true;
        }
        for seat in 0..self.looks.len() {
            if !self.standing[seat] {
                self.seats.hide(seat);
                self.details[seat] = Detail::Gone;
            }
        }

        // Each seat stood and moved on, in order: its figure's frame, its place and its detail,
        // and whether it is posed anew.
        let mut shown = Vec::with_capacity(stands.len());
        let mut due = Vec::new();
        for (k, stand) in stands.iter().enumerate() {
            let seat = stand.seat;
            let around = self.around(stand);
            let frame = self.seats.show(
                seat,
                Footing {
                    feet: stand.feet,
                    stands: stand.stands,
                    crawling: false,
                    sea: stand.sea,
                },
                &stand.entry,
                &around,
                seconds,
            );
            let back = self.back(stand, frame.transform, walls, seconds);
            let piece = stand.piece * Mat4::from_translation(back);
            let transform = piece * frame.transform;
            let was = self.details[seat];
            let detail = match eye {
                Some(eye) => {
                    let middle = transform.transform_point3(Vec3::Y * figure_detail::MIDDLE);
                    figure_detail::detail(eye, middle, self.looks[seat].height, was)
                }
                None => Detail::Near,
            };
            self.details[seat] = detail;
            if !detail.drawn() {
                continue;
            }
            if detail.poses(seat, self.frame, was) || self.palettes[seat].is_empty() {
                due.push(shown.len());
            }
            shown.push((k, frame, transform, detail, piece));
        }

        // The figures due a pose, each into its own palette and marks.
        self.posed = due.len();
        let pose_one = |&d: &usize| {
            let (k, frame, transform, _, _) = &shown[d];
            let seat = stands[*k].seat;
            let which = self.looks[seat].figure.min(self.figures.len() - 1);
            let figure = &self.figures[which];
            let (mut pose, mut blended, mut globals) = (Vec::new(), Vec::new(), Vec::new());
            let mut palette = Vec::new();
            blend(figure, &frame.clips, &mut pose, &mut blended);
            bend_into(
                &figure.skeleton,
                &self.bones[which],
                &frame.bend,
                &mut blended,
            );
            let afloat = matches!(frame.figure_move, FigureMove::Swim | FigureMove::Tread);
            hang_skirt(
                &figure.skeleton,
                &self.bones[which],
                *transform,
                afloat,
                &mut blended,
                &mut globals,
            );
            palette_into(&figure.skeleton, &blended, &mut globals, &mut palette);
            let marks = marks_of(&globals, &self.bones[which], self.rest_heads[which]);
            (seat, palette, marks)
        };
        let posed = match pool {
            Some(pool) if due.len() > 1 => pool.par_map(&due, 1, pose_one),
            _ => due.iter().map(pose_one).collect(),
        };
        for (seat, palette, marks) in posed {
            self.palettes[seat] = palette;
            self.marks[seat] = Some(marks);
        }

        // Each figure drawn, in order: its palette laid in the crowd's, and near the eye its
        // water and its breath.
        for (k, frame, transform, detail, piece) in shown {
            let stand = &stands[k];
            let seat = stand.seat;
            let palette_offset = self.palette.len() as u32;
            self.palette.extend_from_slice(&self.palettes[seat]);
            self.placed.push(Placed {
                seat,
                detail,
                transform,
                palette_offset,
                inside: stand.inside,
            });

            // Its charge, stepped as its figure was shown: its fists and shoulders, its chest,
            // hips and neck in its holder's space.
            let holder = piece * Mat4::from_rotation_translation(stand.stands, stand.feet);
            self.holders[seat] = holder;
            if let Some(marks) = self.marks[seat] {
                let into = holder.inverse() * transform;
                let to = |point: Vec3| into.transform_point3(point);
                let parts = PosedParts {
                    points: vec![
                        to(marks.hands[0]),
                        to(marks.hands[1]),
                        to(marks.shoulders[0]),
                        to(marks.shoulders[1]),
                    ],
                    chest: Some(to(marks.chest)),
                    hips: to(marks.hips),
                    neck: to(marks.neck),
                    ahead: Vec3::X,
                };
                self.seats.charge(seat, &parts);
                // Its bands as Unity's hang under its root: scaled as its figure is.
                let person = self.seats.seat(seat);
                let scale = Mat4::from_scale(Vec3::splat(person.look.height));
                self.bands[seat] = person
                    .bands(&parts)
                    .into_iter()
                    .map(|band| holder * band * scale)
                    .collect();
            }

            let root = transform.w_axis.truncate();
            let distance = eye.map_or(0.0, |eye| eye.position.distance(root));
            if let (Some(marks), true) = (
                self.marks[seat],
                distance <= people_fx::WATER_RANGE.max(people_fx::BREATH_RANGE),
            ) {
                let which = self.figure_of(seat);
                let beats = match frame.figure_move {
                    FigureMove::Swim => self.beats[which][0],
                    FigureMove::Tread => self.beats[which][1],
                    _ => [0.0, 0.5],
                };
                let (mouth, breathes) = people_fx::mouth(marks.head, marks.head_turn);
                let velocity = drawing::axes::point(field(&stand.entry, "vel").as_vec3());
                self.bodies.push(Body {
                    seat,
                    distance,
                    inside: stand.inside,
                    figure_move: frame.figure_move,
                    phase: self.seats.seat(seat).figure.phase(frame.figure_move),
                    beats,
                    collar: transform.transform_point3(marks.neck),
                    hands: marks.hands.map(|hand| transform.transform_point3(hand)),
                    mouth: transform.transform_point3(mouth),
                    breathes: transform.transform_vector3(breathes).normalize_or(Vec3::X),
                    velocity: stand.piece.transform_vector3(velocity),
                    state: State::of(&stand.entry, &self.rules),
                });
            }
        }
    }

    /// The sparks off the fists and shoulders of each figure drawn with a charge held, and the
    /// speed lines running back past it once it walks (Unity's `SeatCharge`).
    pub fn charge_grains(&self, out: &mut Vec<Sprite>) {
        for placed in &self.placed {
            let charge = &self.seats.seat(placed.seat).charge;
            charge_sprites(charge, self.holders[placed.seat], placed.inside, out);
        }
    }

    /// The bands round a drawn seat's chest this frame (world), each with the kind of bonus it
    /// shows.
    pub fn bands(&self, seat: usize) -> impl Iterator<Item = (Mat4, i32)> + '_ {
        let worn = self.seats.seat(seat).charge.bands();
        self.bands[seat]
            .iter()
            .copied()
            .zip(worn.iter().map(|band| band.kind))
    }

    /// What is round a seat as it stands, in its piece's space: the world's up there, where who
    /// shoved it last stands, and the nearest shove coming within its reach.
    fn around(&self, stand: &Stand) -> Around {
        let feet = stand.piece.transform_point3(stand.feet);
        let eyes = feet + (Vec3::Y * HEAD);
        let ahead = stand.piece.transform_vector3(stand.stands * Vec3::X);
        let regard = figure_sway::regard(
            eyes,
            ahead,
            self.shoving
                .iter()
                .filter(|(seat, _)| *seat != stand.seat)
                .map(|(_, at)| *at),
        );
        let by = field(&stand.entry, "last_hit_by").as_i32();
        let hitter = usize::try_from(by)
            .ok()
            .filter(|&by| by != stand.seat)
            .and_then(|by| self.heads.get(by).copied().flatten());
        let into = if regard.is_some() || hitter.is_some() {
            stand.piece.inverse()
        } else {
            Mat4::IDENTITY
        };
        Around {
            up: stand.up,
            regard: regard.map(|at| into.transform_point3(at)),
            hitter: hitter.map(|at| into.transform_point3(at)),
        }
    }
}

/// The seats as people on the GPU: each seat's dress and face, and its figure drawn as the
/// crowd poses it.
pub struct People {
    crowd: Crowd,
    gpu: Vec<GpuFigure>,
    /// Each seat's material for each part of its figure.
    dress: Vec<Vec<MaterialHandle>>,
    /// Each seat's mesh for each part of its figure where its face moves it.
    faces: Vec<Vec<Option<SkinnedMeshHandle>>>,
    rules: BrawlRules,
    arms: Arms,
    clock: Option<f32>,
    /// Whether to print what the crowd drew once a second or so (`PROFILE=1`).
    profile: bool,
    items: Vec<SkinnedItem>,
    palette: Vec<Mat4>,
    /// The water and breath round the figures, and the match's time it last went on to.
    fx: PeopleFx,
    match_clock: Option<f64>,
    /// The band worn round the chest for a bonus held (`seat_charge::band_mesh`), one joint
    /// of the palette placing it; and its coat for each kind of bonus, made as first worn.
    band: SkinnedMeshHandle,
    band_coats: HashMap<i32, MaterialHandle>,
    /// Each seat's scuffs on the deck while it braces (`brawl_marks`), over the people's own
    /// copy of her surfaces made from the match's config (the sim's are its own thread's), and
    /// this frame's as cards lying on her decks.
    marks: BrawlMarks,
    /// Made off the frame (a Titanic's takes some 30 ms), none shown till it is.
    ground: Option<(Arc<MatchConfig>, shoal_jobs::Task<Surfaces>)>,
    surfaces: Option<Surfaces>,
    scuffs: Vec<Sprite>,
}

impl People {
    pub fn new(r: &mut Renderer, seats: usize, rules: BrawlRules) -> Self {
        let made = std::time::Instant::now();
        let figures = readied_figures();
        // Their textures read again for the upload, and the figures uploaded as readied.
        let mut library = figure_library();
        for (baked, readied) in library.figures.iter_mut().zip(figures.iter()) {
            baked.figure = readied.clone();
        }
        let gpu = library.upload(r, |_, _| true);
        drop(library);
        let crowd = Crowd::new(figures, seats, rules.clone());
        let skins = Skins::load(r, crowd.figures());
        let mut dressings = HashMap::new();
        let dress = (0..seats)
            .map(|seat| {
                let look = crowd.look(seat);
                dress(r, look, crowd.figures(), &gpu, &skins, &mut dressings)
            })
            .collect();
        let mut baked = HashMap::new();
        let faces = (0..seats)
            .map(|seat| faces(r, &crowd, seat, &mut baked))
            .collect();
        log::info!(
            "{} figures, {} parts, {} materials dressed, {} faces, in {:?}",
            crowd.figures().len(),
            gpu.iter().map(|g| g.parts.len()).sum::<usize>(),
            dressings.len(),
            baked.len(),
            made.elapsed()
        );
        let marks = BrawlMarks::new(seats, &rules);
        Self {
            arms: Arms::new(Some(rules.clone())),
            crowd,
            gpu,
            dress,
            faces,
            rules,
            clock: None,
            profile: std::env::var_os("PROFILE").is_some(),
            items: Vec::new(),
            palette: Vec::new(),
            fx: PeopleFx::new(seats as u64),
            match_clock: None,
            band: band_mesh(r),
            band_coats: HashMap::new(),
            marks,
            ground: None,
            surfaces: None,
            scuffs: Vec::new(),
        }
    }

    /// The spray and breath round the figures this frame, as the sinking's grains are drawn.
    pub fn grains(&self, out: &mut Vec<Sprite>) {
        self.fx.sprites(out);
        self.crowd.charge_grains(out);
        self.arms.grains(out);
        out.extend_from_slice(&self.scuffs);
    }

    /// The patches of the swimmers' wakes laid this frame, for the sea's foam (`GashFx::wake`).
    pub fn wakes(&self) -> &[Wake] {
        self.fx.wakes()
    }

    /// Every seat still in the match but `hidden`, posed for this frame at a clock (seconds), into
    /// Shoal's skinned items. With a camera the crowd is thinned for it and `hidden` draws its own
    /// arms; without one every seat is drawn whole.
    pub fn draw_seen(
        &mut self,
        r: &mut Renderer,
        between: Between,
        hidden: Option<usize>,
        clock: f32,
        camera: Option<&Camera>,
    ) {
        let Between { then, now, alpha } = between;
        let seconds = match self.clock {
            Some(last) => (clock - last).clamp(0.0, LONGEST_STEP),
            // The first frame goes on by the whole clock, as a shot of a match some ticks in wants.
            None => clock.max(0.0),
        };
        self.clock = Some(clock);
        let waves = r.ocean.as_ref().map(|ocean| ocean.waves());
        let swell = waves.as_deref().map(|waves| (waves, clock));
        let (stands, heads) = stands(
            Between { then, now, alpha },
            &self.rules,
            self.crowd.count(),
            hidden,
            swell,
            camera.map(|camera| camera.position),
        );
        let eye = camera.map(|camera| {
            let (width, height) = r.size();
            Eye::new(
                camera.position,
                camera.forward(),
                camera.fov_y,
                width as f32 / height.max(1) as f32,
            )
        });
        let pool = Arc::clone(r.job_pool());
        self.ground(now);
        let walls = self.surfaces.as_ref().map(|surfaces| Walls {
            surfaces,
            pose: &now.pose,
        });
        self.crowd.pose_on(
            &stands,
            &heads,
            eye.as_ref(),
            seconds,
            Some(&pool),
            walls.as_ref(),
        );
        self.stir(then, now, alpha, hidden, camera, seconds);
        self.scuff(then, now, alpha, hidden);
        if self.profile && self.crowd.frame.is_multiple_of(60) {
            log::info!(
                "people: {} drawn, {} posed, {:.2}M triangles",
                self.crowd.placed().len(),
                self.crowd.posed(),
                self.crowd.triangles() as f64 / 1e6
            );
        }

        self.items.clear();
        self.palette.clear();
        self.palette.extend_from_slice(self.crowd.palette());
        for placed in self.crowd.placed() {
            let seat = placed.seat;
            let which = self.crowd.figure_of(seat);
            for &part in self.crowd.parts(seat, placed.detail) {
                let (_, mesh, _) = &self.gpu[which].parts[part];
                self.items.push(SkinnedItem {
                    mesh: self.faces[seat][part].unwrap_or(*mesh),
                    material: self.dress[seat][part],
                    transform: placed.transform,
                    palette_offset: placed.palette_offset,
                    layers: layers(placed.inside),
                });
            }
        }

        let own = hidden.zip(camera).and_then(|(seat, camera)| {
            let entry = |seen: &Seen| {
                MatchState::entry_of(field(&seen.snapshot, "seats").as_records(), seat as i32)
            };
            let out = now
                .seats
                .get(seat)
                .is_none_or(|s| s.body == PlayerBody::Out);
            match (entry(then), entry(now), out) {
                (Some(was), Some(is), false) => Some((seat, was, is, camera)),
                _ => None,
            }
        });
        match own {
            Some((seat, was, is, camera)) => {
                let inside = inside_at(then, now, seat, alpha);
                let sea_level = r.ocean.as_ref().map_or(0.0, |ocean| ocean.sea_level);
                self.arms.show(
                    r,
                    &crate::arms::Own {
                        seat,
                        then: &was,
                        now: &is,
                        alpha: alpha as f32,
                        inside,
                        seconds,
                        over_sea: camera.position.y - sea_level,
                        deck_up: view::deck_up(then, now, seat, alpha),
                        camera,
                        dress: &self.dress[seat],
                    },
                    &self.crowd,
                    &self.gpu,
                    &mut self.items,
                    &mut self.palette,
                );
            }
            None => self.arms.hide(),
        }
        self.wear_bands(r, now);
        r.set_skinned(&self.items, &self.palette);
    }

    /// The people's own surfaces of the match shown, made off the frame when a new one is: none
    /// (no scuffs, no head held off a wall) till they are.
    fn ground(&mut self, now: &Seen) {
        let Some(config) = &now.config else {
            return;
        };
        if !self
            .ground
            .as_ref()
            .is_some_and(|(made, _)| Arc::ptr_eq(made, config))
        {
            // A new match: her surfaces made afresh, as MatchSim makes hers, its marks cleared.
            let made = Arc::clone(config);
            let task = shoal_jobs::Task::spawn("people's surfaces", move || {
                let stock = made.shapes();
                let grid = made.grid();
                let deck = ShapeStock::deck_of(&stock, &made.ship, &grid);
                Surfaces::new(Arc::clone(&made.ship), Some(grid), Some(&deck))
            });
            self.ground = Some((Arc::clone(config), task));
            self.surfaces = None;
            self.marks.clear();
        }
        if let Some((_, task)) = &self.ground {
            if let Some(made) = task.take() {
                match made {
                    Ok(surfaces) => self.surfaces = Some(surfaces),
                    Err(why) => log::warn!("the people's surfaces: {why}"),
                }
            }
        }
        // Her doors as far shut as her pose has them: a head is held off a shut leaf too.
        if let Some(surfaces) = &self.surfaces {
            surfaces.doors.borrow_mut().honour(&now.pose);
        }
    }

    /// Each seat bracing on her deck scuffs the planks round its feet over its brace's arc
    /// (Unity's `BrawlMarks`): a card lying on the deck a hair over it, its picture's top toward
    /// the seat's back; none on the seat whose eyes the view is in.
    fn scuff(&mut self, then: &Seen, now: &Seen, alpha: f64, hidden: Option<usize>) {
        self.scuffs.clear();
        let Some(surfaces) = &self.surfaces else {
            return;
        };
        let entries = field(&now.snapshot, "seats").as_records();
        let (at, turn) = view::place(then, now, 0, alpha);
        let ship = view::matrix(at, turn);
        let up = ship.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
        let count = now
            .seats
            .len()
            .min(then.seats.len())
            .min(self.marks.count());
        for seat in 0..count {
            let shown = &now.seats[seat];
            let Some(entry) = MatchState::entry_of(entries, seat as i32) else {
                continue;
            };
            let (feet, facing) = view::seat_between(then, now, seat, alpha);
            let feet = sim::Vec3::new(feet.x, feet.y, feet.z);
            let standing = drawing::brawl_marks::Standing {
                piece: shown.piece,
                up: shown.up,
                feet,
                facing,
            };
            let shows = self.marks.show(
                seat as i32,
                &Braced::of(&entry),
                standing,
                Some(seat) == hidden,
                surfaces,
                &now.pose,
            );
            let Some(decal) = self.marks.decal(seat).filter(|_| shows) else {
                continue;
            };
            let back = -ship
                .transform_vector3(drawing::axes::point(decal.ahead))
                .normalize_or_zero();
            self.scuffs.push(Sprite {
                at: ship.transform_point3(drawing::axes::point(decal.at)) + up * SCUFF_LIFT,
                size: decal.size,
                rotation: lying_turn(up, back),
                colour: glam::Vec4::ONE,
                fade: 1.0,
                look: SpriteLook::Scuff,
                stretch: None,
                lying: Some(up),
                frame: None,
                inside: covered(&now.pose, feet),
            });
        }
    }

    /// A band round each drawn figure's chest for each kind of bonus it holds, glowing in the
    /// kind's colour (Unity's `SeatCharge.Wear`): each its own joint of the palette, laid after
    /// the figures', casting no shadow.
    fn wear_bands(&mut self, r: &mut Renderer, now: &Seen) {
        let Some(kinds) = now.bonuses.as_deref().map(|rules| &rules.kinds) else {
            return;
        };
        for placed in self.crowd.placed() {
            for (band, kind) in self.crowd.bands(placed.seat) {
                let Some(of) = usize::try_from(kind).ok().and_then(|at| kinds.get(at)) else {
                    continue;
                };
                let material = *self.band_coats.entry(kind).or_insert_with(|| {
                    let (colour, glow) = drawing::seat_charge::band_colours(of.mark);
                    r.add_material(&shoal_render::MaterialDesc {
                        base_color: drawing::maths::linear(colour),
                        roughness: 0.4,
                        // As bright as a bonus lying aboard is drawn (`BONUS_GLOW`): Unity's
                        // BAND_GLOW blows out to white on Shoal's exposure, as the bonus did.
                        emissive: glow.truncate()
                            * (drawing::loose_view::BONUS_GLOW / drawing::seat_charge::BAND_GLOW),
                        casts_shadow: false,
                        ..Default::default()
                    })
                });
                let palette_offset = self.palette.len() as u32;
                self.palette.push(band);
                self.items.push(SkinnedItem {
                    mesh: self.band,
                    material,
                    transform: Mat4::IDENTITY,
                    palette_offset,
                    layers: layers(placed.inside),
                });
            }
        }
    }

    /// The water and breath round the figures posed, and the eye's own seat's breath, gone on
    /// so many seconds of the figures' clock and as far as the match has come since the last
    /// frame (none paused; a seek back starts it afresh).
    fn stir(
        &mut self,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        hidden: Option<usize>,
        camera: Option<&Camera>,
        seconds: f32,
    ) {
        let tick = then.tick as f64 + (alpha * (now.tick - then.tick) as f64);
        let match_at = tick * sim::ticks::Ticks::SECONDS_PER_TICK;
        let match_seconds = match self.match_clock {
            Some(last) if match_at < last - 1.0 => {
                self.fx.clear();
                0.0
            }
            Some(last) => (match_at - last).max(0.0) as f32,
            None => 0.0,
        };
        self.match_clock = Some(match_at);
        let own = hidden.zip(camera).and_then(|(seat, camera)| {
            if now.seats.get(seat)?.body == PlayerBody::Out || then.seats.len() <= seat {
                return None;
            }
            let entries = field(&now.snapshot, "seats").as_records();
            let entry = MatchState::entry_of(entries, seat as i32)?;
            Some(Own {
                eye: camera.position,
                looking: camera.forward(),
                inside: inside_at(then, now, seat, alpha),
                state: State::of(&entry, &self.rules),
            })
        });
        self.fx
            .step(self.crowd.bodies(), own.as_ref(), seconds, match_seconds);
    }
}

/// Whether a seat's feet stand inside her, between two ticks.
fn inside_at(then: &Seen, now: &Seen, seat: usize, alpha: f64) -> bool {
    let (feet, _) = view::seat_between(then, now, seat, alpha);
    let pose = now.pose.of_piece(now.seats[seat].piece);
    covered(&pose, sim::Vec3::new(feet.x, feet.y, feet.z))
}

/// Whether a point of a piece of her is under cover, and so lit as her inside is (by her lamps,
/// the sky barely): in one of her cells, but not an open well's (a trawler's working deck, a
/// tug's towing deck), whose cell holds her water under the open sky (`drawing::cover`).
pub(crate) fn covered(pose: &sim::ship_pose::ShipPose, at: sim::Vec3) -> bool {
    !pose.levels.is_empty() && drawing::cover::covered(pose.cells.as_deref(), at)
}

/// Every seat still in the match but `hidden`, as it stands between two ticks, and every head,
/// `hidden`'s too; a swimmer in the open rides the swell. A body the eye stands inside is not
/// stood either: it would fill the view with its inside.
fn stands(
    between: Between,
    rules: &BrawlRules,
    count: usize,
    hidden: Option<usize>,
    swell: Option<(&[Wave], f32)>,
    eye: Option<Vec3>,
) -> (Vec<Stand>, Vec<Head>) {
    let Between { then, now, alpha } = between;
    let entries = field(&now.snapshot, "seats").as_records().clone();
    let mut stands = Vec::new();
    let mut heads = Vec::new();
    for seat in 0..now.seats.len().min(then.seats.len()).min(count) {
        let shown = &now.seats[seat];
        if shown.body == PlayerBody::Out {
            continue;
        }
        let Some(entry) = MatchState::entry_of(&entries, seat as i32) else {
            continue;
        };
        let (at, turn) = view::place(then, now, shown.piece, alpha);
        let (feet, facing) = view::seat_between(then, now, seat, alpha);
        let piece = view::matrix(at, turn);
        let world = piece.transform_point3(feet.as_vec3());
        let shoving = matches!(
            PlayerAction::from_i32(field(&entry, "action").as_i32()),
            Some(PlayerAction::Windup | PlayerAction::Charge | PlayerAction::Active)
        );
        heads.push(Head {
            seat,
            at: world + (Vec3::Y * HEAD),
            shoving,
        });
        if Some(seat) == hidden {
            continue;
        }
        let turned = seat_place::stands(shown.up, facing);
        if eye.is_some_and(|eye| {
            drawing::eye::inside_body(
                eye,
                world,
                piece
                    .transform_vector3(turned * Vec3::Y)
                    .normalize_or(Vec3::Y),
                rules.body_radius as f32,
                rules.body_height as f32,
            )
        }) {
            continue;
        }
        let piece_pose = now.pose.of_piece(shown.piece);
        let sim_feet = sim::Vec3::new(feet.x, feet.y, feet.z);
        let inside = covered(&piece_pose, sim_feet);
        let mut sea = seat_place::sea_over(
            &piece_pose,
            shown.up,
            sim_feet,
            rules.swim_depth,
            rules.body_height,
        );
        if let (Some((waves, clock)), false, PlayerBody::Swimming) = (swell, inside, shown.body) {
            sea += self::swell(waves, Vec2::new(world.x, world.z), clock);
        }
        stands.push(Stand {
            seat,
            piece,
            feet: feet.as_vec3(),
            stands: turned,
            entry,
            sea,
            inside,
            up: (turn.inverse() * glam::DVec3::Y).as_vec3(),
            held: shown.piece <= 0
                && shown.up == Up::Deck as i32
                && shown.body == PlayerBody::Grounded,
        });
    }
    (stands, heads)
}

/// How far over its mean level the sea's swell stands at a place (world x, z) at a clock: the
/// waves as the sea is drawn with them (`OceanSettings::height_at`, their list made once a
/// frame rather than at each place).
pub fn swell(waves: &[Wave], xz: Vec2, clock: f32) -> f32 {
    waves
        .iter()
        .map(|w| w.amplitude * (w.k * w.dir.dot(xz) - w.omega * clock + w.phase).sin())
        .sum()
}

/// A pose bent as a figure's sway has it (`figure_sway::Bend`): each turn, in the figure's own
/// space, put through at its bone — its back's shared down its spine, its head's between its
/// neck and its head — so all under the bone turns with it, about it.
pub fn bend_into(skeleton: &Skeleton, bones: &Bones, bend: &Bend, pose: &mut [Trs]) {
    if *bend == Bend::default() {
        return;
    }
    let spine = bones.spine.len().max(1) as f32;
    for &node in &bones.spine {
        turn_at(
            skeleton,
            pose,
            node,
            Quat::IDENTITY.slerp(bend.spine, 1.0 / spine),
        );
    }
    let (neck_share, head_share) = match (bones.neck, bones.head) {
        (Some(_), Some(_)) => (0.4, 0.6),
        _ => (1.0, 1.0),
    };
    if let Some(neck) = bones.neck {
        turn_at(
            skeleton,
            pose,
            neck,
            Quat::IDENTITY.slerp(bend.head, neck_share),
        );
    }
    if let Some(head) = bones.head {
        turn_at(
            skeleton,
            pose,
            head,
            Quat::IDENTITY.slerp(bend.head, head_share),
        );
    }
    let limbs = bones.arms.iter().zip(bend.arms);
    for (bone, by) in limbs.chain(bones.legs.iter().zip(bend.legs)) {
        if let Some(node) = *bone {
            turn_at(skeleton, pose, node, by);
        }
    }
}

/// A woman's skirt hung from her hips as cloth hangs (Unity's `SkirtHang.Hang`): each bone
/// turned so its hem hangs down the world on her feet, down her legs afloat.
fn hang_skirt(
    skeleton: &Skeleton,
    bones: &Bones,
    world: Mat4,
    afloat: bool,
    pose: &mut [Trs],
    globals: &mut Vec<Mat4>,
) {
    let Some((skirt, legs)) = &bones.skirt else {
        return;
    };
    for &(bone, _) in skirt {
        pose[bone] = skeleton.rest[bone];
    }
    globals_into(skeleton, pose, globals);
    let at = |node: usize| world.transform_point3(globals[node].w_axis.truncate());
    let hems: Vec<Vec3> = skirt.iter().map(|&(_, hem)| at(hem)).collect();
    let first = skirt[0].0;
    let posed = drawing::skirt_hang::Posed {
        origin: at(first),
        hems: &hems,
        legs: legs.map(at),
        scale: (world * globals[first]).y_axis.truncate().length(),
    };
    let (_, turn, _) = world.to_scale_rotation_translation();
    let back = turn.inverse();
    for (&(bone, _), by) in skirt.iter().zip(drawing::skirt_hang::hang(&posed, afloat)) {
        turn_at(skeleton, pose, bone, back * by * turn);
    }
}

/// Turns a node of a pose, and all under it, about itself by a turn in the figure's own space.
fn turn_at(skeleton: &Skeleton, pose: &mut [Trs], node: usize, by: Quat) {
    if by == Quat::IDENTITY {
        return;
    }
    let mut over = Quat::IDENTITY;
    let mut at = skeleton.parents[node];
    while let Some(parent) = at {
        over = pose[parent].r * over;
        at = skeleton.parents[parent];
    }
    pose[node].r = (over.inverse() * by * over * pose[node].r).normalize();
}

/// The kit's skins (`FigureLook::skin`'s six: a man's young, grown and old, then a woman's),
/// each its texture set's base colour uploaded once.
struct Skins {
    by_set: HashMap<String, shoal_render::TextureHandle>,
}

impl Skins {
    fn load(r: &mut Renderer, figures: &[Figure]) -> Skins {
        let mut sets: Vec<String> = Vec::new();
        for material in figures.iter().flat_map(|f| &f.materials) {
            for set in &material.look.skins {
                if !sets.contains(set) {
                    sets.push(set.clone());
                }
            }
        }
        let textures = crate::paints::textures_dir();
        let sources: Vec<ImageSource> = sets
            .iter()
            .map(|set| ImageSource::new(skin_map(&textures.join(set)), TexRole::BaseColor))
            .collect();
        let by_set =
            match bake::load_or_bake_images(&sources, &default_cache_dir(), BakeOptions::default())
            {
                Ok(baked) => sets
                    .into_iter()
                    .zip(baked.iter().map(|t| bake::upload_texture(t, r)))
                    .collect(),
                Err(e) => {
                    log::warn!("the figures' skins: {e}; each drawn in its file's own");
                    HashMap::new()
                }
            };
        Skins { by_set }
    }
}

/// A skin set's base colour, whichever picture format it was kept in.
fn skin_map(dir: &std::path::Path) -> std::path::PathBuf {
    ["jpg", "png"]
        .iter()
        .map(|x| dir.join(format!("base_color.{x}")))
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join("base_color.jpg"))
}

/// The skin set a skin slot is drawn in for a look: its own of the slot's sets.
pub fn skin_set<'a>(sets: &'a [String], look: &FigureLook) -> Option<&'a str> {
    if sets.is_empty() {
        return None;
    }
    let at = (look.skin.max(0) as usize).min(sets.len() - 1);
    Some(sets[at].as_str())
}

/// What a material of a figure is made into for a look: its figure and index, its skin set
/// and its tint's bits (its shading is its slot's, so the index's). Seats alike share it, and
/// so are drawn together.
type Dressing = (usize, usize, Option<String>, [u32; 4]);

/// A seat's materials for its figure's parts, in its colours: its skin slot in its own skin, a
/// tinted slot's base colour times the look's tint (gamma, as Unity's, so made linear), lit as
/// its slot's matter is. Each made once for every seat dressed alike.
fn dress(
    r: &mut Renderer,
    look: &FigureLook,
    figures: &[Figure],
    gpu: &[GpuFigure],
    skins: &Skins,
    made: &mut HashMap<Dressing, MaterialHandle>,
) -> Vec<MaterialHandle> {
    let which = look.figure.min(figures.len() - 1);
    let figure = &figures[which];
    figure
        .parts
        .iter()
        .zip(&gpu[which].parts)
        .map(|(part, (_, _, own))| {
            let Some(index) = part.material else {
                return *own;
            };
            let shading =
                figure_shading::shading_of(figure_look::matter_of(&figure.materials[index].name));
            let material = &figure.materials[index].look;
            let skin = skin_set(&material.skins, look)
                .and_then(|set| skins.by_set.get(set).map(|texture| (set, *texture)));
            let tint = material
                .tint_slot
                .as_deref()
                .map(|slot| drawing::maths::linear(look.tint(slot)));
            if skin.is_none() && tint.is_none() && shading == Shading::Standard {
                return *own;
            }
            let key = (
                which,
                index,
                skin.map(|(set, _)| set.to_owned()),
                tint.unwrap_or(glam::Vec4::ONE).to_array().map(f32::to_bits),
            );
            *made.entry(key).or_insert_with(|| {
                let mut desc = r.material_desc(*own).clone();
                if let Some((_, texture)) = skin {
                    desc.base_color_tex = Some(texture);
                }
                if let Some(tint) = tint {
                    desc.base_color *= glam::Vec4::new(tint.x, tint.y, tint.z, 1.0);
                }
                desc.shading = shading;
                r.add_material(&desc)
            })
        })
        .collect()
}

/// A part's corners with a look's face on them: each of its blend shapes moved in at the weight
/// the face takes it (`FigureLook::face`); none for a part the face leaves as it is.
pub fn faced(
    part: &shoal_asset::figure::FigurePart,
    look: &FigureLook,
) -> Option<Vec<shoal_render::SkinnedVertex>> {
    let taken: Vec<_> = part
        .morphs
        .iter()
        .map(|morph| (morph, look.face(&morph.name)))
        .filter(|(_, weight)| *weight > 0.0)
        .collect();
    if taken.is_empty() {
        return None;
    }
    let mut vertices = part.vertices.clone();
    for (morph, weight) in taken {
        for (at, &vertex) in morph.vertices.iter().enumerate() {
            let base = &mut vertices[vertex as usize].base;
            let moved = Vec3::from(morph.positions[at]) * weight;
            base.pos = (Vec3::from(base.pos) + moved).into();
            if let Some(normal) = morph.normals.get(at) {
                base.normal = (Vec3::from(base.normal) + Vec3::from(*normal) * weight).into();
            }
        }
    }
    for vertex in &mut vertices {
        let normal = Vec3::from(vertex.base.normal).normalize_or(Vec3::Y);
        vertex.base.normal = normal.into();
    }
    Some(vertices)
}

/// A seat's faced meshes, each baked once for every seat with that figure and face.
fn faces(
    r: &mut Renderer,
    crowd: &Crowd,
    seat: usize,
    baked: &mut HashMap<(usize, usize, Vec<u32>), SkinnedMeshHandle>,
) -> Vec<Option<SkinnedMeshHandle>> {
    let which = crowd.figure_of(seat);
    let look = crowd.look(seat);
    let figure = &crowd.figures()[which];
    figure
        .parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if part.morphs.is_empty() {
                return None;
            }
            let key: Vec<u32> = part
                .morphs
                .iter()
                .map(|m| look.face(&m.name).to_bits())
                .collect();
            if key.iter().all(|&bits| bits == 0) {
                return None;
            }
            let key = (which, index, key);
            if let Some(handle) = baked.get(&key) {
                return Some(*handle);
            }
            let vertices = faced(part, look)?;
            let handle = r.add_skinned_mesh(&vertices, &part.indices);
            baked.insert(key, handle);
            Some(handle)
        })
        .collect()
}

/// The figure's pose of the clips given, each sampled at its time and weighed in.
pub fn blend(
    figure: &Figure,
    clips: &[drawing::seat_figure::ClipPlay],
    pose: &mut Vec<Trs>,
    blended: &mut Vec<Trs>,
) {
    let rest = &figure.skeleton.rest;
    blended.clear();
    blended.extend_from_slice(rest);
    let mut weighed = 0.0;
    for play in clips {
        if play.weight <= 0.0 {
            continue;
        }
        let Some(clip) = figure.clip(play.clip.name()) else {
            continue;
        };
        pose.clear();
        pose.extend_from_slice(rest);
        clip.sample(play.time, true, pose);
        weighed += play.weight;
        let share = play.weight / weighed;
        for (into, from) in blended.iter_mut().zip(pose.iter()) {
            *into = into.lerp(from, share);
        }
    }
}

/// Each node's place in the figure from a pose of every node, parents first.
pub fn globals_into(skeleton: &Skeleton, pose: &[Trs], globals: &mut Vec<Mat4>) {
    globals.clear();
    for (node, trs) in pose.iter().enumerate() {
        let local = trs.matrix();
        let global = match skeleton.parents[node] {
            Some(parent) => globals[parent] * local,
            None => local,
        };
        globals.push(global);
    }
}

/// The joints' palette of a pose (`Skeleton::palette`, its scratch kept between calls).
pub fn palette_into(
    skeleton: &Skeleton,
    pose: &[Trs],
    globals: &mut Vec<Mat4>,
    out: &mut Vec<Mat4>,
) {
    globals_into(skeleton, pose, globals);
    out.clear();
    out.extend(
        skeleton
            .joint_nodes
            .iter()
            .zip(&skeleton.inverse_bind)
            .map(|(&node, bind)| globals[node] * *bind),
    );
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use shoal_asset::figure::{Channel, Clip, FigurePart, Track};
    use shoal_render::{SkinnedVertex, Vertex};
    use sim::player_state::PlayerState;

    /// A figure of a root, hips and a head, the clips of every move nodding its head, and a
    /// body (with its thinned body) and a cap.
    pub fn small_figure() -> Figure {
        let rest = vec![
            Trs::default(),
            Trs {
                t: Vec3::new(0.0, 0.9, 0.0),
                ..Trs::default()
            },
            Trs {
                t: Vec3::new(0.0, 0.7, 0.0),
                ..Trs::default()
            },
        ];
        let clips = FigureMove::ALL
            .iter()
            .map(|m| Clip {
                name: m.name().to_owned(),
                duration: 1.0,
                tracks: vec![Track {
                    node: 2,
                    channel: Channel::Rotation,
                    times: vec![0.0, 1.0],
                    values: vec![Quat::IDENTITY.into(), Quat::from_rotation_x(0.5).into()],
                    step: false,
                }],
            })
            .collect();
        let part = |name: &str, faces: usize| FigurePart {
            name: name.to_owned(),
            vertices: vec![
                SkinnedVertex {
                    base: Vertex {
                        pos: [0.0, 0.0, 0.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [0.0, 0.0],
                        uv1: [0, 0],
                    },
                    joints: [0; 4],
                    weights: [1.0, 0.0, 0.0, 0.0],
                };
                3
            ],
            indices: (0..faces * 3).map(|i| (i % 3) as u32).collect(),
            material: None,
            morphs: Vec::new(),
        };
        Figure {
            skeleton: Skeleton {
                names: vec!["Root".into(), "pelvis".into(), "head".into()],
                parents: vec![None, Some(0), Some(1)],
                rest,
                joint_nodes: vec![0, 1, 2],
                inverse_bind: vec![Mat4::IDENTITY; 3],
            },
            clips,
            parts: vec![
                part("Body", 100),
                part("Body_LOD1", 30),
                part("Cap", 10),
                part("Bowler", 10),
            ],
            materials: Vec::new(),
            images: Vec::new(),
        }
    }

    fn rules() -> BrawlRules {
        BrawlRules::default()
    }

    /// Seats in a row ahead of the eye (down -Z), the first `behind` of them behind it.
    fn row(seats: usize, behind: usize) -> Vec<Stand> {
        let entry = Arc::new(PlayerState::new(0).to_dict());
        (0..seats)
            .map(|seat| {
                let z = if seat < behind {
                    10.0 + seat as f32 * 3.0
                } else {
                    -(2.0 + (seat - behind) as f32 * 3.0)
                };
                Stand {
                    seat,
                    piece: Mat4::IDENTITY,
                    feet: Vec3::new(0.0, 0.0, z),
                    stands: Quat::IDENTITY,
                    entry: Arc::clone(&entry),
                    sea: 0.6,
                    inside: false,
                    up: Vec3::Y,
                    held: false,
                }
            })
            .collect()
    }

    fn eye() -> Eye {
        Eye::new(
            Vec3::new(0.0, 1.6, 0.0),
            Vec3::NEG_Z,
            70f32.to_radians(),
            16.0 / 9.0,
        )
    }

    /// A figure whose head, as last posed, leans through the trawler's wheelhouse wall (its
    /// after wall at x -8) is stood back from it at once, its holder with it; let go (in the
    /// air), it comes forward again at BACK_EASE; and nothing moves it without her surfaces.
    #[test]
    fn a_figure_whose_head_would_pass_a_wall_stands_back_from_it() {
        let args = sim::match_args::MatchArgs::parse(&[
            "--ship=trawler".to_owned(),
            "--seed=1".to_owned(),
            "--seats=8".to_owned(),
            format!("--data={}", bots::data_root()),
        ]);
        let config = sim::match_args::RunMatch::chosen_config(&args, &mut Vec::new())
            .expect("a match on the trawler");
        let sim = sim::match_sim::MatchSim::create(&config);
        let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
        let walls = Walls {
            surfaces: &surfaces,
            pose: &pose,
        };
        let mut crowd = Crowd::new(vec![small_figure()], 1, rules());
        let mut stands = row(1, 0);
        stands[0].feet = Vec3::new(-7.5, 2.3, 0.0);
        stands[0].held = true;
        // A lunge at the wall: its head 0.9 m aft of its feet.
        let lunging = Marks {
            neck: Vec3::new(-0.7, 1.3, 0.0),
            head: Vec3::new(-0.9, 1.3, 0.0),
            head_turn: Quat::IDENTITY,
            hands: [Vec3::ZERO; 2],
            shoulders: [Vec3::ZERO; 2],
            chest: Vec3::ZERO,
            hips: Vec3::ZERO,
        };
        crowd.marks[0] = Some(lunging);
        let figure = Mat4::from_translation(stands[0].feet);
        let back = crowd.back(&stands[0], figure, Some(&walls), 1.0 / 60.0);
        assert!(back.x > 0.4 && back.y == 0.0 && back.z == 0.0, "{back}");
        assert!(-7.5 - 0.9 + back.x > -8.0 + 0.1, "its crown off the wall");

        // Stood so, with its holder: the frame it is placed in.
        crowd.pose_on(&stands, &[], None, 1.0 / 60.0, None, Some(&walls));
        let stood = stands[0].feet + crowd.backed[0];
        assert!(crowd.backed[0].x > 0.4, "{}", crowd.backed[0]);
        let placed = crowd.placed()[0].transform.w_axis.truncate();
        assert!(placed.distance(stood) < 1e-4, "{placed}");
        let holder = crowd.holders[0].w_axis.truncate();
        assert!(holder.distance(stood) < 1e-4, "{holder}");

        // Let go: forward again, BACK_EASE a second, to where it stands.
        crowd.marks[0] = Some(lunging);
        crowd.backed[0] = back;
        stands[0].held = false;
        let eased = crowd.back(&stands[0], figure, Some(&walls), 0.1);
        assert!((back.x - eased.x - BACK_EASE * 0.1).abs() < 1e-5, "{eased}");
        for _ in 0..10 {
            crowd.back(&stands[0], figure, Some(&walls), 0.1);
        }
        assert_eq!(crowd.backed[0], Vec3::ZERO);

        // Her surfaces not made yet: left where it stands.
        stands[0].held = true;
        assert_eq!(crowd.back(&stands[0], figure, None, 0.1), Vec3::ZERO);
    }

    #[test]
    fn a_lying_card_is_turned_for_its_pictures_top_to_run_the_way_asked() {
        // As sprites.wgsl lays a lying card: its corner (0, 1/2), the top of its picture,
        // turned by the rotation into the plane's t and b.
        let laid = |normal: Vec3, rotation: f32| {
            let mut t = normal.cross(Vec3::Z);
            if t.length_squared() < 1e-6 {
                t = normal.cross(Vec3::X);
            }
            let t = t.normalize();
            let b = normal.cross(t);
            let (sin, cos) = rotation.sin_cos();
            t * -sin + b * cos
        };
        let tilted = Vec3::new(0.1, 1.0, -0.2).normalize();
        for normal in [Vec3::Y, tilted] {
            for degrees in (0..360).step_by(30) {
                let way = Quat::from_axis_angle(normal, (degrees as f32).to_radians())
                    * normal.cross(Vec3::X).normalize();
                let top = laid(normal, lying_turn(normal, way));
                assert!(
                    top.distance(way) < 1e-4,
                    "{normal} {degrees}°: {top} for {way}"
                );
            }
        }
    }

    #[test]
    fn a_seat_holding_bonuses_wears_a_band_of_each_kind_round_its_chest() {
        let mut crowd = Crowd::new(vec![small_figure()], 1, rules());
        let mut state = PlayerState::new(0);
        state.bonuses = vec![0, 2, 2];
        let mut stands = row(1, 0);
        stands[0].feet = Vec3::new(0.5, 0.0, -4.0);
        stands[0].entry = Arc::new(state.to_dict());
        crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
        let bands: Vec<(Mat4, i32)> = crowd.bands(0).collect();
        assert_eq!(
            bands.iter().map(|(_, kind)| *kind).collect::<Vec<_>>(),
            [0, 2],
            "a band a kind"
        );
        let height = |band: &Mat4| band.w_axis.y;
        assert!(
            height(&bands[0].0) > height(&bands[1].0),
            "the next one under the last"
        );
        for (band, _) in &bands {
            let at = band.w_axis.truncate();
            assert!(
                at.distance(Vec3::new(0.5, at.y, -4.0)) < 0.4 && (0.6..1.8).contains(&at.y),
                "round its chest: {at}"
            );
            assert!(
                band.transform_vector3(Vec3::Y).normalize().y > 0.9,
                "level round a body standing"
            );
        }
    }

    #[test]
    fn a_charge_held_streams_sparks_round_its_figure_in_the_world() {
        let mut crowd = Crowd::new(vec![small_figure()], 1, rules());
        let mut state = PlayerState::new(0);
        state.action = PlayerAction::Charge;
        state.charge = 60;
        let mut stands = row(1, 0);
        // Standing 4 m before the eye, turned a quarter to port: the sparks go where it stands.
        stands[0].feet = Vec3::new(0.5, 0.0, -4.0);
        stands[0].stands = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        stands[0].entry = Arc::new(state.to_dict());
        let mut sparks = Vec::new();
        for _ in 0..30 {
            crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
            sparks.clear();
            crowd.charge_grains(&mut sparks);
        }
        assert!(!sparks.is_empty(), "a charge held sparks");
        for spark in &sparks {
            assert_eq!(spark.look, SpriteLook::Spark);
            assert!(
                spark.at.distance(Vec3::new(0.5, 1.0, -4.0)) < 2.5,
                "round its figure: {:?}",
                spark.at
            );
            assert!(spark.colour.truncate().max_element() > 0.0);
        }
        crowd.pose(&[], &[], Some(&eye()), 1.0 / 60.0);
        sparks.clear();
        crowd.charge_grains(&mut sparks);
        assert!(sparks.is_empty(), "none off a figure not drawn");
    }

    #[test]
    fn the_crowd_is_whole_near_thinned_further_and_unposed_behind_the_eye() {
        let mut crowd = Crowd::new(vec![small_figure()], 16, rules());
        let stands = row(16, 4);
        crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
        let placed = crowd.placed();
        assert!(
            placed.iter().all(|p| p.seat >= 4),
            "behind the eye: not drawn"
        );
        assert_eq!(
            crowd.posed(),
            placed.len(),
            "the first frame poses each drawn"
        );
        assert_eq!(placed[0].detail, Detail::Near);
        assert!(placed.iter().any(|p| p.detail == Detail::Far));
        // Seat 0 is a hand in a flat cap: the cap has no thinned mesh, so is drawn as it is.
        assert_eq!(
            crowd.parts(0, Detail::Near),
            &[0, 2],
            "the body and its cap"
        );
        assert_eq!(
            crowd.parts(0, Detail::Far),
            &[1, 2],
            "thinned body, its cap"
        );
        assert_eq!(crowd.parts(4, Detail::Near), &[0], "no cap, no bowler");
        assert_eq!(crowd.palette().len(), placed.len() * 3);

        // The next frames pose the near every frame and the thinned in turns.
        crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
        let near = crowd
            .placed()
            .iter()
            .filter(|p| p.detail == Detail::Near)
            .count();
        assert!(crowd.posed() < crowd.placed().len() && crowd.posed() >= near);

        // Without an eye, every seat is whole and posed every frame.
        crowd.pose(&stands, &[], None, 1.0 / 60.0);
        assert_eq!(crowd.placed().len(), 16);
        assert_eq!(crowd.posed(), 16);
    }

    #[test]
    fn a_bend_turns_its_bone_in_the_figures_own_space_about_itself() {
        let mut figure = small_figure();
        figure.skeleton.rest[1].r = Quat::from_rotation_x(0.7);
        let bones = Bones::of(&figure.skeleton);
        let mut pose = figure.skeleton.rest.clone();
        let mut before = Vec::new();
        globals_into(&figure.skeleton, &pose, &mut before);
        let bend = Bend {
            head: Quat::from_rotation_y(0.5),
            ..Bend::default()
        };
        bend_into(&figure.skeleton, &bones, &bend, &mut pose);
        let mut after = Vec::new();
        globals_into(&figure.skeleton, &pose, &mut after);
        let turned = |m: &Mat4| m.to_scale_rotation_translation().1;
        let wanted = Quat::from_rotation_y(0.5) * turned(&before[2]);
        assert!(turned(&after[2]).angle_between(wanted) < 1e-4);
        assert!(
            (after[2].w_axis - before[2].w_axis).length() < 1e-5,
            "about itself"
        );
        assert_eq!(after[1], before[1], "its parent left be");

        // None bends nothing.
        let mut still = figure.skeleton.rest.clone();
        bend_into(&figure.skeleton, &bones, &Bend::default(), &mut still);
        assert_eq!(still, figure.skeleton.rest);
    }

    #[test]
    fn a_swimmer_rides_the_swell_the_sea_is_drawn_with() {
        let ocean = shoal_render::OceanSettings::default();
        let waves = ocean.waves();
        for (x, z, t) in [(0.0, 0.0, 0.0), (12.5, -40.0, 3.25), (-300.0, 81.0, 97.0)] {
            let xz = Vec2::new(x, z);
            let drawn = ocean.height_at(xz, t) - ocean.sea_level;
            assert!((swell(&waves, xz, t) - drawn).abs() < 1e-4);
        }
    }

    #[test]
    fn the_figures_near_the_eye_breathe_from_their_mouths() {
        let mut crowd = Crowd::new(vec![small_figure()], 16, rules());
        // No hands, no neck: each stroke where a figure without them takes it.
        assert_eq!(crowd.beats[0], [[0.0, 0.5]; 2]);
        let stands = row(16, 0);
        crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
        let bodies = crowd.bodies();
        let range = people_fx::WATER_RANGE.max(people_fx::BREATH_RANGE);
        let near = crowd
            .placed()
            .iter()
            .filter(|p| eye().position.distance(p.transform.w_axis.truncate()) <= range)
            .count();
        assert!(
            near > 0 && bodies.len() == near,
            "{} of {near}",
            bodies.len()
        );
        for body in bodies {
            assert!(body.distance <= range);
            // Its head stands 1.6 over its feet; it faces her bow, +X.
            assert!((1.3..1.8).contains(&body.mouth.y), "{:?}", body.mouth);
            assert!(body.mouth.x > 0.05 && body.breathes.x > 0.5, "{body:?}");
            assert!(!body.afloat());
        }

        // Their breath, stepped a while, is drawn where they stand.
        let mut fx = PeopleFx::new(1);
        for _ in 0..600 {
            crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
            fx.step(crowd.bodies(), None, 1.0 / 60.0, 1.0 / 60.0);
        }
        let mut sprites = Vec::new();
        fx.sprites(&mut sprites);
        assert!(!sprites.is_empty());
        assert!(sprites.iter().all(|s| s.at.z < 0.0 && s.at.y > 1.0));
    }

    #[test]
    fn a_seat_not_stood_is_not_drawn() {
        let mut crowd = Crowd::new(vec![small_figure()], 4, rules());
        let mut stands = row(4, 0);
        stands.remove(2);
        crowd.pose(&stands, &[], Some(&eye()), 0.016);
        assert!(crowd.placed().iter().all(|p| p.seat != 2));
        assert_eq!(crowd.placed().len(), 3);
    }

    #[test]
    fn the_crowd_poses_the_same_every_time() {
        let run = |pool: Option<&JobPool>| {
            let mut crowd = Crowd::new(vec![small_figure()], 24, rules());
            let stands = row(24, 6);
            let mut seen = Vec::new();
            for frame in 0..10 {
                let seconds = 0.013 + frame as f32 * 0.001;
                crowd.pose_on(&stands, &[], Some(&eye()), seconds, pool, None);
                seen.push((
                    crowd.placed().to_vec(),
                    crowd.palette().to_vec(),
                    crowd.bodies().to_vec(),
                    crowd.posed(),
                ));
            }
            seen
        };
        let serial = run(None);
        assert_eq!(serial, run(None));
        // Posed side by side on a pool (ADR 0044), the same.
        assert_eq!(serial, run(Some(&JobPool::new(5))));
    }

    #[test]
    fn a_face_moves_its_body_by_its_shapes() {
        let mut part = small_figure().parts.remove(0);
        let look = FigureLook::new(0);
        let taken = figure_look::FACES
            .iter()
            .flat_map(|g| g.iter())
            .find(|shape| look.face(shape) > 0.0)
            .expect("seat 0 takes a face");
        part.morphs.push(shoal_asset::figure::MorphTarget {
            name: (*taken).to_owned(),
            default_weight: 0.0,
            vertices: vec![1],
            positions: vec![[0.0, 0.1, 0.0]],
            normals: Vec::new(),
        });
        let faced = faced(&part, &look).unwrap();
        assert_eq!(faced[0].base.pos, [0.0, 0.0, 0.0]);
        let moved = 0.1 * figure_look::FACE_WEIGHT;
        assert!((faced[1].base.pos[1] - moved).abs() < 1e-6);
        part.morphs[0].name = "NoSuchShape".into();
        assert!(super::faced(&part, &look).is_none());
    }

    #[test]
    fn each_seat_is_in_its_own_skin() {
        let sets: Vec<String> = ["young", "middle", "old", "w_young", "w_middle", "w_old"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        for seat in 0..16 {
            let look = FigureLook::new(seat);
            let set = skin_set(&sets, &look).unwrap();
            assert_eq!(set.starts_with("w_"), look.is_woman, "seat {seat}");
        }
        assert!(skin_set(&[], &FigureLook::new(0)).is_none());
    }

    /// The process's figures are readied once, each on a thread of its own, as they are one
    /// after another: every part's corners and triangles, to the byte.
    #[test]
    fn the_figures_are_readied_once_as_they_are_in_turn() {
        let readied = readied_figures();
        assert!(Arc::ptr_eq(&readied, &readied_figures()), "once");
        let in_turn = figure_library().figures.into_iter().map(|baked| {
            let mut figure = baked.figure;
            crate::straps::lay_braces(&mut figure);
            figure_shading::ready(&mut figure);
            figure
        });
        let mut figures = 0;
        for (beside, in_turn) in readied.iter().zip(in_turn) {
            assert_eq!(beside.parts.len(), in_turn.parts.len());
            for (a, b) in beside.parts.iter().zip(&in_turn.parts) {
                let corners: (&[u8], &[u8]) = (
                    bytemuck::cast_slice(&a.vertices),
                    bytemuck::cast_slice(&b.vertices),
                );
                assert!(a.name == b.name && a.indices == b.indices, "{}", a.name);
                assert!(corners.0 == corners.1, "{}'s corners", a.name);
            }
            figures += 1;
        }
        assert_eq!(figures, readied.len());
        assert_eq!(figures, figure_look::FIGURES.len());
    }

    /// The figures' posing on 128 seats, measured: run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn crowd_posing_bench() {
        let (library, _) = load_or_bake_figures(
            &figure_paths(),
            &default_cache_dir(),
            BakeOptions::default(),
        )
        .unwrap();
        let figures: Vec<Figure> = library
            .figures
            .into_iter()
            .map(|f| {
                let mut figure = f.figure;
                crate::straps::lay_braces(&mut figure);
                figure
            })
            .collect();
        let seats = 128;
        // A crowd on a deck 60 m by 24 m, a seat every 1.25 m or so, the eye at one end.
        let mut stands = Vec::new();
        for seat in 0..seats {
            let mut state = PlayerState::new(seat as i32);
            state.vel = sim::Vec3::new(if seat % 3 == 0 { 4.0 } else { 1.2 }, 0.0, 0.0);
            stands.push(Stand {
                seat,
                piece: Mat4::IDENTITY,
                feet: Vec3::new(
                    -30.0 + (seat % 16) as f32 * 4.0,
                    0.0,
                    -12.0 + (seat / 16) as f32 * 3.0,
                ),
                stands: Quat::from_rotation_y(seat as f32),
                entry: Arc::new(state.to_dict()),
                sea: 0.6,
                inside: false,
                up: Vec3::Y,
                held: false,
            });
        }
        let frames = 240;
        let pool = JobPool::new(std::thread::available_parallelism().map_or(4, |n| n.get()));
        let run = |eye: Option<Eye>, old: bool, pool: Option<&JobPool>| {
            let mut crowd = Crowd::new(figures.clone(), seats, rules());
            let mut joints = Vec::new();
            let mut palette = Vec::new();
            let (mut pose, mut blended) = (Vec::new(), Vec::new());
            let started = std::time::Instant::now();
            let (mut posed, mut triangles, mut drawn) = (0, 0, 0);
            for _ in 0..frames {
                if old {
                    // The posing as it was: every seat whole, a palette allocated each figure.
                    palette.clear();
                    for stand in &stands {
                        let frame = crowd.seats.show(
                            stand.seat,
                            Footing {
                                feet: stand.feet,
                                stands: stand.stands,
                                crawling: false,
                                sea: stand.sea,
                            },
                            &stand.entry,
                            &Around::default(),
                            1.0 / 60.0,
                        );
                        let figure = &crowd.figures[crowd.figure_of(stand.seat)];
                        blend(figure, &frame.clips, &mut pose, &mut blended);
                        figure.skeleton.palette(&blended, &mut joints);
                        palette.extend_from_slice(&joints);
                    }
                    posed += seats;
                    drawn += seats;
                    triangles += stands
                        .iter()
                        .map(|s| {
                            let figure = &crowd.figures[crowd.figure_of(s.seat)];
                            crowd.near[s.seat]
                                .iter()
                                .map(|&p| figure.parts[p].indices.len() / 3)
                                .sum::<usize>()
                        })
                        .sum::<usize>();
                } else {
                    crowd.pose_on(&stands, &[], eye.as_ref(), 1.0 / 60.0, pool, None);
                    posed += crowd.posed();
                    drawn += crowd.placed().len();
                    triangles += crowd.triangles();
                }
            }
            let per = started.elapsed().as_secs_f64() * 1e3 / frames as f64;
            (per, posed / frames, drawn / frames, triangles / frames)
        };
        let report = |name: &str, (ms, posed, drawn, triangles): (f64, usize, usize, usize)| {
            println!(
                "{name:<34} {ms:6.3} ms/frame, {posed:3} posed, {drawn:3} drawn, {:.2}M triangles",
                triangles as f64 / 1e6
            );
        };
        let along = Eye::new(
            Vec3::new(-34.0, 1.6, 0.0),
            Vec3::X,
            70f32.to_radians(),
            16.0 / 9.0,
        );
        let amid = Eye::new(
            Vec3::new(0.0, 1.6, 0.0),
            Vec3::X,
            70f32.to_radians(),
            16.0 / 9.0,
        );
        let crowd = Crowd::new(figures.clone(), 1, rules());
        for (figure, beats) in crowd.figures.iter().zip(&crowd.beats) {
            let bones = Bones::of(&figure.skeleton);
            println!(
                "strokes: swim {:?}, tread {:?} (hands {:?}, neck {:?}, head {:?})",
                beats[0], beats[1], bones.hands, bones.neck, bones.head
            );
        }
        report("before: every seat whole", run(None, true, None));
        report("all whole, palette kept", run(None, false, None));
        report("LOD, eye at the crowd's end", run(Some(along), false, None));
        report("LOD, eye amid the crowd", run(Some(amid), false, None));
        report("all whole, on a pool", run(None, false, Some(&pool)));
        report(
            "LOD, crowd's end, on a pool",
            run(Some(along), false, Some(&pool)),
        );
        report("LOD, amid, on a pool", run(Some(amid), false, Some(&pool)));
    }

    #[test]
    fn a_body_the_eye_stands_inside_is_not_stood() {
        use crate::match_loop::{MatchLoop, Wish};
        use sim::match_args::{MatchArgs, RunMatch};
        let args = MatchArgs::parse(&[
            "--ship=trawler".to_owned(),
            "--seed=1701".to_owned(),
            "--seats=4".to_owned(),
            format!("--data={}", bots::data_root()),
        ]);
        let mut problems = Vec::new();
        let config = RunMatch::chosen_config(&args, &mut problems).expect("a match");
        let runner = bots::bots_only(&config, None);
        let game = MatchLoop::of(
            runner,
            0,
            Arc::new(std::sync::Mutex::new(Wish::default())),
            None,
        );
        let (then, now) = (&game.then, &game.now);
        let stood = |eye: Option<Vec3>| -> Vec<usize> {
            let (stands, _) = stands(
                Between {
                    then,
                    now,
                    alpha: 1.0,
                },
                &config.rules,
                4,
                Some(0),
                None,
                eye,
            );
            stands.iter().map(|stand| stand.seat).collect()
        };
        assert_eq!(stood(None), vec![1, 2, 3], "all but the seat looked out of");
        let (at, turn) = view::place(then, now, now.seats[2].piece, 1.0);
        let (feet, _) = view::seat_between(then, now, 2, 1.0);
        let chest = view::matrix(at, turn).transform_point3(feet.as_vec3()) + Vec3::Y * 1.2;
        assert_eq!(
            stood(Some(chest)),
            vec![1, 3],
            "an eye in seat 2's chest stands it not, whoever's eyes the view is in"
        );
        assert_eq!(stood(Some(chest + Vec3::Y * 40.0)), vec![1, 2, 3]);
    }

    #[test]
    fn a_womans_skirt_hangs_down_the_world_as_she_leans() {
        let (library, _) = load_or_bake_figures(
            &figure_paths(),
            &default_cache_dir(),
            BakeOptions::default(),
        )
        .unwrap();
        let mut skirted = 0;
        for figure in library.figures.iter().map(|f| &f.figure) {
            let skeleton = &figure.skeleton;
            let bones = Bones::of(skeleton);
            let Some((skirt, _)) = &bones.skirt else {
                continue;
            };
            skirted += 1;
            // Leaning 30° to her side, as on a heeled deck.
            let world = Mat4::from_rotation_z(30f32.to_radians());
            let (mut pose, mut globals) = (skeleton.rest.clone(), Vec::new());
            let hangs = |globals: &[Mat4]| -> f32 {
                let at = |node: usize| world.transform_point3(globals[node].w_axis.truncate());
                let origin = at(skirt[0].0);
                let mean: Vec3 = skirt.iter().map(|&(_, hem)| at(hem) - origin).sum();
                mean.normalize().dot(Vec3::NEG_Y)
            };
            globals_into(skeleton, &pose, &mut globals);
            let leaning = hangs(&globals);
            hang_skirt(skeleton, &bones, world, false, &mut pose, &mut globals);
            globals_into(skeleton, &pose, &mut globals);
            let hung = hangs(&globals);
            // Down the world, drawn after her legs (which lean with her) by at most MOVE.
            assert!(
                hung > leaning + 0.03,
                "her skirt hangs down the world: {leaning:.3} leaning, {hung:.3} hung"
            );
            let scale = (world * globals[skirt[0].0]).y_axis.truncate().length();
            assert!((0.5..2.0).contains(&scale), "her skirt's scale {scale}");
        }
        assert_eq!(skirted, 3, "the three women's builds wear skirts");
    }
}
