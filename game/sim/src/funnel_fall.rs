//! One funnel's fall as a match plays it (§5b.1, SH31): the physics lets it go (SinkTimeline's
//! FunnelFalling) and the schedule places it on the match's ticks — its creak from when it is
//! warned, its fall from when its stays let it go, until it lands a fall's time later along
//! Along, the world's down as it stood in her deck's plane. It lands across a strip: from its
//! foot along that way as long as it stands tall, as wide as it is. What the strip lands on — a
//! roof too light to take it, the railings it crosses — is Surfaces' to say (LandsOn, Crosses,
//! D13); a body in it on its landing tick is knocked down, a rule (Hazards, D12). Match data
//! like the timeline it is read from, never in a snapshot (D5). Ship-local metres (D6).
//!
//! Ported from the C# `FunnelFall.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ship_layout::ShipLayout;
use crate::sinking::ship_fitting::ShipFitting;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// One funnel's fall as a match plays it (§5b.1, SH31): the physics lets it go (SinkTimeline's FunnelFalling) and the schedule places it on the match's ticks — its creak from when it is warned, its fall from when its stays let it go, until it lands a fall's time later along Along, the world's down as it stood in her deck's plane. It lands across a strip: from its foot along that way as long as it stands tall, as wide as it is. What the strip lands on — a roof too light to take it, the railings it crosses — is Surfaces' to say (LandsOn, Crosses, D13); a body in it on its landing tick is knocked down, a rule (Hazards, D12). Match data like the timeline it is read from, never in a snapshot (D5). Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct FunnelFall {
    pub fitting: ShipFitting,
    /// The way it falls, in her deck's plane, x then z: a unit.
    pub along: Vec2,
    /// The ticks its creak begins, its fall begins and it lands.
    pub warned_at: i32,
    pub falls_at: i32,
    pub lands_at: i32,
}

impl FunnelFall {
    /// How far apart, in metres, the strip is sampled along it as Surfaces is asked what lies under it: under the narrowest railing's reach.
    pub const SAMPLE: f64 = 0.1;

    pub fn new(
        funnel: &ShipFitting,
        toward: Vec2,
        warned_tick: i32,
        falls_tick: i32,
        lands_tick: i32,
    ) -> Self {
        todo!()
    }

    /// How far it has fallen at a tick — fractional, as a view reads between ticks — 0 standing, 1 landed.
    pub fn fallen(&self, tick: f64) -> f64 {
        todo!()
    }

    /// Whether a body of a radius, its feet at a point, stands in the strip it lands across: its circle over the strip, its feet within the funnel's reach under its foot — from the deck it stands on down to as far below as it stands tall.
    pub fn covers(&self, feet: Vec3, radius: f64) -> bool {
        todo!()
    }

    /// The platforms of a layout it crushes as it lands, each once: those of the fitting's crushes that are, as the surfaces answer, the highest surface under its strip somewhere along it, from as high as its top stands.
    pub fn lands_on(&self, layout: &Arc<ShipLayout>, surfaces: &mut Surfaces) -> Vec<String> {
        todo!()
    }

    /// The railings it breaks as it lands, in ascending order: each whose span, standing so high on its deck within the funnel's reach under its foot, the strip crosses coming from its foot, as the surfaces meet a falling body's circle.
    pub fn crosses(&self, surfaces: &mut Surfaces, railing_height: f64) -> Vec<i32> {
        todo!()
    }
}
