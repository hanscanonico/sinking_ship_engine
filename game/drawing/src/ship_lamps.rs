//! A lamp under the deckhead of every room of hers a body can stand in, lit as the pose has the
//! room's cell lit (`ShipPose::lit_at`): warm on her generator, a dim red on her emergency power,
//! dark on nothing (Unity's `ShipLamps`). A bulb of 1912 in physical units: a filament's lumens
//! and colour, a globe's width, and a shadow for the lamps near the eye; one further off than
//! SHADOW_REACH casts none, and one further than REACH is not lit at all. A lamp lights what is
//! inside her and nothing in the open air. Each hangs in its fitting where her layout has
//! something to hang it from (`lamp_places`). A great room's lamp is an electrolier of so many
//! bulbs: a third of them its globes, lighting every way (`upward`), the rest shaded and thrown
//! down onto the floor of its square, SPREAD wide. Each room's floor gives back a share of what
//! its lamps (and the day through its panes) send out: a box of light thrown up from its floor,
//! and four thrown across it onto its walls.
//!
//! Here it is the decisions alone, as plain data: `plan` (her layout alone, on any thread)
//! says where every lamp hangs; `ShipLamps` keeps, lamp by lamp, what Unity kept on its `Light`s
//! — on or off, how bright, whether it casts its shadow and when that shadow is drawn again,
//! whether its room's boxes of light are made and lit — and the swing of her hanging globes.
//!
//! **Client glue** (what was `MonoBehaviour` and HDRP):
//! - At load: `plan` (on a worker), then `ShipLamps::new`; `glaze` with `Fittings::daylit`.
//!   Make one Shoal `LocalLight` per lamp (`lamp(i)`: `place`, `range`, `radius`), a point on
//!   `LAYER_INSIDE`; and for a lamp with `has_down`, a second, a spot pointing down
//!   (outer half-angle SPREAD/2, inner SPREAD/4). With no fittings, draw a sphere GLOBE wide at
//!   the lamp, off the shadows, `LAYER_INSIDE` + `LAYER_NO_SEA`; with fittings `lamp_fittings`
//!   hangs the fitting, and its glowing part takes `glow_nits` × `glow_colour`.
//! - Each frame: `shade(eye, facing, turn)` (eye and facing in her ship space, `turn` her
//!   node's world rotation), `show(pose, Some(seconds))` on each tick, `day(pose, nits)`, and
//!   `swing(down, seconds, eye)`. Then for each lamp: on = `lamp_on(i)`, intensity
//!   `lumens_to_candela(lamp_lumens(i))`, colour `kelvin(KELVIN) × tint(i)`; its shadow
//!   `Some(LightShadow { frame: drawn_at(i), version: shadow_version(i) })` while
//!   `casts_shadow(i)`, else None; the downlight on as `down_on(i)` at `down_lumens(i)`, sharing
//!   the lamp's shadow. A swinging globe's node turns by `swung(i)`.
//! - Rooms' boxes of light (`given(i)` on a room's first lamp, `boxes(i)` for where): Unity's
//!   were HDRP box lights in lux, diffuse only. Shoal has no box light; until it has, the client
//!   stands a shadowless spot (no specular) at each box's back facing along it, 90° wide, of
//!   `lux × width × height / π` candela, or leaves them out. Make them as `made(i)` turns true.
//! - LightSwitch's "held while on or shadowed" is Shoal's own: a `LocalLight` not handed to the
//!   renderer costs nothing.

