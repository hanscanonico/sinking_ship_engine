//! The typed statement of one match, the only way a match starts: seed, seat count, the rules,
//! ship and scenario it plays, who fills the seats, and a hash of that data so a replay refuses
//! changed numbers. The sim keeps no static state, so the Data folder it plays from is kept here.

use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::fleet::Fleet;
use crate::index_rules::IndexRules;
use crate::match_rules::MatchRules;
use crate::prop_kind::PropKind;
use crate::prop_kinds::PropKinds;
use crate::seed_streams::SeedStreams;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::sink_scenario::SinkScenario;
use crate::sink_schedule;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::must_sink;
use crate::sinking::must_sink::MustSink;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_pacing::SinkPacing;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::ticks::Ticks;
use std::sync::Arc;
use std::sync::{Mutex, OnceLock};

/// Its DataHash worked out ahead (KeepDataHash), with the fields it is a function of.
#[derive(Clone, Debug)]
struct Hashed {
    pub fields: DataFields,
    pub hash: String,
}
/// What DataHash is a function of (DataFields): the rules, ship, scenario, bonus rules, sea and
/// grid as the instances themselves, and the countdown. C#'s `object?[]` of six, less the goal,
/// with the sea and the grid (ADR 0057).
#[derive(Clone, Debug)]
pub struct DataFields {
    pub rules: Arc<BrawlRules>,
    pub ship: Arc<ShipLayout>,
    pub scenario: Arc<SinkScenario>,
    pub countdown_ticks: i32,
    pub bonus_rules: Option<Arc<BonusRules>>,
    pub sea: Option<Arc<SeaPhysics>>,
    pub grid: Option<Arc<IndexRules>>,
}

/// What a config reads from its Data folder, read as it is made so bad data is one of its
/// problems rather than a panic on the match's thread: each the data, or why it did not read.
struct Loaded {
    sea: Result<Arc<SeaPhysics>, String>,
    grid: Result<Arc<IndexRules>, String>,
    pacing: Result<Arc<SinkPacing>, String>,
}

impl Loaded {
    fn from(data_root: &str) -> Self {
        let text = |error: crate::data::data_exception::DataError| error.to_string();
        Loaded {
            sea: SeaPhysics::load_default(data_root)
                .map(Arc::new)
                .map_err(text),
            grid: IndexRules::load_default(data_root)
                .map(Arc::new)
                .map_err(text),
            pacing: SinkPacing::load_default(data_root)
                .map(Arc::new)
                .map_err(text),
        }
    }
}

/// A value's saved numbers as text, what DataHash hashes: `{Name=value,...}` over the public
/// fields in ordinal order of their C# names (Unsaved ones left out), a double as its 16 hex
/// bits. No golden holds a hash of it, so it need only be the same on every machine.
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

/// A match's stock as its config keeps it: let go of as the config is dropped
/// (ShapeStock::let_go), so no shape left in it keeps it.
struct Shapes(Arc<ShapeStock>);

impl Drop for Shapes {
    fn drop(&mut self) {
        self.0.let_go();
    }
}

/// The typed statement of one match. Changed while a match is set up, then shared as
/// `Arc<MatchConfig>`: what it works out on first asking sits behind a `OnceLock` (the kept hash
/// a `Mutex`), so every getter takes `&self` and it stays `Send + Sync`.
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
    /// How bonuses come aboard: the match data's bonus rules, or `None` for a match without bonuses.
    pub bonus_rules: Option<Arc<BonusRules>>,
    /// The Data folder the match reads its sea, its grid and its pacing from.
    pub data_root: String,
    /// Its sinking, baked once from the ship, the scenario and the seed (Schedule()): match data every MatchSim of this match shares, so a sim resumed from a snapshot never bakes it again.
    schedule: OnceLock<Arc<SinkSchedule>>,
    /// Her shapes as every reader of the match builds them (Shapes()).
    shapes: OnceLock<Shapes>,
    /// The must-sink rule's bakes under way (Choosing), the very one another config took when it shares this one's sinking (ShareSinking, SameSinking: `Shared::ptr_eq`).
    choosing: OnceLock<Shared<must_sink::Choosing>>,
    /// Its sinking received from the host (ReceiveSinking).
    received: Option<Arc<must_sink::Choice>>,
    loaded: Loaded,
    sea: OnceLock<Arc<SeaPhysics>>,
    grid: OnceLock<Arc<IndexRules>>,
    kinds: OnceLock<Arc<PropKinds>>,
    /// Its DataHash worked out ahead (KeepDataHash), or `None`.
    hashed: Mutex<Option<Hashed>>,
}

impl MatchConfig {
    /// The goal as the data hash says it (DataHash): survival's number, from when there were
    /// two (ADR 0056).
    const SURVIVAL_GOAL: &str = ",1";

