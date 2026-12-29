//! What a shot needs that no ship carries (ADR 0369): parts of the models set down, held or shed.

use super::motion::eased;
use super::spaces::{placed, Hers, On};
use crate::grasp::Grip;
#[cfg(test)]
use crate::grasp::Palm;
use crate::kit::{model_kit, Finishes, ModelKit};
use crate::sinking::broken_ice as ice;
use crate::sinking::ice_look::ice_look;
use drawing::maths::{Draws, GRAVITY};
use drawing::paint::Finish;
use drawing::splash_picture::FRAMES;
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use serde::Deserialize;
use shoal_jobs::{JobPool, Task};
use shoal_os::time::{Duration, Instant};
use shoal_render::{
    Cloth, DrawItem, LodMaking, MaterialDesc, MaterialHandle, MeshHandle, MeshLevels, Renderer,
    Shading, Surface, Vertex,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The iceberg close to, in the match's own one's place.
const BERG: &str = "hero_berg";
const LUMPS: [&str; 4] = ["ice_shard_a", "ice_shard_b", "ice_shard_c", "ice_shard_d"];
/// Times as fine as the iceberg's own is the picture on what breaks off it.
const FINER: f32 = 3.2;
const CLARET: &str = "claret";
const COVERS: &str = "covers_four";
/// Nits, linear: a filament's light through the silk of those covers' lamp.
const LAMPSHADE: Vec3 = Vec3::new(44.0, 17.5, 4.8);
const SILK: Vec4 = Vec4::new(0.72, 0.45, 0.30, 1.0);
const LANTERN: &str = "boat_lantern";
/// On a fiddle's strings from its bridge toward its board, half a bow's height over them.
const BOWED: Vec3 = Vec3::new(0.0, -0.187, 0.059);
const FURNACE: &str = "open_furnace";
const EMBERS: &str = "furnace_embers";
/// What an open furnace's coals, its bricks and the clinker on its coals give off.
const COALS: Vec3 = Vec3::new(6.0, 1.25, 0.10);
const BRICK: Vec3 = Vec3::new(2.4, 0.26, 0.012);
const CLINKER: Vec3 = Vec3::new(0.08, 0.004, 0.0002);
const STOKEHOLD: &str = "stokehold";
/// Times her iron's dark paint: a furnace's casting, and plates years of coal dust lie on.
const SOOT: Vec4 = Vec4::new(1.1, 1.0, 0.9, 1.0);
const GRIMED: Vec4 = Vec4::new(1.9, 1.7, 1.45, 1.0);
/// Linear; clear glass covers this little of what is behind it.
const WINE: Vec4 = Vec4::new(0.045, 0.0012, 0.004, 1.0);
const CLEAR: Vec4 = Vec4::new(0.90, 0.97, 0.94, 0.008);
const FLOWER: &str = "white_flower";
/// The same after an hour in the sea, and that one put away in a coat.
const SPENT: &str = "spent_flower";
const TUCKED: &str = "tucked_flower";
/// A carnation's petals at their rims, and down in it where the others shade them.
const PETALS: Vec4 = Vec4::new(0.88, 0.85, 0.79, 1.0);
const THROATS: Vec4 = Vec4::new(0.40, 0.41, 0.27, 1.0);
/// Linear, times those: what the sea bruised.
const BRUISED: Vec4 = Vec4::new(0.84, 0.77, 0.66, 1.0);
/// Petals are so thin that some light goes through them.
const LIT_THROUGH: Cloth = Cloth {
    sheen: 0.10,
    wrap: 0.45,
    specular: 0.3,
    ..Cloth::LINEN
};
/// The share of its fall a lump leaps up again with, and of its way along that it keeps.
const LEAPS: f32 = 0.24;
const SLIDES: f32 = 0.62;
/// Under this (m/s) it leaps no more, and slides to rest.
const RESTS: f32 = 0.5;
/// Seconds a step of its way is worked out in.
const STEP: f32 = 1.0 / 90.0;
/// Seconds its powder hangs, and how fast it must land (m/s) to throw any.
const POWDER: f32 = 1.5;
const POWDERS: f32 = 1.6;
/// Puffs of it, chips off a lump half a metre across, and the share the air takes of a puff's way.
const PUFFS: usize = 8;
const CHIPS: f32 = 16.0;
const HELD: f32 = 5.0;
/// Seconds the water thrown by what falls in the sea is in the air, at most.
const SPLASH: f32 = 2.4;
/// Metres the middle of what fell from a hand lies over its floor, and seconds it slides on there.
const LIES_OVER: f32 = 0.03;
const SLID: f32 = 0.12;
/// m/s a hand flings what it lets go of, at most and never up; seconds a last look may be old.
const FLUNG: f32 = 1.2;
const LAST_SEEN: f64 = 0.1;
/// A struck bell: swings a second, seconds they last, radians.
const SWINGS: f32 = 1.35;
const SWINGS_LAST: f32 = 1.6;
const SWUNG: f32 = 0.24;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    /// Of `assets/models`, by its name.
    pub part: String,
    /// In the shot's space.
    pub at: [f32; 3],
    /// Degrees its front looks, from her bow toward starboard.
    #[serde(default)]
    pub faces: f32,
    /// Degrees it leans that way.
    #[serde(default)]
    pub leans: f32,
    #[serde(default = "whole")]
    pub scale: f32,
    /// Seconds before which it is not there; from then it goes (m/s) and turns over (degrees a second).
    #[serde(default)]
    pub from: f64,
    /// Seconds more it lies still before it does.
    #[serde(default)]
    pub lies: f64,
    #[serde(default)]
    pub goes: [f32; 3],
    /// m/s² more of that, as it slides or falls.
    #[serde(default)]
    pub gathers: [f32; 3],
    #[serde(default)]
    pub tumbles: [f32; 3],
    /// A lever or a wheel: seconds, and the degrees a hand has then turned it about its own axes.
    #[serde(default)]
    pub worked: Vec<(f32, [f32; 3])>,
    /// Seconds it is struck at, hung as a bell is.
    #[serde(default)]
    pub struck: Vec<f64>,
    /// It shivers where it stands: from when, how far (degrees), and until when.
    #[serde(default)]
    pub shivers: Option<[f32; 3]>,
    /// It lies in the sea she steams through, and goes astern with it.
    #[serde(default)]
    pub adrift: bool,
    #[serde(default)]
    pub inside: bool,
    /// Which of her pieces it is on, whatever the shot is; none is where the shot is.
    #[serde(default)]
    pub piece: Option<usize>,
    /// Which of the shot's boats it is in, told from its middle.
    #[serde(default)]
    pub rides: Option<usize>,
}