use crate::axes;
use crate::lamp_places::{self, Hung, Overhead};
use crate::lamp_swing::LampSwing;
use crate::maths::first_of;
use crate::room_kinds;
use crate::window_daylight::{self, Pane};
use glam::{Quat, Vec2 as GVec2, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::Arc;

/// A filament lamp of some seventy candlepower in an opal globe, and what colour it burns.
pub const LUMENS: f32 = 900.0;
pub const EMERGENCY_LUMENS: f32 = 80.0;
pub const KELVIN: f32 = 2900.0;

/// How far a lamp lights, and how far from the eye a lamp is lit at all.
pub const RANGE: f32 = 6.0;

/// How wide a lamp's globe is: the light's own width, and the sphere drawn for it.
pub const GLOBE: f32 = 0.12;

/// How far from the eye a lamp still casts shadows.
pub const SHADOW_REACH: f32 = 14.0;

/// How many lamps cast shadows at once, the nearest the eye within SHADOW_REACH, and how many
/// pixels square each face of a lamp's shadow is.
pub const SHADOWED: usize = 32;
pub const SHADOW_PIXELS: u32 = 256;

/// How far from the eye a lamp is still lit.
pub const REACH: f32 = 24.0;

/// How far a lamp turns, in degrees, before its kept shadow is drawn again.
pub const SHADOW_TURN: f32 = 0.5;

/// How many of her shadowed lamps a frame draws their kept shadow again as she turns.
pub const TURNED_A_FRAME: usize = 4;

/// How many lamps a frame newly take their kept shadow, the nearest first; all at once where the
/// eye has jumped past JUMP_METRES since it was last shaded.
pub const PLACED_A_FRAME: usize = 4;
pub const JUMP_METRES: f64 = 2.0;

/// How wide an electrolier's shaded bulbs throw their light down, in degrees across, and how far
/// their shadow is held off what it falls on.
pub const SPREAD: f32 = 150.0;
pub const SHADED_BIAS: f32 = 1.5;

/// The share of what a lamp sends out that its room's floor gives back up (#181).
pub const BOUNCE: f32 = 0.6;

/// How far over the floor the box of bounced light starts, and how far past the lamp it reaches up.
pub const BOUNCE_FLOOR: f64 = 0.02;
pub const BOUNCE_OVER: f64 = 0.4;

/// How far past the deckhead the box of bounced light reaches.
pub const BOUNCE_PAST: f64 = 0.15;

/// The share of what a room's floor gives back up that falls across onto its walls (#225).
pub const WALLS: f32 = 0.5;

/// How near the eye a room's lamp is for its walls to be given their light.
pub const WALL_REACH: f32 = SHADOW_REACH;

/// How many times over the height between the eye and a room counts in how far it is (`seen`),
/// and how many of the lights nearest the eye are lit at once (#220, #273).
pub const STOREY: f64 = 4.0;
pub const MOST_LAMPS: usize = 48;
pub const MOST_ROOMS: usize = 24;
pub const MOST_WALLED: usize = 4;

/// How many times as far a lamp or room behind the eye counts, and how far behind the eye it
/// must lie to count so.
pub const BEHIND: f64 = 3.0;
pub const LEEWAY: f64 = 4.0;

/// How high over its room's floor a lamp hangs with no fittings.
pub const HEIGHT: f64 = 2.12;

/// A lamp on her emergency power: its colour over the filament's.
pub const EMERGENCY: GVec3 = GVec3::new(1.0, 0.16, 0.08);

/// The colour of the day let in through her panes, in kelvin: the sky's, not the sun's.
pub const DAY_KELVIN: f32 = 6500.0;

/// How many times a second a failing lamp may change its mind, and for how many seconds after its
/// power drops it flickers between the two (the Godot game's ShipLamp).
pub const FLICKER_RATE: f64 = 9.0;
pub const FAILING: f64 = 0.8;

/// How far into her room from a pane a point is asked which room the pane lets the day into.
const PANE_INTO: f64 = 0.3;

/// How many of an electrolier's bulbs light every way, its globes, the third of them.
pub fn upward(bulbs: i32) -> i32 {
    i32::max(1, (bulbs as f64 / 3.0).round_ties_even() as i32)
}

/// How bright, in lux, a room's floor gives back the day let in through so many square metres of
/// glass so many nits bright, over so many square metres of floor.
pub fn day_lux(nits: f32, glass: f32, floor: f32) -> f32 {
    BOUNCE * PI * nits * glass / floor.max(1.0)
}

/// How bright, in lux, a room's floor throws back up what so many lumens of its lamp bring down
/// onto so many square metres of it.
pub fn bounce_lux(lumens: f32, floor: f32) -> f32 {
    BOUNCE * lumens / floor.max(1.0)
}

/// How far a lamp hung so high over its room's floor lights: RANGE, and as much again as it
/// hangs over HEIGHT.
pub fn reaching(over_floor: f64) -> f32 {
    RANGE + f32::max(0.0, (over_floor - HEIGHT) as f32)
}

/// A room as the eye measures it: its floor's area, its floor's height, its deckhead's.
#[derive(Clone, Copy, Debug)]
pub struct RoomBox {
    pub area: Rect2,
    pub floor: f64,
    pub top: f64,
}

/// How far a point is from a room's box, its floor to its deckhead: none inside it.
pub fn away(room: &RoomBox, point: Vec3) -> f64 {
    let low = room.area.position;
    let high = room.area.position + room.area.size;
    let x = f64::max(0.0, f64::max(low.x - point.x, point.x - high.x));
    let y = f64::max(0.0, f64::max(room.floor - point.y, point.y - room.top));
    let z = f64::max(0.0, f64::max(low.y - point.z, point.z - high.y));
    ((x * x) + (y * y) + (z * z)).sqrt()
}

/// How far a room is from the eye as the eye sees her (#273): `away`, the height between them
/// counted STOREY times over.
pub fn seen(room: &RoomBox, point: Vec3) -> f64 {
    let low = room.area.position;
    let high = room.area.position + room.area.size;
    let x = f64::max(0.0, f64::max(low.x - point.x, point.x - high.x));
    let y = STOREY * f64::max(0.0, f64::max(room.floor - point.y, point.y - room.top));
    let z = f64::max(0.0, f64::max(low.y - point.z, point.z - high.y));
    ((x * x) + (y * y) + (z * z)).sqrt()
}

/// How far a lamp in a room is from the eye as the eye sees her: along her deck to the lamp, and
/// STOREY times the height between the eye and its room.
pub fn seen_lamp(room: &RoomBox, lamp: Vec3, point: Vec3) -> f64 {
    let x = lamp.x - point.x;
    let z = lamp.z - point.z;
    let y = STOREY * f64::max(0.0, f64::max(room.floor - point.y, point.y - room.top));
    ((x * x) + (y * y) + (z * z)).sqrt()
}

/// How far before the eye, in metres along the way it looks (a unit vector; zero for every
/// way), a point lies: below zero, behind it.
pub fn ahead(point: Vec3, eye: Vec3, ahead: Vec3) -> f64 {
    (point - eye).dot(ahead)
}

/// How far before the eye the furthest of a room's floor corners lies.
pub fn room_ahead(room: &RoomBox, eye: Vec3, way: Vec3) -> f64 {
    let low = room.area.position;
    let high = room.area.position + room.area.size;
    let a = ahead(Vec3::new(low.x, room.floor, low.y), eye, way);
    let b = ahead(Vec3::new(low.x, room.floor, high.y), eye, way);
    let c = ahead(Vec3::new(high.x, room.floor, low.y), eye, way);
    let d = ahead(Vec3::new(high.x, room.floor, high.y), eye, way);
    f64::max(f64::max(a, b), f64::max(c, d))
}

fn brightness(power: Power) -> i32 {
    match power {
        Power::Dark => 0,
        Power::Emergency => 1,
        Power::Main => 2,
    }
}

/// The power a lamp burns on, now on one, so many seconds after it dropped from another, at a
/// moment of the match: for FAILING seconds it flickers between the two, holding the old less of
/// the time as they pass — FLICKER_RATE times a second it may change its mind, the same at the
/// same moment every time —; a lamp coming up comes up at once.
pub fn glow(now: Power, was: Power, since: f64, clock: f64) -> Power {
    if since < 0.0 || since >= FAILING || brightness(was) <= brightness(now) {
        return now;
    }

    let moment = (clock * FLICKER_RATE).floor();
    if crate::maths::unit(4, moment as i64) > since / FAILING {
        was
    } else {
        now
    }
}

/// The angle between two turns, in degrees (Unity's `Quaternion.Angle`).
pub fn angle_deg(a: Quat, b: Quat) -> f32 {
    let dot = a.dot(b).abs().min(1.0);
    if dot > 1.0 - 1e-6 {
        0.0
    } else {
        (dot.acos() * 2.0).to_degrees()
    }
}

/// Where a layout's lamps hang (Unity's `ShipLamps.Planned`): per room lit, in her rooms' order,
/// its lamps and how many bulbs they carry; per lamp, in order, where it hangs and how high her
/// deckhead stands over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    /// Whether its lamps hang where her fittings' lights are, or HEIGHT over the floor.
    pub fitted: bool,
    pub lit: Vec<(usize, Vec<Hung>, i32)>,
    pub lamps: Vec<(Vec3, f64)>,
}