    /// The rule a match ends by, as the data hash says it: won the tick one seat is left in
    /// (ADR 0107). A log recorded before it, when a lone seat played on to her end for its win,
    /// is refused as made with other data rather than played to another result.
    const WON_AT_ONE_LEFT: &str = ",won at one left";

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
        MatchConfig {
            match_seed: seed_value,
            seats: seat_count,
            rules: brawl_rules,
            ship: layout,
            scenario: sinking,
            countdown_ticks: countdown,
            humans: 0,
            bot_tier: String::new(),
            bonus_rules: None,
            data_root: data_root.to_string(),
            schedule: OnceLock::new(),
            shapes: OnceLock::new(),
            choosing: OnceLock::new(),
            received: None,
            loaded: Loaded::from(data_root),
            sea: OnceLock::new(),
            grid: OnceLock::new(),
            kinds: OnceLock::new(),
            hashed: Mutex::new(None),
        }
    }

    /// A match from data alone, for a tool or a test. A positive `seat_count` overrides the data's;
    /// a non-blank `ship_name` names the fleet's ship it is played on, in her open sea.
    pub fn from_rules(
        match_rules: &Arc<MatchRules>,
        seed_value: i64,
        seat_count: i32,
        ship_name: &str,
        fleet: Option<&Fleet>,
    ) -> MatchConfig {
        let mut layout = match_rules.ship.clone().expect("match: the rules' ship");
        let mut sinking = match_rules
            .sinking
            .clone()
            .expect("match: the rules' sinking");
        if !ship_name.is_empty() && ship_name != Fleet::name_of(&layout) {
            let made;
            let ships = match fleet {
                Some(given) => given,
                None => {
                    made = Fleet::new(&match_rules.data_root, None);
                    &made
                }
            };
            layout = Arc::new(
                ships
                    .layout(ship_name)
                    .unwrap_or_else(|error| panic!("{error}"))
                    .unwrap_or_else(|| panic!("match: no ship {ship_name}")),
            );
            sinking = Arc::new(
                ships
                    .scenario(ship_name)
                    .unwrap_or_else(|error| panic!("{error}"))
                    .unwrap_or_else(|| panic!("match: no scenario for {ship_name}")),
            );
        }

        let mut config = MatchConfig::new(
            &match_rules.data_root,
            seed_value,
            if seat_count > 0 {
                seat_count
            } else {
                match_rules.seats
            },
            match_rules.rules.clone().expect("match: the rules' brawl"),
            layout,
            sinking,
            Ticks::from_seconds(match_rules.countdown),
        );
        config.humans = match_rules.humans;
        config.bot_tier = match_rules.bot_tier.clone();
        config.bonus_rules = match_rules.bonus_rules.clone();
        config
    }

    /// A copy of a scenario played that many times quicker, its limits too: the same sinking,
    /// sooner in match time, never shared with a normal match's.
    pub fn quickened(
        scenario: Option<&Arc<SinkScenario>>,
        clock: f64,
    ) -> Option<Arc<SinkScenario>> {
        let scenario = scenario?;
        if SimMath::is_equal_approx(scenario.clock, clock) {
            return Some(Arc::clone(scenario));
        }

        let mut quick = SinkScenario::clone(scenario);
        quick.clock = clock;
        Some(Arc::new(quick))
    }

    /// The sea's physics of its Data folder, read as the config was made; a sea that did not
    /// read is one of its problems, and asking for it then panics.
    pub fn sea(&self) -> Arc<SeaPhysics> {
        Arc::clone(self.sea.get_or_init(|| {
            Arc::clone(
                self.loaded
                    .sea
                    .as_ref()
                    .unwrap_or_else(|error| panic!("{error}")),
            )
        }))
    }

    /// Its sea as given or read, `None` where it did not read: what the data hash describes.
    fn sea_if_any(&self) -> Option<Arc<SeaPhysics>> {
        match self.sea.get() {
            Some(given) => Some(Arc::clone(given)),
            None => self.loaded.sea.as_ref().ok().cloned(),
        }
    }

    /// Its grid as given or read, `None` where it did not read.
    fn grid_if_any(&self) -> Option<Arc<IndexRules>> {
        match self.grid.get() {
            Some(given) => Some(Arc::clone(given)),
            None => self.loaded.grid.as_ref().ok().cloned(),
        }
    }

    /// The pacing its sinking plays at: the scenario's own, or the Data folder's as read when
    /// the config was made (SinkScenario.Paced).
    pub fn pacing(&self) -> Result<Arc<SinkPacing>, String> {
        match &self.scenario.pacing {
            Some(own) => Ok(Arc::clone(own)),
            None => self.loaded.pacing.clone(),
        }
    }

    /// Gives the config a sea of its own before anything asks for it: what C# does by changing
    /// the one `Sea()` hands out (a test turning capsized_movement off). Panics once asked.
    pub fn give_sea(&self, sea: SeaPhysics) {
        assert!(
            self.sea.set(Arc::new(sea)).is_ok(),
            "a config's sea is given before it is first asked for"
        );
    }

    /// Gives the config a grid of its own before anything asks for it: what C# does by changing
    /// the one `Grid()` hands out (a test scanning every surface). Panics once asked.
    pub fn give_grid(&self, grid: IndexRules) {
        assert!(
            self.grid.set(Arc::new(grid)).is_ok(),
            "a config's grid is given before it is first asked for"
        );
    }

    /// The spatial index's cells of its Data folder, read as the config was made; a grid that
    /// did not read is one of its problems, and asking for it then panics.
    pub fn grid(&self) -> Arc<IndexRules> {
        Arc::clone(self.grid.get_or_init(|| {
            Arc::clone(
                self.loaded
                    .grid
                    .as_ref()
                    .unwrap_or_else(|error| panic!("{error}")),
            )
        }))
    }

    /// Where the kinds of her props are read: her props' own, as she was loaded, or the Data folder's for a ship made by hand with none.
    pub fn kinds(&self) -> Arc<PropKinds> {
        for prop in &self.ship.props {
            if let Some(kinds) = &prop.kinds {
                return Arc::clone(kinds);
            }
        }

        Arc::clone(
            self.kinds
                .get_or_init(|| Arc::new(PropKinds::new(&self.data_root))),
        )
    }

    /// The match's sinking (SinkSchedule.ForMatch), built on first asking.
    pub fn schedule(&self) -> Arc<SinkSchedule> {
        if let Some(schedule) = self.schedule.get() {
            return Arc::clone(schedule);
        }

        // Built with no lock held (the build asks this config for its sinking), then kept
        // unless another asker kept one first — as C#, which builds on one thread.
        let built = Arc::new(SinkSchedule::for_match(self, None));
        Arc::clone(self.schedule.get_or_init(|| built))
    }

    /// The shapes of her every reader of the match builds alike (ShapeStock), kept once.
    pub fn shapes(&self) -> Arc<ShapeStock> {
        let kept = self
            .shapes
            .get_or_init(|| Shapes(Arc::new(ShapeStock::new())));
        Arc::clone(&kept.0)
    }

    /// The match's sinking built as a kind, a SinkSchedule of a tool's own (SinkSchedule.ForMatch), before anything has asked for it; `None`, and the one built left as it is, once something has.
    pub fn schedule_as(&self, kind: sink_schedule::Maker) -> Option<Arc<SinkSchedule>> {
        if self.schedule.get().is_some() {
            return None;
        }

        let built = Arc::new(SinkSchedule::for_match(self, Some(kind)));
        match self.schedule.set(Arc::clone(&built)) {
            Ok(()) => Some(built),
            Err(_) => None,
        }
    }

    /// How its hit was chosen and baked: received from the host, or the must-sink rule run to its end — straight through, or on from where BakeSome left it; `None` for a match the physics does not sink.
    pub fn sinking(&self) -> Option<Arc<must_sink::Choice>> {
        if let Some(received) = &self.received {
            return Some(Arc::clone(received));
        }

        self.bake_some(1i64 << 62);
        self.choosing
            .get()
            .and_then(|choosing| choosing.borrow().choice())
    }

    /// Runs the must-sink rule's bakes on by up to so many steps, one after another, so a scene can spread them across frames; whether they are over — at once for a match with nothing to bake.
    pub fn bake_some(&self, steps: i64) -> bool {
        match self.choosing() {
            None => true,
            Some(choosing) => choosing.borrow_mut().work(steps),
        }
    }

    /// The must-sink rule her sinking is chosen by, begun at the first ask, for a host to run its bakes where it will (MustSink.Choosing.Next); `None` for a match with nothing to bake: her sinking received, no structure, or a scenario that is not physical.
    pub fn choosing(&self) -> Option<Shared<must_sink::Choosing>> {
        if self.received.is_some() || !self.scenario.is_physical() {
            return None;
        }

        let structure = self.ship.structure.as_ref()?;
        Some(
            self.choosing
                .get_or_init(|| {
                    let sink_stream = SeedStreams::derive(self.match_seed, "sink");
                    let sea = self.sea();
                    Shared::new(must_sink::Choosing::new(
                        Arc::clone(structure),
                        Arc::clone(&self.scenario),
                        Some(sink_stream),
                        sea,
                    ))
                })
                .clone(),
        )
    }

    /// The steps its bakes have taken so far, for a scene's progress.
    pub fn bake_steps(&self) -> i64 {
        match self.choosing.get() {
            Some(choosing) => choosing.borrow().steps(),
            None => 0,
        }
    }

    /// Takes another's sinking, baked or under way, when it is this match's too — the same ship, scenario and seed make the same sinking — and none is under way here; whether it took it.
    pub fn share_sinking(&mut self, other: Option<&MatchConfig>) -> bool {
        let Some(other) = other else {
            return false;
        };
        if self.choosing.get().is_some() || self.received.is_some() || self.schedule.get().is_some()
        {
            return false;
        }

        if !Arc::ptr_eq(&other.ship, &self.ship) || other.match_seed != self.match_seed {
            return false;
        }

        if !Arc::ptr_eq(&other.scenario, &self.scenario)
            && Self::describe(&*other.scenario) != Self::describe(&*self.scenario)
        {
            return false;
        }

        self.choosing = other.choosing.clone();
        self.received = other.received.clone();
        self.choosing.get().is_some() || self.received.is_some()
    }

    /// Whether another bakes the very sinking this does, under way or made: one took it from the other (ShareSinking), or it is this one; never before its bakes begin.
    pub fn same_sinking(&self, other: Option<&MatchConfig>) -> bool {
        match (other, self.choosing.get()) {
            (Some(other), Some(mine)) => other
                .choosing
                .get()
                .is_some_and(|theirs| Shared::ptr_eq(mine, theirs)),
            _ => false,
        }
    }

    /// Plays a timeline, the host's, with the hit it was baked from drawn again here (MustSink.Replay) — never baked here; false, and nothing taken, when this end cannot draw that hit.
    pub fn receive_sinking(&mut self, timeline: &Arc<SinkTimeline>) -> bool {
        let sink_stream = SeedStreams::derive(self.match_seed, "sink");
        let structure = self
            .ship
            .structure
            .as_ref()
            .expect("match: a received sinking needs a ship with a structure");
        match MustSink::replay(structure, &self.scenario, &sink_stream, timeline) {
            None => false,
            Some(chosen) => {
                self.received = Some(chosen);
                true
            }
        }
    }

    /// Every reason this match cannot start; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.seats < 1 {
            found.push("match: at least one seat".to_string());
        }

        if self.countdown_ticks < 0 {
            found.push("match: countdown must not be negative".to_string());
        }

        found.extend(self.rules.problems());
        found.extend(self.ship.problems(self.seats));
        for prop in &self.ship.props {
            if let Some(kind) = prop.prop_kind() {
                if kind.solid && self.rules.crate_draft >= prop.height {
                    found.push("match: crate_draft must be below every crate's height".to_string());
                    break;
                }
            }
        }

        for kind in self.prop_kinds_of().iter().flatten() {
            found.extend(kind.problems());
        }

        if let Some(bonus_rules) = &self.bonus_rules {
            found.extend(bonus_rules.problems(Some(&self.rules)));
        }

        found.extend(self.scenario.problems());
        if self.scenario.hit.is_some() && self.ship.structure.is_none() {
            found
                .push("match: the sinking's iceberg hit needs a ship with a structure".to_string());
        }

        found.extend(self.data_problems());
        found
    }

    /// Why the sea, the grid or the pacing it reads from its Data folder cannot serve: each
    /// read as the config was made, the sea and the pacing asked only of a sinking physics plays.
    fn data_problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        match self.grid_if_any() {
            Some(grid) => found.extend(grid.problems()),
            None => found.extend(self.loaded.grid.clone().err()),
        }

        if self.ship.structure.is_none() || !self.scenario.is_physical() {
            return found;
        }

        match self.sea_if_any() {
            Some(sea) => found.extend(sea.problems()),
            None => found.extend(self.loaded.sea.clone().err()),
        }

        if self.scenario.pacing.is_none() {
            match &self.loaded.pacing {
                Ok(pacing) => found.extend(pacing.problems()),
                Err(error) => found.push(error.clone()),
            }
        }

        found
    }

    /// A hash of every number the match loaded, the goal it plays for (ADR 0056) and the rule it
    /// ends by (ADR 0107), the sea and the grid (ADR 0057). The sim's own hash, not the Godot
    /// game's.
    pub fn data_hash(&self) -> String {
        self.hash_of(true)
    }

    /// The data hash as input logs of format 1 kept it, without the sea and the grid: what a
    /// replay recorded before them is held to (InputLog.Matches).
    pub fn data_hash_before_sea(&self) -> String {
        self.hash_of(false)
    }

    fn hash_of(&self, with_sea: bool) -> String {
        // C# describes a list of these: `[rules,ship,scenario,countdown,[kinds…](,bonus)(,goal)]`,
        // then here the rule it ends by (ADR 0107), the sea and the grid.
        let mut text = String::from("[");
        self.rules.describe_into(&mut text);
        text.push(',');
        self.ship.describe_into(&mut text);
        text.push(',');
        self.scenario.describe_into(&mut text);
        text.push(',');
        self.countdown_ticks.describe_into(&mut text);
        text.push(',');
        self.prop_kinds_of().describe_into(&mut text);
        if let Some(bonus_rules) = &self.bonus_rules {
            text.push(',');
            bonus_rules.describe_into(&mut text);
        }

        text.push_str(Self::SURVIVAL_GOAL);
        text.push_str(Self::WON_AT_ONE_LEFT);
        if with_sea {
            text.push(',');
            self.sea_if_any().describe_into(&mut text);
            text.push(',');
            self.grid_if_any().describe_into(&mut text);
        }

        text.push(']');
        let mut hex = String::with_capacity(64);
        for value in sha256(text.as_bytes()) {
            hex.push_str(&format!("{value:02x}"));
        }

        hex
    }

    /// Works out DataHash ahead and keeps it, with the fields it is a function of (DataFields), for the runner the match is made with later (KeptDataHash). Kept already for the data it holds, it is kept as it is.
    pub fn keep_data_hash(&self) {
        let kept = self.hashed.lock().expect("the kept hash").clone();
        if let Some(kept) = kept {
            if self.holds(&kept.fields) {
                return;
            }
        }

        let fields = self.data_fields();
        let hash = self.data_hash();
        *self.hashed.lock().expect("the kept hash") = Some(Hashed::new(fields, &hash));
    }

    /// DataHash: the one kept ahead (KeepDataHash) while this config holds the very data it was worked out from (Holds), else worked out now.
    pub fn kept_data_hash(&self) -> String {
        let kept = self.hashed.lock().expect("the kept hash").clone();
        match kept {
            Some(kept) if self.holds(&kept.fields) => kept.hash,
            _ => self.data_hash(),
        }
    }

    /// What DataHash is a function of, kept as they are now (Holds).
    pub fn data_fields(&self) -> DataFields {
        DataFields {
            rules: Arc::clone(&self.rules),
            ship: Arc::clone(&self.ship),
            scenario: Arc::clone(&self.scenario),
            countdown_ticks: self.countdown_ticks,
            bonus_rules: self.bonus_rules.clone(),
            sea: self.sea_if_any(),
            grid: self.grid_if_any(),
        }
    }

    /// Whether this config holds the very data `fields` kept, without walking her ship: the same
    /// rules, ship and bonus rules (`Arc::ptr_eq`), countdown, and an equal scenario, sea and grid.
    pub fn holds(&self, fields: &DataFields) -> bool {
        fn same<T>(mine: &Option<Arc<T>>, theirs: &Option<Arc<T>>) -> bool {
            match (mine, theirs) {
                (None, None) => true,
                (Some(mine), Some(theirs)) => Arc::ptr_eq(mine, theirs),
                _ => false,
            }
        }

        fn alike<T: Describe + 'static>(mine: &Option<Arc<T>>, theirs: &Option<Arc<T>>) -> bool {
            same(mine, theirs) || MatchConfig::describe(mine) == MatchConfig::describe(theirs)
        }

        Arc::ptr_eq(&self.rules, &fields.rules)
            && Arc::ptr_eq(&self.ship, &fields.ship)
            && self.countdown_ticks == fields.countdown_ticks
            && same(&self.bonus_rules, &fields.bonus_rules)
            && alike(&self.sea_if_any(), &fields.sea)
            && alike(&self.grid_if_any(), &fields.grid)
            && (Arc::ptr_eq(&self.scenario, &fields.scenario)
                || Self::describe(&*self.scenario) == Self::describe(&*fields.scenario))
    }

    /// A value's saved numbers, as text (Describe): what DataHash hashes and what tells two scenarios of the same numbers as one.
    pub fn describe(value: &dyn Describe) -> String {
        let mut text = String::new();
        value.describe_into(&mut text);
        text
    }

    /// Every kind of prop her layout carries, once each, in the order of their names — by their characters' numbers, the same on every machine (Rust's `str` order is UTF-8's, C#'s ordinal UTF-16's: the same for names within the BMP's first part, as every kind's is).
    fn prop_kinds_of(&self) -> Vec<Option<Arc<PropKind>>> {
        let mut names: Vec<&str> = Vec::new();
        for prop in &self.ship.props {
            if !names.contains(&prop.kind.as_str()) {
                names.push(&prop.kind);
            }
        }

        names.sort();
        let from = self.kinds();
        names.into_iter().map(|name| from.named(name)).collect()
    }
}