/// Lumps of ice come down, bouncing where they land.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shed {
    /// What falls in the ice's place, as large as it is modelled times `sizes`.
    #[serde(default)]
    pub parts: Vec<String>,
    /// It lands in the sea: a splash, and it is gone.
    #[serde(default)]
    pub sinks: bool,
    pub from: f64,
    /// Over which they come.
    pub seconds: f64,
    pub count: usize,
    /// Where they start, and metres to each side of it.
    pub at: [f32; 3],
    #[serde(default)]
    pub reach: [f32; 3],
    /// m/s of that place itself.
    #[serde(default)]
    pub drifts: [f32; 3],
    /// m/s.
    #[serde(default)]
    pub going: [f32; 3],
    /// The height they land at, in the shot's space.
    pub floor: f32,
    /// Metres across, the least and the most.
    pub sizes: [f32; 2],
}

/// In an extra's hand.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
    pub part: String,
    pub by: By,
    /// Where its length goes from there.
    pub to: By,
    /// Which way its front looks, in the body's own: to its left, up, ahead.
    pub looks: [f32; 3],
    /// Metres its pivot is moved in the body's own space; it still goes to the other point.
    #[serde(default)]
    pub shift: [f32; 3],
    /// Seconds of the shot it is held from and to; none is all of it.
    #[serde(default)]
    pub during: Option<[f64; 2]>,
    /// Seconds it takes to come here from where another, or the same, had it till then.
    #[serde(default)]
    pub over: f64,
    /// The floor it falls to once let go of, in the shot's space; with none it is gone.
    #[serde(default)]
    pub drops: Option<f32>,
}

/// One who holds things at a moment, and all it holds.
pub struct Holder<'a> {
    pub holds: &'a [Held],
    pub grip: Grip,
    /// Its shot's, or its boat's.
    pub space: Mat4,
}

/// Where a thing was as it was let go of, in its shot's space, and how it went (m/s).
#[derive(Clone, Copy, Debug)]
struct LetGo {
    at: f64,
    place: Mat4,
    going: Vec3,
}

impl LetGo {
    /// Its place as it falls and once it lies flat, its front up.
    fn fallen(&self, floor: f32, seconds: f64) -> Mat4 {
        let (_, turn, from) = self.place.to_scale_rotation_translation();
        let gone = (seconds - self.at).max(0.0) as f32;
        let down = (from.y - floor - LIES_OVER).max(0.0);
        let lands = (self.going.y + (self.going.y.powi(2) + 2.0 * GRAVITY * down).sqrt()) / GRAVITY;
        let flies = gone.min(lands);
        let slid = SLID * (1.0 - (-(gone - flies) / SLID).exp());
        let along = self.going.with_y(0.0) * (flies + slid);
        let up = self.going.y * flies - 0.5 * GRAVITY * flies * flies;
        let length = (turn * Vec3::Y).with_y(0.0).normalize_or(Vec3::X);
        let flat = Quat::from_mat3(&Mat3::from_cols(length.cross(Vec3::Y), length, Vec3::Y));
        let turn = turn.slerp(flat, (flies / lands.max(1e-3)).powf(1.4));
        Mat4::from_rotation_translation(turn, from + along + Vec3::Y * up)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Left,
    Right,
    /// A point of its holder's space: what hangs there and is drawn aside by a hand.
    Hung([f32; 3]),
    /// Its buttonhole.
    Lapel,
    /// The hollow of its left shoulder, where a fiddle sits.
    Chin,
    /// The strings by the bridge of the fiddle at its chin.
    Bridge,
    /// A cello's, stood before one who sits.
    Strings,
    /// Straight down its body from where it is held.
    Under,
}

/// A coat's buttonhole from the breast's joint, that is under the ribs: to its left, up, ahead.
const LAPEL: Vec3 = Vec3::new(0.085, 0.205, 0.147);

fn whole() -> f32 {
    1.0
}

type Pieces = Vec<(MeshHandle, MaterialHandle)>;

/// A frame's time that goes to uploading what was made ahead.
const UPLOADS: Duration = Duration::from_millis(8);

/// One of a part's meshes, worked out on any thread.
struct PieceMade {
    /// Of ice: its corners laid with its picture. None is the kit's own mesh.
    creased: Option<(Vec<Vertex>, Vec<u32>)>,
    levels: MeshLevels,
}

/// None for a part the models have not.
fn made(kit: &ModelKit, part: &str, making: LodMaking) -> Option<Vec<PieceMade>> {
    let made = kit.pieces(kit.part(part)?, false).map(|(key, finish)| {
        let (vertices, indices) = kit.piece_mesh(key);
        let creased = (finish == Finish::Ice).then(|| ice::creased(&vertices, &indices));
        let (corners, order) = match &creased {
            Some((corners, order)) => (&corners[..], &order[..]),
            None => (&*vertices, &*indices),
        };
        PieceMade {
            levels: MeshLevels::of_one(corners, order, making),
            creased,
        }
    });
    Some(made.collect())
}

/// The parts asked for so far, on the GPU.
#[derive(Default)]
pub struct Props {
    /// Every part of the film's, and those of them not yet on the GPU.
    ahead: Option<Task<BTreeMap<String, Vec<PieceMade>>>>,
    made: BTreeMap<String, Vec<PieceMade>>,
    /// All `ready` was asked for is there.
    whole: bool,
    parts: BTreeMap<String, Pieces>,
    /// Their own; every other material of theirs is her fittings'.
    paints: Vec<MaterialHandle>,
    /// Of those, what burns, each as it is at its hottest; and how much of its fire is shown.
    burning: Vec<(MaterialHandle, MaterialDesc)>,
    burns: Option<f32>,
    broken: ice::Broken,
    /// Of a shot's things in hands, those that are to fall, by their places in its list.
    let_go: BTreeMap<usize, LetGo>,
}

/// What a close view needs other than her own fittings are: ice, glass seen through, soot.
fn paint_of(part: &str, finish: Finish, own: &Finishes) -> Option<MaterialDesc> {
    let looks = |colour: Vec4, roughness, surface| MaterialDesc {
        base_color: colour,
        roughness,
        casts_shadow: false,
        surface,
        ..MaterialDesc::default()
    };
    let glows = |emissive| MaterialDesc {
        emissive,
        ..looks(Vec4::new(0.02, 0.018, 0.017, 1.0), 0.9, Surface::Opaque)
    };
    let sooted = |times: Vec4| MaterialDesc {
        base_color: own.iron.base_color * times,
        roughness: 1.0,
        wear: None,
        ..own.iron.clone()
    };
    match (part, finish) {
        (FURNACE, Finish::Plate) => Some(sooted(SOOT)),
        (STOKEHOLD, Finish::Plate) => Some(sooted(GRIMED)),
        (STOKEHOLD, Finish::Iron) => Some(sooted(GRIMED * 0.8)),
        (EMBERS, Finish::Fire) => Some(glows(BRICK)),
        (FURNACE, Finish::Fire) => Some(glows(COALS)),
        (FURNACE, Finish::Glow) => Some(glows(BRICK)),
        (FURNACE, Finish::Coal) => Some(glows(CLINKER)),
        (COVERS, Finish::RoseSilk) => Some(MaterialDesc {
            emissive: LAMPSHADE,
            ..looks(SILK, 0.75, Surface::Opaque)
        }),
        (_, Finish::Ice) => Some(ice_look(LUMPS.contains(&part))),
        (FLOWER | SPENT | TUCKED, Finish::Linen | Finish::Canvas) => {
            let rim = finish == Finish::Linen;
            let colour = if rim { PETALS } else { THROATS };
            let bruised = if part == FLOWER { Vec4::ONE } else { BRUISED };
            Some(MaterialDesc {
                shading: Shading::Cloth(LIT_THROUGH),
                ..looks(colour * bruised, 0.6, Surface::Opaque)
            })
        }
        // Against its glass nothing shines: only its face does.
        (CLARET, Finish::Upholstery) => Some(looks(WINE, 1.0, Surface::Opaque)),
        (CLARET, Finish::Leather) => Some(looks(WINE, 0.03, Surface::Opaque)),
        (CLARET | LANTERN, Finish::Glass) => Some(looks(CLEAR, 0.03, Surface::Glass)),
        _ => None,
    }
}

/// A lump at a moment, and where it struck the floor.
#[derive(Clone, Copy, Debug)]
pub struct Lump {
    pub at: Vec3,
    pub turn: Quat,
    pub size: f32,
    pub kind: usize,
    /// How long ago (s), where and how fast (m/s) it last landed.
    pub landed: Option<(f32, Vec3, f32)>,
    pub sunk: bool,
}

impl Shed {
    /// The parts it lets fall: ice where it names none.
    pub fn asks(&self) -> Vec<String> {
        if self.parts.is_empty() {
            return LUMPS.map(str::to_owned).to_vec();
        }
        self.parts.clone()
    }

