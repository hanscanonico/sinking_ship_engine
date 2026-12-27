//! The seats as people (C5's SeatFigures). Braces ADR 0032, shading ADR 0039, wakes ADR 0030.

use crate::arms::Arms;
use crate::extras::{self, Acted, Extras};
use crate::figure_shading;
use crate::grasp::{self, Reach, Toward};
use crate::match_loop::{Between, Seen};
use crate::sashes::Trunk;
use crate::sinking::water_look::crown_look;
use crate::sinking::SinkingView;
use crate::skirt_cloth::{self, SkirtCloth};
use crate::view;
use drawing::brawl_marks::{Braced, BrawlMarks};
use drawing::cover::Indoors;
use drawing::crown;
use drawing::figure_detail::{self, Detail, Eye};
use drawing::figure_look::{self, FigureLook};
use drawing::figure_move::FigureMove;
use drawing::figure_sway::{self, Around, Bend};
use drawing::first_person_arms::{HeldRing, Wall};
use drawing::foot_hold::FootHolds;
use drawing::grand_stair::Grand;
use drawing::people_fx::{self, Body, Own, PeopleFx, State};
use drawing::seat_figure::FigureClips;
use drawing::seat_figures::{Footing, PosedParts, SeatFigures};
use drawing::seat_place;
use drawing::sprites::{Sprite, SpriteLook};
use drawing::underfoot::Underfoot;
use drawing::wet_bodies::{Damp, Walker, WetBodies};
use glam::{Mat4, Quat, Vec2, Vec3};
use shoal_asset::bake::{
    self, default_cache_dir, load_or_bake_figures, BakeOptions, FigureLibrary, ImageSource, TexRole,
};
use shoal_asset::figure::{Figure, GpuFigure, Skeleton, Trs};
use shoal_jobs::JobPool;
use shoal_render::{
    BodyShape, Camera, Limb, MaterialHandle, Renderer, RippleStir, Shading, SkinnedItem,
    SkinnedMeshHandle, Wet, LAYER_INSIDE, LAYER_MIRRORED_ONLY, LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use shoal_render::{DrawItem, MeshData, MeshHandle, WaterRing, Wave, WATER_RINGS};
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::her_side::HerSide;
use sim::match_config::MatchConfig;
use sim::match_state::MatchState;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::prop_state::PropBody;
use sim::shape_stock::ShapeStock;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::{Contact, ObstacleBody, Surfaces};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Metres over the feet, for a figure whose file has no neck.
const COLLAR: f32 = 1.45;

/// Seconds: a stall is not a leap.
const LONGEST_STEP: f32 = 0.25;

/// Metres over its feet a seat's head is looked at by the others.
const HEAD: f32 = 1.6;

/// Metres over the head's joint, along the head.
const CROWN: f32 = 0.2;

/// Metres a second a figure stood back from a wall comes forward once nothing holds it.
const BACK_EASE: f32 = 2.0;

/// Metres of a crown over its hips a held back is taken to have, however low it is bent.
const LEAST_BACK: f32 = 0.3;

const BEAT_SAMPLES: usize = 48;

/// Metres, for a figure whose file has no hands.
const SHOULDERS: f32 = 0.35;

/// In the figure's own space as last posed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Marks {
    neck: Vec3,
    head: Vec3,
    head_turn: Quat,
    hands: [Vec3; 2],
    shoulders: [Vec3; 2],
    chest: Vec3,
    hips: Vec3,
    feet: [Vec3; 2],
}

/// Metres round about a body's bones, as it shades her lamps.
const HEAD_ROUND: f32 = 0.115;
const TRUNK_ROUND: f32 = 0.16;
const ARM_ROUND: f32 = 0.045;
const LEG_ROUND: f32 = 0.085;
const SKIRT_ROUND: f32 = 0.15;
/// From an ankle down to the sole, less the edge's blur, metres.
const SOLE: f32 = 0.05;

impl Marks {
    fn crown(&self) -> Vec3 {
        self.head + self.head_turn * (Vec3::Y * CROWN)
    }

    /// What it shades her lamps with, `to` the world.
    fn shape(&self, to: Mat4, skirted: bool) -> BodyShape {
        let limb = |from: Vec3, end: Vec3, radius: f32| Limb {
            from: to.transform_point3(from),
            to: to.transform_point3(end),
            radius,
        };
        let crown = self.head + self.head_turn * (Vec3::Y * (CROWN * 0.6));
        let leg = if skirted { SKIRT_ROUND } else { LEG_ROUND };
        // Its round end no lower than her sole: through a deck it would shade the ceiling below.
        let end = |foot: Vec3| foot + (self.hips - foot).normalize_or_zero() * (leg - SOLE);
        BodyShape {
            limbs: [
                limb(self.head, crown, HEAD_ROUND),
                limb(self.neck, self.hips, TRUNK_ROUND),
                limb(self.shoulders[0], self.hands[0], ARM_ROUND),
                limb(self.shoulders[1], self.hands[1], ARM_ROUND),
                limb(self.hips, end(self.feet[0]), leg),
                limb(self.hips, end(self.feet[1]), leg),
            ],
        }
    }
}

/// Any mark the figure lacks is guessed from its neck.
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
    let feet = [0, 1].map(|foot| at(bones.feet[foot]).unwrap_or(hips * Vec3::new(1.0, 0.0, 1.0)));
    Marks {
        neck,
        head,
        head_turn,
        hands,
        shoulders,
        chest,
        hips,
        feet,
    }
}

/// Shares of the Swim and Tread clips (`people_fx::beat`); left at 0, right at 0.5 if unknown.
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

fn figure_library() -> FigureLibrary {
    let read = load_or_bake_figures(
        &figure_paths(),
        &default_cache_dir(),
        BakeOptions::default(),
    );
    read.unwrap_or_else(|e| crate::crash::fatal(&format!("the people's figures: {e:?}")))
        .0
}

static FIGURES: Mutex<Option<Arc<Vec<Figure>>>> = Mutex::new(None);
/// Whether a film may yet play: what only its people wear is kept that long.
static FILM_AHEAD: AtomicBool = AtomicBool::new(true);

/// Once for the process, every match's people made of them; textures not kept.
pub fn readied_figures() -> Arc<Vec<Figure>> {
    let mut held = FIGURES.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(held.get_or_insert_with(|| {
        let made = std::time::Instant::now();
        let mut figures: Vec<Figure> = figure_library()
            .figures
            .into_iter()
            .map(|baked| baked.figure)
            .collect();
        let read = made.elapsed();
        if !FILM_AHEAD.load(Ordering::Relaxed) {
            shed(&mut figures);
        }
        std::thread::scope(|scope| {
            for figure in &mut figures {
                scope.spawn(|| {
                    ready_figure(figure);
                });
            }
        });
        log::info!(
            "the people's {} figures read in {read:?}, and readied in {:?}",
            figures.len(),
            made.elapsed() - read
        );
        Arc::new(figures)
    }))
}

/// `readied_figures` from now on, for matches alone.
fn shed_figures() -> Arc<Vec<Figure>> {
    FILM_AHEAD.store(false, Ordering::Relaxed);
    let mut figures = readied_figures();
    let mut held = FIGURES.lock().unwrap_or_else(PoisonError::into_inner);
    // Let go first, or they are copied whole to be emptied.
    *held = None;
    let own: &mut Vec<Figure> = Arc::make_mut(&mut figures);
    shed(own);
    *held = Some(Arc::clone(&figures));
    figures
}

/// Emptied, not taken out: the parts on the GPU are told by their place.
fn shed(figures: &mut [Figure]) {
    let parts = figures.iter_mut().flat_map(|figure| &mut figure.parts);
    for part in parts.filter(|part| figure_look::filmed_only(&part.name)) {
        part.vertices = Vec::new();
        part.indices = Vec::new();
        part.morphs = Vec::new();
    }
}

fn ready_figure(figure: &mut Figure) {
    dress_figure(figure);
    crate::figure_bind::settle(figure);
}

fn dress_figure(figure: &mut Figure) {
    crate::worn_over::fit(figure);
    crate::straps::lay_braces(figure);
    figure_shading::ready(figure);
    crate::trimmings::lay(figure);
}

#[cfg(test)]
pub fn readied_unbound() -> Vec<Figure> {
    let baked = figure_library().figures.into_iter();
    baked
        .map(|baked| {
            let mut figure = baked.figure;
            dress_figure(&mut figure);
            figure
        })
        .collect()
}

/// Begun ahead of the first match's `People::new`, which waits for what is left.
pub fn ready_figures_ahead(film: bool) {
    FILM_AHEAD.store(film, Ordering::Relaxed);
    let spawned = std::thread::Builder::new()
        .name("the people's figures".into())
        .spawn(|| drop(readied_figures()));
    if let Err(why) = spawned {
        log::warn!("the people's figures are left to the first match: {why}");
    }
}

/// In `figure_look::FIGURES`'s order.
pub fn figure_paths() -> Vec<std::path::PathBuf> {
    let root = crate::asset_path("figures");
    figure_look::FIGURES
        .iter()
        .map(|name| root.join(format!("{name}.glb")))
        .collect()
}

/// The eye's own body's bit: none in the frame, whole in her mirrors.
fn mirrored_only(own: bool) -> u32 {
    if own {
        LAYER_MIRRORED_ONLY
    } else {
        0
    }
}

pub fn layers(inside: bool) -> u32 {
    if inside {
        LAYER_INSIDE | LAYER_NO_SEA
    } else {
        LAYER_OPEN_AIR
    }
}

#[derive(Clone, Debug)]
pub struct Stand {
    pub seat: usize,
    pub piece: Mat4,
    /// In the piece's space (`seat_place::stands`).
    pub feet: Vec3,
    pub stands: Quat,
    pub entry: Arc<Snapshot>,
    /// Over a swimmer's feet (`seat_place::sea_over`), swell and all in the open.
    pub sea: f32,
    pub inside: bool,
    /// In the piece's space.
    pub up: Vec3,
    /// On its feet, on her decks, on her first piece: her walls hold its head back.
    pub held: bool,
    /// In the water, square to her decks, by her first piece: her walls stop it too.
    pub swims: bool,
    /// The seat looked out of: drawn in her mirrors alone (ADR 0189).
    pub own: bool,
    /// The lifebuoy it holds, in the world.
    pub ring: Option<HeldRing>,
    pub climbs: Option<Climbs>,
}

/// What a climber goes up by and over.
#[derive(Clone, Debug)]
pub struct Climbs {
    /// In the world.
    hands: [Reach; 2],
    /// The top of what it goes over, and its way over it, in its piece's space.
    over: Vec3,
    ahead: Vec3,
}

/// The whole ship's surfaces, on her decks' frame, under her pose.
pub struct Walls<'a> {
    pub surfaces: &'a Surfaces,
    pub stairs: &'a Grand,
    pub laid: &'a Underfoot,
    pub pose: &'a ShipPose,
}

impl Walls<'_> {
    /// The level move that keeps a crown over `feet` this side of them.
    fn hold(&self, feet: Vec3, crown: Vec3) -> Vec3 {
        let to = drawing::axes::to_sim;
        let held = drawing::eye_hold::crown_held(self.surfaces, self.pose, to(feet), to(crown));
        drawing::axes::point(held)
    }

    fn hold_limb(&self, feet: Vec3, joint: Vec3, off: f32) -> Vec3 {
        let to = drawing::axes::to_sim;
        let (feet, joint) = (to(feet), to(joint));
        let held =
            drawing::eye_hold::limb_held(self.surfaces, self.pose, feet, joint, f64::from(off));
        drawing::axes::point(held)
    }

    /// The same for an ankle, by a wall that is there at its knee too: a step or a sill is none.
    fn hold_foot(&self, feet: Vec3, ankle: Vec3) -> Vec3 {
        let low = self.hold_limb(feet, ankle, ANKLE_OFF);
        if low == Vec3::ZERO {
            return low;
        }
        let high = self.hold_limb(feet, ankle + Vec3::Y * TO_KNEE, ANKLE_OFF);
        if high.length_squared() < low.length_squared() {
            high
        } else {
            low
        }
    }
}

/// The seat looked out of is one, though not drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    pub seat: usize,
    pub at: Vec3,
    pub shoving: bool,
}

/// Nodes, left before right, spine parents first; any a figure lacks is left be.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bones {
    spine: Vec<usize>,
    /// By node: the back and all it carries.
    upper: Vec<bool>,
    neck: Option<usize>,
    head: Option<usize>,
    arms: [Option<usize>; 2],
    forearms: [Option<usize>; 2],
    legs: [Option<usize>; 2],
    shins: [Option<usize>; 2],
    feet: [Option<usize>; 2],
    hands: [Option<usize>; 2],
    /// And back from how it is turned at rest.
    breast: Option<(usize, Quat)>,
    /// Out of each palm, in its hand's own space.
    palms: [Vec3; 2],
    fingers: [Vec<usize>; 2],
    skirt: Option<Skirt>,
}

/// Each bone with its hem's, round her from her front; then thigh, calf, foot left and right.
type Skirt = (Vec<(usize, usize)>, [usize; 6]);

impl Bones {
    pub fn of(skeleton: &Skeleton) -> Bones {
        let node = |name: &str| {
            skeleton
                .names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
        };
        let hands = [node("hand_l"), node("hand_r")];
        let mut rest = Vec::new();
        globals_into(skeleton, &skeleton.rest, &mut rest);
        let turned = |node: usize| rest[node].to_scale_rotation_translation().1;
        let back = node("spine_01");
        let mut upper: Vec<bool> = Vec::with_capacity(skeleton.parents.len());
        for (at, parent) in skeleton.parents.iter().enumerate() {
            upper.push(Some(at) == back || parent.is_some_and(|up| upper[up]));
        }
        Bones {
            upper,
            spine: ["spine_01", "spine_02", "spine_03"]
                .iter()
                .filter_map(|name| node(name))
                .collect(),
            neck: node("neck_01"),
            head: node("head"),
            arms: [node("upperarm_l"), node("upperarm_r")],
            forearms: [node("lowerarm_l"), node("lowerarm_r")],
            legs: [node("thigh_l"), node("thigh_r")],
            shins: [node("calf_l"), node("calf_r")],
            feet: [node("foot_l"), node("foot_r")],
            hands,
            breast: node("spine_03").map(|breast| (breast, turned(breast).inverse())),
            // At rest they look down.
            palms: hands
                .map(|hand| hand.map_or(Vec3::Z, |hand| turned(hand).inverse() * Vec3::NEG_Y)),
            fingers: ["_l", "_r"].map(|side| {
                let of_it = |name: &str| {
                    let mut names = ["thumb", "index", "middle", "ring", "pinky"].iter();
                    name.ends_with(side) && names.any(|finger| name.starts_with(finger))
                };
                let nodes = skeleton.names.iter().enumerate();
                let nodes = nodes.filter(|(_, name)| of_it(&name.to_ascii_lowercase()));
                nodes.map(|(node, _)| node).collect()
            }),
            skirt: skirt_of(&node),
        }
    }

    /// Its breast's joint, and how it is turned from rest.
    pub fn breast(&self, globals: &[Mat4]) -> Option<(Vec3, Quat)> {
        let (breast, back) = self.breast?;
        let (_, turn, at) = globals[breast].to_scale_rotation_translation();
        Some((at, (turn * back).normalize()))
    }

    /// Upper arm, forearm and hand.
    pub fn arm(&self, side: usize) -> Option<[usize; 3]> {
        Some([self.arms[side]?, self.forearms[side]?, self.hands[side]?])
    }

    /// And the way out of its palm, in its own space.
    pub fn wrist(&self, side: usize) -> Option<(usize, Vec3)> {
        Some((self.hands[side]?, self.palms[side]))
    }

    pub fn fingers(&self, side: usize) -> &[usize] {
        &self.fingers[side]
    }

    pub fn head(&self) -> Option<usize> {
        self.head
    }

    pub fn feet(&self) -> [Option<usize>; 2] {
        self.feet
    }
}

/// As Unity's `SkirtHang.Of`: `skirt_00` on, each with its hem, at least three, and both legs.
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub seat: usize,
    pub detail: Detail,
    pub transform: Mat4,
    pub palette_offset: u32,
    pub inside: bool,
    /// As `Stand::own`.
    pub own: bool,
}

/// Posed on the CPU each frame: no GPU in it.
pub struct Crowd {
    /// Shared with `readied_figures`: never a copy a match.
    figures: Arc<Vec<Figure>>,
    bones: Vec<Bones>,
    /// By figure: none a man's.
    skirts: Vec<Option<SkirtCloth>>,
    looks: Vec<FigureLook>,
    seats: SeatFigures,
    near: Vec<Vec<usize>>,
    far: Vec<Vec<usize>>,
    details: Vec<Detail>,
    palettes: Vec<Vec<Mat4>>,
    frame: u64,
    standing: Vec<bool>,
    placed: Vec<Placed>,
    palette: Vec<Mat4>,
    posed: usize,
    heads: Vec<Option<Vec3>>,
    shoving: Vec<(usize, Vec3)>,
    rules: BrawlRules,
    rest_heads: Vec<Quat>,
    /// Each figure's ankles over its soles at rest, in its own metres.
    soles: Vec<f32>,
    beats: Vec<[[f32; 2]; 2]>,
    marks: Vec<Option<Marks>>,
    /// In the piece's space: how far a figure is moved from a wall an upright back still passes.
    backed: Vec<Vec3>,
    /// The share of its hold a climber's hands have taken since it began.
    climbing: Vec<f32>,
    /// In the piece's space: how far a back is held short of its bend by a wall (`hold_crown`).
    unbent: Vec<Vec3>,
    /// Over its feet, in the piece's space: each crown before it gives way to another's.
    crowns: Vec<Option<Vec3>>,
    /// Its hips, neck and crown as last drawn, over its feet; `None` off them.
    trunks: Vec<Option<[Vec3; 3]>>,
    /// In the piece's space: how far each head gives way to others.
    given: Vec<Vec3>,
    /// In the piece's space: how far each hand is held short of its clip's place by a wall.
    arms_held: Vec<[Vec3; 2]>,
    holds: Vec<FootHolds>,
    /// World: feet, ahead +X, up +Y, right +Z; what its charge flies in (`seat_charge`).
    holders: Vec<Mat4>,
    bodies: Vec<Body>,
    shapes: Vec<BodyShape>,
}