/// SHA-256 (FIPS 180-4): C#'s `SHA256`, for DataHash and the timeline's digests.
pub(crate) fn sha256(message: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&((message.len() as u64).wrapping_mul(8)).to_be_bytes());

    for block in padded.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(t1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1.wrapping_add(t2);
        }

        for (state, worked) in h.iter_mut().zip(v) {
            *state = state.wrapping_add(worked);
        }
    }

    let mut digest = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }

    digest
}

// The walk's values (C#'s `Describe(object, …)` switch): a number, a flag, a text, a list,
// a value that may be none, and a shared one as what it points at.

impl Describe for f64 {
    /// Its bits, sixteen hex digits: the same text on every runtime.
    fn describe_into(&self, text: &mut String) {
        text.push_str(&format!("{:016x}", self.to_bits()));
    }
}

impl Describe for i32 {
    fn describe_into(&self, text: &mut String) {
        text.push_str(&self.to_string());
    }
}

impl Describe for i64 {
    fn describe_into(&self, text: &mut String) {
        text.push_str(&self.to_string());
    }
}

impl Describe for u8 {
    fn describe_into(&self, text: &mut String) {
        text.push_str(&self.to_string());
    }
}

impl Describe for bool {
    fn describe_into(&self, text: &mut String) {
        text.push_str(if *self { "true" } else { "false" });
    }
}

