//! A lamp in every room a body stands in, lit as the pose has its cell; 1912 bulbs, real units.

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

/// A filament lamp of some seventy candlepower in an opal globe.
pub const LUMENS: f32 = 900.0;
pub const EMERGENCY_LUMENS: f32 = 80.0;
pub const KELVIN: f32 = 2900.0;

pub const RANGE: f32 = 6.0;

/// The light's own width, and the sphere drawn for it.
pub const GLOBE: f32 = 0.12;

pub(crate) const SHADOW_REACH: f32 = 14.0;

/// Lamps casting shadows at once, the nearest the eye within SHADOW_REACH.
pub const SHADOWED: usize = 32;

pub const REACH: f32 = 40.0;

/// Degrees a lamp turns before its kept shadow is drawn again.
pub const SHADOW_TURN: f32 = 0.5;

/// Shadowed lamps a frame redrawn as she turns.
pub const TURNED_A_FRAME: usize = 4;

/// Lamps newly shadowed a frame, nearest first; all at once when the eye jumps past JUMP_METRES.
pub const PLACED_A_FRAME: usize = 4;
pub const JUMP_METRES: f64 = 2.0;

/// Degrees across an electrolier's shaded bulbs throw their light down.
pub const SPREAD: f32 = 150.0;

/// The share of what a lamp sends out that its room's floor gives back up.
pub const BOUNCE: f32 = 0.6;

/// The bounce box starts this far over the floor, and reaches this far over the lamp.
pub(crate) const BOUNCE_FLOOR: f64 = 0.02;
pub(crate) const BOUNCE_OVER: f64 = 0.4;

pub(crate) const BOUNCE_PAST: f64 = 0.15;

pub(crate) const WALL_REACH: f32 = SHADOW_REACH;

/// The height between eye and room counts STOREY times over in `seen`.
pub const STOREY: f64 = 4.0;
pub const MOST_LAMPS: usize = 96;
pub const MOST_ROOMS: usize = 24;
pub const MOST_WALLED: usize = 4;

/// Behind the eye, past LEEWAY, a lamp or room counts up to BEHIND times as far (ADR 0073).
pub const BEHIND: f64 = 3.0;
pub(crate) const LEEWAY: f64 = 4.0;
pub const BEHIND_RAMP: f64 = 8.0;
/// In a room no open way leads to from the eye's, a lamp or room counts this many times as far.
pub const UNSEEN: f64 = 3.0;
/// Seconds a room takes to count as seen, and to stop: a lamp ranked by it fades, never blinks.
pub const SEEN_RISE: f32 = 1.5;
pub const SEEN_FALL: f32 = 3.0;

/// A lamp fades in over FADE metres, or FADE_SHARE of the way, short of the cut (ADR 0073).
pub const FADE: f64 = 4.0;
pub const FADE_SHARE: f64 = 0.25;

/// Metres over the floor a lamp hangs with no fittings.
pub const HEIGHT: f64 = 2.12;

/// Emergency power's colour, over the filament's.
pub const EMERGENCY: GVec3 = GVec3::new(1.0, 0.16, 0.08);

/// A failing lamp flickers FLICKER_RATE a second for FAILING seconds (the Godot game's ShipLamp).
pub(crate) const FLICKER_RATE: f64 = 9.0;
pub const FAILING: f64 = 0.8;

/// Metres into her room from a pane where the pane's room is asked.
const PANE_INTO: f64 = 0.3;

/// An electrolier's bulbs lit every way (its globes): a third of them.
pub fn upward(bulbs: i32) -> i32 {
    i32::max(1, (bulbs as f64 / 3.0).round_ties_even() as i32)
}

/// Lux a floor gives back of the day through `glass` m² `nits` bright, over `floor` m².
pub fn day_lux(nits: f32, glass: f32, floor: f32) -> f32 {
    BOUNCE * PI * nits * glass / floor.max(1.0)
}

/// Lux a floor throws back up of `lumens` brought down onto `floor` m².
pub fn bounce_lux(lumens: f32, floor: f32) -> f32 {
    BOUNCE * lumens / floor.max(1.0)
}

/// RANGE, and as much again as the lamp hangs over HEIGHT.
pub fn reaching(over_floor: f64) -> f32 {
    RANGE + f32::max(0.0, (over_floor - HEIGHT) as f32)
}

#[derive(Clone, Copy, Debug)]
pub struct RoomBox {
    pub area: Rect2,
    pub floor: f64,
    pub top: f64,
}

pub fn away(room: &RoomBox, point: Vec3) -> f64 {
    let low = room.area.position;
    let high = room.area.position + room.area.size;
    let x = f64::max(0.0, f64::max(low.x - point.x, point.x - high.x));
    let y = f64::max(0.0, f64::max(room.floor - point.y, point.y - room.top));
    let z = f64::max(0.0, f64::max(low.y - point.z, point.z - high.y));
    ((x * x) + (y * y) + (z * z)).sqrt()
}