    /// None before it comes.
    pub fn lump(&self, index: usize, seconds: f64) -> Option<Lump> {
        let mut draws = Draws::new(0x1912 + index as u64 * 7919 + self.count as u64);
        let mut either = || draws.share() * 2.0 - 1.0;
        let (way, thrown) = (
            Vec3::new(either(), either(), either()),
            Vec3::new(either(), either(), either()),
        );
        let axis = Vec3::new(either(), either(), either()).normalize_or(Vec3::X);
        let (spin, big, late) = (either(), draws.share(), draws.share());
        let gone = (seconds - self.from - self.seconds * f64::from(late)) as f32;
        if gone < 0.0 {
            return None;
        }
        // Many small, few large.
        let size = self.sizes[0] + (self.sizes[1] - self.sizes[0]) * big * big * big;
        let lies = self.floor + size * 0.2;
        let begun = self.seconds as f32 * late;
        let mut at =
            Vec3::from(self.at) + Vec3::from(self.drifts) * begun + way * Vec3::from(self.reach);
        let mut going = Vec3::from(self.going) + thrown * 1.1;
        let mut turned = 0.0;
        let mut turns = spin * 6.0;
        let (mut landed, mut sunk) = (None, false);
        for step in 0..(gone / STEP) as usize {
            going.y -= GRAVITY * STEP;
            at += going * STEP;
            turned += turns * STEP;
            if at.y <= lies && going.y < 0.0 {
                at.y = lies;
                let fell = -going.y;
                if self.sinks {
                    landed = Some((gone - step as f32 * STEP, at, fell));
                    sunk = true;
                    break;
                }
                if fell > POWDERS {
                    landed = Some((gone - step as f32 * STEP, at, fell));
                }
                going.y = if fell > RESTS { fell * LEAPS } else { 0.0 };
                let keeps = if fell > RESTS {
                    SLIDES
                } else {
                    1.0 - 2.4 * STEP
                };
                going.x *= keeps;
                going.z *= keeps;
                turns *= keeps;
            }
        }
        Some(Lump {
            at,
            turn: Quat::from_axis_angle(axis, turned + big * 6.0),
            size,
            kind: index,
            landed,
            sunk,
        })
    }

