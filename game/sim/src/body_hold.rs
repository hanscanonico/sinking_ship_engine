//! What holds a body back in the deck plane (Surfaces.ObstacleContacts, D6), asked the one way
//! by all that move one: Movement, as a body walks, slides or is knocked on; and Hazards, as a
//! crate runs into one or leans on it — her walls hold a body a crate pushes as they hold one
//! that walks, so a crate never puts a body into a wall, to come out of its far side.
//!
//! Ported from the C# `BodyHold.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::player_state::PlayerState;
use crate::prop_state::PropState;
use crate::surfaces;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What holds a body back in the deck plane (Surfaces.ObstacleContacts, D6), asked the one way by all that move one: Movement, as a body walks, slides or is knocked on; and Hazards, as a crate runs into one or leans on it — her walls hold a body a crate pushes as they hold one that walks, so a crate never puts a body into a wall, to come out of its far side.
pub struct BodyHold;

impl BodyHold {
    /// What holds back a player of the rules with its feet at a point, as the surfaces have her: on its feet it ducks under whatever it has a floor to crawl under, and off them it is held by what its height where it is meets; in the air it steps onto nothing (Movement.AirStep), and a swimmer steps swimStep.
    pub fn contacts(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        player: &PlayerState,
        feet: Vec3,
        swim_step: f64,
    ) -> Vec<surfaces::Contact> {
        todo!()
    }

    /// A player, on its feet or in the air, just pushed by a crate — the two touching at reach between their middles — is put back out of whatever of the surfaces holds it there but a crate (those part from it in their own turn): a wall, a blocker, a deck edge, a shut door. What the wall gives back the crate takes: it is moved out of the body, and keeps no more speed toward the body than the body keeps going on from it once the wall has taken what goes into it — against a body a wall holds, the crate stops as against the wall, and as against a wall it is given no speed: a body the wall leaves going at the crate meets it in its own move, as any body does (Movement). A body no wall holds is left as it is.
    pub fn walled(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        player: &mut PlayerState,
        crate_: &mut PropState,
        reach: f64,
    ) {
        todo!()
    }
}