/// `away`, the height between them counted STOREY times over.
pub fn seen(room: &RoomBox, point: Vec3) -> f64 {
    let low = room.area.position;
    let high = room.area.position + room.area.size;
    let x = f64::max(0.0, f64::max(low.x - point.x, point.x - high.x));
    let y = STOREY * f64::max(0.0, f64::max(room.floor - point.y, point.y - room.top));
    let z = f64::max(0.0, f64::max(low.y - point.z, point.z - high.y));
    ((x * x) + (y * y) + (z * z)).sqrt()
}

/// Along her deck to the lamp, and STOREY times the height between the eye and its room.
pub(crate) fn seen_lamp(room: &RoomBox, lamp: Vec3, point: Vec3) -> f64 {
    let x = lamp.x - point.x;
    let z = lamp.z - point.z;
    let y = STOREY * f64::max(0.0, f64::max(room.floor - point.y, point.y - room.top));
    ((x * x) + (y * y) + (z * z)).sqrt()
}

/// Metres before the eye along `ahead` (a unit vector, or zero for every way); below zero behind.
pub fn ahead(point: Vec3, eye: Vec3, ahead: Vec3) -> f64 {
    (point - eye).dot(ahead)
}

/// Once down to LEEWAY behind the eye, BEHIND times BEHIND_RAMP further back, a line between.
pub fn behind(ahead: f64) -> f64 {
    let t = ((-ahead - LEEWAY) / BEHIND_RAMP).clamp(0.0, 1.0);
    1.0 + (BEHIND - 1.0) * t
}

/// The share of its light a lamp ranked `far` gives, where lamps stop being lit at `cut`.
pub fn faded(far: f64, cut: f64) -> f32 {
    ((cut - far) / f64::max(FADE, FADE_SHARE * cut)).clamp(0.0, 1.0) as f32
}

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

/// Flickers from `was` to `now` for FAILING s after a drop, the same at the same `clock`.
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

/// Unity's `Quaternion.Angle`.
pub fn angle_deg(a: Quat, b: Quat) -> f32 {
    let dot = a.dot(b).abs().min(1.0);
    if dot > 1.0 - 1e-6 {
        0.0
    } else {
        (dot.acos() * 2.0).to_degrees()
    }
}

/// Unity's `ShipLamps.Planned`: per lit room its lamps and bulbs; per lamp its place and deckhead.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub fitted: bool,
    pub lit: Vec<(usize, Vec<Hung>, i32)>,
    pub lamps: Vec<(Vec3, f64)>,
}

/// Reads her layout alone, so runs on any thread.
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
            // With no fittings, HEIGHT over the floor: over the middle if the room's only one.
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

/// The top of the lamp's cell, at least BOUNCE_OVER over the lamp.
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

#[derive(Clone, Debug)]
pub struct Lamp {
    pub room: usize,
    /// Ship space.
    pub place: Vec3,
    pub hung: Hung,
    pub range: f32,
    /// What glows of it: a fitting's globe or bulb, or GLOBE.
    pub width: f32,
    pub radius: f32,
    pub bulbs: i32,
    /// An electrolier with shaded bulbs thrown down (a downlight of its own).
    pub has_down: bool,
    pub swings: bool,
    pub room_box: RoomBox,
}

/// Ship space: `at` is the middle of its back face, `size` that face's width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxLight {
    pub at: GVec3,
    pub forward: GVec3,
    pub up: GVec3,
    pub size: GVec2,
    pub range: f32,
}

/// A room's light given back: lamps' lux at `kelvin(KELVIN)` × `lamp_tint`, day's at DAY_KELVIN.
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
    /// The floor's box; each wall's is WALLS of it.
    pub fn lux(&self) -> f32 {
        self.lamp_lux + self.day_lux
    }
}

