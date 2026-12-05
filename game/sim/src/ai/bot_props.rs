//! A bot and her props (#273) as its delayed view shows them (D10) — every prop seen, walls or
//! not, as the cargo is: what it holds; the lifebuoy it goes for, once buoy_from of her decks
//! are under water and its hands are empty — the nearest it can walk to within buoy_range_m,
//! hung on its span, lying loose or afloat at hand — and the Grab press that takes it once a
//! press would (GrabReach), never a second before its view shows the first; whether, of a
//! profile that steals, it would charge a seat for the ring in its hands, once it would go for
//! one itself; and the rules as they stand for it with what it holds and its bonus (SeatRules)
//! — whether it may brace, how fast its cold drains in the sea, how high it climbs out of it,
//! the slope it holds on. Nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotProps.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot and her props (#273) as its delayed view shows them (D10) — every prop seen, walls or not, as the cargo is: what it holds; the lifebuoy it goes for, once buoy_from of her decks are under water and its hands are empty — the nearest it can walk to within buoy_range_m, hung on its span, lying loose or afloat at hand — and the Grab press that takes it once a press would (GrabReach), never a second before its view shows the first; whether, of a profile that steals, it would charge a seat for the ring in its hands, once it would go for one itself; and the rules as they stand for it with what it holds and its bonus (SeatRules) — whether it may brace, how fast its cold drains in the sea, how high it climbs out of it, the slope it holds on. Nothing here rolls the bot's stream.
#[derive(Clone, Debug)]
pub struct BotProps {
    seat: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    /// The match's bonus rules (MatchConfig.BonusRules), null for a match without bonuses.
    bonus_rules: Option<Arc<BonusRules>>,
    /// The props a hand may hold (GrabReach.HoldableOf): all a bot asks of, among the many.
    holdable: Vec<i32>,
    /// The lifebuoy it goes for, by its index in the layout's props, as the last think chose it; -1 for none.
    pub buoy: i32,
    /// The tick of its last Grab press, or -1.
    pressed_at: i32,
    /// Whether, at the last think, it would go for a ring: buoy_from of her decks under water and its hands empty.
    wanting: bool,
}

impl BotProps {
    /// The props of a seat's bot in a match on a layout under the rules, played with bonusRules (null for none).
    pub fn new(
        seat: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        layout: Arc<ShipLayout>,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        todo!()
    }

    /// The rules as they stand for it in a snapshot (SeatRules), by what it holds there and its bonus: as the sim has them for its seat as of its view.
    pub fn rules(&self, seen: &Snapshot) -> Arc<SeatRules> {
        todo!()
    }

    /// Whether, its profile stealing and wanting a ring as its last think found it, it would charge a victim — a seat in a snapshot — for the prop in its hands a charge knocks loose.
    pub fn steals_from(&self, seen: &Snapshot, victim: &Snapshot) -> bool {
        todo!()
    }

    /// Picks the lifebuoy to go for at a think, from a seat in a snapshot with under of her decks under water under a pose, among those found — a search of the graph from where it stands — reaches, but for any a body's height or more nearer the sea than its own feet: it never goes down a deck toward the water for one. Returns its score, buoy_weight by under, or 0 with none to go for.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        under: f64,
        pose: &Arc<ShipPose>,
    ) -> f64 {
        todo!()
    }

    /// Where a body stands to take the prop an entry — a prop of a snapshot — describes: where it lies, or for one hung on a span, a body's radius in from it on its deck.
    pub fn stand_by(&self, entry: &Snapshot) -> Vec3 {
        todo!()
    }

    /// Where it stands to take the lifebuoy it goes for (StandBy), then where that lies, as a snapshot has it; empty, the ring gone (Target).
    pub fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        todo!()
    }

    /// The prop a snapshot has as the lifebuoy it goes for, or none: gone from where it was, taken by another, or none chosen.
    pub fn target(&self, seen: &Snapshot) -> Option<Arc<Snapshot>> {
        todo!()
    }

    /// A Grab press on a tick when a press by the bot — a seat in a snapshot, carried to a point and looking a yaw — would take the lifebuoy it goes for, as the surfaces have her; else nothing. None while its view predates its last.
    pub fn grab(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        look: i32,
        surfaces: &Surfaces,
        tick: i32,
    ) -> i32 {
        todo!()
    }
}
