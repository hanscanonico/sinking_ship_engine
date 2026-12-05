//! Where a bot stands now (D10): its view shows it as it was reaction_ticks ago, so it reckons
//! on from there — by the velocity it was seen at, or, on its feet and free to walk, by the
//! walks it has sent since, which it knows: what it pressed and has yet to see itself do,
//! stepped at full pace or as its feet take them. Asked of the footing and the Surfaces of the
//! floors it stands on (StandOn); nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotReckoning.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_footing::BotFooting;
use crate::ai::bot_profile::BotProfile;
use crate::brawl_rules::BrawlRules;
use crate::input_frame::InputFrame;
use crate::shared::Shared;
use crate::snapshot_field::Snapshot;
use crate::surfaces;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Where a bot stands now (D10): its view shows it as it was reaction_ticks ago, so it reckons on from there — by the velocity it was seen at, or, on its feet and free to walk, by the walks it has sent since, which it knows: what it pressed and has yet to see itself do, stepped at full pace or as its feet take them. Asked of the footing and the Surfaces of the floors it stands on (StandOn); nothing here rolls the bot's stream.
pub struct BotReckoning {
    rules: Arc<BrawlRules>,
    reaction_ticks: i32,
    footing: Shared<BotFooting>,
    surfaces: Shared<Surfaces>,
    /// The walks it has sent and the ticks it sent them on, for as long as its view lags: what it pressed and has yet to see itself do. A tick of -1 is none.
    sent_moves: Vec<Vec2>,
    sent_ticks: Vec<i32>,
    /// The railings that hold it at a tick it steps (Walked), found into this list tick after tick: read before the next is asked.
    held: Vec<surfaces::Contact>,
}

impl BotReckoning {
    pub fn new(profile: Arc<BotProfile>, rules: Arc<BrawlRules>) -> Self {
        todo!()
    }

    /// It stands on floors a footing reads, and their surfaces, from now.
    pub fn stand_on(&mut self, footing: &BotFooting, surfaces: &Surfaces) {
        todo!()
    }

    /// Keeps the walk a frame sends, on its tick: one it has yet to see itself make.
    pub fn sent(&mut self, frame: InputFrame) {
        todo!()
    }

    /// Where the bot stands now, from where its view shows it: carried on by the velocity it was seen at. Its feet have risen or sunk with the walk, up a stair or onto the next deck.
    pub fn reckon(&self, me: &Snapshot) -> Vec3 {
        todo!()
    }

    /// Where the bot stands now — on its feet and free to walk — by the walks it has sent since its view's tick, each taken at full pace on the tick it was sent: it knows what it pressed, so a turn since is no surprise to it. Its body is held by every railing it meets on the way, as BySteps holds it (#589); position only. Otherwise, or where a wall stands across the walk, where it reckoned by its seen velocity.
    pub fn by_walks(&self, me: &Snapshot, seen_tick: i32, reckoned: Vec3) -> Vec3 {
        todo!()
    }

    /// As ByWalks, but stepped as its feet take the walks, tick by tick: from the velocity it was seen at, toward each walk by ground_accel, or slowing by ground_friction with none pressed — a turn or a stop since is no surprise to it, nor the ticks its feet take to make it — its body held by every railing it meets on the way as the sim holds one on its feet (Surfaces.RailContacts), walking there from where the tick before left it — on the side it came from, whatever floor it stepped from (#592): pushed back out, losing the speed into it, it slides along the railing, round its end only once its body is past it (#557). Otherwise, or where a wall stands across the walk, where it reckoned by its seen velocity.
    pub fn by_steps(&self, me: &Snapshot, seen_tick: i32, reckoned: Vec3) -> Vec3 {
        todo!()
    }
}
