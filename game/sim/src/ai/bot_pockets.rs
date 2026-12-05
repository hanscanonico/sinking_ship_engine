//! The air pockets a bot in the water knows of (§5b.3, Q22, D10): the cells it has seen holding
//! trapped air over water — from its eye, nothing between — each with the spot where a swimmer
//! floats in it, its head in the air; kept until it sees one gone. Seen, never foreseen: only
//! the pose its view hands it. Nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotPockets.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The air pockets a bot in the water knows of (§5b.3, Q22, D10): the cells it has seen holding trapped air over water — from its eye, nothing between — each with the spot where a swimmer floats in it, its head in the air; kept until it sees one gone. Seen, never foreseen: only the pose its view hands it. Nothing here rolls the bot's stream.
pub struct BotPockets {
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
    eye: f64,
    /// The pockets it knows, in the order it first saw them: their cells, and where in each a swimmer's feet float.
    cells: Vec<i32>,
    spots: Vec<Vec3>,
}

impl BotPockets {
    pub fn new(surfaces: Shared<Surfaces>, rules: Arc<BrawlRules>, eye_height: f64) -> Self {
        todo!()
    }

    /// Looks round from a swimmer's feet under a pose: each pocket in sight it now knows, where it floats in it as near it as the cell allows; each it knew that it sees gone, it forgets.
    pub fn look(&mut self, feet: Vec3, pose: &Arc<ShipPose>) {
        todo!()
    }

    /// The nearest spot of a pocket it knows that a swim of a reach from a point reaches — none it floats in already — or INF.
    pub fn nearest(&self, feet: Vec3, reach: f64, pose: &Arc<ShipPose>) -> Vec3 {
        todo!()
    }
}
