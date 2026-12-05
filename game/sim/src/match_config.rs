//! The typed statement of one match (D13) — the only way a match starts: its seed, its seat
//! count, the rules, ship and sinking scenario it plays, who fills the seats, and a hash of
//! that data so a replay refuses to run against changed numbers. Every path that starts from a
//! player's choices builds one through MatchChoices.config; the fixed-config tools, the
//! benches, online rooms and the tests build theirs from the rules alone (FromRules). The Godot
//! game's data is its project's, read wherever a class asks for it; the sim keeps no static
//! state, so a match's config is where the Data folder it plays from is kept (DataRoot), and
//! what every part of the match reads from it once — the sea's physics (Sea), the spatial
//! index's cells (Grid), her props' kinds (Kinds) — is handed down from here.
//!
//! Ported from the C# `MatchConfig.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::byte_cursor::Variant;
use crate::fleet::Fleet;
use crate::index_rules::IndexRules;
use crate::match_rules;
use crate::match_rules::MatchRules;
use crate::prop_kinds::PropKinds;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use crate::sink_schedule;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::must_sink;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_timeline::SinkTimeline;
use std::sync::Arc;
use std::sync::{Mutex, OnceLock};

/// Its DataHash worked out ahead (KeepDataHash), with the fields it is a function of.
#[derive(Clone, Debug)]
struct Hashed {
    pub fields: DataFields,
    pub hash: String,
}
/// What DataHash is a function of (DataFields): the rules, ship, scenario and bonus rules as
/// the instances themselves, the countdown and the goal. C#'s `object?[]` of six.
#[derive(Clone, Debug)]
pub struct DataFields {
    pub rules: Arc<BrawlRules>,
    pub ship: Arc<ShipLayout>,
    pub scenario: Arc<SinkScenario>,
    pub countdown_ticks: i32,
    pub bonus_rules: Option<Arc<BonusRules>>,
    pub goal: match_rules::MatchGoal,
}

/// A value's saved numbers, as text (MatchConfig.Describe): what DataHash hashes and what
/// tells two scenarios of the same numbers as one. C# walks a class's public fields by
/// reflection; here each data class implements it by hand: `{Name=value,...}` over its
/// public fields in ordinal order of their C# (PascalCase) names, those marked Unsaved left
/// out (unsaved_attribute.rs), a list `[a,b]`, `null` for none, a double its bits as 16 hex
/// digits, an int or long or enum its decimal number, a bool `true`/`false`, a string in
/// double quotes. The text must be C#'s to the byte only where a golden holds a hash of it;
/// none does, so it need only be the same on every machine.
pub trait Describe {
    /// Appends the value's text.
    fn describe_into(&self, text: &mut String);
}

impl Hashed {
    pub fn new(fields: DataFields, hash: &str) -> Self {
        Hashed {
            fields,
            hash: hash.to_string(),
        }
    }
}

/// The typed statement of one match (D13) — the only way a match starts: its seed, its seat count, the rules, ship and sinking scenario it plays, who fills the seats, and a hash of that data so a replay refuses to run against changed numbers.
///
/// Owned and changed while a match is set up (its fields, ShareSinking, ReceiveSinking),
/// then shared as `Arc<MatchConfig>` by the sim, its runner and the bots' threads: what it
/// works out on first asking is behind a `OnceLock` (or a `Mutex` for the kept hash), so every
/// getter takes `&self` and the config stays `Send + Sync` (docs/sim-architecture.md).
pub struct MatchConfig {
    pub match_seed: i64,
    pub seats: i32,
    pub rules: Arc<BrawlRules>,
    pub ship: Arc<ShipLayout>,
    pub scenario: Arc<SinkScenario>,
    pub countdown_ticks: i32,
    /// Seats 0…humans-1 are played locally; the rest are bots of bot_tier. An online client's counts every seat: the server plays the bots (RoomClient).
    pub humans: i32,
    /// A BotProfile under Data/bots/, by file name.
    pub bot_tier: String,
    /// What the seats play for (MatchRules.MatchGoal): the battle royale unless the data says.
    pub goal: match_rules::MatchGoal,
    /// How bonuses come aboard (#307): the match data's bonus rules, or `None` for a match without bonuses.
    pub bonus_rules: Option<Arc<BonusRules>>,
    /// The Data folder the match reads its sea, its grid and its pacing from.
    pub data_root: String,
    /// Its sinking, baked once from the ship, the scenario and the seed (Schedule()): match data every MatchSim of this match shares, so a sim resumed from a snapshot never bakes it again (D5).
    schedule: OnceLock<Arc<SinkSchedule>>,
    /// Her shapes as every reader of the match builds them (Shapes()).
    shapes: OnceLock<Arc<ShapeStock>>,
    /// The must-sink rule's bakes under way (Choosing), the very one another config took when it shares this one's sinking (ShareSinking, SameSinking: `Shared::ptr_eq`).
    choosing: OnceLock<Shared<must_sink::Choosing>>,
    /// Its sinking received from the host (ReceiveSinking).
    received: Option<Arc<must_sink::Choice>>,
    sea: OnceLock<Arc<SeaPhysics>>,
    grid: OnceLock<Arc<IndexRules>>,
    kinds: OnceLock<Arc<PropKinds>>,
    /// Its DataHash worked out ahead (KeepDataHash), or `None`.
    hashed: Mutex<Option<Hashed>>,
}

impl MatchConfig {
    /// C# defaults: countdown = 0.
    pub fn new(
        data_root: &str,
        seed_value: i64,
        seat_count: i32,
        brawl_rules: Arc<BrawlRules>,
        layout: Arc<ShipLayout>,
        sinking: Arc<SinkScenario>,
        countdown: i32,
    ) -> Self {
        todo!()
    }

