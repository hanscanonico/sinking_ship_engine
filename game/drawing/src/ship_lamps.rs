//! A lamp in every room a body stands in, lit as the pose has its cell; 1912 bulbs, real units.

use crate::lamp_places::{self, Hung, Overhead};
use crate::maths::first_of;
use crate::room_kinds;
use glam::{Quat, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// A filament lamp of some seventy candlepower in an opal globe.
pub const LUMENS: f32 = 900.0;
pub const EMERGENCY_LUMENS: f32 = 80.0;
pub const KELVIN: f32 = 3400.0;

pub const RANGE: f32 = 6.0;

/// The light's own width, and the sphere drawn for it.
pub const GLOBE: f32 = 0.12;

pub(crate) const SHADOW_REACH: f32 = 14.0;

/// Lamps casting shadows at once, the nearest the eye: Shoal's 42, less one for each lift's car.
pub const SHADOWED: usize = 38;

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

pub(crate) const BOUNCE_OVER: f64 = 0.4;

/// The height between eye and room counts STOREY times over in `seen_lamp`.
pub const STOREY: f64 = 4.0;
pub const MOST_LAMPS: usize = 96;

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

/// An electrolier's bulbs lit every way (its globes): a third of them.
pub fn upward(bulbs: i32) -> i32 {
    i32::max(1, (bulbs as f64 / 3.0).round_ties_even() as i32)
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

/// Unity's `ShipLamps.Planned`: per lit room its lamps; per lamp its place and deckhead.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub fitted: bool,
    pub lit: Vec<(usize, Vec<Hung>)>,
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
        let hung =
            lamp_places::all_of_kind(layout, room, cells.as_ref(), kinds[index], Some(&overhead));
        for one in &hung {
            // With no fittings, HEIGHT over the floor: over the middle if the room's only one.
            let over = if hung.len() == 1 {
                room.area.get_center()
            } else {
                Vec2::new(one.light.x, one.light.z)
            };
            // A crawl space's deckhead is lower than HEIGHT: its light is its lamp's, under it.
            let place = if fitted || room.crawl_space {
                one.light
            } else {
                // Never over its own bulb: under a deckhead lower than HEIGHT it would light the room over.
                let high = (room.floor_height + HEIGHT).min(one.light.y);
                Vec3::new(over.x, high, over.y)
            };
            // Its light stops at the deckhead it hangs from, not BOUNCE_OVER into the room over.
            let top = if room.crawl_space {
                one.mount.y
            } else {
                deckhead(cells.as_ref(), place)
            };
            plan.lamps.push((place, top));
        }

        plan.lit.push((index, hung));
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

/// Per lamp, what Unity kept on its lights.
#[derive(Clone, Debug)]
struct State {
    /// Power as a number; -1 for never.
    set: i32,
    shown: Power,
    was: Power,
    dropped: f64,
    cell: i32,
    /// The cell listing its room, nearest its light: its power where its light's cell holds no room.
    own: i32,
    on: bool,
    down_on: bool,
    shadow: bool,
    drawn_at: Quat,
    version: u64,
}

impl State {
    const UNSHOWN: State = State {
        set: -1,
        shown: Power::Dark,
        was: Power::Dark,
        dropped: f64::NEG_INFINITY,
        cell: -2,
        own: CellMap::NONE,
        on: false,
        down_on: false,
        shadow: false,
        drawn_at: Quat::IDENTITY,
        version: 0,
    };
}

#[derive(Default)]
struct Scratch {
    near: Vec<(f64, usize)>,
    lamps_by: Vec<(f64, usize)>,
    ranked_in: Vec<bool>,
    turned: Vec<(f32, usize)>,
}

/// Per room name, the cells listing it.
fn listing(layout: &ShipLayout) -> HashMap<&str, Vec<usize>> {
    let mut listing: HashMap<&str, Vec<usize>> = HashMap::new();
    let cells = layout.structure.iter().flat_map(|s| s.cells.iter());
    for (index, cell) in cells.enumerate() {
        for name in &cell.rooms {
            listing.entry(name.as_str()).or_default().push(index);
        }
    }
    listing
}

/// Of `cells`, the nearest to `place`, the lower index of two as near; NONE of none.
fn own_cell(layout: &ShipLayout, cells: Option<&Vec<usize>>, place: Vec3) -> i32 {
    let (Some(structure), Some(cells)) = (&layout.structure, cells) else {
        return CellMap::NONE;
    };
    let away = |index: usize| {
        let cell = &structure.cells[index];
        let out = |at: f64, low: f64, high: f64| (low - at).max(at - high).max(0.0);
        let x = out(place.x, cell.low.x, cell.high.x);
        let y = out(place.y, cell.low.y, cell.high.y);
        let z = out(place.z, cell.low.z, cell.high.z);
        (x * x) + (y * y) + (z * z)
    };
    let nearest = cells
        .iter()
        .min_by(|a, b| away(**a).total_cmp(&away(**b)).then(a.cmp(b)));
    nearest.map_or(CellMap::NONE, |&index| index as i32)
}

/// Of two as near, the lower index (C#'s sort was unstable).
fn nearest(a: &(f64, usize), b: &(f64, usize)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

pub struct ShipLamps {
    lamps: Vec<Lamp>,
    states: Vec<State>,
    in_reach: Vec<bool>,
    shares: Vec<f32>,
    /// Per room of her layout, 0 to 1 (`RoomDaylight::seen`), eased; empty: every room seen.
    seen: Vec<f32>,
    /// What `see` told last, and the seconds to ease to it by.
    sees: (Vec<f32>, f32),
    /// Whether `mirrored` told of rooms last, and how far their lamps count as ahead, 0 to 1, eased.
    looks_back: (bool, f32),
    /// Her rooms a mirror shows, or showed last.
    mirrored: Vec<usize>,
    shadowed: Vec<usize>,
    scratch: Scratch,
    shaded_from: Vec3,
    shaded_lit: bool,
    showed: bool,
    /// SHADOWED, but while a bench weighs what they cost.
    pub shadowed_now: usize,
    pub redraw_turned: bool,
    /// Lamps the last `show` wrote to, shadows redrawn as she turned and in all.
    pub written: usize,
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
        let mut planned = 0;
        let listing = listing(&layout);
        for (index, hung) in &plan.lit {
            let room: &ShipRoom = &layout.rooms[*index];
            for one in hung {
                let (place, deckhead) = plan.lamps[planned];
                planned += 1;
                let range = f32::max(reaching(place.y - room.floor_height), one.reach as f32);
                let width = if fitted {
                    one.radius() as f32 * 2.0
                } else {
                    GLOBE
                };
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
                    own: own_cell(&layout, listing.get(room.name.as_str()), place),
                    ..State::UNSHOWN
                });
            }
        }

        ShipLamps {
            lamps,
            states,
            in_reach: Vec::new(),
            shares: Vec::new(),
            seen: Vec::new(),
            sees: (Vec::new(), 0.0),
            looks_back: (false, 0.0),
            mirrored: Vec::new(),
            shadowed: Vec::new(),
            scratch: Scratch::default(),
            shaded_from: Vec3::INF,
            shaded_lit: false,
            showed: false,
            shadowed_now: SHADOWED,
            redraw_turned: true,
            written: 0,
            turned_redraws: 0,
            redraws: 0,
        }
    }

    /// As planned, never yet shown, seen or shaded: a drop in her power before now is not flickered.
    pub fn forget(&mut self) {
        for state in &mut self.states {
            *state = State {
                own: state.own,
                ..State::UNSHOWN
            };
        }
        self.in_reach.clear();
        self.shares.clear();
        self.seen.clear();
        self.sees = (Vec::new(), 0.0);
        self.looks_back = (false, 0.0);
        self.mirrored.clear();
        self.shadowed.clear();
        self.shaded_from = Vec3::INF;
        self.shaded_lit = false;
        self.showed = false;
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

    /// `ShipPose::lit_at`, its cell looked up once.
    fn lit_at(&mut self, pose: &ShipPose, index: usize) -> Power {
        let place = self.lamps[index].place;
        if pose.levels.is_empty() || pose.lit.is_empty() {
            return Power::from_i32(pose.lit_at(place)).unwrap_or(Power::Main);
        }

        let state = &mut self.states[index];
        if state.cell == -2 {
            let at = pose.cell_at(place);
            // The sim lights no cell that lists no room: a lamp hung up into one is its room's.
            let roomless = pose.cells.as_deref().is_none_or(|cells| {
                at == CellMap::NONE || cells.structure().cells[at as usize].rooms.is_empty()
            });
            state.cell = match roomless && state.own != CellMap::NONE {
                true => state.own,
                false => at,
            };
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
        }
    }

    /// On with power and in reach, the downlight on her generator alone.
    fn switch(&mut self, index: usize) {
        let state = &mut self.states[index];
        let shown = state.set;
        let reached = index >= self.in_reach.len() || self.in_reach[index];
        state.on = shown > Power::Dark as i32 && reached;
        state.down_on = self.lamps[index].has_down && state.on && shown == Power::Main as i32;
    }

    /// Before `shade`: how open the way to each room from the eye's, eased by `seconds`; empty for all.
    pub fn see(&mut self, seen: Vec<f32>, seconds: f32) {
        self.sees = (seen, seconds);
    }

    /// Before `shade`: `rooms` show in a mirror, so a lamp of theirs behind the eye is no further.
    pub fn mirrored(&mut self, rooms: &[usize]) {
        self.looks_back.0 = !rooms.is_empty();
        if !rooms.is_empty() && self.mirrored != rooms {
            self.mirrored = rooms.to_vec();
        }
    }

    /// Each room towards what `see` told, by its seconds; at once when the eye jumped.
    fn ease_seen(&mut self, at_once: bool) {
        let (to, seconds) = (&self.sees.0, std::mem::take(&mut self.sees.1));
        let back = if self.looks_back.0 { 1.0 } else { 0.0 };
        let eased = (seconds / SEEN_RISE).min((back - self.looks_back.1).abs());
        self.looks_back.1 = match at_once {
            true => back,
            false => self.looks_back.1 + eased.copysign(back - self.looks_back.1),
        };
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
        let first = self.in_reach.len() < count;
        self.in_reach.resize(count, true);
        self.shares.clear();
        self.shares.resize(count, 0.0);
        let mut scratch = std::mem::take(&mut self.scratch);
        let Scratch {
            near,
            lamps_by,
            ranked_in,
            ..
        } = &mut scratch;
        near.clear();
        lamps_by.clear();
        for index in 0..count {
            let lamp = &self.lamps[index];
            let far = seen_lamp(&lamp.room_box, lamp.place, eye);
            if far < REACH as f64 {
                let behind = behind(ahead(lamp.place, eye, way));
                let shown = self.looks_back.1 > 0.0 && self.mirrored.contains(&lamp.room);
                let back = if shown { self.looks_back.1 as f64 } else { 0.0 };
                let behind = 1.0 + (behind - 1.0) * (1.0 - back);
                lamps_by.push((far * behind * self.unseen(lamp.room), index));
            }
        }

        ranked_in.clear();
        ranked_in.resize(count, false);
        // Each fades in short of the cut, so none pops on or off as the eye moves.
        let ranked = first_of(lamps_by, MOST_LAMPS + 1, nearest);
        let cut = ranked.get(MOST_LAMPS).map(|&(far, _)| far);
        for &(far, lamp) in &ranked[..ranked.len().min(MOST_LAMPS)] {
            // Unseen, a lamp is ranked further off; its light reaches and fades as it did.
            let unseen = self.unseen(self.lamps[lamp].room);
            let within = faded(far / unseen, REACH as f64);
            let share = cut.map_or(within, |cut| within.min(faded(far / unseen, cut / unseen)));
            if share > 0.0 {
                ranked_in[lamp] = true;
                self.shares[lamp] = share;
                let near_by = seen_lamp(&self.lamps[lamp].room_box, self.lamps[lamp].place, eye);
                if self.states[lamp].set > Power::Dark as i32 && near_by < SHADOW_REACH as f64 {
                    near.push((near_by, lamp));
                }
            }
        }

        for index in 0..count {
            if first || self.in_reach[index] != ranked_in[index] {
                self.in_reach[index] = ranked_in[index];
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
}