/// Where a layout's lamps hang, for fittings or with none: her layout alone read, so on any thread.
pub fn plan(layout: &ShipLayout, fitted: bool) -> Planned {
    let cells = layout.structure.clone().map(CellMap::new);
    let kinds = room_kinds::of(layout, None);
    let overhead = Overhead::new(layout);
    let mut plan = Planned {
        fitted,
        lit: Vec::new(),
        lamps: Vec::new(),
    };
    for (index, room) in layout.rooms.iter().enumerate() {
        if room.crawl_space {
            continue;
        }

        let hung =
            lamp_places::all_of_kind(layout, room, cells.as_ref(), kinds[index], Some(&overhead));
        let bulbs = hung.iter().map(|one| one.bulbs).sum();
        for one in &hung {
            // With no fittings, a lamp hangs HEIGHT over the floor: over the middle where it is the room's only one.
            let over = if hung.len() == 1 {
                room.area.get_center()
            } else {
                Vec2::new(one.light.x, one.light.z)
            };
            let place = if fitted {
                one.light
            } else {
                Vec3::new(over.x, room.floor_height + HEIGHT, over.y)
            };
            plan.lamps.push((place, deckhead(cells.as_ref(), place)));
        }

        plan.lit.push((index, hung, bulbs));
    }

    plan
}

/// How high her deckhead stands over a lamp: the top of the cell it hangs in, at least
/// BOUNCE_OVER over the lamp.
fn deckhead(cells: Option<&CellMap>, place: Vec3) -> f64 {
    let cell = cells.map_or(CellMap::NONE, |cells| cells.cell_at(place));
    if cell == CellMap::NONE {
        return place.y + BOUNCE_OVER;
    }

    let high = cells.expect("a cell of her map").structure().cells[cell as usize]
        .high
        .y;
    f64::max(place.y + BOUNCE_OVER, high)
}

/// A lamp as planned and hung: what the client makes its light from.
#[derive(Clone, Debug)]
pub struct Lamp {
    /// The room it lights, by its index in her layout.
    pub room: usize,
    /// Where its light is, ship space.
    pub place: Vec3,
    /// Where LampPlaces hung it, and on what.
    pub hung: Hung,
    /// How far it lights, metres.
    pub range: f32,
    /// How wide what glows of it is (a fitting's globe or bulb, or GLOBE), and its radius as a
    /// light.
    pub width: f32,
    pub radius: f32,
    /// How many bulbs it carries.
    pub bulbs: i32,
    /// Whether it is an electrolier with shaded bulbs thrown down (a downlight of its own).
    pub has_down: bool,
    /// Whether it is a globe that hangs to swing (with fittings).
    pub swings: bool,
    /// Its room's box, as near the eye as it is measured by.
    pub room_box: RoomBox,
}