/// Metres: clear of the planks' own depth.
const SCUFF_LIFT: f32 = 0.01;

/// The share of a body under water from which its hair and face are wet too.
pub(crate) const SOAKED_THROUGH: f32 = 0.85;

/// As the renderer lays a lying card: x along normal × z, y along normal × x, its top at +y.
fn lying_turn(normal: Vec3, top: Vec3) -> f32 {
    let mut t = normal.cross(Vec3::Z);
    if t.length_squared() < 1e-6 {
        t = normal.cross(Vec3::X);
    }
    let t = t.normalize();
    let b = normal.cross(t);
    (-top.dot(t)).atan2(top.dot(b))
}

/// Colours as shares of white on the screen: a spark at its hottest a little under white.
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

/// Far: each part's PART_LOD1, else the part itself, a cap say (SeatFigure's LODGroup).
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
        let soles = figures
            .iter()
            .zip(&bones)
            .map(|(figure, bones)| {
                globals_into(&figure.skeleton, &figure.skeleton.rest, &mut globals);
                let ankle = |foot: Option<usize>| foot.map_or(SOLE_MOST, |f| globals[f].w_axis.y);
                ankle(bones.feet[0])
                    .min(ankle(bones.feet[1]))
                    .clamp(SOLE_LEAST, SOLE_MOST)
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
            soles,
            beats,
            marks: vec![None; seats],
            backed: vec![Vec3::ZERO; seats],
            climbing: vec![0.0; seats],
            unbent: vec![Vec3::ZERO; seats],
            crowns: vec![None; seats],
            trunks: vec![None; seats],
            given: vec![Vec3::ZERO; seats],
            arms_held: vec![[Vec3::ZERO; 2]; seats],
            holds: vec![FootHolds::default(); seats],
            holders: vec![Mat4::IDENTITY; seats],
            bodies: Vec::new(),
            shapes: Vec::new(),
            bones,
            skirts: figures.iter().map(SkirtCloth::of).collect(),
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

    pub fn figure_of(&self, seat: usize) -> usize {
        self.looks[seat].figure.min(self.figures.len() - 1)
    }

    pub fn parts(&self, seat: usize, detail: Detail) -> &[usize] {
        if detail.thinned() {
            &self.far[seat]
        } else {
            &self.near[seat]
        }
    }

    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }

    /// From `eye`, the chest of the nearest figure a shove `ahead` would land on.
    pub fn chest_ahead(&self, eye: Vec3, ahead: Vec3) -> Option<Vec3> {
        let reach = (self.rules.shove_reach + self.rules.body_radius * 2.0) as f32;
        let cone = (self.rules.shove_cone_deg as f32).to_radians();
        let level = ahead.with_y(0.0);
        self.placed
            .iter()
            .filter(|placed| !placed.own)
            .filter_map(|placed| {
                let chest = self.marks[placed.seat]?.chest;
                Some(placed.transform.transform_point3(chest) - eye)
            })
            .filter(|chest| {
                let flat = chest.with_y(0.0);
                flat.length() < reach && chest.y.abs() < 1.0 && flat.angle_between(level) < cone
            })
            .min_by(|a, b| a.length().total_cmp(&b.length()))
    }

    pub fn palette(&self) -> &[Mat4] {
        &self.palette
    }

    /// Only the figures near the eye, for their water and breath.
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    /// Posed anew this frame.
    pub fn posed(&self) -> usize {
        self.posed
    }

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

    /// [`Crowd::pose_on`] on this thread alone.
    #[cfg(test)]
    pub fn pose(&mut self, stands: &[Stand], heads: &[Head], eye: Option<&Eye>, seconds: f32) {
        self.pose_on(stands, heads, eye, seconds, None, None);
    }

    /// Too low over it to stand, as the sim finds it (`BrawlRules::height_at`) when it slows a crawler.
    fn crawling(&self, stand: &Stand, walls: Option<&Walls>) -> bool {
        stand.held
            && walls.is_some_and(|walls| {
                let feet = drawing::axes::to_sim(stand.feet);
                self.rules.height_at(walls.surfaces, feet) < self.rules.body_height
            })
    }

    /// Seats not given are not drawn; a `pool` poses side by side, to the same result (ADR 0044).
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
        self.shapes.clear();
        self.posed = 0;
        self.standing.fill(false);
        for stand in stands {
            self.standing[stand.seat] = true;
            let held = &mut self.climbing[stand.seat];
            *held = match &stand.climbs {
                Some(_) => (*held + (seconds / HOLD_TAKEN)).min(1.0),
                None => 0.0,
            };
        }
        for seat in 0..self.looks.len() {
            if !self.standing[seat] {
                self.seats.hide(seat);
                self.details[seat] = Detail::Gone;
            }
        }

        let step = self.rules.step_height;
        let mut shown = Vec::with_capacity(stands.len());
        let mut due = Vec::new();
        for (k, stand) in stands.iter().enumerate() {
            let seat = stand.seat;
            let around = self.around(stand);
            let crawling = self.crawling(stand, walls);
            let frame = self.seats.show(
                seat,
                Footing {
                    feet: stand.feet,
                    stands: stand.stands,
                    crawling,
                    sea: stand.sea,
                },
                &stand.entry,
                &around,
                seconds,
            );
            let was = self.details[seat];
            let detail = match eye {
                Some(eye) => {
                    let middle = frame
                        .transform
                        .transform_point3(Vec3::Y * figure_detail::MIDDLE);
                    let middle = stand.piece.transform_point3(middle);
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
            shown.push((k, frame, detail));
        }

        self.posed = due.len();
        let pose_one = |&d: &usize| {
            let (k, frame, detail) = &shown[d];
            let seat = stands[*k].seat;
            let which = self.looks[seat].figure.min(self.figures.len() - 1);
            let figure = &self.figures[which];
            let (mut pose, mut blended, mut globals) = (Vec::new(), Vec::new(), Vec::new());
            let mut palette = Vec::new();
            blend(figure, &frame.clips, &mut pose, &mut blended);
            if frame.legs != frame.clips || frame.legs_turn.abs() > 1e-3 {
                let legs = (&frame.legs[..], frame.legs_turn);
                over_legs(figure, &self.bones[which], legs, &mut pose, &mut blended);
            }
            bend_into(
                &figure.skeleton,
                &self.bones[which],
                &frame.bend,
                &mut blended,
            );
            let whole = (&figure.skeleton, &self.bones[which], self.rest_heads[which]);
            let afloat = matches!(frame.figure_move, FigureMove::Swim | FigureMove::Tread);
            let stand = &stands[*k];
            let (_, turned, _) = (stand.piece * frame.transform).to_scale_rotation_translation();
            let up = turned.inverse() * Vec3::Y;
            hold_back(whole, up, &mut blended, &mut globals);
            let swum_by = walls.filter(|_| stand.swims && afloat);
            let walls = walls.filter(|_| stand.held && !afloat);
            let ease = BACK_EASE * seconds;
            let (mut unbent, mut wanted) = (Vec3::ZERO, Vec3::ZERO);
            let own_crown = std::cell::Cell::new(None);
            let mut given = Vec3::ZERO;
            if stand.held && !afloat {
                // From where each would have its head, not where it gave way to: none hunts.
                let gives = |crown: Vec3| {
                    own_crown.set(Some(crown - stand.feet));
                    let near = stands.iter().filter(|other| {
                        let off = other.feet.distance(stand.feet);
                        other.held && other.seat != seat && off < HEADS_REACH
                    });
                    let wanted: Vec3 = near
                        .filter_map(|other| {
                            let theirs = other.feet + self.crowns[other.seat]?;
                            Some(parted([stand.feet, other.feet], [crown, theirs]))
                        })
                        .sum();
                    let wanted = wanted.clamp_length_max(MOST_GIVEN);
                    let was = self.given[seat];
                    was + (wanted - was).clamp_length_max(GIVES_AT * seconds)
                };
                (given, _) = hold_crown(
                    whole,
                    frame.transform,
                    (gives, MOST_GIVEN),
                    &mut blended,
                    &mut globals,
                );
            }
            if let Some(walls) = walls {
                let crown;
                let held = |crown| {
                    let wanted = walls.hold(stand.feet, crown);
                    held_or_eased(self.unbent[seat], wanted, ease)
                };
                (unbent, crown) = hold_crown(
                    whole,
                    frame.transform,
                    (held, 0.0),
                    &mut blended,
                    &mut globals,
                );
                wanted = walls.hold(stand.feet, crown);
                globals_into(&figure.skeleton, &blended, &mut globals);
                let marks = marks_of(&globals, &self.bones[which], self.rest_heads[which]);
                for shoulder in marks.shoulders {
                    let at = frame.transform.transform_point3(shoulder) + wanted;
                    wanted += walls.hold_limb(stand.feet, at, SHOULDER_OFF);
                }
            }
            // Laid out along the water it has no back to straighten: all of it is moved.
            if let Some(walls) = swum_by {
                globals_into(&figure.skeleton, &blended, &mut globals);
                let marks = marks_of(&globals, &self.bones[which], self.rest_heads[which]);
                let crown = frame.transform.transform_point3(marks.crown());
                wanted = walls.hold(stand.feet, crown);
            }
            // What an upright back still has past a wall, the whole figure is moved by.
            let back = held_or_eased(self.backed[seat], wanted, ease);
            let on_her = Mat4::from_translation(back) * frame.transform;
            let transform = stand.piece * on_her;
            // Off its feet, or far off and posed now and then, none is held.
            let mut holds = match (walls, *detail) {
                (Some(_), Detail::Near) => self.holds[seat],
                _ => FootHolds::default(),
            };
            let floor = |foot: Vec3| {
                let walls = walls?;
                let (feet, foot) = (
                    drawing::axes::to_sim(stand.feet),
                    drawing::axes::to_sim(foot),
                );
                drawing::foot_floor::under(walls.surfaces, walls.stairs, feet, foot, step)
                    .map(|y| (y + walls.laid.over(foot, y)) as f32)
            };
            let short = |ankle: Vec3| {
                ankle + walls.map_or(Vec3::ZERO, |walls| walls.hold_foot(stand.feet, ankle))
            };
            if walls.is_some() {
                plant_feet(
                    &figure.skeleton,
                    &self.bones[which],
                    (on_her, stand.stands * Vec3::X),
                    (self.soles[which], |ankles, over| {
                        holds.step(ankles, over, seconds).map(short)
                    }),
                    floor,
                    &mut blended,
                    &mut globals,
                );
            }
            // Trailed behind it, its legs draw up under it at a wall.
            if let Some(walls) = swum_by {
                let kept = |ankle| ankle + walls.hold_limb(stand.feet, ankle, ANKLE_OFF);
                plant_feet(
                    &figure.skeleton,
                    &self.bones[which],
                    (on_her, on_her.transform_vector3(Vec3::Z)),
                    (self.soles[which], |ankles: [Vec3; 2], _| ankles.map(kept)),
                    |_| None,
                    &mut blended,
                    &mut globals,
                );
            }
            let mut arms = [Vec3::ZERO; 2];
            if let Some(walls) = walls.or(swum_by) {
                arms = self.arms_held[seat];
                let near: Vec<[Vec3; 3]> = stands
                    .iter()
                    .filter(|other| other.held && other.seat != seat && stand.held)
                    .filter(|other| other.feet.distance(stand.feet) < ARMS_REACH)
                    .filter_map(|other| Some(self.trunks[other.seat]?.map(|at| other.feet + at)))
                    .collect();
                let held = |joint: Vec3, off: f32| {
                    let by = walls.hold_limb(stand.feet, joint, off);
                    near.iter().fold(by, |by, trunk| {
                        by + out_of_body(stand.feet, joint + by, off, trunk)
                    })
                };
                hold_arms(
                    &figure.skeleton,
                    &self.bones[which],
                    on_her,
                    held,
                    (&mut arms, ease),
                    &mut blended,
                    &mut globals,
                );
            }
            let strikes = matches!(frame.figure_move, FigureMove::Windup | FigureMove::Shove);
            if let Some(ring) = stand.ring.as_ref().filter(|_| !strikes) {
                grasp::bring(
                    (figure, &self.bones[which]),
                    (transform, (Vec3::Y * HEAD, Quat::IDENTITY)),
                    &on_ring(ring),
                    &[],
                    &mut blended,
                );
            } else if let Some(climbs) = &stand.climbs {
                let taken = self.climbing[seat];
                plant_feet(
                    &figure.skeleton,
                    &self.bones[which],
                    (on_her, climbs.ahead),
                    (self.soles[which], |ankles: [Vec3; 2], _| {
                        ankles.map(|ankle| climbs.lifted(ankle))
                    }),
                    |_| None,
                    &mut blended,
                    &mut globals,
                );
                let reaches = climbs.hands.clone().map(|reach| {
                    vec![Reach {
                        share: reach.share * taken,
                        ..reach
                    }]
                });
                grasp::bring(
                    (figure, &self.bones[which]),
                    (transform, (Vec3::Y * HEAD, Quat::IDENTITY)),
                    &reaches,
                    &[],
                    &mut blended,
                );
            }
            hang_skirt(
                &figure.skeleton,
                &self.bones[which],
                (transform, afloat),
                |pose, globals| {
                    if walls.is_some() {
                        plant_feet(
                            &figure.skeleton,
                            &self.bones[which],
                            (on_her, stand.stands * Vec3::X),
                            (self.soles[which], |ankles, over| {
                                drawn_in(stand.feet)(ankles, over).map(short)
                            }),
                            floor,
                            pose,
                            globals,
                        );
                    }
                },
                &mut blended,
                &mut globals,
            );
            let holds_on = stand.climbs.is_some() || (stand.ring.is_some() && !strikes);
            if let Some(skirt) = self.skirts[which].as_ref().filter(|_| !afloat && !holds_on) {
                let back = on_her.inverse();
                let short = |wrist: Vec3| {
                    let at = on_her.transform_point3(wrist);
                    let by = walls.map_or(Vec3::ZERO, |walls| {
                        walls.hold_limb(stand.feet, at, WRIST_OFF)
                    });
                    back.transform_vector3(by)
                };
                let whom = (&figure.skeleton, &self.bones[which], skirt);
                skirt_cloth::hands_out(whom, short, &mut blended, &mut globals);
            }
            palette_into(&figure.skeleton, &blended, &mut globals, &mut palette);
            let marks = marks_of(&globals, &self.bones[which], self.rest_heads[which]);
            let trunk = (stand.held && !afloat).then(|| {
                [marks.hips, marks.neck, marks.crown()]
                    .map(|at| on_her.transform_point3(at) - stand.feet)
            });
            let heads = (own_crown.get(), given, trunk);
            (seat, palette, marks, (unbent, back, holds, arms, heads))
        };
        let posed = match pool {
            Some(pool) if due.len() > 1 => pool.par_map(&due, 1, pose_one),
            _ => due.iter().map(pose_one).collect(),
        };
        for (seat, palette, marks, (unbent, back, holds, arms, heads)) in posed {
            (self.crowns[seat], self.given[seat], self.trunks[seat]) = heads;
            self.arms_held[seat] = arms;
            self.holds[seat] = holds;
            self.palettes[seat] = palette;
            self.unbent[seat] = unbent;
            self.backed[seat] = back;
            self.marks[seat] = Some(marks);
        }

        for (k, frame, detail) in shown {
            let stand = &stands[k];
            let seat = stand.seat;
            let piece = stand.piece * Mat4::from_translation(self.backed[seat]);
            let transform = piece * frame.transform;
            let palette_offset = self.palette.len() as u32;
            self.palette.extend_from_slice(&self.palettes[seat]);
            self.placed.push(Placed {
                seat,
                detail,
                transform,
                palette_offset,
                inside: stand.inside,
                own: stand.own,
            });
            if let Some(marks) = self.marks[seat] {
                let skirted = self.bones[self.figure_of(seat)].skirt.is_some();
                self.shapes.push(marks.shape(transform, skirted));
            }
            // Its charge, bands and breath are its arms' (`arms::Arms`), before the eye.
            if stand.own {
                continue;
            }

            // Its charge's parts in its holder's space.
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
                };
                self.seats.charge(seat, &parts);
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

    /// Unity's `SeatCharge`.
    pub fn charge_grains(&self, out: &mut Vec<Sprite>) {
        for placed in self.placed.iter().filter(|placed| !placed.own) {
            let charge = &self.seats.seat(placed.seat).charge;
            charge_sprites(charge, self.holders[placed.seat], placed.inside, out);
        }
    }

    /// In its piece's space.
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

pub struct People {
    crowd: Crowd,
    gpu: Vec<GpuFigure>,
    dress: Vec<Vec<MaterialHandle>>,
    /// Only where its face moves the part.
    faces: Vec<Vec<Option<SkinnedMeshHandle>>>,
    rules: BrawlRules,
    arms: Arms,
    clock: Option<f32>,
    /// `PROFILE=1`.
    profile: bool,
    items: Vec<SkinnedItem>,
    palette: Vec<Mat4>,
    fx: PeopleFx,
    match_clock: Option<f64>,
    /// Seconds of the match since the last frame.
    match_step: f32,
    /// By figure and the parts worn; none where no sash goes round.
    trunks: HashMap<(usize, Vec<usize>), Option<Trunk>>,
    /// And by a band's height and depth, and whether over a thinned figure.
    sashes: HashMap<(usize, Vec<usize>, [u32; 2], bool), SkinnedMeshHandle>,
    band_coats: HashMap<i32, MaterialHandle>,
    marks: BrawlMarks,
    /// Our own copy of her surfaces (the sim's are its thread's), made off the frame (~30 ms).
    ground: Option<(Arc<MatchConfig>, shoal_jobs::Task<Ground>)>,
    surfaces: Option<Surfaces>,
    /// Her grand staircases, whose steps are not her ramps'.
    stairs: Grand,
    laid: Underfoot,
    /// Where her faces are sorted indoors; till made, a figure in any cell of hers is.
    indoors: Option<Indoors>,
    scuffs: Vec<Sprite>,
    wet: WetBodies,
    /// The sheets a fall throws up, out of doors and in.
    crowns: [MeshHandle; 2],
    crown_look: MaterialHandle,
    walkers: Vec<Walker>,
    /// Each seat's body over a step and after a throw, as the eye its own (ADR 0277, 0279).
    steps: Vec<(view::StepEase, view::ThrowEase)>,
    /// Her first piece's place in the world this frame.
    ship: Mat4,
    skins: Skins,
    /// None but in the film (ADR 0369).
    extras: Extras,
    /// Each seat's metres borne up by the swell, and its share of them: none before a first frame.
    borne: (Vec<f32>, Vec<Option<f32>>),
}

/// Seconds a body takes to ride the swell once it swims, and to leave it.
const BORNE_TIME: f32 = 0.2;

impl People {
    /// How high the open sea's swell bears each swimmer this frame: read before the eye is placed.
    pub fn bear(
        &mut self,
        between: Between,
        ocean: Option<&shoal_render::OceanSettings>,
        clock: f32,
        seconds: f32,
    ) {
        let Between { then, now, alpha } = between;
        let (borne, shares) = &mut self.borne;
        borne.clear();
        shares.resize(now.seats.len(), None);
        let mut waves = None;
        for (seat, shown) in now.seats.iter().enumerate() {
            if shown.body == PlayerBody::Out || seat >= then.seats.len() {
                shares[seat] = None;
                borne.push(0.0);
                continue;
            }
            let (feet, _) = view::seat_between(then, now, seat, alpha);
            let swims = shown.body == PlayerBody::Swimming && {
                let at = sim::Vec3::new(feet.x, feet.y, feet.z);
                !stands_covered(&now.pose.of_piece(shown.piece), self.indoors.as_ref(), at)
            };
            let wants = if swims { 1.0 } else { 0.0 };
            let share = shares[seat].map_or(wants, |was| {
                wants + ((was - wants) * (-seconds.max(0.0) / BORNE_TIME).exp())
            });
            shares[seat] = Some(share);
            let Some(ocean) = ocean.filter(|_| share > 1e-3) else {
                borne.push(0.0);
                continue;
            };
            let (at, turn) = view::place(then, now, shown.piece, alpha);
            let world = view::matrix(at, turn).transform_point3(feet.as_vec3());
            let waves = waves.get_or_insert_with(|| ocean.waves());
            borne.push(share * swell(waves, Vec2::new(world.x, world.z), clock));
        }
    }

    /// Metres each seat is borne up by the swell this frame (`bear`).
    pub fn borne(&self) -> &[f32] {
        &self.borne.0
    }

    pub fn new(r: &mut Renderer, seats: usize, rules: BrawlRules) -> Self {
        let made = std::time::Instant::now();
        let figures = readied_figures();
        // The readied figures drop their textures: read again for the upload.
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
            match_step: 0.0,
            trunks: HashMap::new(),
            sashes: HashMap::new(),
            band_coats: HashMap::new(),
            marks,
            ground: None,
            surfaces: None,
            stairs: Grand::default(),
            laid: Underfoot::default(),
            indoors: None,
            scuffs: Vec::new(),
            wet: WetBodies::new(seats as u64),
            crowns: [(); 2].map(|()| r.add_mesh(&MeshData::default())),
            crown_look: r.add_material(&crown_look()),
            walkers: Vec::new(),
            steps: Vec::new(),
            ship: Mat4::IDENTITY,
            skins,
            extras: Extras::default(),
            borne: (Vec::new(), Vec::new()),
        }
    }

    /// As just made, nothing on the GPU made anew: a shot after another starts from no pose.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        let seats = self.crowd.count();
        let figures = std::mem::take(&mut self.crowd.figures);
        self.crowd = Crowd::new(figures, seats, self.rules.clone());
        self.arms = Arms::new(Some(self.rules.clone()));
        self.clock = None;
        self.fx = PeopleFx::new(seats as u64);
        self.match_clock = None;
        self.match_step = 0.0;
        self.marks = BrawlMarks::new(seats, &self.rules);
        self.ground = None;
        self.surfaces = None;
        self.indoors = None;
        self.scuffs.clear();
        self.wet = WetBodies::new(seats as u64);
        self.walkers.clear();
        self.steps.clear();
        self.ship = Mat4::IDENTITY;
    }

    pub fn grains(&self, out: &mut Vec<Sprite>) {
        self.fx.sprites(out);
        self.crowd.charge_grains(out);
        self.arms.grains(out);
        out.extend_from_slice(&self.scuffs);
        self.wet.sprites(self.ship, lying_turn, out);
    }

    /// What bodies do to the water: the sheets they throw up, and the rings they send out.
    pub fn water(&mut self, r: &mut Renderer, eye: Vec3, out: &mut Vec<DrawItem>) {
        let rings = crown::seen(self.wet.rings(), eye, WATER_RINGS);
        let rings: Vec<WaterRing> = rings
            .iter()
            .map(|ring| WaterRing {
                at: ring.at,
                age: ring.age,
                strength: ring.strength,
            })
            .collect();
        r.set_water_rings(&rings);
        let others = self.walkers.iter().filter(|w| !w.own && w.depth > 0.0);
        let mut others: Vec<&Walker> = others.collect();
        others.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        let feet: Vec<Vec3> = others.iter().map(|walker| walker.feet).collect();
        r.set_water_bodies(&feet);
        let off = |at: Vec3| at.distance_squared(eye);
        let mut stirs = self.wet.stirs(&self.walkers);
        stirs.sort_by(|a, b| off(a.at).total_cmp(&off(b.at)));
        let stirs: Vec<RippleStir> = stirs
            .iter()
            .map(|stir| RippleStir {
                at: stir.at,
                radius: stir.radius,
                going: stir.going,
                plunge: stir.plunge,
                foam: stir.foam,
            })
            .collect();
        r.set_ripple_stirs(&stirs);
        for (mesh, inside) in self.crowns.into_iter().zip([false, true]) {
            let standing = self.wet.crowns().iter().filter(|c| c.inside == inside);
            let (vertices, indices) = crown::mesh(standing, eye);
            if indices.is_empty() {
                continue;
            }
            r.update_mesh(
                mesh,
                &MeshData {
                    vertices: bytemuck::cast_slice(&vertices).to_vec(),
                    indices,
                },
            );
            let layers = if inside {
                LAYER_INSIDE | LAYER_NO_SEA
            } else {
                LAYER_OPEN_AIR
            };
            out.push(DrawItem::new(mesh, self.crown_look, Mat4::IDENTITY).with_layers(layers));
        }
    }

    /// How much water struck the eye's own body in the last frame, 0 to 1.
    pub fn splashed(&self) -> f32 {
        self.wet.splashed()
    }

    pub fn stirs(&self, out: &mut Vec<drawing::sea_stir::Stir>) {
        self.fx.stirs(out);
    }

    /// Metres each seat's body is drawn from its feet this frame, in its piece's space.
    fn step_lifts(&mut self, between: Between, seconds: f32) -> Vec<Vec3> {
        let Between { then, now, alpha } = between;
        let count = now.seats.len().min(then.seats.len());
        self.steps.resize(count, Default::default());
        let room = (now.rules.step_height, now.rules.step_height);
        let dt = f64::from(seconds);
        let eases = self.steps.iter_mut().enumerate();
        eases
            .map(|(seat, (step, throw))| {
                let at = (seat, now.tick);
                let lift = step.step(at, view::step_rise(then, now, seat), alpha, dt, room);
                let thrown = throw.step(at, view::throw(then, now, seat), alpha, dt);
                let upright = sim::Faces::to_ship(now.seats[seat].up) * sim::Vec3::UP;
                (view::dvec(upright) * lift + thrown).as_vec3()
            })
            .collect()
    }

    /// With a camera, `hidden` draws only its arms and the crowd is thinned; without, all whole.
    pub fn draw_seen(
        &mut self,
        r: &mut Renderer,
        between: Between,
        hidden: Option<usize>,
        clock: f32,
        camera: Option<&Camera>,
        sinking: Option<&SinkingView>,
    ) {
        let Between { then, now, alpha } = between;
        let seconds = match self.clock {
            Some(last) => (clock - last).clamp(0.0, LONGEST_STEP),
            // The first frame goes on by the whole clock, as a shot of a match some ticks in wants.
            None => clock.max(0.0),
        };
        self.clock = Some(clock);
        let (mut stands, mut heads) = stands(
            Between { then, now, alpha },
            &self.rules,
            self.crowd.count(),
            hidden,
            &self.borne.0,
            camera.map(|camera| camera.position),
            self.indoors.as_ref(),
        );
        let lifts = self.step_lifts(between, seconds);
        ride_steps(&mut stands, &mut heads, &lifts);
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
        let local = hidden.zip(camera.map(|camera| (camera.position, camera.forward())));
        let rings = self.surfaces.as_ref().map_or_else(Vec::new, |surfaces| {
            carried(between, surfaces, local, &self.borne.0)
        });
        for (seat, ring) in &rings {
            for stand in stands.iter_mut().filter(|stand| stand.seat == *seat) {
                stand.ring = Some(*ring);
            }
        }
        if let Some(surfaces) = &self.surfaces {
            for stand in &mut stands {
                stand.climbs = climbs_by(now, surfaces, stand);
            }
        }
        let walls = self.surfaces.as_ref().map(|surfaces| Walls {
            surfaces,
            stairs: &self.stairs,
            laid: &self.laid,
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
        self.soak(between, hidden, camera, sinking);
        if self.profile && self.crowd.frame.is_multiple_of(60) {
            log::info!(
                "people: {} drawn, {} posed, {:.2}M triangles",
                self.crowd.placed().len(),
                self.crowd.posed(),
                self.crowd.triangles() as f64 / 1e6
            );
        }

        self.dress_placed();
        self.extras.draw(&mut self.items, &mut self.palette);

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
                let eye = camera.position;
                let inside = eye_inside((then, now), self.indoors.as_ref(), seat, alpha, eye);
                let sea_level = r.ocean.as_ref().map_or(0.0, |ocean| ocean.sea_level);
                let open = sea_level + self.borne.0.get(seat).copied().unwrap_or(0.0);
                let water = self.wet.face().filter(|_| inside).unwrap_or(open);
                self.arms.show(
                    r,
                    &crate::arms::Own {
                        seat,
                        then: &was,
                        now: &is,
                        alpha: alpha as f32,
                        inside,
                        seconds,
                        over_water: camera.position.y - water,
                        deck_up: view::deck_up(then, now, seat, alpha),
                        wall: self
                            .surfaces
                            .as_ref()
                            .and_then(|surfaces| walked_at(between, surfaces, seat, &is)),
                        edge: self
                            .surfaces
                            .as_ref()
                            .and_then(|surfaces| climbed_over(now, surfaces, seat, &is)),
                        ring: rings
                            .iter()
                            .find(|held| held.0 == seat)
                            .map(|held| HeldRing {
                                middle: held.1.middle - camera.position,
                                ..held.1
                            }),
                        camera,
                        dress: &self.dress[seat],
                        damp: self.wet.damp(seat),
                    },
                    &self.crowd,
                    &self.gpu,
                    &mut self.items,
                    &mut self.palette,
                );
            }
            None => self.arms.hide(),
        }
        self.wet.hands(self.arms.hands(), seconds);
        if let Some(rules) = now.bonuses.as_deref() {
            self.wear_bands(r, &rules.kinds);
        }
        r.set_skinned(&self.items, &self.palette);
        r.set_bodies(&self.crowd.shapes);
    }

    /// The figures the crowd placed, as items dressed and wet.
    fn dress_placed(&mut self) {
        self.items.clear();
        self.palette.clear();
        self.palette.extend_from_slice(self.crowd.palette());
        for placed in self.crowd.placed() {
            let seat = placed.seat;
            let which = self.crowd.figure_of(seat);
            let wet = worn_wet(
                self.wet.damp(seat),
                self.walkers.iter().find(|walker| walker.seat == seat),
                self.rules.body_height as f32,
            );
            for &part in self.crowd.parts(seat, placed.detail) {
                let (_, mesh, _) = &self.gpu[which].parts[part];
                self.items.push(SkinnedItem {
                    mesh: self.faces[seat][part].unwrap_or(*mesh),
                    material: self.dress[seat][part],
                    transform: placed.transform,
                    palette_offset: placed.palette_offset,
                    layers: layers(placed.inside) | mirrored_only(placed.own),
                    wet,
                });
            }
        }
    }

    /// Only these, whole, `seconds` on, with no match behind them (`portraits`).
    #[cfg(feature = "dev")]
    pub fn show_standing(
        &mut self,
        r: &mut Renderer,
        (stands, seconds): (&[Stand], f32),
        kinds: &[Arc<sim::bonus_kind::BonusKind>],
        wet: Wet,
    ) {
        self.crowd.pose_on(stands, &[], None, seconds, None, None);
        self.dress_placed();
        for item in &mut self.items {
            item.wet = wet;
        }
        self.wear_bands(r, kinds);
        r.set_skinned(&self.items, &self.palette);
    }

    /// Only these of those hired, with no match behind them (`portraits`).
    #[cfg(feature = "dev")]
    pub fn show_acted(&mut self, r: &mut Renderer, acted: &[Acted]) {
        let mut extras = std::mem::take(&mut self.extras);
        extras.stand(r, acted, &self.extras_set(), |_| false);
        self.items.clear();
        self.palette.clear();
        extras.draw(&mut self.items, &mut self.palette);
        self.extras = extras;
        r.set_skinned(&self.items, &self.palette);
    }

    /// No scuffs and no head held off a wall till the surfaces are made.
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
                let surfaces = Surfaces::new(Arc::clone(&made.ship), Some(grid), Some(&deck));
                let indoors = Indoors::of(&made.ship);
                let sorting = indoors.as_ref().map(Indoors::sorting);
                let laid = Underfoot::of(&made.ship, sorting);
                (surfaces, (Grand::of(&made.ship), laid), indoors)
            });
            self.ground = Some((Arc::clone(config), task));
            self.surfaces = None;
            self.indoors = None;
            self.marks.clear();
        }
        if let Some((_, task)) = &self.ground {
            if let Some(made) = task.take() {
                match made {
                    Ok((surfaces, (stairs, laid), indoors)) => {
                        self.surfaces = Some(surfaces);
                        (self.stairs, self.laid) = (stairs, laid);
                        self.indoors = indoors;
                    }
                    Err(why) => log::warn!("the people's surfaces: {why}"),
                }
            }
        }
        // Her doors as far shut as her pose has them: a head is held off a shut leaf too.
        if let Some(surfaces) = &self.surfaces {
            surfaces.doors.borrow_mut().honour(&now.pose);
        }
    }

    /// Every body's wetness, by the match's clock: a pause stops the drops too.
    fn soak(
        &mut self,
        between: Between,
        hidden: Option<usize>,
        camera: Option<&Camera>,
        sinking: Option<&SinkingView>,
    ) {
        let Between { then, now, alpha } = between;
        let entries = field(&now.snapshot, "seats").as_records();
        let (at, turn) = view::place(then, now, 0, alpha);
        self.ship = view::matrix(at, turn);
        self.walkers.clear();
        for seat in 0..now
            .seats
            .len()
            .min(then.seats.len())
            .min(self.crowd.count())
        {
            let shown = &now.seats[seat];
            let Some(entry) = MatchState::entry_of(entries, seat as i32) else {
                continue;
            };
            if shown.body == PlayerBody::Out {
                continue;
            }
            let (at, turn) = view::place(then, now, shown.piece, alpha);
            let piece = view::matrix(at, turn);
            let (feet, facing) = view::seat_between(then, now, seat, alpha);
            let pose = now.pose.of_piece(shown.piece);
            let sim_feet = sim::Vec3::new(feet.x, feet.y, feet.z);
            let decks = shown.up == Up::Deck as i32;
            // As drawn where it is, so a step splashes the water seen.
            let drawn = sinking.and_then(|view| view.water_over(shown.piece, feet.as_vec3()));
            let depth = match drawn {
                _ if !decks => 0.0,
                Some(over) => over.max(0.0),
                None => (pose.water_height(sim_feet) - feet.y) as f32,
            };
            let world = piece.transform_point3(feet.as_vec3());
            self.walkers.push(Walker {
                seat,
                distance: camera.map_or(0.0, |camera| camera.position.distance(world)),
                own: Some(seat) == hidden,
                inside: stands_covered(&pose, self.indoors.as_ref(), sim_feet),
                walks: shown.piece <= 0 && decks && shown.body == PlayerBody::Grounded,
                feet: world,
                up: piece.transform_vector3(Vec3::Y).normalize_or(Vec3::Y),
                ship: feet.as_vec3(),
                ahead: Quat::from_rotation_y(-facing as f32) * Vec3::X,
                depth,
                soak: field(&entry, "soak").as_f64() as f32,
                velocity: piece
                    .transform_vector3(drawing::axes::point(field(&entry, "vel").as_vec3())),
            });
        }
        self.wet.step(&self.walkers, self.match_step);
    }

    /// Unity's `BrawlMarks`: a card lying on the deck, its top toward the seat's back.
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
                inside: stands_covered(&now.pose, self.indoors.as_ref(), feet),
            });
        }
    }

    /// Unity's `SeatCharge.Wear`, as sashes on the figures' own joints (ADR 0510).
    fn wear_bands(&mut self, r: &mut Renderer, kinds: &[Arc<sim::bonus_kind::BonusKind>]) {
        // About 5 ms each: one a frame before any is needed, not all as bonuses are taken.
        let mut ahead = 1;
        for placed in self.crowd.placed().iter().filter(|placed| !placed.own) {
            let charge = &self.crowd.seats.seat(placed.seat).charge;
            let bare = charge.bands().is_empty();
            if bare && ahead == 0 {
                continue;
            }
            let which = self.crowd.figure_of(placed.seat);
            let worn = &self.crowd.near[placed.seat];
            let trunk = self.trunks.entry((which, worn.clone())).or_insert_with(|| {
                ahead = 0;
                Trunk::of(&self.crowd.figures[which], worn)
            });
            let Some(trunk) = trunk.as_ref().filter(|_| !bare) else {
                continue;
            };
            let rows = charge.band_rows(trunk.spine());
            for (band, (share, deep)) in charge.bands().iter().zip(rows) {
                let kind = band.kind;
                let Some(of) = usize::try_from(kind).ok().and_then(|at| kinds.get(at)) else {
                    continue;
                };
                let material = *self.band_coats.entry(kind).or_insert_with(|| {
                    let (colour, glow) = drawing::seat_charge::band_colours(of.mark);
                    r.add_material(&shoal_render::MaterialDesc {
                        base_color: drawing::maths::linear(colour),
                        roughness: 0.75,
                        emissive: glow.truncate(),
                        shading: figure_shading::sash(),
                        casts_shadow: false,
                        ..Default::default()
                    })
                });
                let far = placed.detail != Detail::Near;
                let sash = (which, worn.clone(), [share, deep].map(f32::to_bits), far);
                let mesh = *self.sashes.entry(sash).or_insert_with(|| {
                    let (vertices, indices) = trunk.sash((share, deep), far);
                    r.add_skinned_mesh(&vertices, &indices)
                });
                self.items.push(SkinnedItem {
                    mesh,
                    material,
                    transform: placed.transform,
                    palette_offset: placed.palette_offset,
                    layers: layers(placed.inside),
                    wet: Wet::DRY,
                });
            }
        }
    }

    /// Goes on as far as the match came (none paused); a seek back starts it afresh.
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
                self.wet.clear();
                0.0
            }
            Some(last) => (match_at - last).max(0.0) as f32,
            None => 0.0,
        };
        self.match_clock = Some(match_at);
        self.match_step = match_seconds.min(LONGEST_STEP);
        let own = hidden.zip(camera).and_then(|(seat, camera)| {
            if now.seats.get(seat)?.body == PlayerBody::Out || then.seats.len() <= seat {
                return None;
            }
            let entries = field(&now.snapshot, "seats").as_records();
            let entry = MatchState::entry_of(entries, seat as i32)?;
            Some(Own {
                eye: camera.position,
                looking: camera.forward(),
                velocity: drawing::axes::point(field(&entry, "vel").as_vec3()),
                inside: inside_at(then, now, self.indoors.as_ref(), seat, alpha),
                state: State::of(&entry, &self.rules),
            })
        });
        self.fx
            .step(self.crowd.bodies(), own.as_ref(), seconds, match_seconds);
    }

    /// The film's own people, whom no seat stands behind; those of before let go.
    pub fn hire(&mut self, r: &mut Renderer, looks: Vec<FigureLook>) {
        let figures = Arc::clone(&self.crowd.figures);
        let (gpu, skins, mut made) = (&self.gpu, &self.skins, HashMap::new());
        let mut hired = Extras::hire(r, looks, (&figures, gpu), |r, look| {
            dress(r, look, &figures, gpu, skins, &mut made)
        });
        hired.paints = made.into_values().collect();
        std::mem::replace(&mut self.extras, hired).free(r);
    }

    /// The film over: they go, and what no seat wears goes with them.
    pub fn dismiss(&mut self, r: &mut Renderer) {
        self.hire(r, Vec::new());
        for (figure, gpu) in self.crowd.figures().iter().zip(&self.gpu) {
            for (part, (_, mesh, _)) in figure.parts.iter().zip(&gpu.parts) {
                if figure_look::filmed_only(&part.name) {
                    r.remove_skinned_mesh(*mesh);
                }
            }
        }
        self.crowd.figures = Arc::default();
        self.crowd.figures = shed_figures();
    }

    /// Where each of those last acted holds a thing, in their order.
    pub fn grips(&self) -> &[extras::Grip] {
        self.extras.grips()
    }

    /// Where each of these would have its eyes.
    pub fn eyes_of(&self, acted: &[Acted]) -> Vec<Vec3> {
        self.extras.eyes(acted, &self.extras_set())
    }

    fn extras_set(&self) -> extras::Set<'_> {
        extras::Set {
            figures: &self.crowd.figures,
            bones: &self.crowd.bones,
            rest_heads: &self.crowd.rest_heads,
            soles: &self.crowd.soles,
            floors: self.surfaces.as_ref().map(|on| (on, &self.stairs)),
            step: self.rules.step_height,
        }
    }

    /// Before `draw_seen`: who of them the frame shows.
    pub fn act(&mut self, r: &Renderer, acted: &[Acted], now: &Seen) {
        let mut extras = std::mem::take(&mut self.extras);
        let set = self.extras_set();
        let pose = now.pose.of_piece(0);
        let back = self.ship.inverse();
        let indoors = self.indoors.as_ref();
        extras.stand(r, acted, &set, |feet| {
            stands_covered(
                &pose,
                indoors,
                drawing::axes::to_sim(back.transform_point3(feet)),
            )
        });
        self.extras = extras;
    }
}