    /// The part a lump is, and how much larger than it is modelled.
    fn part(&self, lump: &Lump) -> (&str, f32) {
        match self.parts.len() {
            0 => (LUMPS[lump.kind % LUMPS.len()], lump.size),
            many => (&self.parts[lump.kind % many], lump.size),
        }
    }
}

impl Lump {
    /// What it threw where it landed: powder low over the floor, and chips where it is ice.
    fn bursts(
        &self,
        (index, ice): (usize, bool),
        out: &mut Vec<Sprite>,
        place: impl Fn(Vec3) -> Vec3,
    ) {
        let Some((gone, at, fell)) = self.landed.filter(|(gone, ..)| *gone < POWDER) else {
            return;
        };
        let share = gone / POWDER;
        let much = (fell / 9.0).min(1.0) * (self.size / 0.5).clamp(0.25, 1.4);
        let mut draws = Draws::new(index as u64 * 131 + 17);
        let mut thrown = |up: [f32; 2], fast: [f32; 2]| {
            let (turn, high, hard) = (draws.share(), draws.share(), draws.share());
            let (z, x) = (turn * std::f32::consts::TAU).sin_cos();
            let way = Vec3::new(x, up[0] + (up[1] - up[0]) * high, z);
            (way * (fast[0] + (fast[1] - fast[0]) * hard), hard)
        };
        let held = (1.0 - (-HELD * gone).exp()) / HELD;
        for _ in 0..PUFFS {
            let (goes, hard) = thrown([0.06, 0.34], [1.5, 6.5]);
            let size = much * (0.14 + 0.75 * share.sqrt()) * (0.6 + 0.7 * hard);
            let from = place(at + goes * (much * held));
            // Drawn out along its way as it leaves, a round puff once the air has stopped it.
            let along = goes.normalize_or(Vec3::X) * (size * (1.0 + 2.4 * (-HELD * gone).exp()));
            out.push(Sprite {
                at: from,
                size,
                rotation: 0.0,
                // Bluer than it is, or by a lamp it would look like fire.
                colour: Vec4::new(0.34, 0.60, 1.0, 0.13 * much.min(1.0)),
                fade: (1.0 - share).powi(2) * (gone / 0.03).min(1.0),
                look: SpriteLook::Dust,
                stretch: Some(place(at + goes * (much * held) + along) - from),
                lying: None,
                frame: None,
                inside: false,
            });
        }
        let chips = if ice { (CHIPS * much) as usize } else { 0 };
        for _ in 0..chips {
            let (goes, hard) = thrown([0.25, 1.1], [1.0, 4.2]);
            let lands = 2.0 * goes.y / GRAVITY;
            let flies = gone.min(lands);
            // Then it slides, and stops.
            let slid = 0.12 * (1.0 - (-6.0 * (gone - flies)).exp());
            let up = goes.y * flies - 0.5 * GRAVITY * flies * flies;
            let size = 0.018 + 0.05 * hard * hard;
            let turn = hard * 40.0 + flies * 14.0;
            out.push(Sprite {
                at: place(at + goes.with_y(0.0) * (flies + slid) + Vec3::Y * up),
                size,
                rotation: turn,
                colour: Vec4::new(0.36, 0.64, 1.0, 0.9),
                fade: (0.4 + 0.6 * (turn * 1.7).sin().abs()) * (1.0 - share).sqrt(),
                look: SpriteLook::Splinter,
                stretch: None,
                lying: None,
                frame: None,
                inside: false,
            });
        }
    }
}

impl Lump {
    /// The water it threw as it went into the sea.
    fn splash(&self, index: usize, out: &mut Vec<Sprite>, place: impl Fn(Vec3) -> Vec3) {
        let Some((gone, at, fell)) = self.landed.filter(|(gone, ..)| *gone < SPLASH) else {
            return;
        };
        let mut draws = Draws::new(index as u64 * 577 + 71);
        let much = (fell / 14.0).min(1.3);
        for _ in 0..7 {
            let (aside, along, high) = (draws.share() - 0.5, draws.share() - 0.5, draws.share());
            let leaps = 8.5 * much * (0.45 + 0.55 * high);
            let lasts = 2.0 * leaps / GRAVITY;
            let share = gone / lasts;
            if share >= 1.0 {
                continue;
            }
            let up = leaps * gone - 0.5 * GRAVITY * gone * gone;
            let size = much * (0.7 + 1.3 * share.sqrt());
            let frames = FRAMES * FRAMES;
            out.push(Sprite {
                at: place(at + Vec3::new(aside * 5.0 * gone, up + size * 0.2, along * 5.0 * gone)),
                size,
                rotation: aside * 0.8,
                colour: Vec4::new(0.9, 0.95, 1.0, 0.75),
                fade: 1.0 - share * share,
                look: SpriteLook::Splash,
                stretch: None,
                lying: None,
                frame: Some(((share * frames as f32) as u32).min(frames - 1)),
                inside: false,
            });
        }
    }
}

/// Radians a bell hangs aside, each stroke's swings dying away.
fn swung(struck: &[f64], seconds: f64) -> f32 {
    use std::f32::consts::TAU;
    let gone = struck
        .iter()
        .map(|at| (seconds - at) as f32)
        .filter(|gone| *gone > 0.0);
    let swings = gone.map(|gone| (-gone / SWINGS_LAST).exp() * (gone * SWINGS * TAU).sin() * SWUNG);
    swings.sum::<f32>().clamp(-0.8, 0.8)
}

/// How something stood on a table leans as the ship under it shudders, dying away.
fn shivering([from, degrees, until]: [f32; 3], seconds: f32) -> Quat {
    use std::f32::consts::TAU;
    let gone = seconds - from;
    if gone <= 0.0 || seconds >= until {
        return Quat::IDENTITY;
    }
    let left = 1.0 - gone / (until - from);
    let much = degrees.to_radians() * left * (gone / 0.05).min(1.0);
    let [along, across] = [13.0, 17.0].map(|beats: f32| (gone * beats * TAU).sin() * much);
    Quat::from_rotation_x(along) * Quat::from_rotation_z(across)
}

/// Between two turns it runs on through a third, and stops only where it is turned back.
fn worked(turns: &[(f32, [f32; 3])], seconds: f32) -> Vec3 {
    let at = |index: usize| (turns[index].0, Vec3::from(turns[index].1));
    let next = turns.partition_point(|(at, _)| *at <= seconds);
    if next == 0 || next == turns.len() {
        let end = next.saturating_sub(1);
        return turns
            .get(end)
            .map_or(Vec3::ZERO, |(_, turned)| (*turned).into());
    }
    let pace = |from: usize| {
        let ((start, was), (end, is)) = (at(from), at(from + 1));
        (is - was) / (end - start).max(1e-3)
    };
    // The harmonic mean of the paces either side: it never overshoots what it is told.
    let through = |index: usize| {
        if index == 0 || index + 1 == turns.len() {
            return Vec3::ZERO;
        }
        let (before, after) = (pace(index - 1), pace(index));
        let both = before * after;
        let mean = 2.0 * both / (before + after);
        Vec3::select(both.cmpgt(Vec3::ZERO), mean, Vec3::ZERO)
    };
    let ((start, was), (end, is)) = (at(next - 1), at(next));
    let long = (end - start).max(1e-3);
    let share = (seconds - start) / long;
    let (left, eased) = (1.0 - share, drawing::maths::ease(share));
    let bent = through(next - 1) * share * left * left - through(next) * share * share * left;
    was + (is - was) * eased + bent * long
}

impl Prop {
    /// In the world, in a shot told `on` that, where she steams so fast.
    pub fn stands(&self, (on, steams): (On, f32), hers: &Hers, seconds: f64) -> Mat4 {
        let space = hers.space(on, self.piece, self.rides);
        self.place(space, steams, seconds)
    }

