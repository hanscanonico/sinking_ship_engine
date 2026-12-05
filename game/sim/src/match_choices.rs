//! What a player picks before a match (GLOSSARY): ship, seats, bot tier, seed, pace, goal and
//! bonuses, whether they play it or only watch it, and, from the command line only, scenario
//! and hit. A choice left unmade means the match data's, and this is the only place that fills
//! the data's value in. The menu and the command line both start here; it answers for itself
//! against the match rules — its Problems(), and the Config() it makes — and resolves the same
//! choices to the same config every time: it never draws a seed (D13). Each entry point fills a
//! blank seed its own way before asking for a config: the command line with its default, the
//! menu with the seed its next match drew ahead. The Godot game finds the test fixtures a tool
//! may name — the explicit hits, a scenario's file, the test-only ships — in its own project;
//! the sim has no project, so the folder they lie in is given (Fixtures), no choice of the
//! match's and in no replay; with none given no hit is found by name and no test-only ship
//! plays. And a file a choice names is a path to its JSON, where the Godot game's is a res://
//! path.
//!
//! Ported from the C# `MatchChoices.cs`.

use crate::byte_cursor::Variant;
use crate::data::data_files::DataFiles;
use crate::data::data_reader::DataReader;
use crate::data::json::Json;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::fleet::Fleet;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchGoal;
use crate::match_rules::MatchRules;
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::ticks::Ticks;
use indexmap::IndexMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// What a player picks before a match (GLOSSARY): ship, seats, bot tier, seed, pace, goal and bonuses, whether they play it or only watch it, and, from the command line only, scenario and hit. A choice left unmade means the match data's, and this is the only place that fills the data's value in. The menu and the command line both start here; it answers for itself against the match rules — its Problems(), and the Config() it makes — and resolves the same choices to the same config every time: it never draws a seed (D13). Each entry point fills a blank seed its own way before asking for a config: the command line with its default, the menu with the seed its next match drew ahead. The Godot game finds the test fixtures a tool may name — the explicit hits, a scenario's file, the test-only ships — in its own project; the sim has no project, so the folder they lie in is given (Fixtures), no choice of the match's and in no replay; with none given no hit is found by name and no test-only ship plays. And a file a choice names is a path to its JSON, where the Godot game's is a res:// path.
#[derive(Clone, Debug)]
pub struct MatchChoices {
    /// A ship of the Fleet, or a test-only one, by name; empty for the match data's.
    pub ship: String,
    /// The seat count; 0 for the match data's.
    pub seats: i32,
    /// A BotProfile under Data/bots/, by file name; empty for the match data's.
    pub bot_tier: String,
    /// The seed as typed: a whole number of 0 or more, or blank for one still to be drawn.
    pub seed_text: String,
    /// Her sinking on the match data's fast_clock (MatchConfig.Quickened).
    pub fast: bool,
    /// What the match is played for, by name (Goals); empty for the match data's.
    pub goal: String,
    /// Whether bonuses come aboard (#307) as the match data's bonus rules bring them — the menu's Bonuses, ticked —, or none at all, in either goal: on unless the player or the command line turns them off, for a player and a tool alike.
    pub bonuses: bool,
    /// One of a ship's scenarios by name (steamer_coast), whose ship it names when Ship does not, or a test fixture's by the path of its file; empty for her open sea. The command line's only.
    pub scenario: String,
    /// An explicit hit to strike her with, past the must-sink rule (§5b.1): its file, or its name among Hits — hers before any ship's; empty for the must-sink rule's. The command line's only.
    pub hit: String,
    /// Whether the match is only watched (GLOSSARY: Watch): nobody plays it, bots take every seat, the local seat's with them — the menu's Watch rather than its Play. Never her sinking's: two matches that differ only in it sink alike.
    pub watch: bool,
    /// The folder the test fixtures lie in — its ships the fleet's test-only ones, its sinking/hits the hits a tool names; empty for none. No choice of the match's.
    pub fixtures: String,
    /// The ships and scenarios these choices have asked the fleet for, by name, kept by them and by every copy of them: the Godot game's loader hands out one ship a file, so two configs of the same choices play the very same ship (MatchConfig.ShareSinking).
    layouts: Arc<Mutex<IndexMap<String, Option<Arc<ShipLayout>>>>>,
    scenarios: Arc<Mutex<IndexMap<String, Option<Arc<SinkScenario>>>>>,
}

