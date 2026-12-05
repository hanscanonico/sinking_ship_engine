//! The room a swimmer has under what is over its head (Surfaces.Ceiling, D6), asked the one way
//! by all of Movement that floats one: where it rests, and what stops it rising.
//!
//! Ported from the C# `BodyHeadroom.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The room a swimmer has under what is over its head (Surfaces.Ceiling, D6), asked the one way by all of Movement that floats one: where it rests, and what stops it rising.
pub struct BodyHeadroom;

impl BodyHeadroom {
    /// How far apart a swimmer looks for a ceiling along the way it swims, out to where its circle reaches next (Swimming): half the thinnest lintel, so none slips between.
    pub const DUCK_LOOK: f64 = 0.1;

    /// The highest a swimmer of the rules with its feet at from — where they are in x/z, at the height they came from — may be, as the surfaces have her: its height under the lowest deck over its head (Surfaces.Ceiling) — and, swimming a heading, under the lowest along the way to where its circle reaches next, so it ducks under a lintel or a deck's edge it swims into: through a flooded doorway into the next cell, to surface there. Not under one it floats over — stand_depth under its water at sea — nor one too low for a body over bottom. Under a deck the sea is filling, it stays under that deck as the water closes over its head; a head pressed into the deck — by as little as its feet's height rounds up, ClearanceSlack under it — would be pushed out sideways by it, through a wall or the hull. Its bottom is under it: come from deeper water over the edge of a flooded deck, more than a step under that deck's top, it is on that deck (Movement.ComeToRest lifts it there) and looks for what is over its head from there — that deck is its floor, never a ceiling to be put under.
    pub fn swimming(
        surfaces: &mut Surfaces,
        rules: &Arc<BrawlRules>,
        from: Vec3,
        heading: Vec2,
        sea: f64,
        bottom: f64,
        height: f64,
    ) -> f64 {
        todo!()
    }
}