/// A box of light, ship space: the middle of its back face, the way it throws its light, its
/// up, its back face's width and height (across and up), and how far it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxLight {
    pub at: GVec3,
    pub forward: GVec3,
    pub up: GVec3,
    pub size: GVec2,
    pub range: f32,
}

/// What a room's floor gives back now, on its first lamp's boxes of light: its lamps' light in
/// lux and colour (`kelvin(KELVIN)` × `lamp_tint`), and the day's in lux (`kelvin(DAY_KELVIN)`);
/// the walls get WALLS of it. Whether its boxes are made, and which are on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Given {
    pub made: bool,
    pub lamp_lux: f32,
    pub lamp_tint: GVec3,
    pub day_lux: f32,
    pub bounce_on: bool,
    pub walls_on: bool,
}

impl Given {
    /// The lux of the box thrown up from the floor; each wall's is WALLS of it.
    pub fn lux(&self) -> f32 {
        self.lamp_lux + self.day_lux
    }
}

/// Per lamp, what it shows and how it stands (what Unity kept on its lights).
#[derive(Clone, Debug)]
struct State {
    /// What it was last set to show (Power as a number); -1 for never.
    set: i32,
    shown: Power,
    was: Power,
    dropped: f64,
    cell: i32,
    on: bool,
    down_on: bool,
    shadow: bool,
    drawn_at: Quat,
    version: u64,
    swung: Quat,
    hung_at: i64,
    /// On a room's first lamp: its room's light given back.
    gives_back: bool,
    made: bool,
    bounce_on: bool,
    walls_on: bool,
    lamp_lux: f32,
    lamp_tint: GVec3,
    day_lux: f32,
    room_bulbs: i32,
    room_lamps: i32,
    floor: f32,
    glass: f32,
}

/// The lamps and rooms `shade` ranks by how far they are seen, and the shadows it turns.
#[derive(Default)]
struct Scratch {
    near: Vec<(f64, usize)>,
    lamps_by: Vec<(f64, usize)>,
    rooms_by: Vec<(f64, usize)>,
    rank: Vec<u8>,
    turned: Vec<(f32, usize)>,
}

