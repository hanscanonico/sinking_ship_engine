//! The way out of the path of a crate a bot sees sliding at it (SH10) — a solid prop: any other
//! cannot run into it (#273), and a harmless one only nudges it — for one bot's profile: square
//! to the path of the nearest one coming at it — ahead of it, no farther than it slides in the
//! bot's reaction and stopping time plus the edge margin, and passing within a body's radius
//! and the edge margin of the bot — toward the side of the path the bot stands on. Crates are
//! seen as old as the rest of the view and carried on by their speed as the bot carries itself
//! and, on a deck the pose tilts past a crate's grip, by the pull downhill: one seen still as
//! the deck swings is coming too. It knows nothing of edges: the brain keeps them after it.
//! Nothing here remembers a tick, and nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/CargoDodge.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_profile::BotProfile;
use crate::brawl_rules::BrawlRules;
use crate::ship_pose::ShipPose;
use crate::ship_prop::ShipProp;
use crate::snapshot_field::Snapshot;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The way out of the path of a crate a bot sees sliding at it (SH10) — a solid prop: any other cannot run into it (#273), and a harmless one only nudges it — for one bot's profile: square to the path of the nearest one coming at it — ahead of it, no farther than it slides in the bot's reaction and stopping time plus the edge margin, and passing within a body's radius and the edge margin of the bot — toward the side of the path the bot stands on. Crates are seen as old as the rest of the view and carried on by their speed as the bot carries itself and, on a deck the pose tilts past a crate's grip, by the pull downhill: one seen still as the deck swings is coming too. It knows nothing of edges: the brain keeps them after it. Nothing here remembers a tick, and nothing here rolls the bot's stream.
#[derive(Clone, Debug)]
pub struct CargoDodge {
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    /// The layout's cargo: each crate's grip, against the deck's slope; and the crates worth stepping out of the way of, by index.
    cargo: Vec<ShipProp>,
    dodged: Vec<i32>,
}

impl CargoDodge {
    pub fn new(profile: Arc<BotProfile>, rules: Arc<BrawlRules>, cargo: Vec<ShipProp>) -> Self {
        todo!()
    }

    /// The unit walk out of the path of the nearest crate in a snapshot coming at a bot reckoned at a point, under a pose; zero for none, and always for a tier that does not dodge cargo.
    pub fn way_out(&self, seen: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) -> Vec2 {
        todo!()
    }
}