    fn place(&self, (on, her): (On, Mat4), steams: f32, seconds: f64) -> Mat4 {
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - self.faces.to_radians());
        let leans = self.leans.to_radians() + swung(&self.struck, seconds);
        let since = (seconds - self.from - self.lies).max(0.0) as f32;
        let turned = Vec3::from(self.tumbles) * since + worked(&self.worked, seconds as f32);
        let turned = turned * 1f32.to_radians();
        let shivers = (self.shivers).map_or(Quat::IDENTITY, |told| shivering(told, seconds as f32));
        let own = Mat4::from_scale_rotation_translation(
            Vec3::splat(self.scale),
            turn * Quat::from_rotation_x(leans) * Quat::from_scaled_axis(turned) * shivers,
            Vec3::from(self.at)
                + (Vec3::from(self.goes) + Vec3::from(self.gathers) * (0.5 * since)) * since,
        );
        let place = match on {
            On::Sea => own,
            On::Her => her * own,
        };
        if !self.adrift {
            return place;
        }
        let bow = her.transform_vector3(Vec3::X).with_y(0.0);
        let gone = bow.normalize_or(Vec3::X) * (steams * seconds as f32);
        Mat4::from_translation(-gone) * place
    }
}

impl Held {
    pub fn held_at(&self, seconds: f64) -> bool {
        self.during
            .is_none_or(|[from, to]| (from..to).contains(&seconds))
    }

    /// Its pivot in one hand, its length down its -Y to another point, its front +Z.
    fn place(&self, holder: &Holder) -> Mat4 {
        let Holder { holds, grip, space } = holder;
        let (breast, turned) = grip.breast;
        let body = match self.by {
            By::Lapel => Mat3::from_quat(turned),
            _ => Mat3::from_cols(grip.up.cross(grip.ahead), grip.up, grip.ahead),
        };
        let point = |by: By| match by {
            By::Left => grip.palms[0].at,
            By::Right => grip.palms[1].at,
            By::Hung(at) => space.transform_point3(at.into()),
            By::Lapel => breast + turned * LAPEL,
            By::Chin => grip.head + body * Vec3::new(0.075, -0.075, 0.075),
            By::Bridge => {
                let mut fiddles = holds.iter().filter(|held| held.by == By::Chin);
                let fiddle = fiddles.find(|held| held.to != By::Bridge);
                fiddle.map_or(grip.head, |held| held.place(holder).transform_point3(BOWED))
            }
            By::Strings => grip.head + body * Vec3::new(0.06, -0.46, 0.29),
            By::Under => Vec3::ZERO,
        };
        let from = point(self.by) + body * Vec3::from(self.shift);
        let up = match self.to {
            By::Under => body * Vec3::Y,
            to => (from - point(to)).normalize_or(Vec3::Y),
        };
        let front = body * Vec3::from(self.looks);
        let front = (front - up * front.dot(up)).normalize_or(up.any_orthonormal_vector());
        let turn = Mat3::from_cols(up.cross(front), up, front);
        Mat4::from_translation(from) * Mat4::from_mat3(turn)
    }

    /// `place`, or on its way there from where it was held till this took it.
    fn handed(&self, place: Mat4, all: &[(&Held, &Holder)], seconds: f64) -> Mat4 {
        let Some([from, _]) = self.during else {
            return place;
        };
        if seconds >= from + self.over {
            return place;
        }
        let till = |held: &Held| held.during.is_some_and(|[_, to]| (to - from).abs() < 1e-6);
        let Some((held, holder)) = all.iter().find(|(held, _)| till(held)) else {
            return place;
        };
        let [(_, was, at), (_, is, to)] =
            [held.place(holder), place].map(|place| place.to_scale_rotation_translation());
        let share = eased((seconds - from) / self.over);
        Mat4::from_rotation_translation(was.slerp(is, share), at.lerp(to, share))
    }
}

impl Props {
    pub fn free(self, r: &mut Renderer) {
        for (mesh, _) in self.parts.into_values().flatten() {
            r.remove_mesh(mesh);
        }
        for paint in self.paints {
            r.remove_material(paint);
        }
        self.broken.free(r);
    }

    fn part(&mut self, r: &mut Renderer, finishes: &Finishes, part: &str) -> &Pieces {
        let Props {
            made: ahead,
            parts,
            paints,
            burning,
            broken,
            ..
        } = self;
        parts.entry(part.to_owned()).or_insert_with(|| {
            let kit = &finishes.kit;
            let ahead = (ahead.remove(part)).or_else(|| made(kit, part, r.lod_making()));
            let (Some(index), Some(ahead)) = (kit.part(part), ahead) else {
                log::error!("intro: no part {part} in the models");
                return Vec::new();
            };
            let pieces = kit.pieces(index, false).zip(ahead);
            let up = pieces.map(|((key, finish), PieceMade { creased, levels })| {
                let mesh = match creased {
                    Some((corners, order)) => r.add_mesh_slices_made(&corners, &order, &levels),
                    None => {
                        let (vertices, indices) = kit.piece_mesh(key);
                        r.add_mesh_slices_made(&vertices, &indices, &levels)
                    }
                };
                let paint = paint_of(part, finish, finishes).map(|look| match part {
                    BERG => broken.over(r, look, 1.0),
                    _ if LUMPS.contains(&part) => broken.over(r, look, FINER),
                    _ => look,
                });
                let Some(look) = paint else {
                    return (mesh, finishes.material(finish, true));
                };
                let paint = r.add_material(&look);
                paints.push(paint);
                if look.emissive != Vec3::ZERO {
                    burning.push((paint, look));
                }
                (mesh, paint)
            });
            up.collect()
        })
    }