/// Up to where the water reached on it; all of it once it was nearly under.
fn worn_wet(damp: Damp, walker: Option<&Walker>, height: f32) -> Wet {
    let Some(walker) = walker.filter(|_| damp.amount > 0.0) else {
        return Wet::DRY;
    };
    if damp.reach > SOAKED_THROUGH {
        return Wet::all(damp.amount);
    }
    Wet {
        amount: damp.amount,
        below: walker.feet.y + (damp.reach * height * walker.up.y.max(0.0)),
        sea: false,
    }
}

fn inside_at(then: &Seen, now: &Seen, indoors: Option<&Indoors>, seat: usize, alpha: f64) -> bool {
    let (feet, _) = view::seat_between(then, now, seat, alpha);
    let pose = now.pose.of_piece(now.seats[seat].piece);
    stands_covered(&pose, indoors, sim::Vec3::new(feet.x, feet.y, feet.z))
}

/// Metres over its feet a wall must rise to be met by hands, and past its body it is felt.
const CHEST: f64 = 1.3;
const FELT: f64 = 0.15;
/// The share of its stick, or of a swimmer's look, that must be into a wall for hands on it.
const PRESSED: f64 = 0.5;
/// Metres a second over which it is not stopped but going by, along a wall or round a doorpost.
const STOPPED: f64 = 0.8;