impl Default for MatchChoices {
    /// C#'s `new MatchChoices()`: every choice unmade, bonuses on.
    fn default() -> Self {
        MatchChoices {
            ship: String::new(),
            seats: 0,
            bot_tier: String::new(),
            seed_text: String::new(),
            fast: false,
            goal: String::new(),
            bonuses: true,
            scenario: String::new(),
            hit: String::new(),
            watch: false,
            fixtures: String::new(),
            layouts: Arc::new(Mutex::new(IndexMap::new())),
            scenarios: Arc::new(Mutex::new(IndexMap::new())),
        }
    }
}

impl MatchChoices {
    /// The goals by name (MatchRules.MatchGoal), as --goal and the menu's Survival name them.
    pub const LAST_STANDING: &str = "last_standing";

    pub const SURVIVAL: &str = "survival";

    /// The explicit hits a tool can name (--hit=NAME): the test fixtures', each a ship's NAME_HIT or any ship's HIT, under the fixtures' folder.
    pub const HITS: &str = "sinking/hits";

    /// The pace a player's match starts on — the menu's Fast sinking, and `make run`'s — unless they ask for the fast one: paced, her slow, realistic pace (Q20, amended 2026-10-26; fast from 2026-10-22 until then). Fast starts paced as well: the tools play the clock their transcripts are timed on.
    pub const PLAYERS_FAST: bool = false;

    /// The goals' names, in the order of their numbers.
    /// C#: `static readonly IReadOnlyList<string> Goals`.
    pub const GOALS: &'static [&str] = &[Self::LAST_STANDING, Self::SURVIVAL];

    /// C#'s `new MatchChoices()`.
    pub fn new() -> Self {
        MatchChoices::default()
    }

    /// Every choice by its name, in the order they are declared: what a copy copies and a replay keeps (ReplayFile) — where the Godot game lists its script's variables.
    pub fn fields(&self) -> Vec<(String, Variant)> {
        vec![
            ("ship".into(), Variant::from(self.ship.as_str())),
            ("seats".into(), Variant::from(self.seats)),
            ("bot_tier".into(), Variant::from(self.bot_tier.as_str())),
            ("seed_text".into(), Variant::from(self.seed_text.as_str())),
            ("fast".into(), Variant::from(self.fast)),
            ("goal".into(), Variant::from(self.goal.as_str())),
            ("bonuses".into(), Variant::from(self.bonuses)),
            ("scenario".into(), Variant::from(self.scenario.as_str())),
            ("hit".into(), Variant::from(self.hit.as_str())),
            ("watch".into(), Variant::from(self.watch)),
        ]
    }

    /// Makes the choice called a name a value; false, and nothing made, for a name there is no choice of or a value of another kind than that choice's.
    ///
    /// A Variant holds a whole number as C#'s `long`, so "seats" takes one in an int's range,
    /// as C#'s `int` and `long` cases do together.
    pub fn set(&mut self, field: &str, value: Variant) -> bool {
        match (field, value) {
            ("ship", Variant::String(text)) => self.ship = text,
            ("seats", Variant::Int(wide)) if i32::try_from(wide).is_ok() => {
                self.seats = wide as i32
            }
            ("bot_tier", Variant::String(text)) => self.bot_tier = text,
            ("seed_text", Variant::String(text)) => self.seed_text = text,
            ("fast", Variant::Bool(flag)) => self.fast = flag,
            ("goal", Variant::String(text)) => self.goal = text,
            ("bonuses", Variant::Bool(flag)) => self.bonuses = flag,
            ("scenario", Variant::String(text)) => self.scenario = text,
            ("hit", Variant::String(text)) => self.hit = text,
            ("watch", Variant::Bool(flag)) => self.watch = flag,
            _ => return false,
        }

        true
    }

    /// A copy of these choices with a text for their seed — blank to draw a new one.
    pub fn with_seed(&self, text: &str) -> MatchChoices {
        let mut copy = MatchChoices::new();
        for (field, value) in self.fields() {
            copy.set(&field, value);
        }

        copy.fixtures = self.fixtures.clone();
        copy.layouts = Arc::clone(&self.layouts);
        copy.scenarios = Arc::clone(&self.scenarios);
        copy.seed_text = text.to_string();
        copy
    }