impl Describe for String {
    fn describe_into(&self, text: &mut String) {
        text.push('"');
        text.push_str(self);
        text.push('"');
    }
}

impl<T: Describe> Describe for Vec<T> {
    fn describe_into(&self, text: &mut String) {
        text.push('[');
        for (index, item) in self.iter().enumerate() {
            if index > 0 {
                text.push(',');
            }

            item.describe_into(text);
        }

        text.push(']');
    }
}

impl<T: Describe> Describe for Option<T> {
    fn describe_into(&self, text: &mut String) {
        match self {
            None => text.push_str("null"),
            Some(value) => value.describe_into(text),
        }
    }
}

impl<T: Describe + ?Sized> Describe for Arc<T> {
    fn describe_into(&self, text: &mut String) {
        (**self).describe_into(text);
    }
}

/// A data class's walk: its saved fields in the ordinal order of their C# names, each with its
/// `Name=` text. The struct is taken apart whole, so a field neither walked nor listed `unhashed`
/// does not compile. Used where a struct keeps a private cache, in its own module.
macro_rules! describe_fields {
    ($($type:ident)::+ { $($label:literal => $field:ident),* $(,)? } $(unhashed: $($skip:ident),+)?) => {
        impl $crate::match_config::Describe for $($type)::+ {
            fn describe_into(&self, text: &mut String) {
                let $($type)::+ { $($field,)* $($($skip: _,)+)? } = self;
                text.push('{');
                $(
                    text.push_str($label);
                    $crate::match_config::Describe::describe_into($field, text);
                )*
                text.push('}');
            }
        }
    };
}

