//! A great water simulated ahead (tools/film_water, ADR 0398), played back by the second.

use super::reel::Reel;
use crate::sinking::water_look::flood_look;
use drawing::sprites::{clot_frame, Sprite, SpriteLook};
use flate2::read::ZlibDecoder;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use serde::Deserialize;
use shoal_jobs::{JobPool, Task};
use shoal_render::{
    DrawItem, Flow, MaterialDesc, MaterialHandle, MeshData, MeshHandle, Renderer, Surface, Vertex,
    Water, LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use std::collections::BTreeMap;
use std::io::Read;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

const MAGIC: &[u8; 4] = b"POUR";
/// Metres a step of a drop's size is (tools/film_water/pack.py's own).
const GRAIN: f32 = 1e-4;
/// m/s² its drops fall at, seconds they are seen, and seconds of their way a room's is drawn long.
const GRAVITY: f32 = 9.81;
const DROPS_LAST: f32 = 0.85;
const ROOM_SHUTTER: f32 = 1.0 / 110.0;
const DROP: Vec4 = Vec4::new(0.86, 0.92, 0.92, 0.8);
/// Metres under where it was thrown it is water again, and wide from which it is a clot of drops.
const DROPS_FALL: f32 = 0.35;
const CLOTS: f32 = 0.05;
/// One drop in so many has a puff of finer ones about it, as a clot has.
const PUFFS: usize = 14;
const PUFF: Vec4 = Vec4::new(0.88, 0.93, 0.94, 0.20);
/// Of the smoke's pictures, the first few: whole and thick.
const PUFF_FRAMES: u32 = 4;
/// Seconds in which the air stops a puff, and metres it is wide at first and at last.
const STOPS: f32 = 0.3;
const PUFF_WIDE: [f32; 2] = [0.14, 0.75];
/// In a room, the share of that width and of its cover: more, and a wave down a corridor is fog.
const ROOM_HAZE: [f32; 2] = [0.7, 0.45];
/// m/s the night air goes over the sea, and the finest and the heaviest of a sea's mist sinks.
const AIR: Vec3 = Vec3::new(-0.8, 0.0, 0.5);
const SINKS: [f32; 2] = [0.6, 6.5];
/// The cover of a puff of it.
const SEA_HAZE: f32 = 0.10;
/// A sea's drop: of the size told, how much is drawn, and the seconds of its way it is long.
const SEA_FINE: f32 = 0.4;
const SEA_DROP: f32 = 0.5;
const SEA_SHUTTER: f32 = 1.0 / 96.0;
/// Under the northern lights' violet its shaded side would be pink.
const SEA_TINT: Vec3 = Vec3::new(0.86, 1.0, 1.05);
/// Of how far off it is, the least one is drawn wide, a pixel or so: finer ones are fainter.
const HAIR: f32 = 0.0011;
/// Metres off the lens at which a drop and a puff begin to be seen, and by which they are whole.
const DROPS_CLEAR: [f32; 2] = [0.45, 1.3];
const PUFFS_CLEAR: [f32; 2] = [1.0, 3.2];
/// Seconds a room's lump of froth is seen, and what froth's white is.
const FROTH_LASTS: f32 = 0.2;
const FROTH: Vec3 = Vec3::new(0.86, 0.91, 0.91);
/// Of the size told of anything thrown, how much is drawn in a room.
const ROOM_FINE: f32 = 0.55;

/// What one thing thrown in a room is seen to be: so many drops, smoke if drawn as one.
struct Burst {
    drops: usize,
    /// Metres.
    size: f32,
    /// How far about it they begin, of its size, and how far aside they fly, of its speed.
    about: f32,
    aside: f32,
    /// 1 if they fall, 0 if they ride the water.
    falls: f32,
}

const OF_A_CLOT: Burst = Burst {
    drops: 12,
    size: 0.018,
    about: 0.3,
    aside: 0.55,
    falls: 1.0,
};
const OF_FROTH: Burst = Burst {
    drops: 7,
    size: 0.022,
    about: 1.1,
    aside: 0.15,
    falls: 0.0,
};

/// Seconds a sea's froth is in the air, and m/s the highest of it is thrown up at.
const SEA_FROTH_LASTS: f32 = 0.7;
const TOSSED: f32 = 2.4;
/// Times its size a clot is drawn wide at first and at last, and times that it is long.
const CLOT_WIDE: [f32; 2] = [1.3, 2.7];
const CLOT_LONG: f32 = 1.25;
/// Of the light, what drop after drop passes on to a clot that none of it reaches.
const PASSED_ON: f32 = 0.12;
/// The cover of froth tossed up, and of a clot of drops.
const TOSSED_THICK: f32 = 0.55;
const CLOT_THICK: f32 = 0.6;
/// m/s at which it is as broken as water gets.
const BROKEN: f32 = 7.0;
/// Of a sea, the foam and the cover (of 255) it is thick from, which the sea before it mirrors.
const THICK: (f32, u8) = (0.5, 200);
/// Metres that lies within its skin, and its colour: any whiter, thin foam over it is milk.
const WITHIN: f32 = 0.05;
const CORE: Vec4 = Vec4::new(0.50, 0.57, 0.59, 1.0);
/// What a metre of water as clouded as can be hides, and the share of light it sends back.
const CLOUD: f32 = 9.0;
const CLOUDED: Vec3 = Vec3::new(0.115, 0.165, 0.16);
const DROPS_PER_JOB: usize = 4096;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Torrent {
    /// `assets/film/water`'s, by its name; told in her space, or in the sea's if it is of the sea.
    pub water: String,
    /// The shot's second it begins at: it stands as it begins till then.
    #[serde(default)]
    pub from: f64,
    /// Metres it is laid from where it was worked out, to follow her where she now goes by there.
    #[serde(default)]
    pub shifts: [f32; 3],
    /// What it carries, in the order its water was told them (waters.py's `floats`).
    #[serde(default)]
    pub bears: Vec<Borne>,
    /// The air and silt beaten into it: 0 is as clear as her rooms' water, 1 as thick as milk.
    #[serde(default)]
    pub clouds: f32,
    /// Of the finest spray about all it throws, the share seen: whole, a far splash is steam.
    #[serde(default = "whole")]
    pub mist: f32,
    /// The slope of the ripples where it lies calm: a room still filling is never glass.
    #[serde(default)]
    pub stirs: f32,
    /// How far a room's froth gathers and parts, 0 to 1: seen near and even, it is marble.
    #[serde(default)]
    pub parts: f32,
}

fn whole() -> f32 {
    1.0
}

impl Torrent {
    fn space(&self, sea: bool, her: Mat4) -> Mat4 {
        let space = if sea { Mat4::IDENTITY } else { her };
        space * Mat4::from_translation(Vec3::from(self.shifts))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Borne {
    /// Of `assets/models`.
    pub part: String,
    /// The part's own middle, metres from its pivot.
    #[serde(default)]
    pub middle: [f32; 3],
}

#[derive(Debug, Deserialize)]
struct Head {
    fps: f64,
    /// m/s of the most a byte of speed holds.
    fastest: f32,
    low: [f32; 3],
    high: [f32; 3],
    /// Bytes of each, deflated.
    frames: Vec<usize>,
    drops: usize,
    /// By thing and frame: its middle in the water's space, and its turn.
    #[serde(default)]
    floats: Vec<Vec<[f32; 7]>>,
    /// The sea itself, over its face: what stands still of it is left to the game's own.
    #[serde(default)]
    sea: bool,
    /// A room's whose corners tell how much of them shows, as a sea's do: it breaks off its waders.
    #[serde(default)]
    shows: bool,
    /// Times a room's water it is large.
    #[serde(default = "a_rooms")]
    grows: f32,
}

fn a_rooms() -> f32 {
    1.0
}

struct Drop {
    born: f32,
    at: Vec3,
    goes: Vec3,
    /// Below nought, a lump of froth so large riding the water.
    size: f32,
    /// How lit it lies, 0 to 1: less in a hollow, or behind other spray.
    light: f32,
}

struct Corner {
    at: Vec3,
    normal: Vec3,
    goes: Vec3,
    foam: f32,
    /// How much of what is about it is water, 0 to 255: more in a hollow, less on a crest.
    hollow: u8,
    /// How much of it is seen, 0 to 255: a sea thins out into the game's own.
    shows: u8,
}

/// The water's skin at one of its frames, its triangles from the farthest from an eye.
struct Face {
    frame: usize,
    corners: Vec<Corner>,
    indices: Vec<u32>,
}

/// One of `assets/film/water`: its frames deflated, each unpacked as it is shown.
struct Pour {
    head: Head,
    frames: Vec<Vec<u8>>,
    /// As they are thrown, and by frame the first thrown in it or after.
    drops: Vec<Drop>,
    thrown: Vec<usize>,
}

/// What is left to read of a frame.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let (taken, rest) = (self.0.split_at_checked(count)).ok_or("it ends early")?;
        self.0 = rest;
        Ok(taken)
    }

    fn count(&mut self) -> Result<usize, String> {
        let bytes = self.take(4)?.try_into().expect("four bytes");
        Ok(u32::from_le_bytes(bytes) as usize)
    }

    /// Steps from each to the next, their low bytes and then their high ones.
    fn wide(&mut self, count: usize) -> Result<Vec<u16>, String> {
        let (low, high) = (self.take(count)?, self.take(count)?);
        let mut now = 0u16;
        let steps = low.iter().zip(high);
        Ok(steps
            .map(|(&low, &high)| {
                let step = u16::from_le_bytes([low, high]);
                now = now.wrapping_add((step >> 1) ^ (step & 1).wrapping_neg());
                now
            })
            .collect())
    }

    fn narrow(&mut self, count: usize) -> Result<Vec<u8>, String> {
        let mut now = 0u8;
        let steps = self.take(count)?.iter();
        Ok(steps
            .map(|&step| {
                now = now.wrapping_add((step >> 1) ^ (step & 1).wrapping_neg());
                now
            })
            .collect())
    }
}

fn inflated(packed: &[u8]) -> Result<Vec<u8>, String> {
    let mut raw = Vec::with_capacity(packed.len() * 3);
    let read = ZlibDecoder::new(packed).read_to_end(&mut raw);
    read.map_err(|e| e.to_string())?;
    Ok(raw)
}

fn path(name: &str) -> PathBuf {
    crate::asset_path(&format!("film/water/{name}.pour"))
}

/// -1 to 1, of a byte with its sign.
fn share(byte: u8) -> f32 {
    f32::from(byte.cast_signed()) / 127.0
}

impl Head {
    fn place(&self, at: [u16; 3]) -> Vec3 {
        let (low, high) = (Vec3::from(self.low), Vec3::from(self.high));
        low + (high - low) * Vec3::from(at.map(f32::from)) / 65535.0
    }

    fn speed(&self, goes: [u8; 3]) -> Vec3 {
        Vec3::from(goes.map(share)) * self.fastest
    }

    /// The drops, and by frame the first of it or after.
    fn scattered(&self, raw: &[u8]) -> Result<(Vec<Drop>, Vec<usize>), String> {
        let (mut left, count) = (Bytes(raw), self.drops);
        let (frame, before) = (left.wide(count)?, left.narrow(count)?);
        if !frame.is_sorted() {
            return Err("its drops are not in their order".into());
        }
        let from = |of: usize| frame.partition_point(|&born| usize::from(born) < of);
        let thrown = (0..=self.frames.len() + 1).map(from).collect();
        let [x, y, z] = [left.wide(count)?, left.wide(count)?, left.wide(count)?];
        let [a, b, c] = [
            left.narrow(count)?,
            left.narrow(count)?,
            left.narrow(count)?,
        ];
        let (size, light) = (left.wide(count)?, left.narrow(count)?);
        let drops = (0..count).map(|k| Drop {
            born: (f32::from(frame[k]) - f32::from(before[k]) / 255.0) / self.fps as f32,
            at: self.place([x[k], y[k], z[k]]),
            goes: self.speed([a[k], b[k], c[k]]),
            size: f32::from(size[k].cast_signed()) * GRAIN,
            light: f32::from(light[k]) / 255.0,
        });
        Ok((drops.collect(), thrown))
    }
}

impl Pour {
    fn load(name: &str) -> Result<Pour, String> {
        let raw = std::fs::read(path(name)).map_err(|e| e.to_string())?;
        let mut left = Bytes(&raw);
        if left.take(4)? != MAGIC {
            return Err("not a pour".into());
        }
        let head = left.count()?;
        let head: Head = serde_json::from_slice(left.take(head)?).map_err(|e| e.to_string())?;
        let frames = head.frames.iter().map(|&bytes| left.take(bytes));
        let frames = frames.map(|frame| frame.map(<[u8]>::to_vec));
        let frames: Vec<Vec<u8>> = frames.collect::<Result<_, _>>()?;
        if frames.is_empty() {
            return Err("no frames".into());
        }
        let (drops, thrown) = head.scattered(&inflated(left.0)?)?;
        Ok(Pour {
            drops,
            thrown,
            frames,
            head,
        })
    }

    /// Those that may be in the air `seconds` into it, if none is longer than `longest`.
    fn flying(&self, seconds: f32, longest: f32) -> Range<usize> {
        let fps = self.head.fps as f32;
        let last = self.thrown.len() - 1;
        let at = |frame: f32| self.thrown[(frame.max(0.0) as usize).min(last)];
        at(((seconds - longest) * fps).floor())..at((seconds * fps).ceil() + 2.0)
    }

    fn face(&self, frame: usize, eye: Vec3) -> Result<Face, String> {
        let packed = &self.frames[frame];
        if packed.is_empty() {
            return Ok(Face {
                frame,
                corners: Vec::new(),
                indices: Vec::new(),
            });
        }
        let raw = inflated(packed)?;
        let mut left = Bytes(&raw);
        let (corners, faces) = (left.count()?, left.count()?);
        let [x, y, z] = [
            left.wide(corners)?,
            left.wide(corners)?,
            left.wide(corners)?,
        ];
        let [u, v] = [left.narrow(corners)?, left.narrow(corners)?];
        let [a, b, c] = [
            left.narrow(corners)?,
            left.narrow(corners)?,
            left.narrow(corners)?,
        ];
        let [foam, hollow] = [left.narrow(corners)?, left.narrow(corners)?];
        let shows = match self.head.sea || self.head.shows {
            true => left.narrow(corners)?,
            false => vec![255; corners],
        };
        let corners = (0..corners).map(|k| Corner {
            at: self.head.place([x[k], y[k], z[k]]),
            normal: unfolded(Vec2::new(share(u[k]), share(v[k]))),
            goes: self.head.speed([a[k], b[k], c[k]]),
            foam: f32::from(foam[k]) / 255.0,
            hollow: hollow[k],
            shows: shows[k],
        });
        let corners: Vec<Corner> = corners.collect();
        let codes = left.take(faces * 3)?;
        let mut far = left.0.as_chunks().0.iter().copied().map(u16::from_le_bytes);
        let mut met = 0u32;
        let mut indices = Vec::with_capacity(codes.len());
        for &code in codes {
            let back = match code {
                255 => far.next().ok_or("its faces end early")?.into(),
                near => u32::from(near),
            };
            let index = met.checked_sub(back).ok_or("a face of no corner")?;
            met = met.max(index + 1);
            indices.push(index);
        }
        if met as usize > corners.len() {
            return Err(format!("{met} corners met of {}", corners.len()));
        }
        Ok(Face {
            frame,
            indices: far_first(&corners, &indices, eye),
            corners,
        })
    }
}

fn far_first(corners: &[Corner], indices: &[u32], eye: Vec3) -> Vec<u32> {
    let place = |index: u32| corners[index as usize].at;
    let faces = indices.as_chunks::<3>().0;
    let mut order: Vec<(f32, u32)> = (faces.iter().zip(0..))
        .map(|(&[a, b, c], at)| {
            let middle = (place(a) + place(b) + place(c)) / 3.0;
            (middle.distance_squared(eye), at)
        })
        .collect();
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let sorted = order.iter().map(|&(_, at)| faces[at as usize]);
    sorted.flatten().collect()
}

/// A normal off its place on an octahedron, up its middle.
fn unfolded(at: Vec2) -> Vec3 {
    let up = 1.0 - at.x.abs() - at.y.abs();
    let folds = (-up).max(0.0);
    let back = |along: f32| along - folds * along.signum();
    Vec3::new(back(at.x), up, back(at.y)).normalize_or(Vec3::Y)
}

fn look(grows: f32, torrent: &Torrent) -> MaterialDesc {
    let flood = flood_look();
    let Surface::Water(water) = flood.surface else {
        unreachable!("a flood is of water");
    };
    let hides = CLOUD * torrent.clouds;
    let share = hides / (hides + water.absorb.y);
    MaterialDesc {
        surface: Surface::Water(Water {
            flow: Flow::Torrent {
                grows,
                stirs: torrent.stirs,
                parts: torrent.parts,
            },
            absorb: water.absorb + Vec3::splat(hides),
            scatter: water.scatter.lerp(CLOUDED, share),
            ..water
        }),
        ..flood
    }
}

struct Kept {
    /// When its file was.
    written: Option<SystemTime>,
    coming: Option<Task<Result<Pour, String>>>,
    pour: Option<Arc<Pour>>,
    shown: Option<Face>,
    /// The frame to be shown after it, unpacked ahead.
    next: Option<(usize, Task<Result<Face, String>>)>,
    /// And how clouded, how stirred and how parted its material is.
    drawn: Option<(MeshHandle, MaterialHandle, [f32; 3])>,
    /// A sea's thick foam, drawn ahead of the sea so that it is mirrored in it.
    core: Option<(MeshHandle, MaterialHandle)>,
}

/// How a torrent lies in the world, and the eye in the torrent's own space.
#[derive(Clone, Copy)]
struct Seen {
    place: Mat4,
    eye: Vec3,
    grows: f32,
    sea: bool,
    /// Seconds the longest any of it is in the air.
    longest: f32,
    /// The share of its finest spray.
    mist: f32,
}

impl Seen {
    fn of(head: &Head, place: Mat4, eye: Vec3) -> Seen {
        Seen {
            place,
            eye: place.inverse().transform_point3(eye),
            grows: head.grows,
            sea: head.sea,
            longest: DROPS_LAST * head.grows.powf(0.75),
            mist: 1.0,
        }
    }
}

impl Kept {
    fn pour(&mut self, name: &str) -> Option<Arc<Pour>> {
        if let Some(coming) = self.coming.take() {
            let pour = coming.wait().and_then(|read| read);
            let pour = pour.map_err(|why| log::error!("the torrent {name}: {why}"));
            self.pour = pour.ok().map(Arc::new);
        }
        self.pour.clone()
    }

    /// Shown again while it is the same, and otherwise made ready by the time it is asked for.
    fn face(&mut self, pour: &Arc<Pour>, frame: usize, eye: Vec3) -> Result<&Face, String> {
        let before = self.shown.as_ref().map(|shown| shown.frame);
        if before != Some(frame) {
            let ahead = self.next.take().filter(|&(of, _)| of == frame);
            let face = match ahead {
                Some((_, coming)) => coming.wait()??,
                None => pour.face(frame, eye)?,
            };
            self.shown = Some(face);
            let step = before.map_or(1, |before| frame.saturating_sub(before).clamp(1, 4));
            let after = frame + step;
            if after < pour.frames.len() {
                let pour = Arc::clone(pour);
                let coming = Task::spawn("a torrent's next", move || pour.face(after, eye));
                self.next = Some((after, coming));
            }
        }
        self.shown.as_ref().ok_or("none shown".into())
    }
}

#[derive(Default)]
pub struct Torrents {
    kept: BTreeMap<String, Kept>,
    mesh: MeshData,
    core: MeshData,
    /// By job, what is in the air; kept from frame to frame for its memory.
    made: Vec<Vec<Sprite>>,
}

impl Torrents {
    /// Reads those a reel names, and again any written since.
    pub fn read(&mut self, reel: &Reel) {
        for torrent in reel.shots.iter().flat_map(|shot| &shot.torrents) {
            let name = &torrent.water;
            let written = std::fs::metadata(path(name)).and_then(|file| file.modified());
            let written = written.ok();
            let kept = self.kept.get(name);
            if kept.is_none_or(|kept| kept.written != written) {
                let of = name.clone();
                let kept = Kept {
                    written,
                    coming: Some(Task::spawn("a torrent", move || Pour::load(&of))),
                    pour: None,
                    shown: None,
                    next: None,
                    drawn: kept.and_then(|kept| kept.drawn),
                    core: kept.and_then(|kept| kept.core),
                };
                self.kept.insert(name.clone(), kept);
            }
        }
    }

    /// Whether any of them tells the sea itself.
    pub fn tell_the_sea(&self, torrents: &[Torrent]) -> bool {
        let of = |torrent: &Torrent| self.kept.get(&torrent.water)?.pour.as_ref();
        (torrents.iter().filter_map(of)).any(|pour| pour.head.sea)
    }

    /// Seen from `eye`, in the world: what is far is drawn first.
    pub fn draw(
        &mut self,
        r: &mut Renderer,
        torrents: &[Torrent],
        (her, eye): (Mat4, Vec3),
        seconds: f64,
        items: &mut Vec<DrawItem>,
        grains: &mut Vec<Sprite>,
    ) {
        for torrent in torrents {
            let Some(kept) = self.kept.get_mut(&torrent.water) else {
                continue;
            };
            let Some(pour) = kept.pour(&torrent.water) else {
                continue;
            };
            let seen = Seen {
                mist: torrent.mist,
                ..Seen::of(&pour.head, torrent.space(pour.head.sea, her), eye)
            };
            let since = (seconds - torrent.from).max(0.0);
            let ran = since * pour.head.fps;
            let frame = (ran.round() as usize).min(pour.frames.len() - 1);
            let on = ((ran - frame as f64) / pour.head.fps).min(1.0 / pour.head.fps) as f32;
            match kept.face(&pour, frame, seen.eye) {
                Ok(face) => {
                    laid(face, on, &seen, &mut self.mesh);
                    self.core.indices.clear();
                    if seen.sea {
                        thick(face, &self.mesh, &mut self.core);
                    }
                }
                Err(why) => {
                    log::error!("the torrent {}, frame {frame}: {why}", torrent.water);
                    continue;
                }
            }
            pour.grains(r.job_pool(), since as f32, &seen, &mut self.made, grains);
            let told = [torrent.clouds, torrent.stirs, torrent.parts];
            let (mesh, material, lies) = kept.drawn.get_or_insert_with(|| {
                let mesh = r.add_mesh(&MeshData::default());
                (mesh, r.add_material(&look(seen.grows, torrent)), told)
            });
            let (mesh, material) = (*mesh, *material);
            if *lies != told {
                *lies = told;
                r.update_material(material, &look(seen.grows, torrent));
            }
            r.update_mesh(mesh, &self.mesh);
            if !self.mesh.indices.is_empty() {
                let layers = match seen.sea {
                    true => LAYER_OPEN_AIR,
                    false => LAYER_INSIDE | LAYER_NO_SEA,
                };
                items.push(DrawItem::new(mesh, material, seen.place).with_layers(layers));
            }
            if !self.core.indices.is_empty() {
                let (mesh, material) = *kept.core.get_or_insert_with(|| {
                    let mesh = r.add_mesh(&MeshData::default());
                    let white = MaterialDesc {
                        base_color: CORE,
                        roughness: 1.0,
                        casts_shadow: false,
                        ..MaterialDesc::default()
                    };
                    (mesh, r.add_material(&white))
                });
                r.update_mesh(mesh, &self.core);
                let core = DrawItem::new(mesh, material, seen.place);
                items.push(core.with_layers(LAYER_OPEN_AIR));
            }
        }
    }

    /// Each thing a torrent carries, and where in the world, `her` space being there.
    pub fn bears<'a>(
        &self,
        torrent: &'a Torrent,
        her: Mat4,
        seconds: f64,
    ) -> Vec<((&'a str, bool), Mat4)> {
        let pour = (self.kept.get(&torrent.water)).and_then(|kept| kept.pour.as_ref());
        let Some(pour) = pour else {
            return Vec::new();
        };
        let sea = pour.head.sea;
        let space = torrent.space(sea, her);
        let ran = ((seconds - torrent.from).max(0.0) * pour.head.fps) as f32;
        let ways = pour.head.floats.iter();
        let borne = torrent.bears.iter().zip(ways).filter_map(|(borne, way)| {
            let lies = |frame: usize| way.get(frame).or(way.last()).copied();
            let (from, to) = (lies(ran as usize)?, lies(ran as usize + 1)?);
            let middle = |lies: [f32; 7]| Vec3::from_slice(&lies[..3]);
            let turn = |lies: [f32; 7]| Quat::from_slice(&lies[3..]);
            let at = middle(from).lerp(middle(to), ran.fract());
            let turned = turn(from).slerp(turn(to), ran.fract());
            let place = space * Mat4::from_rotation_translation(turned, at);
            Some((
                (borne.part.as_str(), !sea),
                place * Mat4::from_translation(-Vec3::from(borne.middle)),
            ))
        });
        borne.collect()
    }

    pub fn free(self, r: &mut Renderer) {
        let kept = self.kept.into_values();
        let drawn = |kept: Kept| [kept.drawn.map(|(mesh, look, _)| (mesh, look)), kept.core];
        for (mesh, material) in kept.flat_map(drawn).flatten() {
            r.remove_mesh(mesh);
            r.remove_material(material);
        }
    }
}

impl Pour {
    /// All that is in the air put after what `out` holds, in the order it was thrown in.
    fn grains(
        &self,
        pool: &JobPool,
        seconds: f32,
        seen: &Seen,
        made: &mut Vec<Vec<Sprite>>,
        out: &mut Vec<Sprite>,
    ) {
        let flying = self.flying(seconds, seen.longest.max(FROTH_LASTS));
        let first = flying.start;
        let drops = &self.drops[flying];
        let jobs = drops.len().div_ceil(DROPS_PER_JOB);
        made.resize_with(jobs.max(made.len()), Vec::new);
        let made = &mut made[..jobs];
        pool.par_chunks_mut(made, 1, |job, made| {
            let from = job * DROPS_PER_JOB;
            let own = drops[from..].iter().take(DROPS_PER_JOB);
            made[0].clear();
            for (index, drop) in (first + from..).zip(own) {
                drop.grains(index, seconds, seen, &mut made[0]);
            }
        });
        joined(pool, made, out);
    }
}

/// Each of `parts` put after the one before it, and all after what `out` holds.
fn joined<T: Copy + Send + Sync>(pool: &JobPool, parts: &[Vec<T>], out: &mut Vec<T>) {
    let ends: Vec<usize> = (parts.iter())
        .scan(0, |end, part| {
            *end += part.len();
            Some(*end)
        })
        .collect();
    let all = ends.last().copied().unwrap_or(0);
    pool.par_extend(out, all, DROPS_PER_JOB, |range| {
        let part = ends.partition_point(|&end| end <= range.start);
        let before = part.checked_sub(1).map_or(0, |last| ends[last]);
        let all = parts[part..].iter().flatten().copied();
        all.skip(range.start - before)
    });
}

impl Drop {
    fn lit(&self, seen: &Seen) -> f32 {
        match seen.sea {
            true => PASSED_ON + (1.0 - PASSED_ON) * self.light,
            false => self.light,
        }
    }

    /// Till it is back in the water it was thrown off, a little lower than it left it or at the sea.
    fn lasts(&self, seen: &Seen) -> f32 {
        let up = self.goes.y;
        let falls = match seen.sea {
            true => self.at.y.max(DROPS_FALL),
            false => DROPS_FALL,
        };
        let back = (up + (up * up + 2.0 * GRAVITY * falls).sqrt()) / GRAVITY;
        back.min(seen.longest)
    }

    /// A sea's froth, thrown up off its heaps in torn sheets: in whole billows they are cotton wool.
    fn tosses(&self, index: usize, flown: f32, seen: &Seen) -> Option<Sprite> {
        let share = flown / SEA_FROTH_LASTS;
        if !(0.0..1.0).contains(&share) {
            return None;
        }
        let high = ((index % 4096) as f32 * 0.618_034).fract();
        let leaps = Vec3::Y * (TOSSED * high * high * seen.grows.sqrt());
        let goes = self.goes + leaps;
        let at = self.at + goes * flown - Vec3::Y * (0.5 * GRAVITY * flown * flown);
        Some(Sprite {
            colour: (FROTH * self.lit(seen)).extend(TOSSED_THICK),
            fade: (8.0 * share).min(1.0) * clear_of(at, seen.eye, DROPS_CLEAR),
            ..clot(index, at, goes, -self.size, share, seen)
        })
    }

    /// A room's lump, riding its water: near enough to tell apart, as drops drawn out along it.
    fn froth(&self, index: usize, flown: f32, seen: &Seen, out: &mut Vec<Sprite>) {
        let share = flown / FROTH_LASTS;
        if (0.0..1.0).contains(&share) {
            let full = (std::f32::consts::PI * share).sin().sqrt();
            self.bursts(index, (flown, full), seen, &OF_FROTH, out);
        }
    }

    fn bursts(
        &self,
        index: usize,
        (flown, fade): (f32, f32),
        seen: &Seen,
        burst: &Burst,
        out: &mut Vec<Sprite>,
    ) {
        for n in index * burst.drops..(index + 1) * burst.drops {
            let toss = |step: f32| ((n % 4096) as f32 * step).fract() - 0.5;
            let aside = Vec3::new(toss(0.618_034), toss(0.754_878), toss(0.569_84));
            let fine = Drop {
                at: self.at + aside * (burst.about * self.size),
                goes: self.goes * (1.0 + 0.5 * toss(0.324_718))
                    + aside * (burst.aside * self.goes.length()),
                size: burst.size * (0.6 + 2.0 * toss(0.205_57).max(0.0)),
                ..*self
            };
            let falls = burst.falls * 0.5 * GRAVITY * flown * flown;
            let at = fine.at + fine.goes * flown - Vec3::Y * falls;
            out.push(Sprite {
                fade: fade * clear_of(at, seen.eye, DROPS_CLEAR),
                ..fine.bead(at, burst.falls * flown, seen)
            });
        }
    }

    fn grains(&self, index: usize, seconds: f32, seen: &Seen, out: &mut Vec<Sprite>) {
        let flown = seconds - self.born;
        if self.size < 0.0 {
            match seen.sea {
                true => out.extend(self.tosses(index, flown, seen)),
                false => self.froth(index, flown, seen, out),
            }
            return;
        }
        let lasts = self.lasts(seen);
        if !(0.0..lasts).contains(&flown) {
            return;
        }
        let share = flown / lasts;
        let clot = self.size > CLOTS * seen.grows;
        if clot || index.is_multiple_of(PUFFS) {
            out.push(self.haze(index, flown, share, seen));
        }
        let at = self.at + self.goes * flown - Vec3::Y * (0.5 * GRAVITY * flown * flown);
        if clot && !seen.sea {
            self.bursts(index, (flown, 1.0 - share.powi(3)), seen, &OF_A_CLOT, out);
        }
        let size = self.size * if seen.sea { 1.0 } else { ROOM_FINE };
        let drawn = match clot {
            true => Sprite {
                colour: (FROTH * self.lit(seen)).extend(CLOT_THICK),
                ..self::clot(index, at, self.goes, size, share, seen)
            },
            false => self.bead(at, flown, seen),
        };
        out.push(Sprite {
            fade: (1.0 - share.powi(3)) * clear_of(at, seen.eye, DROPS_CLEAR),
            ..drawn
        });
    }

    /// The finer drops about it.
    fn haze(&self, index: usize, flown: f32, share: f32, seen: &Seen) -> Sprite {
        let puff = Puff::of(index, seen);
        let at = self.at + puff.gone(self.goes, flown);
        let (tint, cover) = match seen.sea {
            true => (SEA_TINT, SEA_HAZE),
            false => (Vec3::ONE, PUFF.w),
        };
        let thick = seen.mist * cover * puff.thick;
        Sprite {
            at: seen.place.transform_point3(at),
            size: puff.wide[0] + (puff.wide[1] - puff.wide[0]) * share.sqrt(),
            rotation: index as f32 * 2.4 + share,
            colour: (PUFF.truncate() * tint * self.lit(seen)).extend(thick),
            fade: (1.0 - share) * (12.0 * share).min(1.0) * clear_of(at, seen.eye, PUFFS_CLEAR),
            look: SpriteLook::Mist,
            stretch: None,
            lying: None,
            frame: Some(index as u32 % PUFF_FRAMES),
            inside: !seen.sea,
        }
    }

    /// A drop by itself, drawn as long as the shutter is open on it.
    fn bead(&self, at: Vec3, flown: f32, seen: &Seen) -> Sprite {
        let finest = at.distance(seen.eye) * HAIR;
        let (size, thick, tint, shutter) = match seen.sea {
            true => {
                let own = self.size * SEA_FINE;
                let thick = SEA_DROP * (own / finest).min(1.0);
                (own.max(finest), thick, SEA_TINT, SEA_SHUTTER)
            }
            false => (self.size * ROOM_FINE, DROP.w, Vec3::ONE, ROOM_SHUTTER),
        };
        let goes = self.goes - Vec3::Y * GRAVITY * flown;
        let long = goes * shutter + goes.normalize_or(Vec3::Y) * size;
        Sprite {
            at: seen.place.transform_point3(at),
            size,
            rotation: 0.0,
            colour: (DROP.truncate() * tint * self.light).extend(thick),
            fade: 1.0,
            look: SpriteLook::Rain,
            stretch: Some(seen.place.transform_vector3(long)),
            lying: None,
            frame: None,
            inside: !seen.sea,
        }
    }
}

/// Of a sea's spray: it keeps the way it was thrown, or as it tops and falls it would spin.
fn clot(index: usize, at: Vec3, goes: Vec3, size: f32, share: f32, seen: &Seen) -> Sprite {
    let wide = size * (CLOT_WIDE[0] + (CLOT_WIDE[1] - CLOT_WIDE[0]) * share.sqrt());
    let along = goes.normalize_or(Vec3::Y) * (wide * CLOT_LONG);
    Sprite {
        at: seen.place.transform_point3(at),
        size: wide,
        rotation: 0.0,
        colour: Vec4::ONE,
        fade: 1.0,
        look: SpriteLook::Clot,
        stretch: Some(seen.place.transform_vector3(along)),
        lying: None,
        frame: Some(clot_frame(index, share)),
        inside: !seen.sea,
    }
}

/// The finer drops about one: all of a sea's alike, they would hang in the air as one round ball.
struct Puff {
    /// Metres, at first and at last.
    wide: [f32; 2],
    thick: f32,
    /// Seconds in which the air stops it, m/s it then goes, and m/s² it falls.
    stops: f32,
    drifts: Vec3,
    falls: f32,
}

impl Puff {
    fn of(index: usize, seen: &Seen) -> Puff {
        let stops = STOPS * seen.grows.sqrt();
        let wide = PUFF_WIDE.map(|wide| wide * seen.grows);
        if !seen.sea {
            return Puff {
                wide: wide.map(|wide| ROOM_HAZE[0] * wide),
                thick: ROOM_HAZE[1],
                stops,
                drifts: Vec3::ZERO,
                falls: 1.2,
            };
        }
        let share = |step: f32| ((index % 4096) as f32 * step).fract();
        let (heavy, great) = (share(0.618_034).powi(2), share(0.754_878).powi(2));
        Puff {
            wide: wide.map(|wide| wide * (0.45 + 1.1 * great)),
            thick: 1.35 - 0.8 * great,
            stops: stops * (0.6 + 0.8 * share(0.569_84)),
            drifts: AIR - Vec3::Y * (SINKS[0] + (SINKS[1] - SINKS[0]) * heavy),
            falls: 0.0,
        }
    }

    /// Metres off where it was thrown at `goes`, `flown` seconds after.
    fn gone(&self, goes: Vec3, flown: f32) -> Vec3 {
        let blown = self.stops * (1.0 - (-flown / self.stops).exp());
        goes * blown + self.drifts * (flown - blown) - Vec3::Y * (0.5 * self.falls * flown * flown)
    }
}

/// How much of what is thrown at the lens is seen, 0 to 1: up against it, it would fill the frame.
fn clear_of(at: Vec3, eye: Vec3, [none, whole]: [f32; 2]) -> f32 {
    ((at.distance(eye) - none) / (whole - none)).clamp(0.0, 1.0)
}

/// `face` moved `on` seconds at its own speed.
fn laid(face: &Face, on: f32, seen: &Seen, mesh: &mut MeshData) {
    let broken = BROKEN * seen.grows.sqrt();
    mesh.vertices.clear();
    mesh.vertices.extend(face.corners.iter().map(|corner| {
        let speed = corner.goes.length();
        let way = corner.goes.normalize_or(Vec3::X);
        let broken = (0.45 * corner.foam + speed / broken).min(1.0);
        Vertex {
            pos: (corner.at + corner.goes * on).into(),
            normal: corner.normal.into(),
            tangent: way.extend(speed).into(),
            uv: [corner.foam, broken],
            uv1: [corner.hollow, 255 - corner.shows].map(|share| u16::from(share) * 257),
        }
    }));
    mesh.indices.clone_from(&face.indices);
}

/// Of `skin`, what `face` has of thick foam, a little within it.
fn thick(face: &Face, skin: &MeshData, core: &mut MeshData) {
    let within = |corner: &Vertex| {
        let at = Vec3::from(corner.pos) - Vec3::from(corner.normal) * WITHIN;
        Vertex {
            pos: at.into(),
            uv: [0.0; 2],
            uv1: [0; 2],
            ..*corner
        }
    };
    core.vertices.clear();
    core.vertices.extend(skin.vertices.iter().map(within));
    let is_thick = |&at: &u32| {
        let corner = &face.corners[at as usize];
        corner.foam > THICK.0 && corner.shows > THICK.1
    };
    let faces = skin.indices.as_chunks::<3>().0.iter();
    let faces = faces.filter(|corners| corners.iter().all(is_thick));
    core.indices.extend(faces.flatten());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_is_read_back_off_its_octahedron() {
        for turn in [
            Vec3::Y,
            Vec3::X,
            -Vec3::Z,
            -Vec3::Y,
            Vec3::new(0.5, -0.7, -0.3),
        ] {
            let turn = turn.normalize();
            let flat = turn / turn.abs().element_sum();
            let fold = |along: f32, other: f32| (1.0 - other.abs()) * along.signum();
            let at = if flat.y < 0.0 {
                Vec2::new(fold(flat.x, flat.z), fold(flat.z, flat.x))
            } else {
                Vec2::new(flat.x, flat.z)
            };
            assert!(unfolded(at).distance(turn) < 1e-3, "{turn}");
        }
    }

    fn at_sea(eye: Vec3) -> Seen {
        Seen {
            place: Mat4::IDENTITY,
            eye,
            grows: 5.0,
            sea: true,
            longest: 3.0,
            mist: 1.0,
        }
    }

    fn thrown(size: f32, at: Vec3) -> Drop {
        Drop {
            born: 0.0,
            at,
            goes: Vec3::new(2.0, 9.0, 0.0),
            size,
            light: 1.0,
        }
    }

    #[test]
    fn a_far_drop_of_the_sea_is_fainter_and_never_under_a_pixel() {
        let drawn = |metres: f32| {
            let mut out = Vec::new();
            let seen = at_sea(Vec3::new(0.0, 0.0, metres));
            thrown(0.1, Vec3::ZERO).grains(1, 0.05, &seen, &mut out);
            assert_eq!(out.len(), 1, "a drop, and no puff about it");
            (out[0].size, out[0].colour.w)
        };
        let [near, far] = [20.0, 200.0].map(drawn);
        assert_eq!(near, (0.1 * SEA_FINE, SEA_DROP));
        assert!((far.0 / (200.0 * HAIR) - 1.0).abs() < 0.01, "{far:?}");
        let covers = |(wide, cover): (f32, f32)| wide * cover;
        assert!((covers(far) / covers(near) - 1.0).abs() < 1e-3, "{far:?}");
    }

    #[test]
    fn what_the_sea_throws_up_falls_back_to_it() {
        let seen = at_sea(Vec3::new(0.0, 2.0, 60.0));
        let high = thrown(0.1, Vec3::new(0.0, 1.0, 0.0));
        let lasts = high.lasts(&seen);
        let ends = high.at.y + high.goes.y * lasts - 0.5 * GRAVITY * lasts * lasts;
        assert!(ends.abs() < 1e-3, "{ends}");
        let mut out = Vec::new();
        high.grains(1, lasts + 0.01, &seen, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn what_each_job_made_is_joined_in_its_order_after_what_was_there() {
        let sizes = [3, 0, DROPS_PER_JOB * 2 + 5, 0, 1, 700];
        let mut next = 1..;
        let parts: Vec<Vec<usize>> = (sizes.iter())
            .map(|&size| next.by_ref().take(size).collect())
            .collect();
        let mut out = vec![0];
        joined(&JobPool::new(4), &parts, &mut out);
        assert!(out.iter().copied().eq(0..=sizes.iter().sum()));
        joined(&JobPool::new(4), &[], &mut out);
        assert_eq!(out.len(), 1 + sizes.iter().sum::<usize>());
    }

    #[test]
    fn a_torrent_is_laid_aside_from_where_it_was_worked_out() {
        let of = |shifts| Torrent {
            water: String::new(),
            from: 0.0,
            shifts,
            bears: Vec::new(),
            clouds: 0.0,
            mist: 1.0,
            stirs: 0.0,
            parts: 0.0,
        };
        let her = Mat4::from_rotation_z(0.3) * Mat4::from_translation(Vec3::new(4.0, 1.0, 0.0));
        let at = Vec3::new(1.0, 2.0, 3.0);
        let aside = Vec3::new(2.3, 0.0, 0.2);
        let laid = |sea| of(aside.into()).space(sea, her).transform_point3(at);
        assert!(laid(true).distance(at + aside) < 1e-5);
        assert!(laid(false).distance(her.transform_point3(at + aside)) < 1e-5);
        assert_eq!(of([0.0; 3]).space(false, her), her);
    }

    #[test]
    fn the_reels_torrents_are_whole() {
        let reel = Reel::load().expect("the reel");
        for torrent in reel.shots.iter().flat_map(|shot| &shot.torrents) {
            let pour = Pour::load(&torrent.water).expect(&torrent.water);
            let (low, high) = (Vec3::from(pour.head.low), Vec3::from(pour.head.high));
            let seen = Seen::of(&pour.head, Mat4::IDENTITY, Vec3::new(0.0, 2.0, 40.0));
            for frame in 0..pour.frames.len() {
                let seconds = frame as f32 / pour.head.fps as f32 + 0.013;
                let all = pour.drops.iter().enumerate();
                let flying = pour.flying(seconds, seen.longest.max(FROTH_LASTS));
                let mut grains = Vec::new();
                for (index, drop) in all.filter(|(index, _)| !flying.contains(index)) {
                    drop.grains(index, seconds, &seen, &mut grains);
                }
                assert!(grains.is_empty(), "{}, frame {frame}", torrent.water);
                let face = pour.face(frame, seen.eye).expect(&torrent.water);
                assert_eq!(face.indices.len() % 3, 0);
                for corner in &face.corners {
                    assert!(corner.at.cmpge(low).all() && corner.at.cmple(high).all());
                    assert!(corner.normal.is_normalized() && corner.goes.is_finite());
                }
            }
        }
    }
}