/// Per lamp, what Unity kept on its lights.
#[derive(Clone, Debug)]
struct State {
    /// Power as a number; -1 for never.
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
    /// A room's first lamp, holding its room's light given back.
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

#[derive(Default)]
struct Scratch {
    near: Vec<(f64, usize)>,
    lamps_by: Vec<(f64, usize)>,
    rooms_by: Vec<(f64, usize)>,
    rank: Vec<u8>,
    turned: Vec<(f32, usize)>,
}

/// Of two as near, the lower index (C#'s sort was unstable).
fn nearest(a: &(f64, usize), b: &(f64, usize)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

pub struct ShipLamps {
    layout: Arc<ShipLayout>,
    lamps: Vec<Lamp>,
    states: Vec<State>,
    room_index: RoomIndex,
    giver_of: BTreeMap<usize, usize>,
    glazing: Vec<(usize, Pane)>,
    in_reach: Vec<bool>,
    shares: Vec<f32>,
    /// Per room of her layout, 0 to 1 (`RoomDaylight::seen`), eased; empty: every room seen.
    seen: Vec<f32>,
    /// What `see` told last, and the seconds to ease to it by.
    sees: (Vec<f32>, f32),
    room_near: Vec<bool>,
    walls_near: Vec<bool>,
    shadowed: Vec<usize>,
    scratch: Scratch,
    shaded_from: Vec3,
    shaded_lit: bool,
    showed: bool,
    swing: LampSwing,
    turn: Quat,
    turns: i64,
    /// SHADOWED, but while a bench weighs what they cost.
    pub shadowed_now: usize,
    pub redraw_turned: bool,
    /// Lamps the last `show` wrote to, rooms boxed, shadows redrawn as she turned and in all.
    pub written: usize,
    pub rooms_boxed: usize,
    pub turned_redraws: usize,
    pub redraws: usize,
}

impl ShipLamps {
    /// Planned again here if `plan` was planned for the other `fitted`.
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
            shares: Vec::new(),
            seen: Vec::new(),
            sees: (Vec::new(), 0.0),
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

    pub fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    pub fn count(&self) -> usize {
        self.lamps.len()
    }

    pub fn lamp(&self, index: usize) -> &Lamp {
        &self.lamps[index]
    }

    /// Until `shade`, every lamp counts as in reach.
    pub fn shaded(&self) -> bool {
        self.walls_near.len() >= self.lamps.len()
    }

    pub fn lamp_on(&self, index: usize) -> bool {
        self.states[index].on
    }

    pub fn down_on(&self, index: usize) -> bool {
        self.states[index].down_on
    }

    /// Fading as the eye nears and leaves the lamp; all of it until she is shaded.
    pub fn share(&self, index: usize) -> f32 {
        self.shares.get(index).copied().unwrap_or(1.0)
    }

    pub fn power(&self, index: usize) -> Power {
        Power::from_i32(self.states[index].set).unwrap_or(Power::Dark)
    }

    /// Its globes', or its one dim bulb on her emergency power.
    pub fn lamp_lumens(&self, index: usize) -> f32 {
        if self.power(index) == Power::Emergency {
            EMERGENCY_LUMENS
        } else {
            LUMENS * upward(self.lamps[index].bulbs) as f32
        }
    }

    /// An electrolier's shaded bulbs, lit on her generator alone.
    pub fn down_lumens(&self, index: usize) -> f32 {
        let bulbs = self.lamps[index].bulbs;
        LUMENS * (bulbs - upward(bulbs)) as f32
    }

    /// Over `kelvin(KELVIN)`: white, or EMERGENCY.
    pub fn tint(&self, index: usize) -> GVec3 {
        if self.power(index) == Power::Emergency {
            EMERGENCY
        } else {
            GVec3::ONE
        }
    }

    /// Nits: its candelas over the disc it shows.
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

    /// None for the filament's, `kelvin(KELVIN)`.
    pub fn glow_colour(&self, index: usize) -> Option<GVec3> {
        (self.power(index) == Power::Emergency).then_some(EMERGENCY)
    }

    /// With `drawn_at` and `shadow_version`: Shoal's `LightShadow { frame, version }`.
    pub fn casts_shadow(&self, index: usize) -> bool {
        self.states[index].shadow
    }

    pub fn drawn_at(&self, index: usize) -> Quat {
        self.states[index].drawn_at
    }

    pub fn shadow_version(&self, index: usize) -> u64 {
        self.states[index].version
    }

    /// On a room's first lamp; None on the rest.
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

    /// On a room's first lamp: one box up from its floor, one onto each wall (fore, aft, stbd, port).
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

    /// Each pane (`Fittings::daylit`) goes to its room's first lamp; a room with none drops it.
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

    pub fn glazed(&self) -> usize {
        self.glazing.len()
    }

    /// The day through each room's dry panes, `nits` bright (`window_daylight::nits`).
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

    /// `ShipPose::lit_at`, its cell looked up once.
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

    /// `seconds` into the match, None for no flicker (`glow`).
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

    /// On with power and in reach, the downlight on her generator alone, room boxes when lit and near.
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

    /// Before `shade`: how open the way to each room from the eye's, eased by `seconds`; empty for all.
    pub fn see(&mut self, seen: Vec<f32>, seconds: f32) {
        self.sees = (seen, seconds);
    }

    /// Each room towards what `see` told, by its seconds; at once when the eye jumped.
    fn ease_seen(&mut self, at_once: bool) {
        let (to, seconds) = (&self.sees.0, std::mem::take(&mut self.sees.1));
        if at_once || (to.is_empty() && self.seen.is_empty()) {
            self.seen.clone_from(to);
            return;
        }
        if self.seen.is_empty() {
            self.seen.resize(to.len(), 1.0);
        }
        let (up, down) = (seconds / SEEN_RISE, seconds / SEEN_FALL);
        for (room, shown) in self.seen.iter_mut().enumerate() {
            let to = to.get(room).copied().unwrap_or(1.0);
            *shown = if to > *shown {
                to.min(*shown + up)
            } else {
                to.max(*shown - down)
            };
        }
    }

    fn unseen(&self, room: usize) -> f64 {
        let seen = self.seen.get(room).map_or(1.0, |seen| *seen as f64);
        UNSEEN - (UNSEEN - 1.0) * seen
    }

    /// `facing` zero looks every way; those behind count further (`behind`).
    pub fn shade(&mut self, eye: Vec3, facing: Vec3, turn: Quat) {
        let way = if facing.length() > 0.0 {
            facing / facing.length()
        } else {
            Vec3::ZERO
        };
        let jumped =
            self.shaded_from == Vec3::INF || self.shaded_from.distance_to(eye) > JUMP_METRES;
        self.ease_seen(jumped);
        let count = self.lamps.len();
        let first = self.walls_near.len() < count;
        self.in_reach.resize(count, true);
        self.shares.clear();
        self.shares.resize(count, 0.0);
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
            let far = seen_lamp(&lamp.room_box, lamp.place, eye);
            if far < REACH as f64 {
                let behind = behind(ahead(lamp.place, eye, way));
                lamps_by.push((far * behind * self.unseen(lamp.room), index));
            }

            // What a room gives back is lit by how near its room is, not its first lamp.
            if self.states[index].gives_back {
                let room = seen(&lamp.room_box, eye);
                if room < REACH as f64 {
                    let behind = behind(room_ahead(&lamp.room_box, eye, way));
                    rooms_by.push((room * behind * self.unseen(lamp.room), index));
                }
            }
        }

        rank.clear();
        rank.resize(count, 0);
        // Each fades in short of the cut, so none pops on or off as the eye moves.
        let ranked = first_of(lamps_by, MOST_LAMPS + 1, nearest);
        let cut = ranked.get(MOST_LAMPS).map(|&(far, _)| far);
        for &(far, lamp) in &ranked[..ranked.len().min(MOST_LAMPS)] {
            // Unseen, a lamp is ranked further off; its light reaches and fades as it did.
            let unseen = self.unseen(self.lamps[lamp].room);
            let within = faded(far / unseen, REACH as f64);
            let share = cut.map_or(within, |cut| within.min(faded(far / unseen, cut / unseen)));
            if share > 0.0 {
                rank[lamp] |= 1;
                self.shares[lamp] = share;
                let near_by = seen_lamp(&self.lamps[lamp].room_box, self.lamps[lamp].place, eye);
                if self.states[lamp].set > Power::Dark as i32 && near_by < SHADOW_REACH as f64 {
                    near.push((near_by, lamp));
                }
            }
        }

        for (at, &(far, lamp)) in first_of(rooms_by, MOST_ROOMS, nearest).iter().enumerate() {
            let far = far / self.unseen(self.lamps[lamp].room);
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
        let jumped = jumped || !self.shaded_lit;
        self.shaded_from = eye;
        self.shaded_lit = self.showed;
        let mut placing = 0;
        for &(_, lamp) in first_of(near, self.shadowed_now, nearest) {
            if !jumped && !self.states[lamp].shadow {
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

    /// The furthest turned past SHADOW_TURN first, TURNED_A_FRAME a frame.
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

    /// Its light moved off where its shadow was drawn from (a swinging lamp, `lamp_hang`).
    pub fn redraw(&mut self, index: usize) {
        let state = &mut self.states[index];
        if state.shadow {
            state.version += 1;
            self.redraws += 1;
        }
    }

    pub fn recache(&mut self) {
        for state in &mut self.states {
            if state.shadow {
                state.version += 1;
                self.redraws += 1;
            }
        }
    }

    /// Those whose light reaches a box of `near` (min, max, ship space); how many.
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

    pub fn hanging(&self) -> usize {
        self.lamps.iter().filter(|lamp| lamp.swings).count()
    }

    /// Degrees off her deckhead's square.
    pub fn tilt(&self) -> f32 {
        angle_deg(Quat::IDENTITY, self.turn)
    }

    pub fn swung(&self, index: usize) -> Quat {
        self.states[index].swung
    }

    /// `down` in her ship space; only globes within REACH of the eye are turned, others as they near.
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

    /// Still and plumb again: a replay sought.
    pub fn settle(&mut self) {
        self.swing.reset();
    }

    /// The swing let go, for a picture; only globes within REACH of the eye.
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
