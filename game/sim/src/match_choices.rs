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
//! Ported from the C# `MatchChoices.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::byte_cursor::Variant;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchRules;
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use indexmap::IndexMap;
use std::sync::Arc;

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
    layouts: IndexMap<String, Option<Arc<ShipLayout>>>,
    scenarios: IndexMap<String, Option<Arc<SinkScenario>>>,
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
    pub const GOALS: &'static [&str] = &[Self::LAST_STANDING, Self::SURVIVAL];

    /// Every choice by its name, in the order they are declared: what a copy copies and a replay keeps (ReplayFile) — where the Godot game lists its script's variables.
    pub fn fields(&self) -> Vec<(String, Variant)> {
        todo!()
    }

    /// Makes the choice called a name a value; false, and nothing made, for a name there is no choice of or a value of another kind than that choice's.
    pub fn set(&mut self, field: &str, value: Variant) -> bool {
        todo!()
    }

    /// A copy of these choices with a text for their seed — blank to draw a new one.
    pub fn with_seed(&self, text: &str) -> MatchChoices {
        todo!()
    }

    /// Whether these choices and others shape the same sinking under the match rules: the same ship, scenario, hit and pace — whatever their seeds, seats, tiers, goals and bonuses: bonuses never touch her sinking (D7).
    pub fn sinks_alike(&self, other: &MatchChoices, match_rules: &Arc<MatchRules>) -> bool {
        todo!()
    }

    /// The ship they play on, by name: the one chosen, else the scenario's, else the match rules'.
    pub fn ship_name(&self, match_rules: &Arc<MatchRules>) -> String {
        todo!()
    }

    /// These choices with every unmade one but the seed made as the match rules make it: the data's ship (or the scenario's), seats — as near the data's as she takes —, bot tier and goal — what the menu starts from.
    pub fn filled(&mut self, match_rules: &Arc<MatchRules>) -> MatchChoices {
        todo!()
    }

    /// Every reason these choices make no match under the match rules; empty when they make one. A blank seed is no problem: it is one still to be drawn.
    pub fn problems(&mut self, match_rules: &Arc<MatchRules>) -> Vec<String> {
        todo!()
    }

    /// Why the seed as typed is no seed — not a whole number of 0 or more —; empty when it is one or is blank. What the command line's paths that play the seed alone (the server, the benches) refuse it on.
    pub fn seed_problems(&self) -> Vec<String> {
        todo!()
    }

    /// The seed as a number; -1 when it is blank, or no seed (SeedProblems).
    pub fn seed_number(&self) -> i64 {
        todo!()
    }

    /// The match these choices make under the match rules: every unmade choice the data's, and its bonus rules too, unless bonuses are off — then it has none, and no bonus ever comes —, and no seat played locally when they only watch. baked, when given, is the sinking they make, made already for another match drawn on choices that sink alike (SinksAlike): played as it is, so the two share its bake. Asking for one while they have problems, or before their seed is filled in, is an error, and null.
    /// C# defaults: baked = null.
    pub fn config(
        &mut self,
        match_rules: &Arc<MatchRules>,
        baked: Option<&Arc<SinkScenario>>,
    ) -> Option<Arc<MatchConfig>> {
        todo!()
    }
}