pub(crate) use describe_fields;

/// An enum's walk: its number (C#'s `Convert.ToInt64`).
macro_rules! describe_enums {
    ($($type:ty),* $(,)?) => {
        $(
            impl Describe for $type {
                fn describe_into(&self, text: &mut String) {
                    text.push_str(&(*self as i64).to_string());
                }
            }
        )*
    };
}

// Written by a script from the C# sources and the Rust structs: every class the data hash's walk
// reaches, each one's public fields but [Unsaved] ones, in ordinal order of their names.

describe_fields!(crate::brawl_rules::BrawlRules {
    "AirControl=" => air_control,
    ",AutoaimConeDeg=" => autoaim_cone_deg,
    ",BlastFullAir=" => blast_full_air,
    ",BlastReach=" => blast_reach,
    ",BlastSpeed=" => blast_speed,
    ",BlastTime=" => blast_time,
    ",BodyGive=" => body_give,
    ",BodyHeight=" => body_height,
    ",BodyImpactSpeed=" => body_impact_speed,
    ",BodyMass=" => body_mass,
    ",BodyRadius=" => body_radius,
    ",BodyRestitution=" => body_restitution,
    ",BraceArcDeg=" => brace_arc_deg,
    ",BraceDrain=" => brace_drain,
    ",BraceHoldsTo=" => brace_holds_to,
    ",BraceReduction=" => brace_reduction,
    ",BreathMeter=" => breath_meter,
    ",BreathRegen=" => breath_regen,
    ",ChargeCost=" => charge_cost,
    ",ChargeFull=" => charge_full,
    ",ChargeThreshold=" => charge_threshold,
    ",ChargeWalk=" => charge_walk,
    ",ChargedKnockback=" => charged_knockback,
    ",ClimbPenalty=" => climb_penalty,
    ",ClimbReach=" => climb_reach,
    ",ClimbTime=" => climb_time,
    ",ColdMeter=" => cold_meter,
    ",ColdRegen=" => cold_regen,
    ",CrateAdriftDepth=" => crate_adrift_depth,
    ",CrateAgroundSlack=" => crate_aground_slack,
    ",CrateBraceReduction=" => crate_brace_reduction,
    ",CrateDamage=" => crate_damage,
    ",CrateDraft=" => crate_draft,
    ",CrateFloatDrag=" => crate_float_drag,
    ",CrateFloatPull=" => crate_float_pull,
    ",CrateImpactSpeed=" => crate_impact_speed,
    ",CrateKnockback=" => crate_knockback,
    ",CrateLiftDepth=" => crate_lift_depth,
    ",CrateRestitution=" => crate_restitution,
    ",CrawlHeight=" => crawl_height,
    ",CrawlSpeed=" => crawl_speed,
    ",CreditWindow=" => credit_window,
    ",CurrentLeast=" => current_least,
    ",CurrentLeastFlow=" => current_least_flow,
    ",CurrentReach=" => current_reach,
    ",CurrentWadeShare=" => current_wade_share,
    ",DunkDepth=" => dunk_depth,
    ",DunkDrag=" => dunk_drag,
    ",FallStaggerPerM=" => fall_stagger_per_m,
    ",FastRadii=" => fast_radii,
    ",FineStep=" => fine_step,
    ",FloatSpeed=" => float_speed,
    ",GrabConeDeg=" => grab_cone_deg,
    ",GrabReach=" => grab_reach,
    ",Gravity=" => gravity,
    ",GripAngleDeg=" => grip_angle_deg,
    ",GroundAccel=" => ground_accel,
    ",GroundFriction=" => ground_friction,
    ",HangDrain=" => hang_drain,
    ",HangReach=" => hang_reach,
    ",HangSlide=" => hang_slide,
    ",HangSpeed=" => hang_speed,
    ",Hitstop=" => hitstop,
    ",HitstopBraced=" => hitstop_braced,
    ",HitstopCharged=" => hitstop_charged,
    ",JumpCost=" => jump_cost,
    ",JumpHeight=" => jump_height,
    ",Knockback=" => knockback,
    ",LadderSpeed=" => ladder_speed,
    ",PocketColdRate=" => pocket_cold_rate,
    ",PourTopple=" => pour_topple,
    ",PullUpOnto=" => pull_up_onto,
    ",PullUpPress=" => pull_up_press,
    ",RailingBreakSpeed=" => railing_break_speed,
    ",RailingHeight=" => railing_height,
    ",RailingHp=" => railing_hp,
    ",Recoil=" => recoil,
    ",RestaggerMult=" => restagger_mult,
    ",ScrambleAndHang=" => scramble_and_hang,
    ",ScrambleDrain=" => scramble_drain,
    ",ScramblePaceHigh=" => scramble_pace_high,
    ",ScramblePaceLow=" => scramble_pace_low,
    ",ShoveActive=" => shove_active,
    ",ShoveConeDeg=" => shove_cone_deg,
    ",ShoveReach=" => shove_reach,
    ",ShoveRecovery=" => shove_recovery,
    ",ShoveWindup=" => shove_windup,
    ",SlideFriction=" => slide_friction,
    ",Stagger=" => stagger,
    ",StaggerFriction=" => stagger_friction,
    ",StaggerGuard=" => stagger_guard,
    ",StaminaMax=" => stamina_max,
    ",StaminaRegen=" => stamina_regen,
    ",StaminaRegenDelay=" => stamina_regen_delay,
    ",StandDepth=" => stand_depth,
    ",StandLimitDeg=" => stand_limit_deg,
    ",StepHeight=" => step_height,
    ",StruckKnockback=" => struck_knockback,
    ",StruckStagger=" => struck_stagger,
    ",SwimDepth=" => swim_depth,
    ",SwimSpeed=" => swim_speed,
    ",ToppleHv=" => topple_hv,
    ",VaultDamage=" => vault_damage,
    ",VaultLift=" => vault_lift,
    ",VaultSpeed=" => vault_speed,
    ",WadeDepth=" => wade_depth,
    ",WadeSpeed=" => wade_speed,
    ",WadeSpeedDeep=" => wade_speed_deep,
    ",WalkSpeed=" => walk_speed,
    ",WetGrip=" => wet_grip,
});