    /// `fires`, 0 to 1: how much of its fire the water has left what burns.
    pub fn burn(&mut self, r: &mut Renderer, fires: f32) {
        if self.burning.is_empty() || self.burns == Some(fires) {
            return;
        }
        self.burns = Some(fires);
        for (paint, hottest) in &self.burning {
            let dimmed = MaterialDesc {
                emissive: hottest.emissive * fires,
                ..hottest.clone()
            };
            r.update_material(*paint, &dimmed);
        }
    }

    /// Every part `asked` for worked out off the window's thread, for `ready` to upload.
    pub fn begin(&mut self, asked: BTreeSet<String>, making: LodMaking, pool: &Arc<JobPool>) {
        self.broken.read();
        let pool = Arc::clone(pool);
        self.ahead = Some(Task::spawn("the film's things", move || {
            let kit = match model_kit() {
                Ok(kit) => kit,
                Err(why) => panic!("{why}"),
            };
            let asked: Vec<String> = asked.into_iter().collect();
            let all = pool.par_map(&asked, 1, |part| made(&kit, part, making));
            let all = asked.into_iter().zip(all);
            all.filter_map(|(part, made)| Some((part, made?))).collect()
        }));
    }

    /// What was asked of `ready` is not all there yet.
    pub fn waits(&self) -> bool {
        !self.whole
    }

    /// Every part `asked` for on the GPU ahead of its shot, a few a frame.
    pub fn ready(
        &mut self,
        r: &mut Renderer,
        finishes: &Finishes,
        asked: impl Iterator<Item = String>,
    ) {
        self.whole = false;
        self.broken.read();
        if let Some(ahead) = self.ahead.take_if(|ahead| ahead.is_done()) {
            match ahead.wait() {
                Ok(made) => self.made = made,
                Err(why) => log::error!("the film's things are made as they are met: {why}"),
            }
        }
        if self.ahead.is_some() || self.broken.is_coming() {
            return;
        }
        let begun = Instant::now();
        for part in asked {
            if begun.elapsed() > UPLOADS {
                return;
            }
            self.part(r, finishes, &part);
        }
        self.whole = true;
    }

    pub fn put(
        &mut self,
        r: &mut Renderer,
        finishes: &Finishes,
        (part, inside): (&str, bool),
        place: Mat4,
        items: &mut Vec<DrawItem>,
    ) {
        let layers = crate::draw_layers::layers(inside);
        let pieces = self.part(r, finishes, part).iter();
        let drawn = |&(mesh, paint): &_| DrawItem::new(mesh, paint, place).with_layers(layers);
        items.extend(pieces.map(drawn));
    }

    /// In its hand, or on its way to the floor from where that let it go.
    fn held(&mut self, index: usize, held: &Held, holder: &Holder, seconds: f64) -> Option<Mat4> {
        let space = holder.space;
        if held.held_at(seconds) {
            let place = held.place(holder);
            if held.drops.is_some() {
                let place = space.inverse() * place;
                let last = self.let_go.get(&index);
                let last = last.filter(|last| (0.0..LAST_SEEN).contains(&(seconds - last.at)));
                let going = last.map_or(Vec3::ZERO, |last| {
                    let went = (place.w_axis - last.place.w_axis).truncate();
                    went / ((seconds - last.at) as f32).max(1e-3)
                });
                let going = going.min(going.with_y(0.0)).clamp_length_max(FLUNG);
                let at = seconds;
                self.let_go.insert(index, LetGo { at, place, going });
            }
            return Some(place);
        }
        let (floor, [_, to]) = (held.drops?, held.during?);
        let last = self.let_go.get(&index)?;
        let seen = seconds >= to && (to - last.at).abs() < LAST_SEEN;
        seen.then(|| space * last.fallen(floor, seconds))
    }

    /// What `holders` hold, each in its hand or fallen from it.
    pub fn draw_held(
        &mut self,
        r: &mut Renderer,
        finishes: &Finishes,
        holders: &[Holder],
        seconds: f64,
        items: &mut Vec<DrawItem>,
    ) {
        let all = holders.iter();
        let all = all.flat_map(|holder| holder.holds.iter().map(move |held| (held, holder)));
        let all: Vec<_> = all.collect();
        for (index, &(held, holder)) in all.iter().enumerate() {
            if let Some(place) = self.held(index, held, holder, seconds) {
                let place = held.handed(place, &all, seconds);
                self.put(r, finishes, (&held.part, holder.grip.inside), place, items);
            }
        }
    }