    /// Whether these choices and others shape the same sinking under the match rules: the same ship, scenario, hit and pace — whatever their seeds, seats, tiers, goals and bonuses: bonuses never touch her sinking (D7).
    pub fn sinks_alike(&self, other: &MatchChoices, match_rules: &Arc<MatchRules>) -> bool {
        self.ship_name(match_rules) == other.ship_name(match_rules)
            && self.scenario == other.scenario
            && self.hit == other.hit
            && self.fast == other.fast
    }

    /// The ship they play on, by name: the one chosen, else the scenario's, else the match rules'.
    pub fn ship_name(&self, match_rules: &Arc<MatchRules>) -> String {
        if !self.ship.is_empty() {
            return self.ship.clone();
        }

        let of_scenario = self.fleet_of(match_rules).ship_of(&self.scenario);
        if !of_scenario.is_empty() {
            of_scenario
        } else {
            Fleet::name_of(match_rules.ship.as_ref().expect("the match rules' ship")).to_string()
        }
    }

    /// These choices with every unmade one but the seed made as the match rules make it: the data's ship (or the scenario's), seats — as near the data's as she takes —, bot tier and goal — what the menu starts from.
    pub fn filled(&mut self, match_rules: &Arc<MatchRules>) -> MatchChoices {
        let mut full = self.with_seed(&self.seed_text);
        full.ship = self.ship_name(match_rules);
        if self.seats == 0 {
            full.seats = match_rules.seats;
            if let Some(layout) = self.layout(match_rules, &full.ship) {
                full.seats = layout.seats_near(match_rules.seats);
            }
        }

        if self.bot_tier.is_empty() {
            full.bot_tier = match_rules.bot_tier.clone();
        }

        if self.goal.is_empty() {
            full.goal = Self::GOALS[match_rules.goal as usize].to_string();
        }

        full
    }

    /// Every reason these choices make no match under the match rules; empty when they make one. A blank seed is no problem: it is one still to be drawn.
    pub fn problems(&mut self, match_rules: &Arc<MatchRules>) -> Vec<String> {
        let mut found = Vec::new();
        let named = self.ship_name(match_rules);
        match self.layout(match_rules, &named) {
            None => found.push(format!(
                "ship: no ship called {named}; the fleet has {}",
                self.fleet_names(match_rules)
            )),
            Some(layout) => {
                if self.seats != 0
                    && (self.seats < layout.min_seats || self.seats > layout.max_seats)
                {
                    found.push(format!(
                        "seats: {named} takes {} to {} seats, not {}",
                        layout.min_seats, layout.max_seats, self.seats
                    ));
                }
            }
        }

        if !self.scenario.is_empty()
            && (self.setting(match_rules).is_none()
                || (!Self::is_file(&self.scenario)
                    && self.fleet_of(match_rules).ship_of(&self.scenario) != named))
        {
            found.push(format!(
                "scenario: {} is no scenario of {named}",
                self.scenario
            ));
        }

        if !self.hit.is_empty() && self.hit_of(match_rules, &named).is_none() {
            found.push(format!("hit: {} is not an IcebergHit", self.hit));
        }

        if !self.goal.is_empty() && !Self::GOALS.contains(&self.goal.as_str()) {
            found.push(format!(
                "goal: {} is no goal; one of {}",
                self.goal,
                Self::GOALS.join(", ")
            ));
        }

        found.extend(self.seed_problems());
        found
    }

    /// Why the seed as typed is no seed — not a whole number of 0 or more —; empty when it is one or is blank. What the command line's paths that play the seed alone (the server, the benches) refuse it on.
    pub fn seed_problems(&self) -> Vec<String> {
        let typed = self.seed_text.trim();
        if typed.is_empty() || self.seed_number() >= 0 {
            return Vec::new();
        }

        vec![format!("seed: {typed} is not a whole number of 0 or more")]
    }