/// Metres a climb stands in from the foot of the ladder it is by: two radii and a railing's give.
const BY_LADDER: f64 = 0.9;
/// Metres her side may stand over the deck climbed to and still be what is climbed over.
const BULWARK: f64 = 1.2;

/// Climbing by no ladder, on her first piece: how high the edge stands over the floor climbed to.
fn climbed_over(now: &Seen, surfaces: &Surfaces, seat: usize, is: &Snapshot) -> Option<f32> {
    let shown = &now.seats[seat];
    if field(is, "climb").as_i32() <= 0 || shown.piece != 0 || shown.up != 0 {
        return None;
    }
    let layout = surfaces.layout();
    let to = field(is, "climb_to").as_vec3();
    let stand = sim::Vec2::new(to.x, to.z);
    let by_ladder = layout.ladders.iter().any(|ladder| {
        let foot = sim::Geometry2D::get_closest_point_to_segment(stand, ladder.from, ladder.to);
        let deck = layout.platforms[ladder.platform as usize].height;
        foot.distance_to(stand) <= BY_LADDER && (deck - to.y).abs() < 0.1
    });
    if by_ladder {
        return None;
    }
    // Within her it is a ledge in a drowned room, no bulwark over it.
    let from_the_sea = !HerSide::holds(layout, shown.feet);
    let bulwark = HerSide::top(layout, shown.feet)
        .map(|top| top - to.y)
        .filter(|over| from_the_sea && (0.0..BULWARK).contains(over));
    Some(bulwark.unwrap_or(0.0) as f32)
}

/// Each seat's lifebuoy held, where `place_rings` draws it; `local`: whose eye, where, and ahead.
fn carried(
    between: Between,
    surfaces: &Surfaces,
    local: Option<(usize, (Vec3, Vec3))>,
    borne: &[f32],
) -> Vec<(usize, HeldRing)> {
    let Between { then, now, alpha } = between;
    if then.snapshot.get("props").is_none() || now.snapshot.get("props").is_none() {
        return Vec::new();
    }
    let props = field(&now.snapshot, "props").as_records();
    let held = PropBody::Held as i32;
    if !(props.iter()).any(|prop| field(prop, "state").as_i32() == held) {
        return Vec::new();
    }
    let borne_up = |seat: usize| Vec3::Y * borne.get(seat).copied().unwrap_or(0.0);
    let own = local.and_then(|(seat, (eye, ahead))| {
        let (at, turn) = view::place(then, now, now.seats.get(seat)?.piece, alpha);
        drawing::loose_view::Own::of(seat, view::matrix(at, turn), eye - borne_up(seat), ahead)
    });
    let rings = drawing::loose_view::rings(
        surfaces.layout(),
        &now.rules,
        &then.snapshot,
        &now.snapshot,
        alpha,
        own,
    );
    let held = rings.into_iter().flatten().filter_map(|ring| {
        let seat = ring.holder.filter(|&seat| seat < now.seats.len())?;
        let (at, turn) = view::place(then, now, now.seats[seat].piece, alpha);
        let held = HeldRing {
            middle: (at + (turn * view::dvec(ring.middle))).as_vec3() + borne_up(seat),
            up: turn.as_quat() * (ring.turn() * Vec3::Y),
            facing: (turn * view::dvec(ring.facing)).as_vec3(),
        };
        Some((seat, held))
    });
    held.collect()
}

/// Metres from a held ring's middle to a palm on its outer edge.
const RING_EDGE: f32 = 0.34;

/// A figure's hands on the ring it holds, left then right, one either side of it.
fn on_ring(ring: &HeldRing) -> [Vec<Reach>; 2] {
    let right = ring.facing.cross(ring.up);
    // Lying on the water before a swimmer it faces up: the fingers still go ahead.
    let lies = ring.facing.y.clamp(0.0, 1.0);
    let ahead = ring.facing.lerp(-ring.up, lies);
    [-1.0, 1.0].map(|side| {
        let out = (right * side * 0.95) + (ring.up * 0.31);
        vec![Reach {
            to: Toward::Point(ring.middle + (out * RING_EDGE)),
            share: 1.0,
            ways: Some([ahead - (out * 0.3), -out]),
            shape: Some("Hang".into()),
            elbow: None,
        }]
    })
}

/// Seconds in which a climber's hands go from its stroke to their first hold.
const HOLD_TAKEN: f32 = 0.12;
/// Metres a climber's hands are apart, and from its edge in to where it will stand: two radii.
const HANDS_APART: f32 = 0.36;
const EDGE_TO_STAND: f32 = 0.8;
/// Metres over its eye a climber's hands take hold at most, and over its feet that they let go by.
const TAKES_HOLD: f32 = 0.2;
const LETS_GO: f32 = 0.2;

/// In the world: a climber's hands on its ladder's rungs by turns, else on the edge it goes over.
fn climbs_by(now: &Seen, surfaces: &Surfaces, stand: &Stand) -> Option<Climbs> {
    use drawing::axes::{point, to_sim};
    let shown = &now.seats[stand.seat];
    if field(&stand.entry, "climb").as_i32() <= 0 || shown.piece != 0 || shown.up != 0 {
        return None;
    }
    let to = field(&stand.entry, "climb_to").as_vec3();
    let (deck, eye) = (to.y as f32, stand.feet.y + drawing::eye::EYE_HEIGHT);
    let ladder = surfaces.ladder_to(to, &now.rules);
    let ahead = ladder.map_or(stand.stands * Vec3::X, |ladder| {
        let outward = surfaces.layout().ladder_outward(ladder);
        point(sim::Vec3::new(-outward.x, 0.0, -outward.y))
    });
    let right = ahead.cross(Vec3::Y);
    let edge = point(to) - (ahead * EDGE_TO_STAND);
    let from = to_sim(edge - (ahead * 0.5));
    let top = deck + surfaces.stands_over(from, to, &now.rules) as f32;
    // Let go once the edge is behind it.
    let short = (((edge - stand.feet).dot(ahead) + 0.35) / 0.3).clamp(0.0, 1.0);
    let hands = [(-0.5, 0.0), (0.5, 1.0)].map(|(side, odd): (f32, f32)| {
        let abreast = stand.feet + (right * side * HANDS_APART);
        let over = abreast + (ahead * (edge - abreast).dot(ahead));
        let y = top.min(eye + TAKES_HOLD);
        let (mut at, mut flat) = (over.with_y(y), 1.0 - ((top - y) / 0.15).min(1.0));
        if let Some(ladder) = ladder {
            let y = eye + drawing::arm_poses::rung_held(deck - eye, odd).0;
            let hangs = surfaces.layout().ladder_at(ladder, f64::from(y));
            let near = sim::Vec2::new(f64::from(abreast.x), f64::from(abreast.z));
            let on = sim::Geometry2D::get_closest_point_to_segment(near, hangs[0], hangs[1]);
            let rung = point(sim::Vec3::new(on.x, f64::from(y), on.y))
                - (ahead * drawing::ship_drawing::LADDER_THICKNESS);
            // From the rungs to what stands at its head, one hand after the other.
            let up = ((eye - top - (0.2 * odd)) / 0.25).clamp(0.0, 1.0);
            (at, flat) = (rung.lerp(over.with_y(top), up), up);
        }
        // Up her side, then palm down over the edge.
        let fingers = Vec3::Y.lerp(ahead, flat);
        let palm = ahead.lerp(Vec3::NEG_Y, flat);
        let turn = |way: Vec3| stand.piece.transform_vector3(way);
        Reach {
            to: Toward::Point(stand.piece.transform_point3(at)),
            share: short * ((at.y - stand.feet.y - LETS_GO) / 0.2).clamp(0.0, 1.0),
            ways: Some([turn(fingers), turn(palm)]),
            shape: ladder.map(|_| "Hang".to_owned()),
            elbow: None,
        }
    });
    Some(Climbs {
        hands,
        over: edge.with_y(top),
        ahead,
    })
}

/// Metres either side of an edge that a climber's feet are lifted over it, and the most they are.
const LIFTS_BY: f32 = 0.45;
const LIFTS_MOST: f32 = 0.6;
const SOLE_OVER: f32 = 0.1;

impl Climbs {
    /// An ankle's place, its foot lifted over the edge as it goes by.
    fn lifted(&self, ankle: Vec3) -> Vec3 {
        let off = (ankle - self.over).dot(self.ahead).abs();
        let need = self.over.y + SOLE_OVER - ankle.y;
        if off >= LIFTS_BY || need <= 0.0 {
            return ankle;
        }
        let near = ((LIFTS_BY - off) / (LIFTS_BY * 0.6)).min(1.0);
        // Hung far under it, on the rungs still, a foot is not yet on its way over.
        let far = ((LIFTS_MOST * 1.5 - need) / (LIFTS_MOST * 0.5)).clamp(0.0, 1.0);
        ankle + (Vec3::Y * need.min(LIFTS_MOST) * near * far)
    }
}

/// The wall, shut door or her side that a seat walks or swims at, on her first piece.
fn walked_at(between: Between, surfaces: &Surfaces, seat: usize, is: &Snapshot) -> Option<Wall> {
    let Between { then, now, alpha } = between;
    let shown = &now.seats[seat];
    let swims = shown.body == PlayerBody::Swimming;
    let on_her = (swims || shown.body == PlayerBody::Grounded) && shown.piece == 0 && shown.up == 0;
    if !on_her || shown.vel.length() > STOPPED {
        return None;
    }
    let stick = field(is, "last_input").as_ints();
    let most = f64::from(sim::input_frame::InputFrame::AXIS_MAX);
    let stick = sim::Vec2::new(f64::from(stick[0]) / most, f64::from(stick[1]) / most);
    // Treading water, or held there by a current, it keeps itself off the wall it looks at.
    let way = if swims && stick == sim::Vec2::ZERO {
        sim::Vec2::new(shown.facing.cos(), shown.facing.sin())
    } else {
        stick
    };
    let (feet, _) = view::seat_between(then, now, seat, alpha);
    let radius = now.rules.body_radius + FELT;
    let body = ObstacleBody {
        ship_point: sim::Vec3::new(feet.x, feet.y, feet.z),
        radius,
        body_height: now.rules.body_height,
        step: CHEST,
        except_prop: Surfaces::NONE,
        crawl_height: now.rules.crawl_height,
        crawl_reach: -1.0,
        there: true,
    };
    let into = |contact: &Contact| -contact.normal.dot(way);
    let mut met = surfaces.obstacle_contacts(&body, None);
    if swims {
        met.extend(surfaces.her_side(body.ship_point, radius, CHEST, body.body_height));
    }
    let met = met.iter().max_by(|a, b| into(a).total_cmp(&into(b)))?;
    let (_, turn) = view::place(then, now, shown.piece, alpha);
    (into(met) > PRESSED).then(|| Wall {
        toward: (turn * glam::DVec3::new(met.normal.x, 0.0, met.normal.y)).as_vec3(),
        away: (radius - met.depth) as f32,
    })
}

