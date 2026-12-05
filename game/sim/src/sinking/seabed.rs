//! The bottom under her (§5b.1, SH32): a plane the scenario's depth under the still sea, level
//! with the world. Where the lowest points of her hull — the corners of her sections' outlines:
//! her keel, her bilges, her deck edges, the tops of her deckhouses — reach into it, it pushes
//! each back like a stiff spring, seabed_contacts of them holding her whole weight sunk
//! seabed_sink into it, critically damped so she settles on it rather than bouncing; and it
//! drags on each as it slides across it, up to seabed_friction of that push — Coulomb's
//! friction, eased to nothing at a standstill below Eased so a step of any length settles it.
//! The push takes weight off her lift at her lowest points, which is why a hull aground is the
//! less stable and rolls onto her side until a side or a deck edge rests on the bottom.
//! ShipMotion adds it to the push on her, her stiffness and her damping in its one implicit
//! step. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local
//! metres, seconds; forces as volumes of sea, moments as volumes times metres, as ShipMotion's.
//!
//! Ported from the C# `Sinking/Seabed.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::sea_physics::SeaPhysics;
use std::sync::Arc;

/// What Press() gives, by place: the push — heave, pitch, roll — then her stiffness and the friction's damping, each three by three, row by row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Pressed {
    #[default]
    Push = 0,
    Stiffness = 3,
    Damping = 12,
    Size = 21,
}

impl Pressed {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Pressed> {
        match value {
            0 => Some(Pressed::Push),
            3 => Some(Pressed::Stiffness),
            12 => Some(Pressed::Damping),
            21 => Some(Pressed::Size),
            _ => None,
        }
    }
}

/// The bottom under her (§5b.1, SH32): a plane the scenario's depth under the still sea, level with the world. Where the lowest points of her hull — the corners of her sections' outlines: her keel, her bilges, her deck edges, the tops of her deckhouses — reach into it, it pushes each back like a stiff spring, seabed_contacts of them holding her whole weight sunk seabed_sink into it, critically damped so she settles on it rather than bouncing; and it drags on each as it slides across it, up to seabed_friction of that push — Coulomb's friction, eased to nothing at a standstill below Eased so a step of any length settles it. The push takes weight off her lift at her lowest points, which is why a hull aground is the less stable and rolls onto her side until a side or a deck edge rests on the bottom. ShipMotion adds it to the push on her, her stiffness and her damping in its one implicit step. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds; forces as volumes of sea, moments as volumes times metres, as ShipMotion's.
#[derive(Clone, Debug)]
pub struct Seabed {
    /// How far under the still sea the bottom lies, in metres; each contact's push for a metre sunk into it, and the share of it friction can take.
    depth: f64,
    spring: f64,
    friction: f64,
    /// Her contact points from her centre of mass, x, y, z each, and how far the farthest of them stands from it.
    points: Vec<f64>,
    reach: f64,
}

impl Seabed {
    /// Below this a contact point's speed across the bottom, in m/s, its friction eases off in proportion (est.: a centimetre a second).
    pub const EASED: f64 = 0.01;

    /// The share of critical damping on the contacts' springs (est.).
    pub const DAMPING: f64 = 1.0;

    /// The bottom a depth under the still sea, under the sea's constants, for a hull of own m³ of sea's weight whose contact points (x, y, z each, ship space) stand about her centre of mass.
    pub fn new(depth: f64, own: f64, sea: Arc<SeaPhysics>, points: &[f64], centre: &[f64]) -> Self {
        todo!()
    }

    /// Whether any of her points reaches into the bottom under a rotation, her centre of mass rise over the still sea.
    pub fn touches(&self, rotation: &[f64], rise: f64) -> bool {
        todo!()
    }

    /// The bottom's part of the step (Pressed's places) under a rotation, her centre of mass rise over the still sea and moving at rates — heave, pitch, roll — with gravity g: its push, as ShipMotion pushes; its stiffness, times g and negated as ShipMotion's is; and its friction's damping, times g, at the speed each point slides at now.
    pub fn press(&self, rotation: &[f64], rise: f64, rates: &[f64], g: f64) -> Vec<f64> {
        todo!()
    }
}