/// Nearest first; of two as near, the lower index (C#'s sort was unstable).
fn nearest(a: &(f64, usize), b: &(f64, usize)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

/// Her lamps, lit as the pose has her rooms and shaded for the eye.
pub struct ShipLamps {
    layout: Arc<ShipLayout>,
    lamps: Vec<Lamp>,
    states: Vec<State>,
    room_index: RoomIndex,
    giver_of: BTreeMap<usize, usize>,
    glazing: Vec<(usize, Pane)>,
    in_reach: Vec<bool>,
    room_near: Vec<bool>,
    walls_near: Vec<bool>,
    shadowed: Vec<usize>,
    /// What `shade` sorts, kept from frame to frame.
    scratch: Scratch,
    shaded_from: Vec3,
    shaded_lit: bool,
    showed: bool,
    swing: LampSwing,
    turn: Quat,
    turns: i64,
    /// How many lamps cast shadows now: SHADOWED, but while a bench weighs what they cost.
    pub shadowed_now: usize,
    /// Whether her shadowed lamps are drawn again as she turns.
    pub redraw_turned: bool,
    /// How many lamps the last `show` wrote to; how many rooms' boxes have been made; how many
    /// lamps have drawn their kept shadow again as she turned, and in all.
    pub written: usize,
    pub rooms_boxed: usize,
    pub turned_redraws: usize,
    pub redraws: usize,
}

impl ShipLamps {
    /// Hangs a layout's lamps where they were planned (`plan`, worked out ahead where it may be);
    /// planned again here if planned for fittings and `fitted` is not, or the other way.
    pub fn new(layout: Arc<ShipLayout>, plan: Planned, fitted: bool) -> ShipLamps {
        let plan = if plan.fitted != fitted {
            self::plan(&layout, fitted)
        } else {
            plan
        };
        let mut lamps = Vec::new();
        let mut states = Vec::new();
        let mut giver_of = BTreeMap::new();
        let mut planned = 0;
        for (index, hung, bulbs) in &plan.lit {
            let room: &ShipRoom = &layout.rooms[*index];
            for (at, one) in hung.iter().enumerate() {
                let (place, deckhead) = plan.lamps[planned];
                planned += 1;
                let range = f32::max(reaching(place.y - room.floor_height), one.reach as f32);
                let width = if fitted {
                    one.radius() as f32 * 2.0
                } else {
                    GLOBE
                };
                if at == 0 {
                    giver_of.insert(*index, lamps.len());
                }

                lamps.push(Lamp {
                    room: *index,
                    place,
                    hung: *one,
                    range,
                    width,
                    radius: GLOBE * 0.5,
                    bulbs: one.bulbs,
                    has_down: one.bulbs > upward(one.bulbs),
                    swings: fitted && one.globe && one.fitted,
                    room_box: RoomBox {
                        area: room.area,
                        floor: room.floor_height,
                        top: deckhead,
                    },
                });
                states.push(State {
                    set: -1,
                    shown: Power::Dark,
                    was: Power::Dark,
                    dropped: f64::NEG_INFINITY,
                    cell: -2,
                    on: false,
                    down_on: false,
                    shadow: false,
                    drawn_at: Quat::IDENTITY,
                    version: 0,
                    swung: Quat::IDENTITY,
                    hung_at: -1,
                    gives_back: at == 0,
                    made: false,
                    bounce_on: false,
                    walls_on: false,
                    lamp_lux: 0.0,
                    lamp_tint: GVec3::ONE,
                    day_lux: 0.0,
                    room_bulbs: *bulbs,
                    room_lamps: hung.len() as i32,
                    floor: (room.area.size.x * room.area.size.y) as f32,
                    glass: 0.0,
                });
            }
        }

        ShipLamps {
            room_index: RoomIndex::new(layout.clone()),
            layout,
            lamps,
            states,
            giver_of,
            glazing: Vec::new(),
            in_reach: Vec::new(),
            room_near: Vec::new(),
            walls_near: Vec::new(),
            shadowed: Vec::new(),
            scratch: Scratch::default(),
            shaded_from: Vec3::INF,
            shaded_lit: false,
            showed: false,
            swing: LampSwing::default(),
            turn: Quat::IDENTITY,
            turns: 0,
            shadowed_now: SHADOWED,
            redraw_turned: true,
            written: 0,
            rooms_boxed: 0,
            turned_redraws: 0,
            redraws: 0,
        }
    }

    /// Her lamps, as planned and hung.
    pub fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    pub fn count(&self) -> usize {
        self.lamps.len()
    }

    pub fn lamp(&self, index: usize) -> &Lamp {
        &self.lamps[index]
    }

    /// Whether she has been shaded for an eye (`shade`): until then every lamp counts as in reach.
    pub fn shaded(&self) -> bool {
        self.walls_near.len() >= self.lamps.len()
    }

    /// Whether a lamp's light is on, and its electrolier's downlight.
    pub fn lamp_on(&self, index: usize) -> bool {
        self.states[index].on
    }

    pub fn down_on(&self, index: usize) -> bool {
        self.states[index].down_on
    }

    /// The power a lamp is shown on now (flickering as it fails).
    pub fn power(&self, index: usize) -> Power {
        Power::from_i32(self.states[index].set).unwrap_or(Power::Dark)
    }

    /// How many lumens a lamp's light sends out as last shown: its globes', or its one dim bulb on
    /// her emergency power.
    pub fn lamp_lumens(&self, index: usize) -> f32 {
        if self.power(index) == Power::Emergency {
            EMERGENCY_LUMENS
        } else {
            LUMENS * upward(self.lamps[index].bulbs) as f32
        }
    }

    /// How many lumens an electrolier's shaded bulbs throw down (on her generator alone).
    pub fn down_lumens(&self, index: usize) -> f32 {
        let bulbs = self.lamps[index].bulbs;
        LUMENS * (bulbs - upward(bulbs)) as f32
    }

    /// What a lamp's colour is over `kelvin(KELVIN)`: white, or EMERGENCY on her emergency power.
    pub fn tint(&self, index: usize) -> GVec3 {
        if self.power(index) == Power::Emergency {
            EMERGENCY
        } else {
            GVec3::ONE
        }
    }

    /// How bright what glows of a lamp is to look at, in nits: its candelas over the disc it shows.
    pub fn glow_nits(&self, index: usize) -> f32 {
        let power = self.power(index);
        if power == Power::Dark {
            return 0.0;
        }

        let lumens = if power == Power::Emergency {
            EMERGENCY_LUMENS
        } else {
            LUMENS
        };
        let width = self.lamps[index].width;
        lumens / (4.0 * PI) / (PI * width * width * 0.25)
    }

    /// The glow's colour: the filament's (`kelvin(KELVIN)`, so None) or EMERGENCY on its own.
    pub fn glow_colour(&self, index: usize) -> Option<GVec3> {
        (self.power(index) == Power::Emergency).then_some(EMERGENCY)
    }

    /// Whether a lamp casts its shadow, the turn its kept shadow is drawn in, and how many times
    /// it has been asked drawn again (Shoal's `LightShadow { frame, version }`).
    pub fn casts_shadow(&self, index: usize) -> bool {
        self.states[index].shadow
    }

    pub fn drawn_at(&self, index: usize) -> Quat {
        self.states[index].drawn_at
    }

    pub fn shadow_version(&self, index: usize) -> u64 {
        self.states[index].version
    }

    /// What a room's floor gives back, on its first lamp; None on the rest.
    pub fn given(&self, index: usize) -> Option<Given> {
        let state = &self.states[index];
        state.gives_back.then_some(Given {
            made: state.made,
            lamp_lux: state.lamp_lux,
            lamp_tint: state.lamp_tint,
            day_lux: state.day_lux,
            bounce_on: state.bounce_on,
            walls_on: state.walls_on,
        })
    }

    /// The boxes of light a room's floor gives back on, on its first lamp (None on the rest): a
    /// box thrown up from its floor to its deckhead (BOUNCE), and four thrown across it, one onto
    /// each of its walls (WALLS) — fore, aft, starboard, port —, each as wide and high as the room.
    pub fn boxes(&self, index: usize) -> Option<(BoxLight, [BoxLight; 4])> {
        if !self.states[index].gives_back {
            return None;
        }

        let lamp = &self.lamps[index];
        let room = &self.layout.rooms[lamp.room];
        let middle = room.area.get_center();
        let size = room.area.size;
        let high = lamp.room_box.top - room.floor_height;
        let bounce = BoxLight {
            at: axes::point_of(middle.x, room.floor_height + BOUNCE_FLOOR, middle.y),
            forward: GVec3::Y,
            up: axes::BOW,
            size: GVec2::new(size.y as f32, size.x as f32),
            range: (high - BOUNCE_FLOOR + BOUNCE_PAST) as f32,
        };
        let mid = room.floor_height + (high * 0.5);
        let walls = std::array::from_fn(|way| {
            let along = way < 2;
            let sign = if way % 2 == 0 { 1.0 } else { -1.0 };
            let length = if along { size.x } else { size.y };
            let from = if along {
                axes::point_of(
                    middle.x - (sign * ((length * 0.5) + BOUNCE_PAST)),
                    mid,
                    middle.y,
                )
            } else {
                axes::point_of(
                    middle.x,
                    mid,
                    middle.y - (sign * ((length * 0.5) + BOUNCE_PAST)),
                )
            };
            let toward = if along {
                axes::point_of(sign, 0.0, 0.0)
            } else {
                axes::point_of(0.0, 0.0, sign)
            };
            let wide = if along { size.y } else { size.x };
            BoxLight {
                at: from,
                forward: toward,
                up: GVec3::Y,
                size: GVec2::new(wide as f32, high as f32),
                range: (length + (2.0 * BOUNCE_PAST)) as f32,
            }
        });
        Some((bounce, walls))
    }

    /// Takes the panes that let the day in (`Fittings::daylit`), each given to the lamp that
    /// gives back its room's light; a pane into a room with no lamp gives none back.
    pub fn glaze(&mut self, panes: &[Pane]) {
        self.glazing.clear();
        for pane in panes {
            let into = axes::to_sim(pane.at + (pane.inward * PANE_INTO as f32));
            let room = self.room_index.room_around(into, PANE_INTO);
            if room >= 0 {
                if let Some(&lamp) = self.giver_of.get(&(room as usize)) {
                    self.glazing.push((lamp, *pane));
                }
            }
        }
    }

    /// How many panes let the day into a room whose floor gives it back.
    pub fn glazed(&self) -> usize {
        self.glazing.len()
    }

    /// Gives back the day let in through each room's dry panes under a pose, the day so many nits
    /// bright through them (`window_daylight::nits`).
    pub fn day(&mut self, pose: &ShipPose, nits: f32) {
        for state in &mut self.states {
            state.glass = 0.0;
        }

        if nits > 0.0 {
            for (lamp, pane) in &self.glazing {
                if window_daylight::dry(pose, pane) {
                    self.states[*lamp].glass += pane.wide * pane.high;
                }
            }
        }

        for index in 0..self.lamps.len() {
            let state = &mut self.states[index];
            if !state.gives_back {
                continue;
            }

            let day = day_lux(nits, state.glass, state.floor);
            if (day - state.day_lux).abs() > 0.01 * day.max(1.0) {
                state.day_lux = day;
                self.switch(index);
            }
        }
    }

    /// The power a lamp burns on as a pose has it: `ShipPose::lit_at`, its cell looked up once.
    fn lit_at(&mut self, pose: &ShipPose, index: usize) -> Power {
        let place = self.lamps[index].place;
        if pose.levels.is_empty() || pose.lit.is_empty() {
            return Power::from_i32(pose.lit_at(place)).unwrap_or(Power::Main);
        }

        let state = &mut self.states[index];
        if state.cell == -2 {
            state.cell = pose.cell_at(place);
        }

        if state.cell == CellMap::NONE {
            Power::Main
        } else {
            Power::from_i32(pose.lit[state.cell as usize] as i32).unwrap_or(Power::Dark)
        }
    }

    /// Lights each lamp as the pose has its room, at a moment of the match in seconds (None for
    /// none: no flicker): a lamp whose power has just dropped flickers a moment (`glow`).
    pub fn show(&mut self, pose: &ShipPose, seconds: Option<f64>) {
        self.showed = true;
        self.written = 0;
        for index in 0..self.lamps.len() {
            let mut lit = self.lit_at(pose, index);
            let state = &mut self.states[index];
            if lit != state.shown {
                if let (true, Some(now)) = (brightness(lit) < brightness(state.shown), seconds) {
                    state.was = state.shown;
                    state.dropped = now;
                }

                state.shown = lit;
            }

            if let Some(now) = seconds {
                lit = glow(
                    lit,
                    state.was,
                    now - state.dropped,
                    now + (index as f64 * 0.37),
                );
            }

            if state.set == lit as i32 {
                continue;
            }

            state.set = lit as i32;
            self.written += 1;
            self.switch(index);

            // What its room gives back of all its lamps send out, in their colour.
            let state = &mut self.states[index];
            if state.gives_back {
                state.lamp_lux = match lit {
                    Power::Dark => 0.0,
                    Power::Emergency => {
                        bounce_lux(EMERGENCY_LUMENS * state.room_lamps as f32, state.floor)
                    }
                    Power::Main => bounce_lux(LUMENS * state.room_bulbs as f32, state.floor),
                };
                state.lamp_tint = if lit == Power::Emergency {
                    EMERGENCY
                } else {
                    GVec3::ONE
                };
                self.switch(index);
            }
        }
    }

    /// Turns a lamp and its downlight on or off as it is now shown and reached: on where its room
    /// has power and it is within reach of the eye, its electrolier's shaded bulbs on her
    /// generator alone; and its room's boxes of light as its room is lit and near.
    fn switch(&mut self, index: usize) {
        let state = &self.states[index];
        let shown = state.set;
        let reached = index >= self.in_reach.len() || self.in_reach[index];
        let on = shown > Power::Dark as i32 && reached;
        let down_on = self.lamps[index].has_down && on && shown == Power::Main as i32;
        let lit = shown > Power::Dark as i32 || state.day_lux > 0.0;
        let given = lit && (index >= self.room_near.len() || self.room_near[index]);
        let make = given && !state.made && state.gives_back && index < self.room_near.len();
        let walls = lit && (index >= self.walls_near.len() || self.walls_near[index]);
        let state = &mut self.states[index];
        state.on = on;
        state.down_on = down_on;
        if make {
            state.made = true;
            self.rooms_boxed += 1;
        }

        if state.made {
            state.bounce_on = given;
            state.walls_on = walls;
        }
    }

    /// Shades the lit lamps nearest the eye (a point of her ship space), the eye looking along
    /// `facing` (any length; zero for every way), her node turned so in the world: a lamp or room
    /// behind the eye counts BEHIND times as far; the nearest MOST_LAMPS lamps are on, the
    /// nearest MOST_ROOMS rooms give back their light and the MOST_WALLED their walls'; the
    /// nearest `shadowed_now` lit lamps within SHADOW_REACH cast their shadows, PLACED_A_FRAME
    /// newly a frame unless the eye jumped; and TURNED_A_FRAME of them a frame draw theirs again
    /// once she has turned SHADOW_TURN past where they were drawn.
    pub fn shade(&mut self, eye: Vec3, facing: Vec3, turn: Quat) {
        let way = if facing.length() > 0.0 {
            facing / facing.length()
        } else {
            Vec3::ZERO
        };
        let count = self.lamps.len();
        let first = self.walls_near.len() < count;
        self.in_reach.resize(count, true);
        self.room_near.resize(count, true);
        self.walls_near.resize(count, true);
        let mut scratch = std::mem::take(&mut self.scratch);
        let Scratch {
            near,
            lamps_by,
            rooms_by,
            rank,
            ..
        } = &mut scratch;
        near.clear();
        lamps_by.clear();
        rooms_by.clear();
        for index in 0..count {
            let lamp = &self.lamps[index];
            let on = self.states[index].set > Power::Dark as i32;
            let far = seen_lamp(&lamp.room_box, lamp.place, eye);
            if far < REACH as f64 {
                let behind = if ahead(lamp.place, eye, way) < -LEEWAY {
                    BEHIND
                } else {
                    1.0
                };
                lamps_by.push((far * behind, index));
                if on && far < SHADOW_REACH as f64 {
                    near.push((far, index));
                }
            }

            // What a room gives back is lit by how near its room is, not its first lamp.
            if self.states[index].gives_back {
                let room = seen(&lamp.room_box, eye);
                if room < REACH as f64 {
                    let behind = if room_ahead(&lamp.room_box, eye, way) < -LEEWAY {
                        BEHIND
                    } else {
                        1.0
                    };
                    rooms_by.push((room * behind, index));
                }
            }
        }

        rank.clear();
        rank.resize(count, 0);
        for &(_, lamp) in first_of(lamps_by, MOST_LAMPS, nearest) {
            rank[lamp] |= 1;
        }

        for (at, &(far, lamp)) in first_of(rooms_by, MOST_ROOMS, nearest).iter().enumerate() {
            rank[lamp] |= if at < MOST_WALLED && far < WALL_REACH as f64 {
                6
            } else {
                2
            };
        }

        for index in 0..count {
            let reached = rank[index] & 1 != 0;
            let room_near = rank[index] & 2 != 0;
            let walls_near = rank[index] & 4 != 0;
            if first
                || self.in_reach[index] != reached
                || self.room_near[index] != room_near
                || self.walls_near[index] != walls_near
            {
                self.in_reach[index] = reached;
                self.room_near[index] = room_near;
                self.walls_near[index] = walls_near;
                self.switch(index);
            }
        }

        self.shadowed.clear();

        // A jump, or the first shading since she was shown lit.
        let jumped = self.shaded_from == Vec3::INF
            || self.shaded_from.distance_to(eye) > JUMP_METRES
            || !self.shaded_lit;
        self.shaded_from = eye;
        self.shaded_lit = self.showed;
        let mut placing = 0;
        for &(_, lamp) in first_of(near, self.shadowed_now, nearest) {
            if !jumped && !self.states[lamp].shadow {
                // Newly shadowed: PLACED_A_FRAME a frame, the nearest first.
                if placing >= PLACED_A_FRAME {
                    continue;
                }

                placing += 1;
            }

            self.shadowed.push(lamp);
        }

        self.shadowed.sort_unstable();
        for index in 0..count {
            let wanted = self.shadowed.binary_search(&index).is_ok();
            let state = &mut self.states[index];
            if wanted && !state.shadow {
                // Drawn as it is placed: true for how it stands now.
                state.drawn_at = turn;
                state.version += 1;
            }

            state.shadow = wanted;
        }

        self.scratch = scratch;
        self.turn_shadows(turn);
    }

    /// Draws again the kept shadows of the shadowed lamps turned past SHADOW_TURN since theirs
    /// were drawn, the furthest turned first, TURNED_A_FRAME of them a frame.
    fn turn_shadows(&mut self, turn: Quat) {
        if !self.redraw_turned {
            return;
        }

        let mut turned = std::mem::take(&mut self.scratch.turned);
        turned.clear();
        for &index in &self.shadowed {
            let angle = angle_deg(self.states[index].drawn_at, turn);
            if angle >= SHADOW_TURN {
                turned.push((angle, index));
            }
        }

        let furthest = |a: &(f32, usize), b: &(f32, usize)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
        for &(_, index) in first_of(&mut turned, TURNED_A_FRAME, furthest) {
            let state = &mut self.states[index];
            state.version += 1;
            state.drawn_at = turn;
            self.redraws += 1;
            self.turned_redraws += 1;
        }
        self.scratch.turned = turned;
    }

    /// A lamp's kept shadow drawn again, where it casts one: its light has moved off where the
    /// shadow was drawn from (a hanging lamp swinging, `lamp_hang`).
    pub fn redraw(&mut self, index: usize) {
        let state = &mut self.states[index];
        if state.shadow {
            state.version += 1;
            self.redraws += 1;
        }
    }

    /// Each lamp casting a shadow now has its kept shadow drawn again: what was kept in it has
    /// moved or gone.
    pub fn recache(&mut self) {
        for state in &mut self.states {
            if state.shadow {
                state.version += 1;
                self.redraws += 1;
            }
        }
    }

    /// Each lamp casting a shadow whose light reaches into one of so many boxes (min, max, ship
    /// space) has its kept shadow drawn again; how many were.
    pub fn recache_near(&mut self, near: &[(Vec3, Vec3)]) -> usize {
        let mut asked = 0;
        if near.is_empty() {
            return asked;
        }

        for &index in &self.shadowed {
            let lamp = &self.lamps[index];
            let range = lamp.range as f64 * lamp.range as f64;
            let reaches = near.iter().any(|(low, high)| {
                let nearest = lamp.place.max(*low).min(*high);
                nearest.distance_squared_to(lamp.place) <= range
            });
            if reaches {
                self.states[index].version += 1;
                self.redraws += 1;
                asked += 1;
            }
        }

        asked
    }

    /// How many globes hang to swing.
    pub fn hanging(&self) -> usize {
        self.lamps.iter().filter(|lamp| lamp.swings).count()
    }

    /// How far the globes are drawn turned off her deckhead's square now, in degrees.
    pub fn tilt(&self) -> f32 {
        angle_deg(Quat::IDENTITY, self.turn)
    }

    /// The turn a swinging globe's node is drawn with now, off its deckhead's square.
    pub fn swung(&self, index: usize) -> Quat {
        self.states[index].swung
    }

    /// Swings her globes by so many seconds toward the world's down as her node now has it (a
    /// direction in her ship space), and turns those within REACH of the eye to where the swing
    /// has them — one further off is turned once it comes within reach.
    pub fn swing(&mut self, down: GVec3, seconds: f32, eye: Vec3) {
        if self.hanging() == 0 {
            return;
        }

        if self.swing.step(down, seconds) {
            let turn = self.swing.turn();
            if angle_deg(turn, self.turn) > 0.01 || self.swing.resting() {
                self.turn = turn;
                self.turns += 1;
            }
        }

        self.turn_globes(eye);
    }

    /// Hangs her globes still and plumb again: a replay sought.
    pub fn settle(&mut self) {
        self.swing.reset();
    }

    /// Holds her globes turned so off her deckhead's square, those within REACH of the eye, the
    /// swing let go: for a picture.
    pub fn hold(&mut self, turn: Quat, eye: Vec3) {
        self.swing.reset();
        if angle_deg(turn, self.turn) > 0.01 {
            self.turn = turn;
            self.turns += 1;
        }

        self.turn_globes(eye);
    }

    fn turn_globes(&mut self, eye: Vec3) {
        for (lamp, state) in self.lamps.iter().zip(&mut self.states) {
            if lamp.swings
                && state.hung_at != self.turns
                && (lamp.place - eye).length() < REACH as f64
            {
                state.swung = self.turn;
                state.hung_at = self.turns;
            }
        }
    }
}