/// Its own arms are lit where its eye is: a swimmer's feet hang in another space as she heels.
fn eye_inside(
    (then, now): (&Seen, &Seen),
    indoors: Option<&Indoors>,
    seat: usize,
    alpha: f64,
    eye: Vec3,
) -> bool {
    let piece = now.seats[seat].piece;
    let (at, turn) = view::place(then, now, piece, alpha);
    let in_her = turn.inverse() * (eye.as_dvec3() - at);
    let at = sim::Vec3::new(in_her.x, in_her.y, in_her.z);
    covered(&now.pose.of_piece(piece), indoors, at)
}

/// Her surfaces, her grand stairs, what lies on her decks, her faces' sorting: made off the frame.
type Ground = (Surfaces, (Grand, Underfoot), Option<Indoors>);

/// Lit as her inside is, by her lamps: as her faces there are sorted (`drawing::cover`).
pub(crate) fn covered(
    pose: &sim::ship_pose::ShipPose,
    indoors: Option<&Indoors>,
    at: sim::Vec3,
) -> bool {
    !pose.levels.is_empty() && drawing::cover::inside(indoors, pose.cells.as_deref(), at)
}

/// Metres: a deck is the top of the cell below it, so feet on it fall either side by a rounding.
const COVER_OVER_FEET: f64 = 0.5;

/// Whether what stands at `feet` is under cover, read clear of the deck it stands on.
pub(crate) fn stands_covered(
    pose: &sim::ship_pose::ShipPose,
    indoors: Option<&Indoors>,
    feet: sim::Vec3,
) -> bool {
    covered(
        pose,
        indoors,
        feet + sim::Vec3::new(0.0, COVER_OVER_FEET, 0.0),
    )
}

/// Each body and its head moved by its seat's metres of `lifts`, in its piece's space.
fn ride_steps(stands: &mut [Stand], heads: &mut [Head], lifts: &[Vec3]) {
    for stand in stands {
        let lift = lifts.get(stand.seat).copied().unwrap_or(Vec3::ZERO);
        if lift == Vec3::ZERO {
            continue;
        }
        stand.feet += lift;
        if let Some(head) = heads.iter_mut().find(|head| head.seat == stand.seat) {
            head.at += stand.piece.transform_vector3(lift);
        }
    }
}

/// Heads include `hidden`'s; a body the eye is inside is not stood: it would fill the view.
fn stands(
    between: Between,
    rules: &BrawlRules,
    count: usize,
    hidden: Option<usize>,
    borne: &[f32],
    eye: Option<Vec3>,
    indoors: Option<&Indoors>,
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
        let own = Some(seat) == hidden;
        let turned = seat_place::stands(shown.up, facing);
        if !own
            && eye.is_some_and(|eye| {
                drawing::eye::inside_body(
                    eye,
                    world,
                    piece
                        .transform_vector3(turned * Vec3::Y)
                        .normalize_or(Vec3::Y),
                    rules.body_radius as f32,
                    rules.body_height as f32,
                )
            })
        {
            continue;
        }
        let piece_pose = now.pose.of_piece(shown.piece);
        let sim_feet = sim::Vec3::new(feet.x, feet.y, feet.z);
        let inside = stands_covered(&piece_pose, indoors, sim_feet);
        let mut sea = seat_place::sea_over(
            &piece_pose,
            shown.up,
            sim_feet,
            rules.swim_depth,
            rules.body_height,
        );
        if shown.body == PlayerBody::Swimming {
            sea += borne.get(seat).copied().unwrap_or(0.0);
        }
        let on_her = shown.piece <= 0 && shown.up == Up::Deck as i32;
        stands.push(Stand {
            seat,
            piece,
            feet: feet.as_vec3(),
            stands: turned,
            entry,
            sea,
            inside,
            up: (turn.inverse() * glam::DVec3::Y).as_vec3(),
            held: on_her && shown.body == PlayerBody::Grounded,
            swims: on_her && shown.body == PlayerBody::Swimming,
            own,
            ring: None,
            climbs: None,
        });
    }
    (stands, heads)
}

/// `OceanSettings::height_at` with the waves' list made once a frame, not at each place.
pub fn swell(waves: &[Wave], xz: Vec2, clock: f32) -> f32 {
    waves
        .iter()
        .map(|w| w.amplitude * (w.k * w.dir.dot(xz) - w.omega * clock + w.phase).sin())
        .sum()
}

fn bend_spine(skeleton: &Skeleton, bones: &Bones, by: Quat, pose: &mut [Trs]) {
    let share = 1.0 / bones.spine.len().max(1) as f32;
    for &node in &bones.spine {
        turn_at(skeleton, pose, node, Quat::IDENTITY.slerp(by, share));
    }
}

/// Its clip's throw, a blow's recoil and its lean off the world's `up` add up to what a back bends.
fn hold_back(
    (skeleton, bones, rest_head): (&Skeleton, &Bones, Quat),
    up: Vec3,
    pose: &mut [Trs],
    globals: &mut Vec<Mat4>,
) {
    let (Some(neck), Some(&hips)) = (bones.neck, bones.spine.first()) else {
        return;
    };
    let leans = (-figure_sway::thrown_back(up)).max(0.0);
    let mut thrown = |pose: &[Trs]| {
        globals_into(skeleton, pose, globals);
        let at = |node: usize| globals[node].w_axis.truncate();
        figure_sway::thrown_back(at(neck) - at(hips))
    };
    let was = thrown(pose);
    let most = figure_sway::bends_back(was + leans) - leans;
    let mut over = was - most;
    // Shared down the spine, a turn moves the neck by less than itself.
    for _ in 0..4 {
        if over < 1e-3 {
            break;
        }
        bend_spine(skeleton, bones, Quat::from_rotation_x(over), pose);
        over = thrown(pose) - most;
    }
    globals_into(skeleton, pose, globals);
    let marks = marks_of(globals, bones, rest_head);
    let was = figure_sway::thrown_back(marks.crown() - marks.neck);
    let over = was + leans - figure_sway::head_goes_back(was + leans);
    if over > 1e-3 {
        turn_at(skeleton, pose, neck, Quat::from_rotation_x(over));
    }
}

/// At `wanted` at once if it is held further, else let go by no more than `ease`.
fn held_or_eased(was: Vec3, wanted: Vec3, ease: f32) -> Vec3 {
    if wanted.length_squared() >= was.length_squared() || was.distance(wanted) <= ease {
        wanted
    } else {
        was + (wanted - was).normalize() * ease
    }
}

/// Metres between two crowns, and the most a head gives another of that.
const HEADS_APART: f32 = 0.3;
const MOST_GIVEN: f32 = 0.28;

/// Metres a second a head moves out of another's way, and back.
const GIVES_AT: f32 = 4.0;

/// Metres between two bodies' feet past which their heads never meet.
const HEADS_REACH: f32 = 1.8;

/// Half the level way two heads must part, back toward its own `feet` from the other's.
fn parted(feet: [Vec3; 2], crowns: [Vec3; 2]) -> Vec3 {
    let Some(back) = (feet[0] - feet[1]).with_y(0.0).try_normalize() else {
        return Vec3::ZERO;
    };
    let over = crowns[0] - crowns[1];
    let along = over.dot(back);
    let left = HEADS_APART * HEADS_APART - (over.length_squared() - along * along);
    if left <= 0.0 {
        return Vec3::ZERO;
    }
    back * ((left.sqrt() - along) * 0.5).clamp(0.0, MOST_GIVEN)
}

/// Metres between two bodies' feet past which an arm of one never meets the other.
const ARMS_REACH: f32 = 2.0;

/// The most a hand is moved back out of a body: past that it is reaching round it.
const MOST_OUT: f32 = 0.6;

/// The level way back toward `feet` that has `joint` out of a body's hips, neck and crown by `off`.
fn out_of_body(feet: Vec3, joint: Vec3, off: f32, &[hips, neck, crown]: &[Vec3; 3]) -> Vec3 {
    let (low, high, round) = if joint.y < neck.y {
        (hips, neck, TRUNK_ROUND)
    } else {
        (neck, crown, HEAD_ROUND)
    };
    if joint.y < hips.y - off || joint.y > crown.y + off {
        return Vec3::ZERO;
    }
    let share = (joint.y - low.y) / (high.y - low.y).max(1e-3);
    let middle = low.lerp(high, share.clamp(0.0, 1.0));
    let Some(back) = (feet - middle).with_y(0.0).try_normalize() else {
        return Vec3::ZERO;
    };
    let over = (joint - middle).with_y(0.0);
    let along = over.dot(back);
    let left = (round + off).powi(2) - (over.length_squared() - along * along);
    if left <= 0.0 {
        return Vec3::ZERO;
    }
    let out = left.sqrt() - along;
    back * if out > MOST_OUT { 0.0 } else { out.max(0.0) }
}

/// Its back bent till its crown is where `held` has it, `past` upright at most: by what, and it.
fn hold_crown(
    (skeleton, bones, rest_head): (&Skeleton, &Bones, Quat),
    figure: Mat4,
    (held, past): (impl Fn(Vec3) -> Vec3, f32),
    pose: &mut [Trs],
    globals: &mut Vec<Mat4>,
) -> (Vec3, Vec3) {
    let mut over_hips = |pose: &[Trs]| {
        globals_into(skeleton, pose, globals);
        let crown = figure.transform_point3(marks_of(globals, bones, rest_head).crown());
        let hips = bones.spine.first().map_or(Vec3::ZERO, |&hips| {
            figure.transform_point3(globals[hips].w_axis.truncate())
        });
        (crown, crown - hips)
    };
    let (mut crown, mut leant) = over_hips(pose);
    let unbent = held(crown);
    let Some(way) = unbent.try_normalize() else {
        return (Vec3::ZERO, crown);
    };
    let to = (leant.dot(way) + unbent.length()).min(past);
    let (_, turned, _) = figure.to_scale_rotation_translation();
    let axis = turned.inverse() * Vec3::Y.cross(way);
    // Shared down the spine, a turn moves the crown by less than itself.
    for _ in 0..4 {
        let short = to - leant.dot(way);
        if short < 5e-3 {
            break;
        }
        let angle = (short / leant.y.max(LEAST_BACK)).min(1.0);
        bend_spine(skeleton, bones, Quat::from_axis_angle(axis, angle), pose);
        (crown, leant) = over_hips(pose);
    }
    (unbent, crown)
}

/// Turns in the figure's own space: the back's shared down the spine, the head's with the neck.
pub fn bend_into(skeleton: &Skeleton, bones: &Bones, bend: &Bend, pose: &mut [Trs]) {
    if *bend == Bend::default() {
        return;
    }
    bend_spine(skeleton, bones, bend.spine, pose);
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

/// Hems down the world on her feet, down her legs afloat; a leg let down is `planted` again.
pub(crate) fn hang_skirt(
    skeleton: &Skeleton,
    bones: &Bones,
    (world, afloat): (Mat4, bool),
    planted: impl FnOnce(&mut [Trs], &mut Vec<Mat4>),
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
    let mut posed = drawing::skirt_hang::Posed {
        origin: at(first),
        hems: &hems,
        legs: legs.map(at),
        scale: (world * globals[first]).y_axis.truncate().length(),
    };
    let (_, turn, _) = world.to_scale_rotation_translation();
    let back = turn.inverse();
    let tucked = match afloat {
        true => [[Quat::IDENTITY; 2]; 2],
        false => drawing::skirt_hang::tuck(&posed),
    };
    if tucked != [[Quat::IDENTITY; 2]; 2] {
        for (leg, by) in legs.chunks(3).zip(tucked) {
            turn_at(skeleton, pose, leg[0], back * by[0] * turn);
            turn_at(skeleton, pose, leg[1], back * by[1] * turn);
        }
        planted(pose, globals);
        globals_into(skeleton, pose, globals);
        posed.legs = legs.map(|node| world.transform_point3(globals[node].w_axis.truncate()));
    }
    for (&(bone, _), by) in skirt.iter().zip(drawing::skirt_hang::hang(&posed, afloat)) {
        turn_at(skeleton, pose, bone, back * by * turn);
    }
}

/// Metres an ankle stands over its sole, whatever a figure's rest says.
const SOLE_LEAST: f32 = 0.04;
const SOLE_MOST: f32 = 0.15;

/// Metres a foot may lie under her floor and be left there.
const FOOT_SLACK: f32 = 0.005;

/// Shares of its way in under the body a foot goes for each metre it is lifted, and at most.
const DRAWN_IN: f32 = 2.0;
const MOST_DRAWN_IN: f32 = 0.3;

/// Holds for `plant_feet` a foot that comes in as it comes up, else its knee is out of the cloth.
fn drawn_in(under: Vec3) -> impl Fn([Vec3; 2], [Option<f32>; 2]) -> [Vec3; 2] {
    move |ankles, over| {
        [0, 1].map(|leg| {
            let lifted = over[leg].map_or(0.0, |over| (-over).max(0.0));
            let share = (lifted * DRAWN_IN).min(MOST_DRAWN_IN);
            ankles[leg] + (under - ankles[leg]).with_y(0.0) * share
        })
    }
}

/// Each foot where `hold` has it and no lower than her floor, its knee ahead, its sole as it was.
pub(crate) fn plant_feet(
    skeleton: &Skeleton,
    bones: &Bones,
    (on_her, ahead): (Mat4, Vec3),
    (sole, mut hold): (f32, impl FnMut([Vec3; 2], [Option<f32>; 2]) -> [Vec3; 2]),
    floor: impl Fn(Vec3) -> Option<f32>,
    pose: &mut [Trs],
    globals: &mut Vec<Mat4>,
) {
    globals_into(skeleton, pose, globals);
    let (scale, turn, _) = on_her.to_scale_rotation_translation();
    let back = turn.inverse();
    let sole = sole * scale.y;
    let ankles = bones.feet.map(|foot| {
        let at = foot.map_or(Vec3::ZERO, |foot| globals[foot].w_axis.truncate());
        on_her.transform_point3(at)
    });
    let over = ankles.map(|ankle| floor(ankle).map(|floor| ankle.y - floor - sole));
    let raised = [0, 1].map(|leg| {
        let under = over[leg].map_or(0.0, |over: f32| over.min(0.0));
        ankles[leg] - Vec3::Y * under
    });
    let goals = hold(raised, over);
    for leg in 0..2 {
        let (Some(thigh), Some(shin), Some(foot)) =
            (bones.legs[leg], bones.shins[leg], bones.feet[leg])
        else {
            continue;
        };
        let at = |node: usize| on_her.transform_point3(globals[node].w_axis.truncate());
        let (hip, knee, ankle) = (at(thigh), at(shin), ankles[leg]);
        let least = floor(goals[leg]).map_or(f32::MIN, |floor| floor + sole);
        let goal = goals[leg].with_y(goals[leg].y.max(least));
        if goal.distance(ankle) <= FOOT_SLACK {
            continue;
        }
        let (first, second) = drawing::arm_reach::reach(hip, knee, ankle, goal, knee + ahead * 0.3);
        turn_at(skeleton, pose, thigh, back * first * turn);
        turn_at(skeleton, pose, shin, back * second * turn);
        turn_at(
            skeleton,
            pose,
            foot,
            back * (second * first).inverse() * turn,
        );
    }
}

/// Metres from a wrist to its fingertips, in a figure's file.
const HAND: f32 = 0.17;

/// Metres an ankle and a shoulder are kept off a wall, and from an ankle up to its knee.
const ANKLE_OFF: f32 = 0.08;
const SHOULDER_OFF: f32 = 0.03;
const TO_KNEE: f32 = 0.4;

/// Metres a fingertip, a wrist and an elbow are kept off a wall.
const TIP_OFF: f32 = 0.02;
const WRIST_OFF: f32 = 0.05;
const ELBOW_OFF: f32 = 0.06;

/// Metres aside a hand goes for each it is held back, and at most.
const SPREADS: f32 = 0.6;
const MOST_SPREAD: f32 = 0.18;

/// How far out a folded arm's elbow goes for each metre down.
const ELBOW_OUT: f32 = 1.5;

/// Metres a hand is held back by at which its elbow is all the way there.
const FOLDS_BY: f32 = 0.08;

/// Halvings to find how far out of a wall an elbow has to go.
const ELBOW_TRIES: usize = 4;

/// Each arm bent so that no hand or elbow of it is past a wall, by `held`'s level moves.
fn hold_arms(
    skeleton: &Skeleton,
    bones: &Bones,
    on_her: Mat4,
    held: impl Fn(Vec3, f32) -> Vec3,
    (eased, ease): (&mut [Vec3; 2], f32),
    pose: &mut [Trs],
    globals: &mut Vec<Mat4>,
) {
    globals_into(skeleton, pose, globals);
    let (scale, turn, _) = on_her.to_scale_rotation_translation();
    let back = turn.inverse();
    for side in 0..2 {
        let (Some(upper), Some(fore), Some(hand)) =
            (bones.arms[side], bones.forearms[side], bones.hands[side])
        else {
            continue;
        };
        let at = |node: usize| on_her.transform_point3(globals[node].w_axis.truncate());
        let (shoulder, elbow, wrist) = (at(upper), at(fore), at(hand));
        let along = on_her.transform_vector3(globals[hand].y_axis.truncate());
        let tip = wrist + along.normalize_or_zero() * HAND * scale.y;
        // Held back toward the body's middle, two hands would meet before its face.
        let aside = turn * if side == 0 { Vec3::X } else { Vec3::NEG_X };
        let by_tip = held(tip, TIP_OFF);
        let apart = aside * (by_tip.length() * SPREADS).min(MOST_SPREAD);
        let by_tip = apart + held(tip + apart, TIP_OFF);
        let wanted = by_tip + held(wrist + by_tip, WRIST_OFF);
        let moved = held_or_eased(eased[side], wanted, ease);
        eased[side] = moved;
        let goal = wrist + moved;
        // A straight arm says nothing of where its elbow goes: out and down, as in a press-up.
        let (down, behind) = (turn * Vec3::NEG_Y, turn * Vec3::NEG_Z);
        let own = (elbow - shoulder).normalize_or(down);
        let bent = |to: Vec3, share: f32| {
            let hint = shoulder + own.lerp(to, share);
            drawing::arm_reach::reach(shoulder, elbow, wrist, goal, hint)
        };
        let past_by = |to: Vec3, share: f32| {
            let at = shoulder + bent(to, share).0 * (elbow - shoulder);
            held(at, ELBOW_OFF).length()
        };
        let mut out = (down + aside * ELBOW_OUT).normalize();
        let mut share = (moved.length() / FOLDS_BY).min(1.0);
        if past_by(out, share) > 1e-3 {
            // With a wall at its side there is no out: behind it, then under it, then ahead.
            let mut least = past_by(out, 1.0);
            for way in [behind + aside, behind, Vec3::ZERO, -behind] {
                let to = (down + way * ELBOW_OUT).normalize();
                if least < 1e-3 {
                    break;
                }
                let past = past_by(to, 1.0);
                if past < least {
                    (out, least) = (to, past);
                }
            }
        }
        let bent = |share: f32| bent(out, share);
        let clear = |share: f32| past_by(out, share) < 1e-3;
        if !clear(share) {
            let (mut past, mut free) = (share, 1.0);
            for _ in 0..ELBOW_TRIES {
                let middle = (past + free) * 0.5;
                if clear(middle) {
                    free = middle;
                } else {
                    past = middle;
                }
            }
            share = free;
        }
        if share < 1e-3 {
            continue;
        }
        let (first, second) = bent(share);
        turn_at(skeleton, pose, upper, back * first * turn);
        turn_at(skeleton, pose, fore, back * second * turn);
        turn_at(
            skeleton,
            pose,
            hand,
            back * (second * first).inverse() * turn,
        );
    }
}

/// `by` is in the figure's own space; all under the node turns with it.
pub(crate) fn turn_at(skeleton: &Skeleton, pose: &mut [Trs], node: usize, by: Quat) {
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

/// `FigureLook::skin`'s six: a man's young, grown and old, then a woman's.
struct Skins {
    by_set: HashMap<String, shoal_render::TextureHandle>,
    /// How what the film's people wear is folded (tools/figures/film_folds.py).
    folds: Option<shoal_render::TextureHandle>,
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
        let folds = ImageSource::new(textures.join("garment_folds/folds.png"), TexRole::Orm);
        let folds =
            match bake::load_or_bake_images(&[folds], &default_cache_dir(), BakeOptions::default())
            {
                Ok(baked) => baked.first().map(|t| bake::upload_texture(t, r)),
                Err(e) => {
                    log::warn!("how clothes fold: {e}; the film's drawn pressed flat");
                    None
                }
            };
        Skins { by_set, folds }
    }
}

fn skin_map(dir: &std::path::Path) -> std::path::PathBuf {
    ["jpg", "png"]
        .iter()
        .map(|x| dir.join(format!("base_color.{x}")))
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join("base_color.jpg"))
}