describe_fields!(crate::ship_layout::ShipLayout {
    "Blockers=" => blockers,
    ",BonusSpots=" => bonus_spots,
    ",DeckThickness=" => deck_thickness,
    ",Dressed=" => dressed,
    ",Freeboard=" => freeboard,
    ",Ladders=" => ladders,
    ",MaxSeats=" => max_seats,
    ",MinSeats=" => min_seats,
    ",Platforms=" => platforms,
    ",Props=" => props,
    ",Railings=" => railings,
    ",Ramps=" => ramps,
    ",Rooms=" => rooms,
    ",Spawns=" => spawns,
    ",Structure=" => structure,
    ",WhiteAbove=" => white_above,
} unhashed: resource_name);

describe_fields!(crate::sink_scenario::SinkScenario {
    "BakeCap=" => bake_cap,
    ",Bakes=" => bakes,
    ",Clock=" => clock,
    ",Events=" => events,
    ",ExplicitHit=" => explicit_hit,
    ",Hit=" => hit,
    ",Keyframes=" => keyframes,
    ",Pacing=" => pacing,
    ",Pivot=" => pivot,
    ",QuickFailing=" => quick_failing,
    ",QuickRedraws=" => quick_redraws,
    ",Rungs=" => rungs,
    ",SeaDepth=" => sea_depth,
    ",SinksWithin=" => sinks_within,
    ",SpareDeck=" => spare_deck,
    ",StartsAt=" => starts_at,
    ",WaveHeight=" => wave_height,
});

describe_fields!(crate::prop_kind::PropKind {
    "Afloat=" => afloat,
    ",CarryBrace=" => carry_brace,
    ",CarryCharge=" => carry_charge,
    ",CarryWalk=" => carry_walk,
    ",Draft=" => draft,
    ",FloatsAboard=" => floats_aboard,
    ",GivesWay=" => gives_way,
    ",Harmless=" => harmless,
    ",Height=" => height,
    ",Holdable=" => holdable,
    ",Lid=" => lid,
    ",LooseOnCharge=" => loose_on_charge,
    ",Radius=" => radius,
    ",SeaColdRate=" => sea_cold_rate,
    ",Solid=" => solid,
});

describe_fields!(crate::bonus_rules::BonusRules {
    "AdriftAt=" => adrift_at,
    ",AgroundDepth=" => aground_depth,
    ",DeckClear=" => deck_clear,
    ",DeckSpots=" => deck_spots,
    ",DropOnOut=" => drop_on_out,
    ",FallLift=" => fall_lift,
    ",First=" => first,
    ",Interval=" => interval,
    ",Jitter=" => jitter,
    ",Kinds=" => kinds,
    ",KnockFlight=" => knock_flight,
    ",KnockedLoose=" => knocked_loose,
    ",KnockerWaits=" => knocker_waits,
    ",LooseSettle=" => loose_settle,
    ",LoserWaits=" => loser_waits,
    ",Odds=" => odds,
    ",PartedFrom=" => parted_from,
    ",SeaDrift=" => sea_drift,
    ",SeaFrom=" => sea_from,
    ",SeaLeast=" => sea_least,
    ",SeaOff=" => sea_off,
    ",SpillAlongFar=" => spill_along_far,
    ",SpillAlongNear=" => spill_along_near,
    ",SpillCargo=" => spill_cargo,
    ",SpillFunnel=" => spill_funnel,
    ",SpillGaveWay=" => spill_gave_way,
    ",SpillLift=" => spill_lift,
    ",SpillMost=" => spill_most,
    ",SpillParted=" => spill_parted,
    ",SpillPour=" => spill_pour,
    ",SpillSpread=" => spill_spread,
} unhashed: finder_seat_range);

