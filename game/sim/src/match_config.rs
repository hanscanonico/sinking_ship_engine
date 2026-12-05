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
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use crate::sink_schedule;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::must_sink;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_timeline::SinkTimeline;
use std::sync::Arc;

/// A DataHash and the fields it was worked out from (DataFields).
#[derive(Clone, Debug)]
struct Hashed {
    pub fields: Vec<Option<Variant>>,
    pub hash: String,
}

impl Hashed {
    pub fn new(fields: &[Option<Variant>], hash: &str) -> Self {
        todo!()
    }
}

/// The typed statement of one match (D13) — the only way a match starts: its seed, its seat count, the rules, ship and sinking scenario it plays, who fills the seats, and a hash of that data so a replay refuses to run against changed numbers. Every path that starts from a player's choices builds one through MatchChoices.config; the fixed-config tools, the benches, online rooms and the tests build theirs from the rules alone (FromRules). The Godot game's data is its project's, read wherever a class asks for it; the sim keeps no static state, so a match's config is where the Data folder it plays from is kept (DataRoot), and what every part of the match reads from it once — the sea's physics (Sea), the spatial index's cells (Grid), her props' kinds (Kinds) — is handed down from here.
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
    /// How bonuses come aboard (#307): the match data's bonus rules, or null for a match without bonuses.
    pub bonus_rules: Option<Arc<BonusRules>>,
    /// The Data folder the match reads its sea, its grid and its pacing from.
    pub data_root: String,
    /// Its sinking, baked once from the ship, the scenario and the seed (Schedule()): match data every MatchSim of this match shares, so a sim resumed from a snapshot never bakes it again (D5). The must-sink rule's bake may run a slice at a time first (BakeSome, R20), or come baked from the host (ReceiveSinking, D11).
    schedule: Option<Arc<SinkSchedule>>,
    /// Her shapes as every reader of the match builds them (Shapes()).
    shapes: Option<Arc<ShapeStock>>,
    choosing: Option<must_sink::Choosing>,
    received: Option<Arc<must_sink::Choice>>,
    sea: Option<Arc<SeaPhysics>>,
    grid: Option<Arc<IndexRules>>,
    kinds: Option<Arc<PropKinds>>,
    /// Its DataHash worked out ahead (KeepDataHash), or null.
    hashed: Option<Hashed>,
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

    /// The sea's physics, the Data folder's, read once.
    pub fn sea(&mut self) -> Arc<SeaPhysics> {
        todo!()
    }

    /// The spatial index's cells, the Data folder's, read once.
    pub fn grid(&mut self) -> Arc<IndexRules> {
        todo!()
    }

    /// Where the kinds of her props are read: her props' own, as she was loaded, or the Data folder's for a ship made by hand with none.
    pub fn kinds(&mut self) -> Arc<PropKinds> {
        todo!()
    }

    /// The match's sinking (SinkSchedule.ForMatch), built on first asking.
    pub fn schedule(&mut self) -> Arc<SinkSchedule> {
        todo!()
    }

    /// The shapes of her every reader of the match builds alike (ShapeStock), kept once.
    pub fn shapes(&mut self) -> Arc<ShapeStock> {
        todo!()
    }

    /// The match's sinking built as a kind, a SinkSchedule of a tool's own (SinkSchedule.ForMatch), before anything has asked for it; null, and the one built left as it is, once something has.
    pub fn schedule_as(&mut self, kind: sink_schedule::Maker) -> Option<Arc<SinkSchedule>> {
        todo!()
    }

    /// How its hit was chosen and baked: received from the host, or the must-sink rule run to its end — straight through, or on from where BakeSome left it; null for a match the physics does not sink.
    pub fn sinking(&mut self) -> Option<Arc<must_sink::Choice>> {
        todo!()
    }

    /// Runs the must-sink rule's bakes on by up to so many steps, one after another, so a scene can spread them across frames; whether they are over — at once for a match with nothing to bake.
    pub fn bake_some(&mut self, steps: i64) -> bool {
        todo!()
    }

    /// The must-sink rule her sinking is chosen by, begun at the first ask, for a host to run its bakes where it will (MustSink.Choosing.Next); null for a match with nothing to bake: her sinking received, no structure, or a scenario that is not physical.
    pub fn choosing(&mut self) -> Option<must_sink::Choosing> {
        todo!()
    }

    /// The steps its bakes have taken so far, for a scene's progress.
    pub fn bake_steps(&self) -> i64 {
        todo!()
    }

    /// Takes another's sinking, baked or under way, when it is this match's too — the same ship, scenario and seed make the same sinking (D7) — and none is under way here; whether it took it. A scenario is the same when its numbers are: one made again of the same choices — quickened, or struck by a --hit — is a copy, and still hers.
    pub fn share_sinking(&mut self, other: Option<&Arc<MatchConfig>>) -> bool {
        todo!()
    }

    /// Whether another bakes the very sinking this does, under way or made: one took it from the other (ShareSinking), or it is this one; never before its bakes begin.
    pub fn same_sinking(&self, other: Option<&Arc<MatchConfig>>) -> bool {
        todo!()
    }

    /// Plays a timeline, the host's, with the hit it was baked from drawn again here (MustSink.Replay) — never baked here (D11); false, and nothing taken, when this end cannot draw that hit.
    pub fn receive_sinking(&mut self, timeline: &Arc<SinkTimeline>) -> bool {
        todo!()
    }

    /// Every reason this match cannot start; empty when it can.
    pub fn problems(&mut self) -> Vec<String> {
        todo!()
    }

    /// A hash of every number the match loaded: the rules, ship and scenario, the countdown, the kinds of her props (#273), the bonus rules and their kinds (#307), and the goal — but for the battle royale's, which the hash has always left out, so its logs and wire stay as they were; and a match without bonuses hashes as before they came. The sim's own hash, not the Godot game's: no log or replay crosses between the two.
    pub fn data_hash(&mut self) -> String {
        todo!()
    }

    /// Works out DataHash ahead and keeps it, with the fields it is a function of (DataFields), for the runner the match is made with later (KeptDataHash): the walk over her whole ship, a fifth of a second on a liner under the player's Mono, done where her shapes are warmed (ShapeWarmer) rather than while her drawing's workers hold the cores. Kept already for the data it holds, it is kept as it is.
    pub fn keep_data_hash(&mut self) {
        todo!()
    }

    /// DataHash: the one kept ahead (KeepDataHash) while this config holds the very data it was worked out from (Holds), else worked out now. The same text either way, as nothing changes a match's loaded data in place (InputLog.Matches, #645).
    pub fn kept_data_hash(&mut self) -> String {
        todo!()
    }

    /// What DataHash is a function of, kept as they are now: the rules, ship, scenario and bonus rules as the instances themselves, the countdown and the goal (her prop kinds follow from her ship). Held with a hash, it lets Holds() skip the walk (#645).
    pub fn data_fields(&self) -> Vec<Option<Variant>> {
        todo!()
    }

    /// Whether this config holds the very data some fields (DataFields) kept, told without walking her ship: the same rules, ship and bonus rules — the instances —, the same countdown and goal, and a scenario that is the same or describes the same (fast and a chosen hit make a fresh copy each time). Where it answers true, DataHash answers as it did for the config the fields came from — unless one of those was changed in place since, which nothing does to a match's loaded data.
    pub fn holds(&self, fields: &[Option<Variant>]) -> bool {
        todo!()
    }

    /// A value's saved numbers, as text: what DataHash hashes and what tells two scenarios of the same numbers as one. The Godot game walks each resource's stored script variables and writes each as its engine does; here a class of the sim's is its public fields — but those marked Unsaved, which no file holds — in the order of their names, a list its items, a number its bits (the same text on every runtime), and anything the walk does not know refuses it rather than leave a number out.
    pub fn describe(value: Option<Variant>) -> String {
        todo!()
    }
}