    /// What `sheds` let fall, in the space they are told in.
    pub fn draw_shed(
        &mut self,
        r: &mut Renderer,
        finishes: &Finishes,
        (sheds, on, her): (&[Shed], On, Mat4),
        seconds: f64,
        items: &mut Vec<DrawItem>,
        grains: &mut Vec<Sprite>,
    ) {
        for shed in sheds {
            for index in 0..shed.count {
                let Some(lump) = shed.lump(index, seconds) else {
                    continue;
                };
                let place = |at: Vec3| placed(on, at.to_array(), her);
                if lump.sunk {
                    lump.splash(index, grains, place);
                    continue;
                }
                let (part, scale) = shed.part(&lump);
                let own = Mat4::from_scale_rotation_translation(
                    Vec3::splat(scale),
                    lump.turn,
                    place(lump.at),
                );
                let pieces = self.part(r, finishes, part).iter();
                items.extend(pieces.map(|&(mesh, paint)| DrawItem::new(mesh, paint, own)));
                lump.bursts((index, shed.parts.is_empty()), grains, place);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shed() -> Shed {
        let text = r#"{"from": 1, "seconds": 2, "count": 40, "at": [0, 9, 0], "reach": [2, 1, 2],
            "going": [0, 0, -3], "floor": 1.5, "sizes": [0.1, 0.6]}"#;
        serde_json::from_str(text).expect("ice")
    }

    #[test]
    fn ice_falls_to_the_floor_leaps_and_comes_to_rest_the_same_each_time() {
        let shed = shed();
        assert!((0..40).all(|index| shed.lump(index, 0.9).is_none()));
        let mut higher = 0;
        for index in 0..40 {
            let rest = shed.lump(index, 14.0).expect("fallen");
            let later = shed.lump(index, 14.5).expect("fallen");
            assert!(rest.at.distance(later.at) < 0.02, "{index} still goes");
            assert!((rest.at.y - 1.5 - rest.size * 0.2).abs() < 0.02, "{rest:?}");
            assert!(rest.size >= 0.1 && rest.size <= 0.6);
            let again = shed.lump(index, 14.0).expect("fallen");
            assert_eq!(rest.at, again.at);
            higher += usize::from(shed.lump(index, 3.0).is_some_and(|l| l.at.y > 2.5));
        }
        assert!(higher > 3, "{higher} in the air");
    }

    #[test]
    fn ice_bursts_into_powder_and_chips_over_the_floor_and_a_chair_into_powder_alone() {
        let shed = shed();
        let of = |ice: bool, look: SpriteLook, seconds: f64| {
            let mut grains = Vec::new();
            for index in 0..40 {
                let lump = shed.lump(index, seconds);
                if let Some(lump) = lump {
                    lump.bursts((index, ice), &mut grains, |at| at);
                }
            }
            grains.retain(|grain| grain.look == look);
            grains
        };
        assert!(of(true, SpriteLook::Dust, 3.2).len() > 40);
        let chips = of(true, SpriteLook::Splinter, 3.2);
        assert!(chips.len() > 40, "{}", chips.len());
        assert!(chips.iter().all(|chip| (1.5..4.0).contains(&chip.at.y)));
        assert!(of(false, SpriteLook::Splinter, 3.2).is_empty());
        assert!(of(true, SpriteLook::Dust, 20.0).is_empty(), "all settled");
    }

    #[test]
    fn what_a_hand_lets_go_of_falls_from_there_and_comes_to_lie_flat() {
        let from = Mat4::from_rotation_translation(Quat::from_rotation_z(0.4), Vec3::Y * 2.0);
        let going = Vec3::new(1.0, 0.5, 0.0);
        let let_go = LetGo {
            at: 1.0,
            place: from,
            going,
        };
        let at = |seconds: f64| let_go.fallen(1.0, seconds).w_axis.truncate();
        assert!(at(1.0).distance(Vec3::Y * 2.0) < 1e-4);
        assert!((at(1.02) - at(1.0)).distance(going * 0.02) < 5e-3);
        assert!((1..80).all(|step| at(1.0 + f64::from(step) * 0.02).y >= 1.0));
        let rest = let_go.fallen(1.0, 4.0);
        assert!((rest.w_axis.y - 1.0 - LIES_OVER).abs() < 1e-3);
        assert!(rest.transform_vector3(Vec3::Y).y.abs() < 1e-3, "on end");
        assert!(at(4.0).distance(at(4.5)) < 1e-3, "still goes");
    }

    #[test]
    fn what_falls_into_the_sea_throws_a_splash_and_is_gone() {
        let shed: Shed = serde_json::from_str(
            r#"{"parts": ["chair", "table"], "sinks": true, "from": 0, "seconds": 1, "count": 12,
                "at": [0, 15, 0], "reach": [1, 1, 1], "floor": 0, "sizes": [1, 1]}"#,
        )
        .expect("wreckage");
        for index in 0..12 {
            let falling = shed.lump(index, 1.1).expect("on its way");
            assert!(!falling.sunk);
            assert_eq!(shed.part(&falling), (["chair", "table"][index % 2], 1.0));
            let gone = shed.lump(index, 3.4).expect("fallen");
            let mut grains = Vec::new();
            gone.splash(index, &mut grains, |at| at);
            assert!(gone.sunk && !grains.is_empty(), "{gone:?}");
            assert!(grains.iter().all(|grain| (0.0..14.0).contains(&grain.at.y)));
        }
    }

    #[test]
    fn what_a_wave_carries_goes_with_it_turning_over() {
        let trunk: Prop = serde_json::from_str(
            r#"{"part": "luggage", "at": [9, 1, 2], "from": 2, "goes": [-4, 0, 0], "tumbles": [90, 0, 0]}"#,
        )
        .expect("a trunk");
        let place = |seconds| trunk.place((On::Sea, Mat4::IDENTITY), 0.0, seconds);
        assert_eq!(place(2.0).w_axis.truncate(), Vec3::new(9.0, 1.0, 2.0));
        assert_eq!(place(3.0).w_axis.truncate(), Vec3::new(5.0, 1.0, 2.0));
        let up = place(3.0).transform_vector3(Vec3::Y);
        assert!(up.y.abs() < 1e-5, "a quarter over in a second: {up}");
    }

    #[test]
    fn what_slides_lies_still_first_and_gathers_way() {
        let chest: Prop = serde_json::from_str(
            r#"{"part": "luggage", "at": [0, 3, 1], "lies": 1.5, "goes": [1, 0, 0], "gathers": [4, 0, 0]}"#,
        )
        .expect("a chest");
        let along = |seconds| {
            let place = chest.place((On::Sea, Mat4::IDENTITY), 0.0, seconds);
            place.w_axis.x
        };
        assert_eq!([0.0, 1.5, 2.5, 3.5].map(along), [0.0, 0.0, 3.0, 10.0]);
    }

    #[test]
    fn a_lever_stops_where_it_is_thrown_back_and_a_wheel_runs_on_from_hand_to_hand() {
        let thrown = [
            (0.5, [-78.0, 0.0, 0.0]),
            (0.9, [84.0, 0.0, 0.0]),
            (1.0, [78.0, 0.0, 0.0]),
        ];
        let at = |seconds: f32| worked(&thrown, seconds).x;
        assert_eq!([0.0, 0.5, 1.0, 4.0].map(at), [-78.0, -78.0, 78.0, 78.0]);
        assert!((0..100).all(|step| (-78.0..=84.0).contains(&at(step as f32 * 0.02))));
        assert!((at(0.9) - at(0.89)).abs() < 1.0, "it is still at its stop");
        let wheel = [0.0, 1.0, 2.0, 3.0].map(|at| (at, [0.0, 0.0, at * 90.0]));
        let pace = |at: f32| worked(&wheel, at + 0.01).z - worked(&wheel, at - 0.01).z;
        assert!((pace(1.0) - 1.8).abs() < 0.02, "{}", pace(1.0));
        assert_eq!(worked(&[], 3.0), Vec3::ZERO);
    }

    #[test]
    fn a_struck_bell_swings_and_hangs_still_again() {
        assert_eq!(swung(&[1.0], 0.5), 0.0);
        let most = (0..60)
            .map(|frame| swung(&[1.0], 1.0 + f64::from(frame) / 60.0).abs())
            .fold(0.0, f32::max);
        assert!(most > 0.14, "{most}");
        assert!(swung(&[1.0], 12.0).abs() < 1e-3);
    }

    #[test]
    fn what_is_held_goes_from_one_hand_to_the_other_its_front_the_way_told() {
        let held: Held = serde_json::from_str(
            r#"{"part": "coal_shovel", "by": "right", "to": "left", "looks": [0, 1, 0]}"#,
        )
        .expect("a shovel");
        let hands = [Vec3::new(0.2, 0.8, 0.6), Vec3::new(-0.2, 1.1, 0.2)];
        let holder = Holder {
            holds: &[],
            grip: gripping(hands),
            space: Mat4::from_translation(Vec3::new(0.0, 2.0, 1.0)),
        };
        let rope: Held = serde_json::from_str(
            r#"{"part": "bell_rope", "by": {"hung": [0, 1, 0]}, "to": "right", "looks": [0, 0, 1]}"#,
        )
        .expect("a bell's rope");
        let place = rope.place(&holder);
        let down = place.transform_vector3(Vec3::NEG_Y);
        let crown = Vec3::new(0.0, 3.0, 1.0);
        assert!(place.w_axis.truncate().distance(crown) < 1e-5);
        assert!(down.dot((hands[1] - crown).normalize()) > 0.9999);
        let place = held.place(&holder);
        assert!(place.transform_point3(Vec3::ZERO).distance(hands[1]) < 1e-5);
        let long = hands[1].distance(hands[0]);
        assert!(
            place
                .transform_point3(Vec3::NEG_Y * long)
                .distance(hands[0])
                < 1e-4
        );
        assert!(place.transform_vector3(Vec3::Z).y > 0.7);
        let worn: Held = serde_json::from_str(
            r#"{"part": "white_flower", "by": "lapel", "to": "under", "looks": [0, 0, 1]}"#,
        )
        .expect("a buttonhole");
        let place = worn.place(&holder);
        let (breast, leant) = holder.grip.breast;
        assert!(place.transform_vector3(Vec3::Y).distance(leant * Vec3::Y) < 1e-5);
        assert!(place.w_axis.truncate().distance(breast + leant * LAPEL) < 1e-5);
    }

    #[test]
    fn a_flower_goes_from_her_fingers_to_his_coat_and_never_leaps() {
        let holds = |text: &str| -> Vec<Held> { serde_json::from_str(text).expect("a flower") };
        let hers = holds(
            r#"[{"part": "flower", "by": "left", "to": "under", "looks": [0, 0, 1], "during": [0, 1]}]"#,
        );
        let his = holds(
            r#"[{"part": "flower", "by": "lapel", "to": "under", "looks": [0, 1, 0.2], "during": [1, 9], "over": 0.5}]"#,
        );
        let hands = [Vec3::new(0.3, 1.4, 0.5), Vec3::new(-0.2, 1.1, 0.2)];
        let [her, him] = [&hers, &his].map(|holds| Holder {
            holds,
            grip: gripping(hands),
            space: Mat4::IDENTITY,
        });
        let all = [(&hers[0], &her), (&his[0], &him)];
        let at = |seconds: f64| {
            let (held, holder) = all[usize::from(seconds >= 1.0)];
            held.handed(held.place(holder), &all, seconds)
        };
        let gone = |a: f64, b: f64| at(a).w_axis.distance(at(b).w_axis);
        let whole = gone(0.5, 9.0);
        assert!(whole > 0.1 && gone(0.999, 1.0) < 1e-4, "{whole}");
        let frames = (0..30).map(|frame| 0.9 + f64::from(frame) / 30.0);
        let most = frames.map(|t| gone(t, t + 1.0 / 30.0)).fold(0.0, f32::max);
        assert!(most < whole * 0.12, "{most} of {whole}");
        assert!(gone(1.5, 9.0) < 1e-6);
    }

    #[test]
    fn a_bow_goes_from_its_hand_over_the_strings_of_the_fiddle_at_the_chin() {
        let holds: Vec<Held> = serde_json::from_str(
            r#"[{"part": "violin_bow", "by": "right", "to": "bridge", "looks": [0, -1, 0]},
                {"part": "violin", "by": "chin", "to": "left", "looks": [-0.5, 1, 0], "shift": [-0.05, 0, 0]}]"#,
        )
        .expect("a fiddler's");
        let holder = Holder {
            holds: &holds,
            grip: gripping([Vec3::new(0.3, 1.45, 0.5), Vec3::new(-0.3, 1.3, 0.4)]),
            space: Mat4::IDENTITY,
        };
        let [bow, fiddle] = [0, 1].map(|index: usize| holds[index].place(&holder));
        let crossed = bow.inverse() * fiddle.transform_point3(BOWED).extend(1.0);
        assert!(
            crossed.x.abs() < 1e-4 && crossed.z.abs() < 1e-4,
            "{crossed}"
        );
        assert!(
            (-0.7..-0.1).contains(&crossed.y),
            "past its hair: {crossed}"
        );
    }

    fn gripping(hands: [Vec3; 2]) -> Grip {
        Grip {
            palms: hands.map(|at| Palm {
                at,
                ..Palm::default()
            }),
            arms: [[Vec3::Y; 3]; 2],
            breast: (Vec3::new(0.0, 1.3, 0.0), Quat::from_rotation_x(0.3)),
            head: Vec3::new(0.0, 1.55, 0.0),
            mouth: Vec3::new(0.0, 1.6, 0.1),
            looks: Quat::IDENTITY,
            breathes: Vec3::Z,
            up: Vec3::Y,
            ahead: Vec3::Z,
            inside: true,
        }
    }
}