    /// The seed as a number; -1 when it is blank, or no seed (SeedProblems).
    ///
    /// C#'s `long.TryParse` with a leading sign allowed: digits after an optional + or -,
    /// what Rust's `i64` parse takes too.
    pub fn seed_number(&self) -> i64 {
        match self.seed_text.trim().parse::<i64>() {
            Ok(number) if number >= 0 => number,
            _ => -1,
        }
    }

    /// The match these choices make under the match rules: every unmade choice the data's, and its bonus rules too, unless bonuses are off — then it has none, and no bonus ever comes —, and no seat played locally when they only watch. baked, when given, is the sinking they make, made already for another match drawn on choices that sink alike (SinksAlike): played as it is, so the two share its bake. Asking for one while they have problems, or before their seed is filled in, is an error, and null.
    /// C# defaults: baked = null.
    pub fn config(
        &mut self,
        match_rules: &Arc<MatchRules>,
        baked: Option<&Arc<SinkScenario>>,
    ) -> Option<Arc<MatchConfig>> {
        let mut found = self.problems(match_rules);
        if self.seed_text.trim().is_empty() {
            found.push("seed: blank, still to be drawn".into());
        }

        if !found.is_empty() {
            return None;
        }

        let full = self.filled(match_rules);
        let layout = self.layout(match_rules, &full.ship).expect("a ship");
        let mut sinking = Arc::clone(match_rules.sinking.as_ref().expect("the rules' sinking"));
        let theirs = match_rules.ship.as_ref().expect("the rules' ship");
        if !Arc::ptr_eq(&layout, theirs) {
            sinking = self
                .open_sea_of(match_rules, &full.ship)
                .expect("her open sea");
        }

        if !self.scenario.is_empty() {
            sinking = self.setting(match_rules).expect("the scenario");
        }

        if !self.hit.is_empty() {
            let mut copied = (*sinking.copy()).clone();
            copied.explicit_hit = self.hit_of(match_rules, &full.ship);
            sinking = Arc::new(copied);
        }

        if self.fast {
            sinking = MatchConfig::quickened(Some(&sinking), match_rules.fast_clock)
                .expect("a quickened scenario");
        }

        if let Some(baked) = baked {
            sinking = Arc::clone(baked);
        }

        let mut made = MatchConfig::new(
            &match_rules.data_root,
            self.seed_number(),
            full.seats,
            Arc::clone(match_rules.rules.as_ref().expect("the rules' brawl rules")),
            layout,
            sinking,
            Ticks::from_seconds(match_rules.countdown),
        );
        made.humans = if self.watch { 0 } else { match_rules.humans };
        made.bot_tier = full.bot_tier.clone();
        made.goal = MatchGoal::from_i32(Self::index_of(Self::GOALS, &full.goal)).expect("a goal");
        made.bonus_rules = if self.bonuses {
            match_rules.bonus_rules.clone()
        } else {
            None
        };
        Some(Arc::new(made))
    }

    /// The fleet of the match rules' Data folder, its test-only ships the fixtures'.
    fn fleet_of(&self, match_rules: &MatchRules) -> Fleet {
        if self.fixtures.is_empty() {
            Fleet::new(&match_rules.data_root, None)
        } else {
            let ships = Path::new(&self.fixtures).join(Fleet::SHIPS);
            Fleet::new(&match_rules.data_root, Some(&ships.to_string_lossy()))
        }
    }

    /// The ship called a name: the match rules' own when it is hers, else the Fleet's; null when there is none.
    ///
    /// C#'s fleet throws on a ship file that does not read; here that is a panic.
    fn layout(&self, match_rules: &MatchRules, named: &str) -> Option<Arc<ShipLayout>> {
        let theirs = match_rules.ship.as_ref().expect("the match rules' ship");
        if named == Fleet::name_of(theirs) {
            return Some(Arc::clone(theirs));
        }

        let kept = self.layouts.lock().expect("layouts").get(named).cloned();
        if let Some(layout) = kept {
            return layout;
        }

        let layout = self
            .fleet_of(match_rules)
            .layout(named)
            .unwrap_or_else(|error| panic!("ship {named}: {error}"))
            .map(Arc::new);
        self.layouts
            .lock()
            .expect("layouts")
            .insert(named.to_string(), layout.clone());
        layout
    }