describe_fields!(crate::ship_platform::ShipPlatform {
    "Area=" => area,
    ",Fitted=" => fitted,
    ",Height=" => height,
    ",Name=" => name,
    ",Slab=" => slab,
});

describe_fields!(crate::ship_ramp::ShipRamp {
    "Area=" => area,
    ",Axis=" => axis,
    ",EndHeight=" => end_height,
    ",Fitted=" => fitted,
    ",StartHeight=" => start_height,
});

describe_fields!(crate::ship_blocker::ShipBlocker {
    "Area=" => area,
    ",Bottom=" => bottom,
    ",Centre=" => centre,
    ",Fitted=" => fitted,
    ",Name=" => name,
    ",Radius=" => radius,
    ",Shape=" => shape,
    ",Top=" => top,
});

describe_fields!(crate::ship_railing::ShipRailing {
    "From=" => from,
    ",Platform=" => platform,
    ",To=" => to,
});

describe_fields!(crate::ship_ladder::ShipLadder {
    "From=" => from,
    ",Platform=" => platform,
    ",To=" => to,
});

describe_fields!(crate::vec3::Vec3 {
    "X=" => x,
    ",Y=" => y,
    ",Z=" => z,
});

describe_fields!(crate::ship_prop::ShipProp {
    "FacingDeg=" => facing_deg,
    ",Friction=" => friction,
    ",GripAngleDeg=" => grip_angle_deg,
    ",Height=" => height,
    ",Kind=" => kind,
    ",Mass=" => mass,
    ",Pos=" => pos,
    ",Radius=" => radius,
    ",Railing=" => railing,
} unhashed: kinds);

describe_fields!(crate::ship_room::ShipRoom {
    "Area=" => area,
    ",CrawlSpace=" => crawl_space,
    ",FloorHeight=" => floor_height,
    ",Name=" => name,
});

describe_fields!(crate::ship_bonus_spot::ShipBonusSpot {
    "Point=" => point,
    ",Room=" => room,
});

describe_fields!(crate::sink_keyframe::SinkKeyframe {
    "At=" => at,
    ",HeelDeg=" => heel_deg,
    ",Phase=" => phase,
    ",Sink=" => sink,
    ",TrimDeg=" => trim_deg,
});

describe_fields!(crate::sink_event::SinkEvent {
    "At=" => at,
    ",Duration=" => duration,
    ",HeelDeg=" => heel_deg,
    ",Kind=" => kind,
    ",Platform=" => platform,
    ",Railing=" => railing,
    ",Warning=" => warning,
});

describe_fields!(crate::sinking::hit_bands::HitBands {
    "Bite=" => bite,
    ",Depth=" => depth,
    ",LeastRun=" => least_run,
    ",Length=" => length,
    ",Moment=" => moment,
    ",Starboard=" => starboard,
    ",StartX=" => start_x,
    ",Unevenness=" => unevenness,
    ",WeakenedTo=" => weakened_to,
    ",WeakensWithin=" => weakens_within,
    ",Width=" => width,
});

describe_fields!(crate::sinking::iceberg_hit::IcebergHit {
    "Bite=" => bite,
    ",DepthEnd=" => depth_end,
    ",DepthStart=" => depth_start,
    ",Jammed=" => jammed,
    ",LeftOpen=" => left_open,
    ",Length=" => length,
    ",Moment=" => moment,
    ",Side=" => side,
    ",StartX=" => start_x,
    ",Width=" => width,
});

describe_fields!(crate::vec2::Vec2 {
    "X=" => x,
    ",Y=" => y,
});

describe_fields!(crate::sinking::sink_pacing::SinkPacing {
    "Fastest=" => fastest,
    ",Length=" => length,
    ",MiddleShare=" => middle_share,
    ",MiddleUntil=" => middle_until,
    ",OpeningShare=" => opening_share,
    ",OpeningUntil=" => opening_until,
    ",PlungeFrom=" => plunge_from,
    ",PlungeLeast=" => plunge_least,
    ",Slowest=" => slowest,
});

describe_fields!(crate::bonus_kind::BonusKind {
    "ClimbReach=" => climb_reach,
    ",Finds=" => finds,
    ",GripAngleDeg=" => grip_angle_deg,
    ",Height=" => height,
    ",Icon=" => icon,
    ",JumpHeight=" => jump_height,
    ",KickMult=" => kick_mult,
    ",KnockbackShare=" => knockback_share,
    ",KnocksLoose=" => knocks_loose,
    ",LadderSpeedMult=" => ladder_speed_mult,
    ",Mark=" => mark,
    ",PaceMult=" => pace_mult,
    ",Radius=" => radius,
    ",ShoveMult=" => shove_mult,
    ",ShoveStagger=" => shove_stagger,
    ",SpareMeter=" => spare_meter,
    ",StandLimitDeg=" => stand_limit_deg,
    ",TackleFrom=" => tackle_from,
    ",TackleShare=" => tackle_share,
    ",Title=" => title,
    ",UndertowReach=" => undertow_reach,
} unhashed: resource_path);

describe_fields!(crate::sinking::hull_section::HullSection {
    "Length=" => length,
    ",Outline=" => outline,
    ",X=" => x,
});

