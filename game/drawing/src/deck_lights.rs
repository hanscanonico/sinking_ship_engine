//! The lights on her open decks (Unity's `DeckLights`; the Godot game's DeckLights), where
//! `deck_light_places` puts them: a door's lamp in the caged well-glass fitting
//! (`lamp_fittings::hang`), the sidelights and the stern light lanterns of plain boxes — a
//! screen board in its light's colour, a dark body and cap, a pane of coloured glass. Each is a
//! light of its own in physical units, lighting the open air and nothing inside her: a door's
//! lamp a filament's lumens at its colour, a lantern's what comes through its coloured glass;
//! and its glass is as bright as its lamp, in nits. Each burns as the pose has the cell behind
//! it lit — on her generator, dim on her emergency power, out on nothing, flickering a moment as
//! its power drops (`ship_lamps::glow`) — and goes out once that cell's water, or the sea,
//! reaches its glass.
//!
//! **Client glue.** At load, `DeckLights::new(deck_light_places::all(..))`: for each light a
//! Shoal `LocalLight` at `glass` on `LAYER_OPEN_AIR`, no shadow, range `range(kind)`, radius
//! `radius(kind)`; a door's a point coloured `kelvin(ship_lamps::KELVIN)`, a lantern's a spot
//! along `facing` (outer half-angle `arc(kind)/2`, inner 0.9 of it) coloured `colour_of(kind)`.
//! A door's fitting is `lamp_fittings::hang` of `door_hung`; a lantern's boxes are `lantern`
//! (unit cubes, each painted its finish, tinted where it says, on `LAYER_OPEN_AIR`). Each tick,
//! `show(pose, Some(seconds))`; then each light on as `on(i)` at
//! `lumens_to_candela(lumens(i))` (a spot: Unity's lumen spot is HDRP's, candela = lumens/4π),
//! and its glowing part's emission `colour_of(kind) × glow_nits(i)`.

use crate::deck_light_places::{self, Kind, Light, LANTERN, LANTERN_CAP, LANTERN_GLASS};
use crate::lamp_places::{self, Hung};
use crate::paint::Finish;
use crate::ship_lamps::{self, EMERGENCY_LUMENS, LUMENS};
use glam::Vec3 as GVec3;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;
use sim::vec3::Vec3;
use std::f32::consts::PI;

/// A door's lamp: some thirty candlepower in a well glass, as warm as her rooms'.
pub const DOOR_LUMENS: f32 = 380.0;

/// A lantern's lamp, and the share of its light its coloured glass lets through.
pub const LANTERN_LUMENS: f32 = 300.0;
pub const THROUGH: f32 = 0.35;

/// How far a door's lamp lights, and a lantern's.
pub(crate) const DOOR_RANGE: f32 = 6.0;
pub(crate) const LANTERN_RANGE: f32 = 3.0;

/// How far from the eye a deck light is still lit.
pub const REACH: f32 = 40.0;

/// The colour each light's glass shows: a sidelight's red and green, the stern light's white.
pub(crate) const PORT_LIGHT: GVec3 = GVec3::new(1.0, 0.227, 0.165);
pub(crate) const STARBOARD_LIGHT: GVec3 = GVec3::new(0.235, 1.0, 0.541);
pub(crate) const STERN_LIGHT: GVec3 = GVec3::new(1.0, 0.957, 0.878);

/// How much darker than its light's colour a sidelight's screen board is painted.
pub const BOARD_SHADE: f32 = 0.45;

/// How wide a lantern shows its light, in degrees: a sidelight from right ahead to two points
/// abaft its beam; her stern light across the six points either side of right astern.
pub(crate) const SIDE_ARC: f32 = 112.5;
pub(crate) const STERN_ARC: f32 = 135.0;

/// The colour a light's glass shows; None for a door's lamp, a filament's
/// (`kelvin(ship_lamps::KELVIN)`).
pub fn colour_of(kind: Kind) -> Option<GVec3> {
    match kind {
        Kind::Port => Some(PORT_LIGHT),
        Kind::Starboard => Some(STARBOARD_LIGHT),
        Kind::Stern => Some(STERN_LIGHT),
        Kind::Door => None,
    }
}

/// A lantern's glass unlit: its colour, darkened.
pub fn glass_tint(kind: Kind) -> Option<GVec3> {
    colour_of(kind).map(|colour| colour * 0.6)
}