    /// The open-sea scenario of the ship called a name, the fleet's, asked once.
    fn open_sea_of(&self, match_rules: &MatchRules, named: &str) -> Option<Arc<SinkScenario>> {
        let key = format!("{named}{}", Fleet::OPEN_SEA);
        let kept = self.scenarios.lock().expect("scenarios").get(&key).cloned();
        if let Some(sinking) = kept {
            return sinking;
        }

        let sinking = self
            .fleet_of(match_rules)
            .scenario(named)
            .unwrap_or_else(|error| panic!("scenario {key}: {error}"))
            .map(Arc::new);
        self.scenarios
            .lock()
            .expect("scenarios")
            .insert(key, sinking.clone());
        sinking
    }

    /// The scenario's sinking: one of the Fleet's by name, or a test fixture's by its file's path — an authored roll (the fixtures' sinking/rolling_over.json) a capture stages her on to look at her faces (SH32), never a match's.
    fn setting(&self, match_rules: &MatchRules) -> Option<Arc<SinkScenario>> {
        let kept = self
            .scenarios
            .lock()
            .expect("scenarios")
            .get(&self.scenario)
            .cloned();
        if let Some(sinking) = kept {
            return sinking;
        }

        let mut sinking = None;
        if !Self::is_file(&self.scenario) {
            sinking = self
                .fleet_of(match_rules)
                .setting(&self.scenario)
                .unwrap_or_else(|error| panic!("scenario {}: {error}", self.scenario))
                .map(Arc::new);
        } else if Path::new(&self.scenario).is_file() {
            let text = std::fs::read_to_string(&self.scenario)
                .unwrap_or_else(|error| panic!("{}: {error}", self.scenario));
            let value = Json::parse(&text).unwrap_or_else(|error| panic!("{error}"));
            if DataReader::class_of(&value) == "SinkScenario" {
                let root = if self.fixtures.is_empty() {
                    match_rules.data_root.clone()
                } else {
                    self.fixtures.clone()
                };
                let files = DataFiles::new(root);
                sinking = Some(Arc::new(
                    SinkingLoaders::read_sink_scenario(&value, &self.scenario, Some(&files))
                        .unwrap_or_else(|error| panic!("{error}")),
                ));
            }
        }

        self.scenarios
            .lock()
            .expect("scenarios")
            .insert(self.scenario.clone(), sinking.clone());
        sinking
    }

    /// The hit's IcebergHit: the file it gives, or by name one of Hits — the ship's own called a name, her fleet ship's for a test-only one (titanic_britannic strikes as titanic), then any ship's.
    fn hit_of(&self, match_rules: &MatchRules, named: &str) -> Option<Arc<IcebergHit>> {
        let mut path = PathBuf::from(&self.hit);
        if !self.hit.contains('/') {
            if self.fixtures.is_empty() {
                return None;
            }

            for owner in [
                named.to_string(),
                self.fleet_of(match_rules).ship_of(named),
                String::new(),
            ] {
                let file = if owner.is_empty() {
                    format!("{}.json", self.hit)
                } else {
                    format!("{owner}_{}.json", self.hit)
                };
                path = Path::new(&self.fixtures).join(Self::HITS).join(file);
                if path.is_file() {
                    break;
                }
            }
        }

        if !path.is_file() {
            return None;
        }

        let text = std::fs::read_to_string(&path).ok()?;
        let value = Json::parse(&text).unwrap_or_else(|error| panic!("{error}"));
        if DataReader::class_of(&value) != "IcebergHit" {
            return None;
        }

        let where_ = path.to_string_lossy();
        Some(Arc::new(
            SinkingLoaders::read_iceberg_hit(&value, &where_)
                .unwrap_or_else(|error| panic!("{error}")),
        ))
    }

    /// Whether a scenario is named by its file's path, not by its name in the fleet.
    fn is_file(scenario: &str) -> bool {
        scenario.ends_with(".json")
    }

    fn fleet_names(&self, match_rules: &MatchRules) -> String {
        self.fleet_of(match_rules).names().join(", ")
    }

    fn index_of(names: &[&str], name: &str) -> i32 {
        names
            .iter()
            .position(|candidate| *candidate == name)
            .map_or(-1, |index| index as i32)
    }
}