describe_fields!(crate::sinking::flood_cell::FloodCell {
    "High=" => high,
    ",Kind=" => kind,
    ",LeakArea=" => leak_area,
    ",Low=" => low,
    ",Name=" => name,
    ",Permeability=" => permeability,
    ",Rooms=" => rooms,
    ",Shape=" => shape,
    ",ShippingEdges=" => shipping_edges,
    ",Sideways=" => sideways,
});

describe_fields!(crate::sinking::ship_wall::ShipWall {
    "At=" => at,
    ",Axis=" => axis,
    ",Bottom=" => bottom,
    ",Cells=" => cells,
    ",CollapseHead=" => collapse_head,
    ",LeakArea=" => leak_area,
    ",LeakHead=" => leak_head,
    ",Name=" => name,
    ",Span=" => span,
    ",Top=" => top,
});

describe_fields!(crate::sinking::ship_opening::ShipOpening {
    "Area=" => area,
    ",Centre=" => centre,
    ",CollapseHead=" => collapse_head,
    ",FlipChance=" => flip_chance,
    ",Joins=" => joins,
    ",Kind=" => kind,
    ",LeakArea=" => leak_area,
    ",LeakHead=" => leak_head,
    ",Name=" => name,
    ",OpensToward=" => opens_toward,
    ",ShutTime=" => shut_time,
    ",ShutsAtHit=" => shuts_at_hit,
    ",Size=" => size,
    ",Starts=" => starts,
});

describe_fields!(crate::sinking::mass_item::MassItem {
    "Along=" => along,
    ",Centre=" => centre,
    ",Mass=" => mass,
    ",Name=" => name,
});

describe_fields!(crate::sinking::ship_fitting::ShipFitting {
    "Base=" => base,
    ",BoilerCells=" => boiler_cells,
    ",Cell=" => cell,
    ",Crushes=" => crushes,
    ",DrownsAt=" => drowns_at,
    ",EmergencyCells=" => emergency_cells,
    ",EmergencyMinutes=" => emergency_minutes,
    ",FallTime=" => fall_time,
    ",Height=" => height,
    ",Kind=" => kind,
    ",ListLimitDeg=" => list_limit_deg,
    ",Name=" => name,
    ",Radius=" => radius,
    ",Rate=" => rate,
    ",RecoversDeg=" => recovers_deg,
    ",Side=" => side,
    ",TrimLimitDeg=" => trim_limit_deg,
    ",X=" => x,
});

describe_fields!(crate::sinking::girder_strength::GirderStrength {
    "Hog=" => hog,
    ",Sag=" => sag,
    ",Weak=" => weak,
});

describe_fields!(crate::vec4::Vec4 {
    "W=" => w,
    ",X=" => x,
    ",Y=" => y,
    ",Z=" => z,
});

describe_fields!(crate::sinking::weak_spot::WeakSpot {
    "Name=" => name,
    ",Share=" => share,
    ",Wrecks=" => wrecks,
    ",X=" => x,
});

describe_fields!(crate::sinking::sea_physics::SeaPhysics {
    "Air=" => air,
    ",AirDensity=" => air_density,
    ",AirPressure=" => air_pressure,
    ",Attitude=" => attitude,
    ",Bending=" => bending,
    ",Breaking=" => breaking,
    ",CapsizedMovement=" => capsized_movement,
    ",CreakShare=" => creak_share,
    ",Discharge=" => discharge,
    ",Failures=" => failures,
    ",FallWarning=" => fall_warning,
    ",Flooding=" => flooding,
    ",FullSurface=" => full_surface,
    ",GoneDepth=" => gone_depth,
    ",Gravity=" => gravity,
    ",HingeKeeps=" => hinge_keeps,
    ",HingeSeconds=" => hinge_seconds,
    ",KeepAir=" => keep_air,
    ",KeepLevel=" => keep_level,
    ",KeepTurnDeg=" => keep_turn_deg,
    ",LampDrop=" => lamp_drop,
    ",LurchRateDeg=" => lurch_rate_deg,
    ",LurchWarning=" => lurch_warning,
    ",MostPieces=" => most_pieces,
    ",PermeabilityAccommodation=" => permeability_accommodation,
    ",PermeabilityBunker=" => permeability_bunker,
    ",PermeabilityCargo=" => permeability_cargo,
    ",PermeabilityMachinery=" => permeability_machinery,
    ",PermeabilityOpenWell=" => permeability_open_well,
    ",PermeabilityStores=" => permeability_stores,
    ",PermeabilityVoid=" => permeability_void,
    ",PocketLeast=" => pocket_least,
    ",SeaDensity=" => sea_density,
    ",SeabedContacts=" => seabed_contacts,
    ",SeabedFriction=" => seabed_friction,
    ",SeabedSink=" => seabed_sink,
    ",ShippingDischarge=" => shipping_discharge,
    ",ShortestPiece=" => shortest_piece,
    ",SinkDrag=" => sink_drag,
    ",SpreadFroude=" => spread_froude,
    ",SteelDensity=" => steel_density,
    ",StepListDeg=" => step_list_deg,
    ",StepMax=" => step_max,
    ",StepMin=" => step_min,
    ",StepSink=" => step_sink,
    ",StepTrimDeg=" => step_trim_deg,
    ",StressedShare=" => stressed_share,
    ",Tear=" => tear,
    ",WaveReach=" => wave_reach,
});

describe_fields!(crate::index_rules::IndexRules {
    "BodyCell=" => body_cell,
    ",ScanOver=" => scan_over,
    ",SurfaceBand=" => surface_band,
    ",SurfaceCell=" => surface_cell,
});

describe_enums!(
    crate::ship_blocker::BlockerShape,
    crate::sinking::flood_cell::CellKind,
    crate::sink_event::EventKind,
    crate::sinking::ship_fitting::FittingKind,
    crate::sinking::ship_opening::OpeningKind,
    crate::sinking::ship_opening::OpeningStart,
    crate::ship_ramp::RampAxis,
    crate::sinking::ship_wall::WallAxis,
);