/// How far a light lights, and the radius of what shines.
pub fn range(kind: Kind) -> f32 {
    if kind == Kind::Door {
        DOOR_RANGE
    } else {
        LANTERN_RANGE
    }
}

pub fn radius(kind: Kind) -> f32 {
    if kind == Kind::Door {
        lamp_places::BULB_RADIUS as f32
    } else {
        (LANTERN_GLASS.x * 0.5) as f32
    }
}

/// How wide a lantern's beam is, in degrees across; None for a door's lamp, which lights every way.
pub fn arc(kind: Kind) -> Option<f32> {
    match kind {
        Kind::Door => None,
        Kind::Stern => Some(STERN_ARC),
        Kind::Port | Kind::Starboard => Some(SIDE_ARC),
    }
}

/// The way a light's lantern faces and throws its light: a sidelight's the middle of its arc,
/// forward of its beam; the stern light's right astern; a door's lamp out of its wall.
pub fn facing(placed: &Light) -> Vec3 {
    if placed.kind != Kind::Port && placed.kind != Kind::Starboard {
        return placed.out;
    }

    let forward = (90.0 - (SIDE_ARC as f64 * 0.5)) * std::f64::consts::PI / 180.0;
    let beam = Vec3::new(
        0.0,
        0.0,
        if placed.kind == Kind::Starboard {
            1.0
        } else {
            -1.0
        },
    );
    (beam * forward.cos()) + (Vec3::new(1.0, 0.0, 0.0) * forward.sin())
}

/// A door's lamp as its fitting hangs (`lamp_fittings::hang`).
pub fn door_hung(placed: &Light) -> Hung {
    Hung::new(placed.glass, placed.mount, placed.out, false, true)
}

/// The power a light burns on under a pose: its cell's at the point it is wired from, and none
/// once that cell's water stands at its glass — nor once the sea does (#234).
pub fn power_of(light: &Light, pose: &ShipPose) -> Power {
    let cell = pose.cell_at(light.behind);
    let glass = pose.world_height(light.glass);
    if glass < 0.0
        || (cell != CellMap::NONE
            && (cell as usize) < pose.levels.len()
            && pose.levels[cell as usize] >= glass)
    {
        return Power::Dark;
    }

    Power::from_i32(pose.lit_at(light.behind)).unwrap_or(Power::Main)
}

/// A box of a lantern: its middle (ship space), the way its face looks, its size across, up and
/// out, its paint, and its tint where it has one. The glass is the last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanternBox {
    pub name: &'static str,
    pub middle: Vec3,
    pub facing: Vec3,
    pub size: Vec3,
    pub finish: Finish,
    pub tint: Option<GVec3>,
}

/// A lantern of boxes: a sidelight's screen board in its colour, darkened, and its lantern on
/// it; the stern light's lantern on its plinth on the rail. Its glass (the last) is what glows.
/// None for a door's lamp.
pub fn lantern(placed: &Light) -> Vec<LanternBox> {
    let Some(colour) = colour_of(placed.kind) else {
        return Vec::new();
    };
    let outward = placed.out;
    let facing = facing(placed);
    let stern = placed.kind == Kind::Stern;
    let mut boxes = Vec::new();
    let body = if stern {
        boxes.push(LanternBox {
            name: "Plinth",
            middle: placed.mount + Vec3::new(0.0, deck_light_places::STERN_PLINTH * 0.5, 0.0),
            facing: outward,
            size: Vec3::new(
                LANTERN_CAP.x,
                deck_light_places::STERN_PLINTH,
                LANTERN_CAP.z,
            ),
            finish: Finish::Iron,
            tint: None,
        });
        placed.mount
            + Vec3::new(
                0.0,
                deck_light_places::STERN_PLINTH + (LANTERN.y * 0.5),
                0.0,
            )
    } else {
        // Its lantern turned to the middle of its arc, stood off its board as far as its turned
        // corner reaches back.
        let along = facing.dot(outward);
        let turned = f64::max(0.0, 1.0 - (along * along)).sqrt();
        let off = (LANTERN.x * 0.5 * turned) + (LANTERN.z * 0.5 * along);
        let screen = deck_light_places::SCREEN;
        boxes.push(LanternBox {
            name: "Screen",
            middle: placed.mount + (outward * (deck_light_places::SCREEN_DEPTH * 0.5)),
            facing: outward,
            size: Vec3::new(screen.x, screen.y, deck_light_places::SCREEN_DEPTH),
            finish: Finish::White,
            tint: Some(colour * (1.0 - BOARD_SHADE)),
        });
        placed.mount
            + Vec3::new(0.0, deck_light_places::LANTERN_LIFT, 0.0)
            + (outward * (deck_light_places::SCREEN_DEPTH + off))
    };
    boxes.push(LanternBox {
        name: "Body",
        middle: body,
        facing,
        size: LANTERN,
        finish: Finish::Iron,
        tint: None,
    });
    boxes.push(LanternBox {
        name: "Cap",
        middle: body + Vec3::new(0.0, (LANTERN.y + LANTERN_CAP.y) * 0.5, 0.0),
        facing,
        size: LANTERN_CAP,
        finish: Finish::Iron,
        tint: None,
    });
    let pane = if stern {
        placed.glass
    } else {
        body + (facing * ((LANTERN.z + LANTERN_GLASS.z) * 0.5))
    };
    boxes.push(LanternBox {
        name: "Glass",
        middle: pane,
        facing,
        size: LANTERN_GLASS,
        finish: Finish::Glow,
        tint: glass_tint(placed.kind),
    });
    boxes
}