pub fn skin_set<'a>(sets: &'a [String], look: &FigureLook) -> Option<&'a str> {
    if sets.is_empty() {
        return None;
    }
    let at = (look.skin.max(0) as usize).min(sets.len() - 1);
    Some(sets[at].as_str())
}

/// Figure, material index, skin set, tint bits, shading: seats alike share, drawn together.
type Dressing = (usize, usize, Option<String>, [u32; 4], String);

/// Tints are gamma, as Unity's, so made linear.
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
            let slot = figure.materials[index].name.as_str();
            let metres = figure_shading::metres_a_unit(part);
            // The film's people are seen from nearer than a match ever shows one.
            let folds = skins.folds.filter(|_| look.costume.is_some());
            let shading = figure_shading::dressed(look, slot, metres, folds);
            let material = &figure.materials[index].look;
            let skin = skin_set(&material.skins, look)
                .and_then(|set| skins.by_set.get(set).map(|texture| (set, *texture)));
            let tint = material
                .tint_slot
                .as_deref()
                .map(|slot| drawing::maths::linear(look.tint(slot)))
                .or_else(|| (slot == figure_look::SKIN_SLOT).then_some(look.complexion));
            if skin.is_none() && tint.is_none() && shading == Shading::Standard {
                return *own;
            }
            let key = (
                which,
                index,
                skin.map(|(set, _)| set.to_owned()),
                tint.unwrap_or(glam::Vec4::ONE).to_array().map(f32::to_bits),
                format!("{shading:?}"),
            );
            *made.entry(key).or_insert_with(|| {
                let mut desc = r.material_desc(*own).clone();
                if let Some((_, texture)) = skin {
                    desc.base_color_tex = Some(texture);
                }
                if let Some(tint) = tint {
                    let tint = glam::Vec4::new(tint.x, tint.y, tint.z, 1.0);
                    // With no map the tint is the colour itself; the file's grey stood in for it.
                    desc.base_color = match desc.base_color_tex {
                        Some(_) => desc.base_color * tint,
                        None => tint,
                    };
                }
                desc.shading = shading;
                r.add_material(&desc)
            })
        })
        .collect()
}

/// None for a part the face (`FigureLook::face`) leaves as it is.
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

/// Each baked once for every seat with that figure and face.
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

/// A node's turn in the figure's own space.
fn turn_of(skeleton: &Skeleton, pose: &[Trs], node: usize) -> Quat {
    let above = std::iter::successors(skeleton.parents[node], |&up| skeleton.parents[up]);
    above.fold(pose[node].r, |turn, up| pose[up].r * turn)
}

/// Hips and legs by a mix of their own, turned to their left; the back over them faces as it did.
fn over_legs(
    figure: &Figure,
    bones: &Bones,
    (legs, turned): (&[drawing::seat_figure::ClipPlay], f32),
    pose: &mut Vec<Trs>,
    blended: &mut [Trs],
) {
    let Some(&back) = bones.spine.first() else {
        return;
    };
    let turn = turn_of(&figure.skeleton, blended, back);
    let mut lower = Vec::new();
    blend(figure, legs, pose, &mut lower);
    for ((into, from), upper) in blended.iter_mut().zip(lower).zip(&bones.upper) {
        if !upper {
            *into = from;
        }
    }
    let Some(hips) = figure.skeleton.parents[back] else {
        return;
    };
    turn_at(
        &figure.skeleton,
        blended,
        hips,
        Quat::from_rotation_y(turned),
    );
    let under = turn_of(&figure.skeleton, blended, hips);
    blended[back].r = (under.inverse() * turn).normalize();
}

/// Nodes come parents first.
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

