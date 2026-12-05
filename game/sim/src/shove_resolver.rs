//! Who a shove hits (D13). It reads bodies as data — never the live seats — so a caller may
//! hand it positions from any moment (SH13 rewinds them for lag compensation) without the rule
//! changing. Whether a blocker stands between two bodies it asks the ship's Surfaces.
//!
//! Ported from the C# `ShoveResolver.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A body a shove could land on, as of the moment being resolved.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub seat: i32,
    pub pos: Vec3,
    pub radius: f64,
    pub height: f64,
}

impl Candidate {
    pub fn new(body_seat: i32, body_pos: Vec3, body_radius: f64, body_height: f64) -> Self {
        todo!()
    }
}

/// A shove in its active window: who throws it, from where, and which way.
#[derive(Clone, Debug)]
pub struct Attempt {
    pub seat: i32,
    pub origin: Vec3,
    pub radius: f64,
    /// Unit vector in the ship plane (x, z).
    pub direction: Vec2,
}

impl Attempt {
    pub fn new(
        shover_seat: i32,
        shover_pos: Vec3,
        shover_radius: f64,
        shove_direction: Vec2,
    ) -> Self {
        todo!()
    }
}

/// C# `ShoveResolver.Hit`.
#[derive(Clone, Debug)]
pub struct Hit {
    pub shover: i32,
    pub target: i32,
    /// The shove's direction, which is where the target is sent.
    pub direction: Vec2,
}

impl Hit {
    pub fn new(shover_seat: i32, target_seat: i32, shove_direction: Vec2) -> Self {
        todo!()
    }
}

/// Who a shove hits (D13). It reads bodies as data — never the live seats — so a caller may hand it positions from any moment (SH13 rewinds them for lag compensation) without the rule changing. Whether a blocker stands between two bodies it asks the ship's Surfaces.
pub struct ShoveResolver;

impl ShoveResolver {
    /// Every hit of every attempt, all against the same candidates: simultaneous shoves all land. Ordered by attempt, then by candidate. The surfaces are the ship's, and step the rules' step_height.
    pub fn resolve(
        attempts: &[Attempt],
        candidates: &[Candidate],
        reach: f64,
        cone_deg: f64,
        surfaces: &Surfaces,
        step: f64,
    ) -> Vec<Hit> {
        todo!()
    }

    /// True when a target is within reach beyond both bodies' edges, inside the half-angle coneDeg of a direction, level enough with the shover to touch, and no blocker stands between them.
    pub fn lands(
        origin: Vec3,
        radius: f64,
        direction: Vec2,
        target: &Candidate,
        reach: f64,
        cone_deg: f64,
        surfaces: &mut Surfaces,
        step: f64,
    ) -> bool {
        todo!()
    }

    /// The facing a shove starting now should take: toward the nearest candidate a shove could reach inside the half-angle coneDeg of a facing, or the facing unchanged when there is none. Ties go to the lower seat.
    pub fn autoaim(
        shover: &Candidate,
        facing: f64,
        candidates: &[Candidate],
        reach: f64,
        cone_deg: f64,
        surfaces: &Surfaces,
        step: f64,
    ) -> f64 {
        todo!()
    }

    /// Whether a shove a seat threw now, in a snapshot, would land on anyone: bent and resolved as the sim does both, against the bodies the snapshot holds. The one answer the first-person crosshair asks (D13).
    pub fn would_hit(
        snapshot: &Snapshot,
        seat: i32,
        rules: &Arc<BrawlRules>,
        surfaces: &Surfaces,
    ) -> bool {
        todo!()
    }
}