/// Her deck lights as last shown.
pub struct DeckLights {
    placed: Vec<Light>,
    shown: Vec<Power>,
    was: Vec<Power>,
    dropped: Vec<f64>,
    set: Vec<i32>,
}

impl DeckLights {
    pub fn new(placed: Vec<Light>) -> DeckLights {
        let count = placed.len();
        DeckLights {
            placed,
            shown: vec![Power::Dark; count],
            was: vec![Power::Dark; count],
            dropped: vec![f64::NEG_INFINITY; count],
            set: vec![-1; count],
        }
    }

    /// The lights hung, as `deck_light_places` placed them.
    pub fn placed(&self) -> &[Light] {
        &self.placed
    }

    /// The power a light is shown on now.
    pub fn power(&self, index: usize) -> Power {
        Power::from_i32(self.set[index]).unwrap_or(Power::Dark)
    }

    pub fn on(&self, index: usize) -> bool {
        self.power(index) != Power::Dark
    }

    /// How many lumens a light sends out now: a door's lamp's, a lantern's through its glass;
    /// dimmed on her emergency power.
    pub fn lumens(&self, index: usize) -> f32 {
        let door = self.placed[index].kind == Kind::Door;
        let lumens = if door {
            DOOR_LUMENS
        } else {
            LANTERN_LUMENS * THROUGH
        };
        let share = if self.power(index) == Power::Emergency {
            EMERGENCY_LUMENS / LUMENS
        } else {
            1.0
        };
        lumens * share
    }

    /// How bright what glows is, in nits: a bulb its candelas over the disc it shows, a lantern's
    /// pane what comes through it over its face.
    pub fn glow_nits(&self, index: usize) -> f32 {
        if !self.on(index) {
            return 0.0;
        }

        let area = if self.placed[index].kind == Kind::Door {
            PI * (lamp_places::BULB_RADIUS * lamp_places::BULB_RADIUS) as f32
        } else {
            (LANTERN_GLASS.x * LANTERN_GLASS.y) as f32
        };
        self.lumens(index) / (4.0 * PI) / area
    }

    /// Lights each as the pose has it, at a moment of the match in seconds (None: no flicker):
    /// one whose power has just dropped flickers a moment (`ship_lamps::glow`). How many changed.
    pub fn show(&mut self, pose: &ShipPose, seconds: Option<f64>) -> usize {
        let mut written = 0;
        for index in 0..self.placed.len() {
            let mut lit = power_of(&self.placed[index], pose);
            if lit != self.shown[index] {
                if let (true, Some(now)) = (lit < self.shown[index], seconds) {
                    self.was[index] = self.shown[index];
                    self.dropped[index] = now;
                }

                self.shown[index] = lit;
            }

            if let Some(now) = seconds {
                lit = ship_lamps::glow(
                    lit,
                    self.was[index],
                    now - self.dropped[index],
                    now + (index as f64 * 0.53),
                );
            }

            if self.set[index] != lit as i32 {
                self.set[index] = lit as i32;
                written += 1;
            }
        }

        written
    }
}
