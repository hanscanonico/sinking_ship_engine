//! A bot and the bonuses aboard (#307) as its delayed view shows them (D10) — every one, walls
//! or not, as the props are: the feed has told every player each one's kind and room. The bonus
//! it goes for, chosen at a think: of a kind worth something to it — each it takes adds to
//! those it has, one more of a kind it has worth as much less as it gives less
//! (BonusKind.NextShare) — a walk of its range or less away — bonus_range_m, grown on a hull
//! longer than the steamer's (BotProfile.BonusRange) — while the floor it lies on and the
//! lowest point of its way there stand bonus_margin_m or more above the water as its view has
//! the water now — never as the timeline has it next; the best for its worth, less the farther
//! it lies. Unlike a lifebuoy, it goes down toward the water for one by design. Then the Grab
//! press that takes it once a press would (GrabReach), never a second before its view shows the
//! first. And the spare cold meters its own bonuses give it, unspent (Double life): more time
//! in the sea, which its swim counts on. Nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotBonuses.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::grab_reach::GrabReach;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot and the bonuses aboard (#307) as its delayed view shows them (D10) — every one, walls or not, as the props are: the feed has told every player each one's kind and room. The bonus it goes for, chosen at a think: of a kind worth something to it — each it takes adds to those it has, one more of a kind it has worth as much less as it gives less (BonusKind.NextShare) — a walk of its range or less away — bonus_range_m, grown on a hull longer than the steamer's (BotProfile.BonusRange) — while the floor it lies on and the lowest point of its way there stand bonus_margin_m or more above the water as its view has the water now — never as the timeline has it next; the best for its worth, less the farther it lies. Unlike a lifebuoy, it goes down toward the water for one by design. Then the Grab press that takes it once a press would (GrabReach), never a second before its view shows the first. And the spare cold meters its own bonuses give it, unspent (Double life): more time in the sea, which its swim counts on. Nothing here rolls the bot's stream.
#[derive(Clone, Debug)]
pub struct BotBonuses {
    /// The bonus spot of the bonus it goes for, by its index in the layout's, as the last think chose it; -1 for none.
    pub spot: i32,
    seat: i32,
    profile: Arc<BotProfile>,
    /// How far a walk it goes for a bonus on her hull (BotProfile.BonusRange).
    range: f64,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    /// What a Grab press reaches, in a match played with bonuses; null in one without.
    reach: Option<GrabReach>,
    /// The kinds of the match's bonuses (BonusRules.Kinds): none in a match without bonuses.
    kinds: Vec<Arc<BonusKind>>,
    /// The props a hand may hold (GrabReach.HoldableOf).
    holdable: Vec<i32>,
    /// The tick of its last Grab press, or -1.
    pressed_at: i32,
}

impl BotBonuses {
    /// The bonuses of a seat's bot in a match on a layout under the rules, played with bonusRules (null for none).
    pub fn new(
        seat: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        layout: Arc<ShipLayout>,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        todo!()
    }

    /// Picks the bonus to go for at a think, from a seat in a snapshot, among those found — a search of the graph from where it stands — reaches under a pose: of a kind worth something to it (Worth), less for each of the kind it has (BonusKind.NextShare), a walk of its range or less away, its floor and its way there its margin above the water (Clear) — the best by its worth, less by up to bonus_walk_share of that the farther away it lies. Returns its score, that by bonus_weight, or 0 with none to go for: none, too, off her decks, where a body takes nothing (GrabReach) and her spots are no points of the frame it finds its way in.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        pose: &Arc<ShipPose>,
    ) -> f64 {
        todo!()
    }

    /// What a bonus of a kind — by its index among the match's bonus kinds, -1 for none — is worth to the bot: its tier's worth for the kind (BotProfile.WorthOf), nothing for one it leaves out.
    pub fn worth(&self, kind: i32) -> f64 {
        todo!()
    }

    /// The bonus a snapshot has aboard at the spot it goes for, or none: taken, lost, or none chosen.
    pub fn target(&self, seen: &Snapshot) -> Option<Arc<Snapshot>> {
        todo!()
    }

    /// Where it stands to take the bonus it goes for and where that lies, as a snapshot has it — the one spot: it walks onto it — or empty, the bonus gone.
    pub fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        todo!()
    }

    /// A Grab press on a tick when a press by the bot — a seat in a snapshot, carried to a point and looking a yaw — would take the bonus it goes for, as the surfaces have her; else nothing. None while its view predates its last. A press that reaches no bonus lets go of what the hands hold: holding a prop, it presses only once a press would take the bonus from where its view shows it, too.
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

    /// The seconds of cold the spare meters a seat's bonuses give it add while unspent (Double life): a whole cold meter more each, as the sim counts them (MatchVerdict.ColdLeft); none without one.
    pub fn spare(&self, me: &Snapshot) -> f64 {
        todo!()
    }

    /// How high above the water there is in her now under a pose the floor under a body at a point in the layout's room of an index — None on an open deck — stands (ShipPose.AboveWaterHeld): a room's by its lowest corner, where the water comes in first, an open deck's where the body stands. A dry room on dry cells stands clear of any water, however far below the sea outside her it lies (#340); a room with water in it, or in a cell under it, as far as its floor is over that. A room's corners are where a body's middle can come to, a body's radius in from the middle of its walls its area runs out to: at her shell that middle lies past her cells, where the sea outside her would read as water in the room (#491).
    pub fn floor_held(&self, room_index: i32, at: Vec3, pose: &Arc<ShipPose>) -> f64 {
        todo!()
    }
}