/// `Skeleton::palette` with its scratch kept between calls.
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
    use std::sync::OnceLock;

    /// `assets/figures` by file name, in the crowd's order, without pictures: read once.
    pub(crate) fn filed_figures() -> &'static [(String, Figure)] {
        static FILED: OnceLock<Vec<(String, Figure)>> = OnceLock::new();
        FILED.get_or_init(|| {
            figure_paths()
                .iter()
                .map(|path| {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let figure = shoal_asset::figure::load_figure_meshes(path)
                        .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                    (name, figure)
                })
                .collect()
        })
    }

    /// Hips at 0.9 m over a leg that hangs straight down to an ankle 0.1 m up, twice.
    fn legged() -> (Skeleton, Bones) {
        let names = [
            "hips", "thigh_l", "calf_l", "foot_l", "thigh_r", "calf_r", "foot_r",
        ];
        let down = |by: f32| Trs {
            t: Vec3::new(0.0, -by, 0.0),
            ..Trs::default()
        };
        let hip = |side: f32| Trs {
            t: Vec3::new(0.0, 0.0, side),
            ..Trs::default()
        };
        let hips = Trs {
            t: Vec3::new(0.0, 0.9, 0.0),
            ..Trs::default()
        };
        let skeleton = Skeleton {
            names: names.iter().map(|n| n.to_string()).collect(),
            parents: vec![None, Some(0), Some(1), Some(2), Some(0), Some(4), Some(5)],
            rest: vec![
                hips,
                hip(-0.1),
                down(0.4),
                down(0.4),
                hip(0.1),
                down(0.4),
                down(0.4),
            ],
            joint_nodes: Vec::new(),
            inverse_bind: Vec::new(),
        };
        let bones = Bones::of(&skeleton);
        (skeleton, bones)
    }

    #[test]
    fn a_foot_under_her_floor_is_lifted_onto_it_and_the_other_left() {
        let (skeleton, bones) = legged();
        let mut pose = skeleton.rest.clone();
        let mut globals = Vec::new();
        let floor = |foot: Vec3| Some(if foot.z < 0.0 { 0.3 } else { -0.2 });
        plant_feet(
            &skeleton,
            &bones,
            (Mat4::IDENTITY, Vec3::X),
            (0.1, |ankles, _| ankles),
            floor,
            &mut pose,
            &mut globals,
        );

        globals_into(&skeleton, &pose, &mut globals);
        let at = |node: usize| globals[node].w_axis.truncate();
        assert!(
            (at(3) - Vec3::new(0.0, 0.4, -0.1)).length() < 1e-3,
            "{}",
            at(3)
        );
        assert!(at(2).x > 0.2, "its knee bends ahead: {}", at(2));
        let sole = globals[3].transform_vector3(Vec3::Y);
        assert!(
            (sole - Vec3::Y).length() < 1e-3,
            "its sole is turned: {sole}"
        );
        assert_eq!(pose[4..], skeleton.rest[4..]);
    }

    /// Root, hips and a nodding head; a body, its LOD1, a cap and a bowler.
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

    /// Ahead of the eye down -Z, the first `behind` of them behind it.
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
                    swims: false,
                    own: false,
                    ring: None,
                    climbs: None,
                }
            })
            .collect()
    }

    #[test]
    fn a_rings_holder_has_a_palm_on_either_side_of_it() {
        let ring = HeldRing {
            middle: Vec3::new(0.0, 1.12, 0.32),
            up: Vec3::Y,
            facing: Vec3::Z,
        };
        for figure in readied_figures().iter() {
            let bones = Bones::of(&figure.skeleton);
            let mut pose = figure.skeleton.rest.clone();
            let head = (Vec3::Y * HEAD, Quat::IDENTITY);
            let reaches = on_ring(&ring);
            grasp::bring(
                (figure, &bones),
                (Mat4::IDENTITY, head),
                &reaches,
                &[],
                &mut pose,
            );
            let mut globals = Vec::new();
            globals_into(&figure.skeleton, &pose, &mut globals);
            let [left, right] = grasp::palms(&bones, &globals).map(|palm| palm.at - ring.middle);
            assert!(left.x > 0.3 && right.x < -0.3, "{left} {right}");
            for palm in [left, right] {
                assert!((palm.length() - RING_EDGE).abs() < 0.01, "{palm}");
            }
        }
    }

    fn eye() -> Eye {
        Eye::new(
            Vec3::new(0.0, 1.6, 0.0),
            Vec3::NEG_Z,
            70f32.to_radians(),
            16.0 / 9.0,
        )
    }

    fn aboard(ship: &str) -> sim::match_sim::MatchSim {
        let args = sim::match_args::MatchArgs::parse(&[
            format!("--ship={ship}"),
            "--seed=1".to_owned(),
            "--seats=6".to_owned(),
            format!("--data={}", bots::data_root()),
        ]);
        let config = sim::match_args::RunMatch::chosen_config(&args, &mut Vec::new())
            .expect("a match aboard her");
        sim::match_sim::MatchSim::create(&config)
    }

    #[test]
    fn a_seat_walks_at_the_wall_that_stops_it_and_at_nothing_it_passes() {
        let sim = aboard("trawler");
        let surfaces = sim.surfaces.borrow();
        let met = |x: f64, stick: [i32; 2], speed: f64| {
            let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
            seen.rules = Arc::clone(&sim.config.rules);
            seen.seats[0].feet = sim::Vec3::new(x, 2.3, 0.0);
            seen.seats[0].vel = sim::Vec3::new(0.0, 0.0, speed);
            let mut seat = PlayerState::new(0);
            seat.last_move = sim::vec2i::Vec2i::new(stick[0], stick[1]);
            let between = Between {
                then: &seen,
                now: &seen,
                alpha: 1.0,
            };
            walked_at(between, &surfaces, 0, &seat.to_dict())
        };
        // The wheelhouse's after wall faces forward at x -7.9.
        let wall = met(-7.5, [-127, 0], 0.0).expect("the wall it walks at");
        assert!(wall.toward.distance(Vec3::X) < 1e-3, "{wall:?}");
        assert!((wall.away - 0.4).abs() < 1e-3, "{wall:?}");
        assert_eq!(met(-7.5, [0, 0], 0.0), None, "it stands by it");
        assert_eq!(met(-7.5, [127, 0], 0.0), None, "it walks off");
        assert_eq!(met(-7.5, [-90, 90], 2.0), None, "it goes along it");
        assert_eq!(met(-7.2, [-127, 0], 0.0), None, "it is not there yet");
    }

    /// Up the ferry's ladder at x -26.5, then over the railing at its head.
    #[test]
    fn a_climbers_hands_are_on_the_rungs_then_on_the_rail_its_feet_go_over() {
        let sim = aboard("ferry");
        let surfaces = sim.surfaces.borrow();
        let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
        let deck = 4.8;
        let mut seat = PlayerState::new(0);
        seat.body = PlayerBody::Swimming;
        (seat.climb_left, seat.climb_to) = (20, sim::Vec3::new(-26.5, deck, 5.6));
        let drawn = |feet: Vec3| {
            let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
            seen.rules = Arc::clone(&sim.config.rules);
            let mut crowd = Crowd::new(figures.clone(), 1, rules());
            let mut stands = row(1, 0);
            stands[0].entry = Arc::new(seat.to_dict());
            stands[0].feet = feet;
            stands[0].stands = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            stands[0].climbs = climbs_by(&seen, &surfaces, &stands[0]);
            for _ in 0..60 {
                crowd.pose_on(&stands, &[], None, 1.0 / 60.0, None, None);
            }
            let (marks, at) = (crowd.marks[0].unwrap(), crowd.placed()[0].transform);
            let world = |ends: [Vec3; 2]| ends.map(|end| at.transform_point3(end));
            (
                world(marks.hands),
                world(marks.feet),
                stands[0].climbs.clone(),
            )
        };
        let rail = deck as f32 + sim.config.rules.railing_height as f32;
        for at in 0..12 {
            let feet = Vec3::new(-26.5, -1.0 + (0.31 * at as f32), 7.3);
            let (hands, _, climbs) = drawn(feet);
            for (hand, reach) in hands.iter().zip(&climbs.unwrap().hands) {
                let Toward::Point(rung) = reach.to else {
                    unreachable!()
                };
                let off = hand.distance(rung);
                assert!(off < 0.14, "{at}: a hand {off} m off its rung at {rung}");
            }
        }
        // As the body goes over the railing, 35 cm under its top as the sim has it.
        let (_, feet, climbs) = drawn(Vec3::new(-26.5, rail - 0.35, 6.4));
        assert!(
            (climbs.unwrap().over.y - rail).abs() < 1e-4,
            "it goes over it"
        );
        for foot in feet {
            assert!(foot.y > rail, "a foot {} m under the rail", rail - foot.y);
        }
        let (hands, _, _) = drawn(Vec3::new(-26.5, rail - 0.9, 6.8));
        for hand in hands {
            let off = hand.y - rail;
            assert!(off.abs() < 0.15, "a hand {off} m over it");
        }
    }

    #[test]
    fn a_swimmer_that_her_side_stops_is_at_it_and_a_seat_in_the_air_is_not() {
        let sim = aboard("tug");
        let surfaces = sim.surfaces.borrow();
        let looking = |z: f64, body: PlayerBody, stick: i32, facing: f64| {
            let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
            seen.rules = Arc::clone(&sim.config.rules);
            seen.seats[0].feet = sim::Vec3::new(-7.0, -2.0, z);
            seen.seats[0].vel = sim::Vec3::ZERO;
            seen.seats[0].body = body;
            seen.seats[0].facing = facing;
            let mut seat = PlayerState::new(0);
            seat.last_move = sim::vec2i::Vec2i::new(0, stick);
            let between = Between {
                then: &seen,
                now: &seen,
                alpha: 1.0,
            };
            walked_at(between, &surfaces, 0, &seat.to_dict())
        };
        let met = |z: f64, body: PlayerBody| looking(z, body, 127, 0.0);
        // In from the open sea, to where her side first is in reach.
        let reached = (0..400)
            .map(|step| -8.0 + (f64::from(step) * 0.01))
            .find_map(|z| met(z, PlayerBody::Swimming).map(|wall| (z, wall)));
        let (z, wall) = reached.expect("her side");
        assert!(wall.toward.z < -0.8, "{wall:?}");
        assert!((wall.away - 0.55).abs() < 0.03, "{wall:?}");
        assert_eq!(met(z - 0.5, PlayerBody::Swimming), None, "open water");
        assert_eq!(met(z, PlayerBody::Airborne), None, "in the air");
        let at_it = std::f64::consts::FRAC_PI_2;
        let off_it = -at_it;
        let held = |stick, facing| looking(z, PlayerBody::Swimming, stick, facing);
        assert!(held(0, at_it).is_some(), "treading water, its face to her");
        assert_eq!(held(0, off_it), None, "its back to her");
        assert_eq!(held(-127, at_it), None, "it swims off");
        let stood = looking(z, PlayerBody::Grounded, 0, at_it);
        assert_eq!(stood, None, "a seat on its feet stands by a wall");
    }

    /// The tug's bulwark stands 0.7 m over her towing deck, whose ladders are at x -9.5.
    #[test]
    fn what_is_climbed_over_is_her_bulwark_from_the_sea_and_a_ledge_in_a_room() {
        let sim = aboard("tug");
        let surfaces = sim.surfaces.borrow();
        let over = |feet: sim::Vec3, to: sim::Vec3, climbing: i32| {
            let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
            seen.seats[0].feet = feet;
            let mut seat = PlayerState::new(0);
            (seat.climb_left, seat.climb_to) = (climbing, to);
            climbed_over(&seen, &surfaces, 0, &seat.to_dict())
        };
        let beside = |x: f64| sim::Vec3::new(x, -1.0, -4.65);
        let deck = |x: f64| sim::Vec3::new(x, 0.0, -3.6);
        let bulwark = over(beside(-7.0), deck(-7.0), 9).expect("an edge");
        assert!((bulwark - 0.7).abs() < 0.05, "{bulwark}");
        let within = sim::Vec3::new(-7.0, -1.0, -3.0);
        assert_eq!(over(within, deck(-7.0), 9), Some(0.0), "in a room of hers");
        assert_eq!(over(beside(-7.0), deck(-7.0), 0), None, "not climbing");
        assert_eq!(over(beside(-9.5), deck(-9.5), 9), None, "by a ladder");
    }

    /// The trawler's wheelhouse's after wall is at x -8.
    #[test]
    fn a_back_bent_at_a_wall_straightens_till_its_crown_is_this_side_of_it() {
        let sim = aboard("trawler");
        let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
        let walls = Walls {
            surfaces: &surfaces,
            stairs: &Grand::default(),
            laid: &Underfoot::default(),
            pose: &pose,
        };
        let feet = Vec3::new(-7.5, 2.3, 0.0);
        let hold = |crown: Vec3| walls.hold(feet, crown);
        // Bent forward at the wall, then thrown back at it.
        let quarter = std::f32::consts::FRAC_PI_2;
        for (turned, by) in [(-quarter, 1.2), (quarter, -1.0)] {
            let figure = Mat4::from_rotation_translation(Quat::from_rotation_y(turned), feet);
            for (name, filed) in filed_figures() {
                let (skeleton, bones) = (&filed.skeleton, Bones::of(&filed.skeleton));
                let (mut pose, mut globals) = (skeleton.rest.clone(), Vec::new());
                globals_into(skeleton, &pose, &mut globals);
                let head = globals[bones.head.unwrap()];
                let rest_head = head.to_scale_rotation_translation().1;
                bend_spine(skeleton, &bones, Quat::from_rotation_x(by), &mut pose);
                globals_into(skeleton, &pose, &mut globals);
                let of = |globals: &[Mat4]| {
                    figure.transform_point3(marks_of(globals, &bones, rest_head).crown())
                };
                let bent = of(&globals);
                assert!(bent.x < -8.0, "{name}: {bent} is this side of the wall");
                let whole = (skeleton, &bones, rest_head);
                let to = (&hold, 0.0);
                let (unbent, crown) = hold_crown(whole, figure, to, &mut pose, &mut globals);
                globals_into(skeleton, &pose, &mut globals);
                assert!(of(&globals).distance(crown) < 1e-4, "{name}");
                assert!(unbent.x > 0.1 && unbent.y == 0.0, "{name}: {unbent}");
                assert!(crown.x > -8.0 + 0.1, "{name}: {crown} by {by}");
                assert!(crown.y > bent.y, "{name}: {crown} no more upright");
                let left = hold(crown);
                assert!(left.length() < 0.05, "{name}: its feet moved by {left}");
            }
        }
    }

    #[test]
    fn a_foot_that_is_down_stays_there_whichever_way_the_body_goes_and_the_chest_keeps_its_way() {
        let figure = &filed_figures()[0].1;
        let (skeleton, bones) = (&figure.skeleton, Bones::of(&figure.skeleton));
        let look = (0..200).map(FigureLook::new).find(|look| look.figure == 0);
        let look = look.unwrap();
        let (mut pose, mut blended, mut globals) = (Vec::new(), Vec::new(), Vec::new());
        let step = 1.0 / 60.0;
        for told in [FigureMove::Idle, FigureMove::Shove] {
            for toward in [0.0_f32, 45.0, 90.0, 135.0, 180.0, -45.0, -90.0, -135.0] {
                let toward = toward.to_radians();
                let way = Vec3::new(toward.cos(), 0.0, -toward.sin());
                for speed in [0.9, 1.8, 2.7] {
                    let mut seat = drawing::seat_figure::SeatFigure::new(&look, &clips_of(figure));
                    seat.gait.toward = toward;
                    let mut was: Option<[Vec3; 2]> = None;
                    let (mut slid, mut down) = (0.0, 0);
                    for n in 0..300 {
                        let feet = way * speed * step * n as f32;
                        let frame = seat.show(feet, Quat::IDENTITY, told, speed, 0.0, step);
                        blend(figure, &frame.clips, &mut pose, &mut blended);
                        let chest = turn_of(skeleton, &blended, bones.spine[2]);
                        let legs = (&frame.legs[..], frame.legs_turn);
                        over_legs(figure, &bones, legs, &mut pose, &mut blended);
                        let kept = turn_of(skeleton, &blended, bones.spine[2]);
                        assert!(kept.angle_between(chest) < 1e-2, "{told:?} {toward}");
                        globals_into(skeleton, &blended, &mut globals);
                        let now = bones.feet.map(|f| {
                            let ankle = globals[f.unwrap()].w_axis.truncate();
                            frame.transform.transform_point3(ankle)
                        });
                        let low = usize::from(now[1].y < now[0].y);
                        if let Some(was) = was.filter(|_| n > 120 && now[low].y < 0.12) {
                            down += 1;
                            slid += (now[low] - was[low]).with_y(0.0).length() / step / speed;
                        }
                        was = Some(now);
                    }
                    let slid = slid / down as f32;
                    // A body that goes and feet that do not would make it 1.
                    assert!(
                        down > 60 && slid < 0.5,
                        "{told:?} {toward} at {speed}: {slid}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_arm_is_past_a_wall_a_body_stands_at_nor_through_its_own_chest() {
        let moves = [
            FigureMove::Idle,
            FigureMove::Run,
            FigureMove::Windup,
            FigureMove::Shove,
            FigureMove::Stagger,
            FigureMove::Brace,
        ];
        let (mut pose, mut blended, mut globals) = (Vec::new(), Vec::new(), Vec::new());
        for (which, (name, figure)) in filed_figures().iter().enumerate() {
            let look = (0..200).map(FigureLook::new).find(|l| l.figure == which);
            let look = look.unwrap();
            let bones = Bones::of(&figure.skeleton);
            let mut seat = drawing::seat_figure::SeatFigure::new(&look, &clips_of(figure));
            for told in moves {
                for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                    for tenth in 0..10 {
                        let share = tenth as f32 * 0.1;
                        let frame = seat.pose(Vec3::ZERO, Quat::IDENTITY, told, share, 0.0);
                        let on_her = frame.transform;
                        let held = |joint: Vec3, off: f32| {
                            let level = joint.with_y(0.0);
                            let (out, far) = (level.dot(way), level.length());
                            let past = out + off * out / far.max(1e-4) - 0.4;
                            match past > 0.0 {
                                true => -level * (past / out),
                                false => Vec3::ZERO,
                            }
                        };
                        blend(figure, &frame.clips, &mut pose, &mut blended);
                        hold_arms(
                            &figure.skeleton,
                            &bones,
                            on_her,
                            held,
                            (&mut [Vec3::ZERO; 2], 0.1),
                            &mut blended,
                            &mut globals,
                        );
                        globals_into(&figure.skeleton, &blended, &mut globals);
                        let at = |node: Option<usize>| {
                            on_her.transform_point3(globals[node.unwrap()].w_axis.truncate())
                        };
                        let hips = at(bones.spine.first().copied());
                        let back = at(bones.neck) - hips;
                        for side in 0..2 {
                            let (elbow, wrist) = (at(bones.forearms[side]), at(bones.hands[side]));
                            let what = format!("{name} {told:?} {share} {way} {side}");
                            for (joint, most) in [(elbow, 0.05), (wrist, 0.0)] {
                                let past = joint.dot(way) - 0.4;
                                assert!(past < most, "{what}: {past} m past");
                            }
                            for limb in [elbow, elbow.lerp(wrist, 0.5), wrist] {
                                let on = (limb - hips).dot(back) / back.length_squared();
                                let near = limb.distance(hips + back * on.clamp(0.0, 1.1));
                                assert!(near > 0.08, "{what}: {near} m from its back");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_shove_goes_to_the_nearest_chest_ahead_of_the_eye_and_within_its_reach() {
        let mut rules = rules();
        (rules.shove_reach, rules.shove_cone_deg, rules.body_radius) = (0.9, 40.0, 0.4);
        let mut crowd = Crowd::new(vec![small_figure()], 4, rules);
        let mut stands = row(4, 0);
        let at = [Vec3::ZERO, Vec3::X * 1.5, Vec3::X, Vec3::Z * 0.9];
        for (stand, at) in stands.iter_mut().zip(at) {
            stand.feet = at;
        }
        stands[0].own = true;
        crowd.pose(&stands, &[], None, 1.0 / 60.0);
        let eye = Vec3::Y * 1.6;
        let near = |ahead: Vec3, at: Vec3| {
            let chest = crowd.chest_ahead(eye, ahead).expect("a chest");
            chest.with_y(0.0).distance(at) < 0.3
        };
        assert!(near(Vec3::X, Vec3::X), "the nearer of two in line");
        assert!(near(Vec3::Z, Vec3::Z * 0.9));
        assert_eq!(crowd.chest_ahead(eye, Vec3::NEG_X), None, "behind");
        assert_eq!(crowd.chest_ahead(eye - Vec3::X, Vec3::X), None, "too far");
    }

    /// Another stood as near as two bodies do and leaning in, square on or a little aside.
    #[test]
    fn no_hand_is_in_another_body_it_stands_against() {
        let moves = [FigureMove::Idle, FigureMove::Shove, FigureMove::Brace];
        let (mut pose, mut blended, mut globals) = (Vec::new(), Vec::new(), Vec::new());
        let mut met = 0;
        for (which, (name, figure)) in filed_figures().iter().enumerate() {
            let look = (0..200).map(FigureLook::new).find(|l| l.figure == which);
            let bones = Bones::of(&figure.skeleton);
            let mut seat = drawing::seat_figure::SeatFigure::new(&look.unwrap(), &clips_of(figure));
            for (told, aside, tenth) in moves.into_iter().flat_map(|told| {
                [-0.15, 0.0, 0.15]
                    .into_iter()
                    .flat_map(move |aside| (0..10).map(move |tenth| (told, aside, tenth)))
            }) {
                let share = tenth as f32 * 0.1;
                let on_her = seat
                    .pose(Vec3::ZERO, Quat::IDENTITY, told, share, 0.0)
                    .transform;
                let frame = seat.pose(Vec3::ZERO, Quat::IDENTITY, told, share, 0.0);
                let trunk = [(0.75, 0.9), (0.65, 1.45), (0.6, 1.7)]
                    .map(|(ahead, up)| Vec3::new(ahead, up, aside));
                let inside = |wrist: Vec3| out_of_body(Vec3::ZERO, wrist, 0.0, &trunk).length();
                let mut wrists = |eased: &mut [Vec3; 2], held: bool| {
                    blend(figure, &frame.clips, &mut pose, &mut blended);
                    let out = |joint: Vec3, off: f32| match held {
                        true => out_of_body(Vec3::ZERO, joint, off, &trunk),
                        false => Vec3::ZERO,
                    };
                    let (skeleton, eased) = (&figure.skeleton, (eased, 1.0));
                    hold_arms(
                        skeleton,
                        &bones,
                        on_her,
                        out,
                        eased,
                        &mut blended,
                        &mut globals,
                    );
                    globals_into(skeleton, &blended, &mut globals);
                    bones.hands.map(|hand| {
                        on_her.transform_point3(globals[hand.unwrap()].w_axis.truncate())
                    })
                };
                let was = wrists(&mut [Vec3::ZERO; 2], false).map(inside);
                met += was.iter().filter(|by| **by > 0.03).count();
                for by in wrists(&mut [Vec3::ZERO; 2], true).map(inside) {
                    assert!(
                        by < 0.01,
                        "{name} {told:?} {share} {aside}: {by} m in, was {was:?}"
                    );
                }
            }
        }
        assert!(met > 20, "{met} hands would have been in it");
        let trunk = [Vec3::new(0.7, 0.9, 0.0), Vec3::new(0.7, 1.4, 0.0), Vec3::X];
        let beside = Vec3::new(0.7, 1.2, 0.3);
        assert_eq!(out_of_body(Vec3::ZERO, beside, 0.02, &trunk), Vec3::ZERO);
    }

    /// A shove of 11 m/s, held three ticks by its hit-stop.
    #[test]
    fn a_head_thrown_by_a_shove_goes_far_but_not_all_at_once() {
        let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
        let step = 1.0 / 60.0;
        for speed in [0.0, 4.0] {
            for degrees in [0.0_f64, 90.0, 180.0, 270.0] {
                let mut crowd = Crowd::new(figures.clone(), 1, rules());
                let mut stands = row(1, 0);
                let mut player = PlayerState::new(0);
                player.last_hit_at = 1;
                player.vel = sim::Vec3::new(speed, 0.0, 0.0);
                let way = degrees.to_radians();
                let knock = sim::Vec3::new(11.0 * way.cos(), 0.0, 11.0 * way.sin());
                let mut crowns = Vec::new();
                for n in 0..90 {
                    if n == 60 {
                        player.last_hit_at = 90;
                        player.stagger_ticks = 20;
                        player.hitstop = 3;
                        player.held_vel = knock;
                        player.vel = sim::Vec3::ZERO;
                    }
                    if n == 66 {
                        player.hitstop = 0;
                        player.vel = knock;
                    }
                    stands[0].entry = Arc::new(player.to_dict());
                    crowd.pose(&stands, &[], None, step);
                    let transform = crowd.placed()[0].transform;
                    let feet = transform.w_axis.truncate();
                    let crown = crowd.marks[0].unwrap().crown();
                    crowns.push(transform.transform_point3(crown) - feet);
                }
                let thrown = &crowns[58..];
                let most = |over: usize| {
                    let moved = thrown.windows(over + 1).map(|w| w[0].distance(w[over]));
                    moved.fold(0.0, f32::max)
                };
                let far = thrown.iter().map(|at| at.distance(thrown[0]));
                let far = far.fold(0.0, f32::max);
                let fast = most(2) / (2.0 * step);
                assert!(fast < 14.0, "{degrees} at {speed}: {fast} m/s");
                // Shoved from behind it runs on, thrown less.
                let least = if degrees == 0.0 { 0.3 } else { 0.6 };
                assert!(far > least, "{degrees} at {speed}: {far} m in all");
            }
        }
    }

    #[test]
    fn a_figure_stood_back_from_a_wall_is_placed_so_and_comes_forward_evenly() {
        let mut crowd = Crowd::new(vec![small_figure()], 1, rules());
        let stands = row(1, 0);
        crowd.backed[0] = Vec3::new(0.5, 0.0, 0.0);
        crowd.pose(&stands, &[], None, 0.1);
        let left = 0.5 - BACK_EASE * 0.1;
        assert!((crowd.backed[0].x - left).abs() < 1e-5);
        let stood = stands[0].feet + crowd.backed[0];
        let placed = crowd.placed()[0].transform.w_axis.truncate();
        assert!(placed.distance(stood) < 1e-4, "{placed}");
        let holder = crowd.holders[0].w_axis.truncate();
        assert!(holder.distance(stood) < 1e-4, "{holder}");
        for _ in 0..10 {
            crowd.pose(&stands, &[], None, 0.1);
        }
        assert_eq!(crowd.backed[0], Vec3::ZERO);
        // Held further at once, let go no faster than it may.
        let (near, far) = (Vec3::X * 0.1, Vec3::X * 0.4);
        assert_eq!(held_or_eased(near, far, 0.05), far);
        assert!((held_or_eased(far, near, 0.05).x - 0.35).abs() < 1e-6);
    }

    /// Two face to face as near as two bodies stand, square on or a little aside.
    #[test]
    fn two_heads_that_lean_into_each_other_part_and_come_to_rest() {
        let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
        let mut met = 0;
        for (bracing, action) in [
            (true, PlayerAction::Idle),
            (false, PlayerAction::Windup),
            (false, PlayerAction::Active),
        ] {
            for aside in [0.0, 0.15, 0.3] {
                let mut crowd = Crowd::new(figures.clone(), 2, rules());
                let mut stands = row(2, 0);
                for (seat, stand) in stands.iter_mut().enumerate() {
                    let mut player = PlayerState::new(seat as i32);
                    (player.bracing, player.action) = (bracing, action);
                    stand.entry = Arc::new(player.to_dict());
                    stand.held = true;
                    stand.stands = Quat::from_rotation_y(std::f32::consts::PI * seat as f32);
                    stand.feet = Vec3::new(0.8 * seat as f32, 0.0, aside * seat as f32);
                }
                let mut was = [Vec3::ZERO; 2];
                for n in 0..180 {
                    crowd.pose(&stands, &[], None, 1.0 / 60.0);
                    let now = [0, 1].map(|seat| {
                        let crown = crowd.marks[seat].unwrap().crown();
                        crowd.placed()[seat].transform.transform_point3(crown)
                    });
                    if n > 60 {
                        let near = now[0].distance(now[1]);
                        assert!(near > 0.22, "{action:?} {aside}: {near} m apart");
                        let moved = now[0].distance(was[0]).max(now[1].distance(was[1]));
                        assert!(moved < 0.02, "{action:?} {aside}: {moved} m in a frame");
                    }
                    was = now;
                }
                let own = [0, 1].map(|seat| stands[seat].feet + crowd.crowns[seat].unwrap());
                met += usize::from(own[0].distance(own[1]) < 0.2);
            }
        }
        assert!(met > 0, "none would have met");
        let feet = [Vec3::ZERO, Vec3::X];
        let apart = [Vec3::new(0.3, 1.6, 0.0), Vec3::new(0.7, 1.6, 0.0)];
        assert_eq!(parted(feet, apart), Vec3::ZERO);
        let met = [Vec3::new(0.45, 1.6, 0.0), Vec3::new(0.55, 1.6, 0.0)];
        assert!(parted(feet, met).distance(Vec3::NEG_X * 0.1) < 1e-5);
    }

    /// Running and shoving with its back to the trawler's deckhouse, a body's radius from it.
    #[test]
    fn no_foot_kicked_up_behind_is_past_a_wall_the_body_stands_at() {
        let sim = aboard("trawler");
        let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
        let walls = Walls {
            surfaces: &surfaces,
            stairs: &Grand::default(),
            laid: &Underfoot::default(),
            pose: &pose,
        };
        let deck = Vec3::new(-7.5, 2.3, 0.0);
        let far = deck + Vec3::new(-2.0, 0.3, 0.0);
        let wall = (far + walls.hold_limb(deck, far, 0.0)).x;
        assert!((-9.4..-7.6).contains(&wall), "a wall behind it: {wall}");
        let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
        let mut kicked = 0.0_f32;
        for (action, speed) in [(PlayerAction::Idle, 5.0), (PlayerAction::Active, 2.0)] {
            let mut player = PlayerState::new(0);
            (player.action, player.vel) = (action, sim::Vec3::new(speed, 0.0, 0.0));
            let past = |held: bool| {
                let mut crowd = Crowd::new(figures.clone(), 1, rules());
                let mut stands = row(1, 0);
                stands[0].entry = Arc::new(player.to_dict());
                stands[0].feet = deck.with_x(wall + 0.4);
                stands[0].held = held;
                let mut most = 0.0_f32;
                for _ in 0..120 {
                    crowd.pose_on(&stands, &[], None, 1.0 / 60.0, None, Some(&walls));
                    let marks = crowd.marks[0].unwrap();
                    let transform = crowd.placed()[0].transform;
                    for at in marks.feet.into_iter().chain(marks.shoulders) {
                        most = most.max(wall - transform.transform_point3(at).x);
                    }
                }
                most
            };
            kicked = kicked.max(past(false));
            let held = past(true);
            assert!(held < 0.01, "{action:?}: {held} m past");
        }
        assert!(kicked > 0.1, "none would have been: {kicked}");
    }

    /// The steamer's side by her fore hold, 5 m off her middle, a body's radius from it.
    #[test]
    fn a_swimmer_at_her_side_has_its_head_hands_and_feet_this_side_of_it() {
        let args = sim::match_args::MatchArgs::parse(&[
            "--ship=steamer".to_owned(),
            "--seed=1".to_owned(),
            "--seats=8".to_owned(),
            format!("--data={}", bots::data_root()),
        ]);
        let config = sim::match_args::RunMatch::chosen_config(&args, &mut Vec::new())
            .expect("a match on the steamer");
        let sim = sim::match_sim::MatchSim::create(&config);
        let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
        let walls = Walls {
            surfaces: &surfaces,
            stairs: &Grand::default(),
            laid: &Underfoot::default(),
            pose: &pose,
        };
        let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
        let mut player = PlayerState::new(0);
        player.body = PlayerBody::Swimming;
        player.vel = sim::Vec3::new(0.0, 0.0, 2.0);
        let past = |swims: bool, away: f32| {
            let mut crowd = Crowd::new(figures.clone(), 1, rules());
            let mut stands = row(1, 0);
            stands[0].entry = Arc::new(player.to_dict());
            stands[0].feet = Vec3::new(5.5, -4.85, -5.25);
            stands[0].stands = Quat::from_rotation_y(away * std::f32::consts::FRAC_PI_2);
            stands[0].sea = 1.45;
            stands[0].swims = swims;
            let mut most = [0.0_f32; 3];
            for _ in 0..120 {
                crowd.pose_on(&stands, &[], None, 1.0 / 60.0, None, Some(&walls));
                let marks = crowd.marks[0].unwrap();
                let transform = crowd.placed()[0].transform;
                let past = |at: Vec3| {
                    let at = transform.transform_point3(at);
                    walls.hold_limb(stands[0].feet, at, 0.0).length()
                };
                most[0] = most[0].max(past(marks.crown()));
                most[1] = most[1].max(past(marks.hands[0]).max(past(marks.hands[1])));
                most[2] = most[2].max(past(marks.feet[0]).max(past(marks.feet[1])));
            }
            most
        };
        let [crown, hands, _] = past(false, -1.0);
        assert!(crown > 0.1 && hands > 0.1, "in her side: {crown}, {hands}");
        let [crown, hands, _] = past(true, -1.0);
        assert!(crown < 0.02 && hands < 0.02, "{crown}, {hands}");
        let [_, _, trailed] = past(false, 1.0);
        assert!(trailed > 0.1, "swum away from her, in her side: {trailed}");
        let [_, _, feet] = past(true, 1.0);
        assert!(feet < 0.02, "{feet}, of {trailed}");
    }

    /// The steamer's double bottom, as `sim/tests/eye_headroom.rs` crawls it.
    #[test]
    fn a_figure_crawls_where_the_sim_has_its_body_crawl() {
        let args = sim::match_args::MatchArgs::parse(&[
            "--ship=steamer".to_owned(),
            "--seed=1".to_owned(),
            "--seats=8".to_owned(),
            format!("--data={}", bots::data_root()),
        ]);
        let config = sim::match_args::RunMatch::chosen_config(&args, &mut Vec::new())
            .expect("a match on the steamer");
        let sim = sim::match_sim::MatchSim::create(&config);
        let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
        let walls = Walls {
            surfaces: &surfaces,
            stairs: &Grand::default(),
            laid: &Underfoot::default(),
            pose: &pose,
        };
        let crowd = Crowd::new(vec![small_figure()], 1, (*config.rules).clone());
        let mut stand = row(1, 0).remove(0);
        stand.feet = Vec3::new(1.37, -5.31, -2.63);
        stand.held = true;
        assert!(crowd.crawling(&stand, Some(&walls)));
        assert!(!crowd.crawling(&stand, None), "her surfaces not made yet");
        stand.held = false;
        assert!(!crowd.crawling(&stand, Some(&walls)), "off her decks");

        let above = sim::Vec3::new(1.37, 100.0, -2.63);
        let top = surfaces.height_at(surfaces.landing(above, Surfaces::NONE), above);
        stand.feet = Vec3::new(1.37, top as f32, -2.63);
        stand.held = true;
        assert!(!crowd.crawling(&stand, Some(&walls)), "on her open deck");
    }

    #[test]
    fn a_lying_card_is_turned_for_its_pictures_top_to_run_the_way_asked() {
        // As sprites.wgsl lays a lying card: corner (0, 1/2), its top, turned into t and b.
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
        let charge = &crowd.seats.seat(0).charge;
        let kinds: Vec<i32> = charge.bands().iter().map(|band| band.kind).collect();
        assert_eq!(kinds, [0, 2], "a band a kind");
        let rows = charge.band_rows(0.5);
        assert!(rows[0].0 > rows[1].0, "the next one under the last");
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

    /// Readied side by side, to the byte as in turn.
    #[test]
    fn the_figures_are_readied_once_as_they_are_in_turn() {
        let readied = readied_figures();
        assert!(Arc::ptr_eq(&readied, &readied_figures()), "once");
        let in_turn = figure_library().figures.into_iter().map(|baked| {
            let mut figure = baked.figure;
            ready_figure(&mut figure);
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

    /// Run with `--ignored --nocapture`.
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
                swims: false,
                own: false,
                ring: None,
                climbs: None,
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
        let all = |eye: Option<Vec3>| {
            let (stands, _) = stands(
                Between {
                    then,
                    now,
                    alpha: 1.0,
                },
                &config.rules,
                4,
                Some(0),
                &[],
                eye,
                None,
            );
            stands
        };
        let stood = |eye: Option<Vec3>| -> Vec<usize> {
            let others = all(eye).into_iter().filter(|stand| !stand.own);
            others.map(|stand| stand.seat).collect()
        };
        assert_eq!(stood(None), vec![1, 2, 3], "all but the seat looked out of");
        let own: Vec<usize> = (all(None).iter().filter(|stand| stand.own))
            .map(|stand| stand.seat)
            .collect();
        assert_eq!(own, vec![0], "which stands for her mirrors alone");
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
    fn a_body_and_its_head_ride_a_step_and_a_throw_in_their_pieces_space() {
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
        let wish = Arc::new(std::sync::Mutex::new(Wish::default()));
        let game = MatchLoop::of(bots::bots_only(&config, None), 0, wish, None);
        let between = Between {
            then: &game.then,
            now: &game.now,
            alpha: 1.0,
        };
        let (was, heads_were) = stands(between, &config.rules, 4, None, &[], None, None);
        let (mut now, mut heads) = stands(between, &config.rules, 4, None, &[], None, None);
        let side = Vec3::new(0.3, 0.0, -0.1);
        let lifts = [Vec3::ZERO, Vec3::Y * 0.2, Vec3::ZERO, side];
        ride_steps(&mut now, &mut heads, &lifts);
        for (seat, lift) in lifts.into_iter().enumerate() {
            let moved = now[seat].feet - was[seat].feet;
            assert!((moved - lift).length() < 1e-6, "seat {seat}: {moved}");
            let world = was[seat].piece.transform_vector3(lift);
            let head = heads[seat].at - heads_were[seat].at;
            assert!((head - world).length() < 1e-5, "seat {seat}'s head: {head}");
        }
    }

    #[test]
    fn a_hard_blow_bends_no_back_further_than_one_goes() {
        let (library, _) = load_or_bake_figures(
            &figure_paths(),
            &default_cache_dir(),
            BakeOptions::default(),
        )
        .unwrap();
        // Twice a plain shove's recoil, over the clip that throws a back by itself.
        let blow = Bend {
            spine: Quat::from_rotation_x(-36f32.to_radians()),
            ..Bend::default()
        };
        for figure in library.figures.iter().map(|f| &f.figure) {
            let skeleton = &figure.skeleton;
            let bones = Bones::of(skeleton);
            let mut globals = Vec::new();
            globals_into(skeleton, &skeleton.rest, &mut globals);
            let head = globals[bones.head.unwrap()].to_scale_rotation_translation();
            let whole = (skeleton, &bones, head.1);
            let mut thrown = |figure_move: FigureMove, bend: &Bend, held: Option<f32>| {
                let clip = figure.clip(figure_move.name()).expect("a clip a move");
                let mut most = [f32::MIN; 2];
                for step in 0..12 {
                    let mut pose = skeleton.rest.clone();
                    clip.sample(clip.duration * step as f32 / 12.0, true, &mut pose);
                    bend_into(skeleton, &bones, bend, &mut pose);
                    if let Some(leans) = held {
                        let up = Quat::from_rotation_x(leans.to_radians()) * Vec3::Y;
                        hold_back(whole, up, &mut pose, &mut globals);
                    }
                    globals_into(skeleton, &pose, &mut globals);
                    let marks = marks_of(&globals, &bones, head.1);
                    let back = figure_sway::thrown_back(marks.neck - marks.hips);
                    let head = figure_sway::thrown_back(marks.crown() - marks.neck);
                    most = [
                        most[0].max(back.to_degrees()),
                        most[1].max(head.to_degrees()),
                    ];
                }
                most
            };
            let free = thrown(FigureMove::Stagger, &blow, None);
            assert!(free[0] > 50.0 && free[1] > 50.0, "folded: {free:?}");
            // Off upright, the whole figure's lean and its own throw together.
            for leans in [0.0, 14.0] {
                let held = thrown(FigureMove::Stagger, &blow, Some(leans));
                let off = held.map(|own| own + leans);
                assert!((20.0..29.0).contains(&off[0]), "{leans}: back {off:?}");
                assert!((22.0..41.0).contains(&off[1]), "{leans}: head {off:?}");
            }
            let still = Bend::default();
            let run = [None, Some(0.0), Some(-14.0)].map(|h| thrown(FigureMove::Run, &still, h));
            assert_eq!(run[0], run[1], "bent forward, as its clip has it");
            assert_eq!(run[0], run[2], "nor less for leaning ahead");
        }
    }

    #[test]
    fn no_womans_boot_is_kicked_out_through_her_skirt() {
        let (library, _) = load_or_bake_figures(
            &figure_paths(),
            &default_cache_dir(),
            BakeOptions::default(),
        )
        .unwrap();
        for figure in library.figures.iter().map(|f| &f.figure) {
            let skeleton = &figure.skeleton;
            let bones = Bones::of(skeleton);
            let Some((skirt, legs)) = &bones.skirt else {
                continue;
            };
            let mut globals = Vec::new();
            globals_into(skeleton, &skeleton.rest, &mut globals);
            let ankle = |globals: &[Mat4], leg: usize| globals[legs[leg * 3 + 2]].w_axis.y;
            let sole = ankle(&globals, 0).min(ankle(&globals, 1));
            for (figure_move, floored) in FigureMove::ALL
                .into_iter()
                .flat_map(|it| [(it, false), (it, true)])
            {
                // Lying along the water or the floor, her skirt hangs along her.
                let lies = matches!(
                    figure_move,
                    FigureMove::Swim | FigureMove::Tread | FigureMove::Crawl
                );
                // Never made with a floor under it (`Stand::held`).
                let aloft = matches!(
                    figure_move,
                    FigureMove::Jump | FigureMove::Fall | FigureMove::Climb
                );
                let skipped = lies || (floored && aloft);
                let Some(clip) = figure.clip(figure_move.name()).filter(|_| !skipped) else {
                    continue;
                };
                let mut worst = 0.0f32;
                for step in 0..16 {
                    let mut pose = skeleton.rest.clone();
                    clip.sample(clip.duration * step as f32 / 16.0, true, &mut pose);
                    let planted = |pose: &mut [Trs], globals: &mut Vec<Mat4>| {
                        plant_feet(
                            skeleton,
                            &bones,
                            (Mat4::IDENTITY, Vec3::Z),
                            (sole, drawn_in(Vec3::ZERO)),
                            |_| floored.then_some(0.0),
                            pose,
                            globals,
                        );
                    };
                    planted(&mut pose, &mut globals);
                    hang_skirt(
                        skeleton,
                        &bones,
                        (Mat4::IDENTITY, false),
                        planted,
                        &mut pose,
                        &mut globals,
                    );
                    globals_into(skeleton, &pose, &mut globals);
                    let low = ankle(&globals, 0).min(ankle(&globals, 1)) - sole;
                    assert!(
                        !floored || low > -0.01,
                        "{}: {low} m under her floor",
                        figure_move.name()
                    );
                    let at = |node: usize| globals[node].w_axis.truncate();
                    let origin = at(skirt[0].0);
                    let hems: Vec<Vec3> = skirt.iter().map(|&(_, hem)| at(hem) - origin).collect();
                    let low = hems.iter().map(|hem| -hem.y).sum::<f32>() / hems.len() as f32;
                    let calf = |leg: usize, share: f32| {
                        at(legs[leg * 3 + 1]).lerp(at(legs[leg * 3 + 2]), share) - origin
                    };
                    for step in 0..10 {
                        let point = calf(step % 2, 0.4 + (step / 2) as f32 * 0.15);
                        let down = -point.y / low;
                        if !(0.2..1.0).contains(&down) {
                            continue;
                        }
                        // The cloth between two hems is straight: the least of what they hold it to.
                        let off = Vec2::new(point.x, point.z);
                        let cloth = (0..hems.len())
                            .map(|k| {
                                let ends = [k, (k + 1) % hems.len()].map(|k| hems[k]);
                                let [a, b] = ends.map(|hem| Vec2::new(hem.x, hem.z));
                                let side = (b - a).perp().normalize_or_zero();
                                let side = side * side.dot(a).signum();
                                side.dot(off) - (0.16 + (side.dot(a) - 0.16) * down)
                            })
                            .fold(f32::MIN, f32::max);
                        worst = worst.max(cloth + 0.05);
                    }
                }
                // Squatting, her knees are as high as her hips, where no cone of cloth goes round.
                let squats = floored && figure_move == FigureMove::Land;
                assert!(
                    worst < if squats { 0.155 } else { 0.05 },
                    "{}, on a floor {floored}: a calf's middle {worst:.3} m by her skirt's cloth",
                    figure_move.name()
                );
            }
        }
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
            let down = (world, false);
            hang_skirt(skeleton, &bones, down, |_, _| (), &mut pose, &mut globals);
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
