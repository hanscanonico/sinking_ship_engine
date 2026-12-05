//! Where a bot in the sea swims (SH5): for the nearest way out it can reach — round through
//! open water when the hull or a wall stands across the straight swim — or, where none is in
//! reach, for the nearest air pocket it has seen that is (BotPockets, SH29); and in a flooded
//! room with no way out in sight, out by the doorways and stairs the walk graph has from it to
//! dry ground: the sea takes the stair's foot first, never its head. With its head in a pocket
//! it climbs onto a dry face there if there is one, else waits, the cold coming slower (Q22),
//! until its meter is down to what the swim on costs — and its own lag — then goes (§5b.3); a
//! swim on longer than its meter it does not start. Every answer is asked of Surfaces, the pose
//! and the walk graph under the pose handed in; nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotSwim.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_pockets::BotPockets;
use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::surfaces;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Where a bot in the sea swims (SH5): for the nearest way out it can reach — round through open water when the hull or a wall stands across the straight swim — or, where none is in reach, for the nearest air pocket it has seen that is (BotPockets, SH29); and in a flooded room with no way out in sight, out by the doorways and stairs the walk graph has from it to dry ground: the sea takes the stair's foot first, never its head. With its head in a pocket it climbs onto a dry face there if there is one, else waits, the cold coming slower (Q22), until its meter is down to what the swim on costs — and its own lag — then goes (§5b.3); a swim on longer than its meter it does not start. Every answer is asked of Surfaces, the pose and the walk graph under the pose handed in; nothing here rolls the bot's stream.
pub struct BotSwim {
    /// The way out the last look found, and the point it swims through on the way — the open water round a wall, the next portal out of a flooded room, or a pocket; null and INF for none.
    pub way_out: Option<surfaces::Climb>,
    pub via: Vec3,
    /// Whether the last look found it in a pocket, waiting there.
    pub waiting: bool,
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    rules: Arc<BrawlRules>,
    eye_height: f64,
    pockets: BotPockets,
    /// The cold meter a wait in a pocket keeps in hand past the swim's own cost: what drains there between its looks and while its view of itself lags.
    lag: f64,
    /// The walk graph's portals to dry ground the last look found, for the swim's length; and the cell of the pocket it has set out from, or -1: once it goes, it goes.
    legs: Vec<walk_graph::Portal>,
    leaving: i32,
    /// For each point Round tries, the distance its last ask for a way out was made within: a second Round of the same look, further out, asks only past it.
    tried: Vec<f64>,
    /// The highest over the water the swimmer climbs onto, as the last look had its rules.
    climb_reach: f64,
}

impl BotSwim {
    /// Directions probed around the swimmer for open water.
    pub const PROBES: i32 = 8;

    /// How far apart the open-water points a swimmer tries for a way round are, in metres.
    pub const SWIM_LEG: f64 = 1.5;

    /// Well past what single-precision points can round a ring's leg by, in metres.
    pub const RING_SLACK: f64 = 0.001;

    pub fn new(
        walk_graph: Shared<WalkGraph>,
        rules: Arc<BrawlRules>,
        profile: Arc<BotProfile>,
    ) -> Self {
        todo!()
    }

    /// Where a swimmer swims next, as the last look found it: through Via first; INF when it found nowhere to make for, or waits.
    pub fn goal(&self) -> Vec3 {
        todo!()
    }

    /// Looks for the way out of the sea of a swimmer at a point with so many seconds of cold left — its meter's, and a spare meter's still unspent (BotBonuses.Spare) — by its own rules (SeatRules): the cold lasting the longer the slower it drains, and climbing out up to its climb reach. The nearest way out within the swim that leaves, straight across the water; failing that, the nearest by way of a point of open water a leg or a few off that nothing hides from it; failing that, the nearest pocket it knows within that swim; failing that, the nearest way out within a whole cold meter's swim, so it keeps swimming while there is one; and in a flooded room with none of those, the next portal of the walk graph's way to dry ground. With its head in a pocket it takes a dry face there at once, and anything else only once its cold is down to what that swim costs.
    pub fn find(&mut self, cold: f64, now_pos: Vec3, pose: &Arc<ShipPose>, mine: &Arc<SeatRules>) {
        todo!()
    }
}
