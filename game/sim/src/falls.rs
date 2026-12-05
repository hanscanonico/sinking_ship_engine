//! Water falling and air going free hit the bodies under and beside them (#631, D12): one per
//! piece of her, beside its currents (Currents), read under that piece's pose, its points that
//! piece's ship space. Movement asks it of every body. A pour: water through a hole in a floor
//! (Currents.Pours) lands on the deck below under the hole — its footprint carried along the
//! world's down to the body's height. It lands at v = √(u0² + 2 g drop), the drop from the hole
//! to the body's surface or the water over it, and pushes a body under it with F = ρ Q v ×
//! share, the share of the footprint the body's circle covers (taken as the square of its
//! area). A grounded body pushed pour_topple or harder is knocked down; a swimmer under it is
//! dunked as if it had dived from the hole and thrown outward from the footprint's middle
//! (Movement). A blast: as a pocket's air goes free (SinkTimeline.EventKind.Vented) it bursts
//! out of the opening it leaves by (AirVents, InnerWater's burst's too). For blast_time from
//! then a swimmer within blast_reach of that opening, on its outer side, is pushed away from it
//! and up at blast_speed × (1 − r / blast_reach), scaled by the pocket's air at its last state
//! as a share of blast_full_air, at most 1. All of it is the timeline's and the point's:
//! nothing here is match state, so a snapshot and the digest hold none of it (D5), and it
//! replays and runs online alike (D4, D11).
//!
//! Ported from the C# `Falls.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::air_vents::AirVents;
use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::match_config::MatchConfig;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What a pour does to a body under it (PourOn).
#[derive(Clone, Debug)]
pub struct Hit {
    /// The push, in newtons; how fast its water lands, in m/s; the height it fell, in metres; and the way out of its footprint's middle the body stands, x/z, a unit long (none at the middle).
    pub force: f64,
    pub speed: f64,
    pub drop: f64,
    pub out: Vec2,
}

/// Water falling and air going free hit the bodies under and beside them (#631, D12): one per piece of her, beside its currents (Currents), read under that piece's pose, its points that piece's ship space. Movement asks it of every body. A pour: water through a hole in a floor (Currents.Pours) lands on the deck below under the hole — its footprint carried along the world's down to the body's height. It lands at v = √(u0² + 2 g drop), the drop from the hole to the body's surface or the water over it, and pushes a body under it with F = ρ Q v × share, the share of the footprint the body's circle covers (taken as the square of its area). A grounded body pushed pour_topple or harder is knocked down; a swimmer under it is dunked as if it had dived from the hole and thrown outward from the footprint's middle (Movement). A blast: as a pocket's air goes free (SinkTimeline.EventKind.Vented) it bursts out of the opening it leaves by (AirVents, InnerWater's burst's too). For blast_time from then a swimmer within blast_reach of that opening, on its outer side, is pushed away from it and up at blast_speed × (1 − r / blast_reach), scaled by the pocket's air at its last state as a share of blast_full_air, at most 1. All of it is the timeline's and the point's: nothing here is match state, so a snapshot and the digest hold none of it (D5), and it replays and runs online alike (D4, D11).
pub struct Falls {
    rules: Arc<BrawlRules>,
    currents: Shared<Currents>,
    sea: Arc<SeaPhysics>,
    schedule: Arc<SinkSchedule>,
    structure: Arc<ShipStructure>,
    piece: i32,
    vents: Option<AirVents>,
    /// The pockets of this piece that go free, each once: the tick, the cell, and — found the first time a tick of its blast asks — the opening it goes out by (-1 for none) and how hard it blows, 0…1.
    blast_ticks: Vec<i32>,
    blast_cells: Vec<i32>,
    blast_ways: Vec<i32>,
    blast_scales: Vec<f64>,
    blast_found: Vec<u8>,
    blast_lasts: i32,
    /// The pose the world's down was last found under, and that down in its ship space.
    downed: Option<Arc<ShipPose>>,
    down: Vec3,
}

impl Falls {
    /// How near flat a hole's water must fall for a footprint to be carried: past this the world's down runs too far along her decks for a hole to be over anything.
    pub const STEEPEST: f64 = 0.2;

    /// How far over a point its cell is looked for (Currents.Lift).
    pub const LIFT: f64 = 0.05;

    /// The falls of the piece whose structure is given, its holes' water as the currents find it, its pockets' air as the schedule's timeline has it go free — that piece's events — out by the schedule's passages and failing walls, under the rules and a sea.
    pub fn new(
        rules: Arc<BrawlRules>,
        currents: Shared<Currents>,
        structure: Arc<ShipStructure>,
        schedule: Arc<SinkSchedule>,
        piece: i32,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        todo!()
    }

    /// The falls of a piece of a config's match, under a schedule, its holes' water as the currents find it: null without currents.
    pub fn of_piece(
        config: &Arc<MatchConfig>,
        schedule: &Arc<SinkSchedule>,
        piece: i32,
        currents: Option<&Currents>,
    ) -> Option<Falls> {
        todo!()
    }

    /// What the water pouring through the holes over it does to a body with its feet at a point, in a circle body_radius round, under a pose: the hardest-hitting pour whose footprint it stands under, or null for none.
    pub fn pour_on(&mut self, pose: &Arc<ShipPose>, feet: Vec3) -> Option<Hit> {
        todo!()
    }

    /// The push, in m/s, the air going free blows a swimmer at a point with at a tick under a pose: away from the opening it goes out by and up, the sum of every blast under way; none outside them.
    pub fn blast_on(&mut self, pose: &Arc<ShipPose>, tick: i32, point: Vec3) -> Vec3 {
        todo!()
    }

    /// How many times a pocket of the piece goes free, each a blast (BlastAt, WayOutOf).
    pub fn blasts(&self) -> i32 {
        todo!()
    }

    /// The tick a blast's pocket goes free at, and its cell.
    pub fn blast_at(&self, blast: i32) -> Vec2i {
        todo!()
    }

    /// The opening a blast's air goes out by (AirVents.WayOut), or null for none.
    pub fn way_out_of(&mut self, blast: i32) -> Option<ShipOpening> {
        todo!()
    }
}