    /// A match from data alone, for a tool or a test. seatCount overrides the data's seat count when positive; shipName names the ship of the fleet it is played on, struck in her open-sea scenario, when it is not the data's — blank for the data's own. The fleet is the rules' Data folder's when none is given (a test's has its test-only ships).
    /// C# defaults: seatCount = 0, shipName = "", fleet = null.
    pub fn from_rules(
        match_rules: &Arc<MatchRules>,
        seed_value: i64,
        seat_count: i32,
        ship_name: &str,
        fleet: Option<&Fleet>,
    ) -> MatchConfig {
        todo!()
    }

    /// A scenario played on a clock — that many times quicker than her paced clock (Q20), its limits too: the same sinking, baked the same, sooner in match time. A copy, so the loaded data is left as it is and a fast match never shares a normal one's sinking (ShareSinking); the scenario itself when it already plays on that clock.
    pub fn quickened(
        scenario: Option<&Arc<SinkScenario>>,
        clock: f64,
    ) -> Option<Arc<SinkScenario>> {
        todo!()
    }

    /// The sea's physics of its Data folder, read on first asking.
    pub fn sea(&self) -> Arc<SeaPhysics> {
        todo!()
    }

    /// The spatial index's cells of its Data folder, read on first asking.
    pub fn grid(&self) -> Arc<IndexRules> {
        todo!()
    }

    /// Where the kinds of her props are read: her props' own, as she was loaded, or the Data folder's for a ship made by hand with none.
    pub fn kinds(&self) -> Arc<PropKinds> {
        todo!()
    }

    /// The match's sinking (SinkSchedule.ForMatch), built on first asking.
    pub fn schedule(&self) -> Arc<SinkSchedule> {
        todo!()
    }

    /// The shapes of her every reader of the match builds alike (ShapeStock), kept once.
    pub fn shapes(&self) -> Arc<ShapeStock> {
        todo!()
    }

    /// The match's sinking built as a kind, a SinkSchedule of a tool's own (SinkSchedule.ForMatch), before anything has asked for it; `None`, and the one built left as it is, once something has.
    pub fn schedule_as(&self, kind: sink_schedule::Maker) -> Option<Arc<SinkSchedule>> {
        todo!()
    }

    /// How its hit was chosen and baked: received from the host, or the must-sink rule run to its end — straight through, or on from where BakeSome left it; `None` for a match the physics does not sink.
    pub fn sinking(&self) -> Option<Arc<must_sink::Choice>> {
        todo!()
    }

    /// Runs the must-sink rule's bakes on by up to so many steps, one after another, so a scene can spread them across frames; whether they are over — at once for a match with nothing to bake.
    pub fn bake_some(&self, steps: i64) -> bool {
        todo!()
    }

    /// The must-sink rule her sinking is chosen by, begun at the first ask, for a host to run its bakes where it will (MustSink.Choosing.Next); `None` for a match with nothing to bake: her sinking received, no structure, or a scenario that is not physical.
    pub fn choosing(&self) -> Option<Shared<must_sink::Choosing>> {
        todo!()
    }

    /// The steps its bakes have taken so far, for a scene's progress.
    pub fn bake_steps(&self) -> i64 {
        todo!()
    }

    /// Takes another's sinking, baked or under way, when it is this match's too — the same ship, scenario and seed make the same sinking (D7) — and none is under way here; whether it took it.
    pub fn share_sinking(&mut self, other: Option<&MatchConfig>) -> bool {
        todo!()
    }

    /// Whether another bakes the very sinking this does, under way or made: one took it from the other (ShareSinking), or it is this one; never before its bakes begin.
    pub fn same_sinking(&self, other: Option<&MatchConfig>) -> bool {
        todo!()
    }

    /// Plays a timeline, the host's, with the hit it was baked from drawn again here (MustSink.Replay) — never baked here (D11); false, and nothing taken, when this end cannot draw that hit.
    pub fn receive_sinking(&mut self, timeline: &Arc<SinkTimeline>) -> bool {
        todo!()
    }

    /// Every reason this match cannot start; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }

    /// A hash of every number the match loaded: the rules, ship and scenario, the countdown, the kinds of her props (#273), the bonus rules and their kinds (#307), and the goal — but for the battle royale's, which the hash has always left out. The sim's own hash, not the Godot game's.
    pub fn data_hash(&self) -> String {
        todo!()
    }

    /// Works out DataHash ahead and keeps it, with the fields it is a function of (DataFields), for the runner the match is made with later (KeptDataHash). Kept already for the data it holds, it is kept as it is.
    pub fn keep_data_hash(&self) {
        todo!()
    }

    /// DataHash: the one kept ahead (KeepDataHash) while this config holds the very data it was worked out from (Holds), else worked out now.
    pub fn kept_data_hash(&self) -> String {
        todo!()
    }

    /// What DataHash is a function of, kept as they are now (Holds).
    pub fn data_fields(&self) -> DataFields {
        DataFields {
            rules: Arc::clone(&self.rules),
            ship: Arc::clone(&self.ship),
            scenario: Arc::clone(&self.scenario),
            countdown_ticks: self.countdown_ticks,
            bonus_rules: self.bonus_rules.clone(),
            goal: self.goal,
        }
    }

    /// Whether this config holds the very data some fields (DataFields) kept, told without walking her ship: the same rules, ship and bonus rules — the instances (`Arc::ptr_eq`) —, the same countdown and goal, and a scenario that is the same or describes the same.
    pub fn holds(&self, fields: &DataFields) -> bool {
        todo!()
    }

    /// A value's saved numbers, as text (Describe): what DataHash hashes and what tells two scenarios of the same numbers as one.
    pub fn describe(value: &dyn Describe) -> String {
        let mut text = String::new();
        value.describe_into(&mut text);
        text
    }
}
