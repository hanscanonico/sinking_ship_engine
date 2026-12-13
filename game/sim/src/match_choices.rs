//! The only place an unmade choice is filled with the match data's; never draws a seed.

use crate::byte_cursor::Variant;
use crate::crowd;
use crate::data::data_files::DataFiles;
use crate::data::data_reader::DataReader;
use crate::data::json::Json;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::fleet::Fleet;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchRules;
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::ticks::Ticks;
use indexmap::IndexMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Empty strings and 0 mean the match data's choice.
#[derive(Clone, Debug)]
pub struct MatchChoices {
    pub ship: String,
    pub seats: i32,
    /// A BotProfile under Data/bots/, by file name.
    pub bot_tier: String,
    /// A whole number of 0 or more, or blank for one still to be drawn.
    pub seed_text: String,
    /// Her sinking on the match data's fast_clock (MatchConfig.Quickened).
    pub fast: bool,
    pub bonuses: bool,
    /// By name (names her ship when `ship` does not) or a fixture's file; command line only.
    pub scenario: String,
    /// Past the must-sink rule: a file, or a name among HITS (hers first); command line only.
    pub hit: String,
    /// Bots take every seat; never touches her sinking.
    pub watch: bool,
    /// 64 to 128 seats, crowded round her spawns (ADR 0006); kept so a crowd's replay plays.
    pub crowd: bool,
    /// Test-only ships and named hits; no choice of the match's and in no replay.
    pub fixtures: String,
    /// Shared by copies, so alike choices play the very same ship (MatchConfig.ShareSinking).
    layouts: Arc<Mutex<IndexMap<String, Option<Arc<ShipLayout>>>>>,
    scenarios: Arc<Mutex<IndexMap<String, Option<Arc<SinkScenario>>>>>,
}

impl Default for MatchChoices {
    fn default() -> Self {
        MatchChoices {
            ship: String::new(),
            seats: 0,
            bot_tier: String::new(),
            seed_text: String::new(),
            fast: false,
            bonuses: true,
            scenario: String::new(),
            hit: String::new(),
            watch: false,
            crowd: false,
            fixtures: String::new(),
            layouts: Arc::new(Mutex::new(IndexMap::new())),
            scenarios: Arc::new(Mutex::new(IndexMap::new())),
        }
    }
}

impl MatchChoices {
    /// Under the fixtures: a ship's NAME_HIT.json or any ship's HIT.json (--hit=NAME).
    pub const HITS: &str = "sinking/hits";

    /// Her slow, realistic pace; the tools play the clock their transcripts are timed on.
    pub const PLAYERS_FAST: bool = false;

    pub fn new() -> Self {
        MatchChoices::default()
    }

    /// What a copy copies and a replay keeps (ReplayFile), in declared order.
    pub fn fields(&self) -> Vec<(String, Variant)> {
        vec![
            ("ship".into(), Variant::from(self.ship.as_str())),
            ("seats".into(), Variant::from(self.seats)),
            ("bot_tier".into(), Variant::from(self.bot_tier.as_str())),
            ("seed_text".into(), Variant::from(self.seed_text.as_str())),
            ("fast".into(), Variant::from(self.fast)),
            ("bonuses".into(), Variant::from(self.bonuses)),
            ("scenario".into(), Variant::from(self.scenario.as_str())),
            ("hit".into(), Variant::from(self.hit.as_str())),
            ("watch".into(), Variant::from(self.watch)),
            ("crowd".into(), Variant::from(self.crowd)),
        ]
    }

    /// False, nothing made, for no such choice or a value of another kind.
    pub fn set(&mut self, field: &str, value: Variant) -> bool {
        match (field, value) {
            ("ship", Variant::String(text)) => self.ship = text,
            ("seats", Variant::Int(wide)) if i32::try_from(wide).is_ok() => {
                self.seats = wide as i32;
            }
            ("bot_tier", Variant::String(text)) => self.bot_tier = text,
            ("seed_text", Variant::String(text)) => self.seed_text = text,
            ("fast", Variant::Bool(flag)) => self.fast = flag,
            ("bonuses", Variant::Bool(flag)) => self.bonuses = flag,
            ("scenario", Variant::String(text)) => self.scenario = text,
            ("hit", Variant::String(text)) => self.hit = text,
            ("watch", Variant::Bool(flag)) => self.watch = flag,
            ("crowd", Variant::Bool(flag)) => self.crowd = flag,
            _ => return false,
        }

        true
    }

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

    pub fn sinks_alike(&self, other: &MatchChoices, match_rules: &Arc<MatchRules>) -> bool {
        self.ship_name(match_rules) == other.ship_name(match_rules)
            && self.scenario == other.scenario
            && self.hit == other.hit
            && self.fast == other.fast
    }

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

    /// Every unmade choice but the seed made; seats as near the data's as she takes.
    pub fn filled(&mut self, match_rules: &Arc<MatchRules>) -> MatchChoices {
        let mut full = self.with_seed(&self.seed_text);
        full.ship = self.ship_name(match_rules);
        if self.seats == 0 {
            full.seats = match_rules.seats;
            if let Ok(Some(layout)) = self.layout(match_rules, &full.ship) {
                full.seats = layout.seats_near(match_rules.seats);
            }
        }

        if self.bot_tier.is_empty() {
            full.bot_tier = match_rules.bot_tier.clone();
        }

        full
    }

    /// A blank seed is no problem: it is one still to be drawn.
    pub fn problems(&mut self, match_rules: &Arc<MatchRules>) -> Vec<String> {
        let mut found = Vec::new();
        let named = self.ship_name(match_rules);
        match self.layout(match_rules, &named) {
            Err(error) => found.push(format!("ship: {named} does not read: {error}")),
            Ok(None) => found.push(format!(
                "ship: no ship called {named}; the fleet has {}",
                self.fleet_names(match_rules)
            )),
            Ok(Some(layout)) => {
                if self.crowd {
                    found.extend(self.crowd_problems(match_rules, &named, &layout));
                } else if self.seats != 0
                    && (self.seats < layout.min_seats || self.seats > layout.max_seats)
                {
                    found.push(format!(
                        "seats: {named} takes {} to {} seats, not {}",
                        layout.min_seats, layout.max_seats, self.seats
                    ));
                }

                let theirs = match_rules.ship.as_ref().expect("the match rules' ship");
                if self.scenario.is_empty() && !Arc::ptr_eq(&layout, theirs) {
                    match self.open_sea_of(match_rules, &named) {
                        Ok(Some(_)) => {}
                        Ok(None) => found.push(format!("ship: {named} has no open sea")),
                        Err(error) => {
                            found.push(format!("ship: {named}'s open sea does not read: {error}"));
                        }
                    }
                }
            }
        }

        if !self.bot_tier.is_empty() && !self.has_tier(match_rules) {
            found.push(format!("bot_tier: no tier called {}", self.bot_tier));
        }

        if !self.scenario.is_empty() {
            match self.setting(match_rules) {
                Err(error) => found.push(format!(
                    "scenario: {} does not read: {error}",
                    self.scenario
                )),
                Ok(made) => {
                    if made.is_none()
                        || (!Self::is_file(&self.scenario)
                            && self.fleet_of(match_rules).ship_of(&self.scenario) != named)
                    {
                        found.push(format!(
                            "scenario: {} is no scenario of {named}",
                            self.scenario
                        ));
                    }
                }
            }
        }

        if !self.hit.is_empty() {
            match self.hit_of(match_rules, &named) {
                Err(error) => found.push(format!("hit: {} does not read: {error}", self.hit)),
                Ok(None) => found.push(format!("hit: {} is not an IcebergHit", self.hit)),
                Ok(Some(_)) => {}
            }
        }

        found.extend(self.seed_problems());
        found
    }

    fn crowd_problems(
        &self,
        match_rules: &MatchRules,
        named: &str,
        layout: &ShipLayout,
    ) -> Vec<String> {
        if !(crowd::FEWEST..=crowd::MOST).contains(&self.seats) {
            return vec![format!(
                "seats: a crowd is {} to {} seats, not {}",
                crowd::FEWEST,
                crowd::MOST,
                self.seats
            )];
        }

        let rules = match_rules.rules.as_ref().expect("the rules' brawl rules");
        if crowd::crowded(layout, self.seats, rules).is_none() {
            return vec![format!(
                "seats: {named}'s decks have no room for a crowd of {}",
                self.seats
            )];
        }

        Vec::new()
    }

    /// What the server and the benches, playing the seed alone, refuse it on.
    pub fn seed_problems(&self) -> Vec<String> {
        let typed = self.seed_text.trim();
        if typed.is_empty() || self.seed_number() >= 0 {
            return Vec::new();
        }

        vec![format!("seed: {typed} is not a whole number of 0 or more")]
    }

    /// -1 when blank or no seed (SeedProblems).
    pub fn seed_number(&self) -> i64 {
        match self.seed_text.trim().parse::<i64>() {
            Ok(number) if number >= 0 => number,
            _ => -1,
        }
    }

    /// `baked`: a sinking of another match whose choices sink alike (SinksAlike), shared.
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

        // Problems() read each of these: none fails but for a file changed since.
        let full = self.filled(match_rules);
        let layout = self.layout(match_rules, &full.ship).ok().flatten()?;
        let mut sinking = Arc::clone(match_rules.sinking.as_ref().expect("the rules' sinking"));
        let theirs = match_rules.ship.as_ref().expect("the rules' ship");
        if !Arc::ptr_eq(&layout, theirs) && self.scenario.is_empty() {
            sinking = self.open_sea_of(match_rules, &full.ship).ok().flatten()?;
        }

        if !self.scenario.is_empty() {
            sinking = self.setting(match_rules).ok().flatten()?;
        }

        if !self.hit.is_empty() {
            let mut copied = (*sinking.copy()).clone();
            copied.explicit_hit = self.hit_of(match_rules, &full.ship).ok().flatten();
            sinking = Arc::new(copied);
        }

        if self.fast {
            sinking = MatchConfig::quickened(Some(&sinking), match_rules.fast_clock)
                .expect("a quickened scenario");
        }

        if let Some(baked) = baked {
            sinking = Arc::clone(baked);
        }

        let seats = if self.crowd {
            layout.max_seats
        } else {
            full.seats
        };
        let mut made = MatchConfig::new(
            &match_rules.data_root,
            self.seed_number(),
            seats,
            Arc::clone(match_rules.rules.as_ref().expect("the rules' brawl rules")),
            layout,
            sinking,
            Ticks::from_seconds(match_rules.countdown),
        );
        made.humans = if self.watch { 0 } else { match_rules.humans };
        made.bot_tier = full.bot_tier.clone();
        made.bonus_rules = if self.bonuses {
            match_rules.bonus_rules.clone()
        } else {
            None
        };
        if self.crowd {
            // Her match at her own most seats, then crowded, as the menu makes a crowd's.
            made = crowd::crowd_config(&made, full.seats)?;
        }

        Some(Arc::new(made))
    }

    fn fleet_of(&self, match_rules: &MatchRules) -> Fleet {
        if self.fixtures.is_empty() {
            Fleet::new(&match_rules.data_root, None)
        } else {
            let ships = Path::new(&self.fixtures).join(Fleet::SHIPS);
            Fleet::new(&match_rules.data_root, Some(&ships.to_string_lossy()))
        }
    }

    /// An error where her file does not read (C#'s fleet throws).
    pub fn layout(
        &self,
        match_rules: &MatchRules,
        named: &str,
    ) -> Result<Option<Arc<ShipLayout>>, String> {
        let theirs = match_rules.ship.as_ref().expect("the match rules' ship");
        if named == Fleet::name_of(theirs) {
            return Ok(Some(Arc::clone(theirs)));
        }

        let kept = self.layouts.lock().expect("layouts").get(named).cloned();
        if let Some(layout) = kept {
            return Ok(layout);
        }

        let layout = self
            .fleet_of(match_rules)
            .layout(named)
            .map_err(|error| error.to_string())?
            .map(Arc::new);
        self.layouts
            .lock()
            .expect("layouts")
            .insert(named.to_string(), layout.clone());
        Ok(layout)
    }

    fn open_sea_of(
        &self,
        match_rules: &MatchRules,
        named: &str,
    ) -> Result<Option<Arc<SinkScenario>>, String> {
        let key = format!("{named}{}", Fleet::OPEN_SEA);
        let kept = self.scenarios.lock().expect("scenarios").get(&key).cloned();
        if let Some(sinking) = kept {
            return Ok(sinking);
        }

        let sinking = self
            .fleet_of(match_rules)
            .scenario(named)
            .map_err(|error| error.to_string())?
            .map(Arc::new);
        self.scenarios
            .lock()
            .expect("scenarios")
            .insert(key, sinking.clone());
        Ok(sinking)
    }

    /// A fixture's file is an authored roll a capture stages her on, never a match's.
    fn setting(&self, match_rules: &MatchRules) -> Result<Option<Arc<SinkScenario>>, String> {
        let kept = self
            .scenarios
            .lock()
            .expect("scenarios")
            .get(&self.scenario)
            .cloned();
        if let Some(sinking) = kept {
            return Ok(sinking);
        }

        let mut sinking = None;
        if !Self::is_file(&self.scenario) {
            if Self::is_plain(&self.scenario) {
                sinking = self
                    .fleet_of(match_rules)
                    .setting(&self.scenario)
                    .map_err(|error| error.to_string())?
                    .map(Arc::new);
            }
        } else if !self.fixtures.is_empty() && Path::new(&self.scenario).is_file() {
            let text = std::fs::read_to_string(&self.scenario)
                .map_err(|error| format!("{}: {error}", self.scenario))?;
            let value = Json::parse(&text).map_err(|error| error.to_string())?;
            if DataReader::class_of(&value) == "SinkScenario" {
                let files = DataFiles::new(self.fixtures.clone());
                sinking = Some(Arc::new(
                    SinkingLoaders::read_sink_scenario(&value, &self.scenario, Some(&files))
                        .map_err(|error| error.to_string())?,
                ));
            }
        }

        self.scenarios
            .lock()
            .expect("scenarios")
            .insert(self.scenario.clone(), sinking.clone());
        Ok(sinking)
    }

    /// Hers, then her fleet ship's (titanic_britannic strikes as titanic), then any ship's.
    fn hit_of(
        &self,
        match_rules: &MatchRules,
        named: &str,
    ) -> Result<Option<Arc<IcebergHit>>, String> {
        if self.fixtures.is_empty() {
            return Ok(None);
        }

        let mut path = PathBuf::from(&self.hit);
        if !self.hit.contains('/') {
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
            return Ok(None);
        }

        let Ok(text) = std::fs::read_to_string(&path) else {
            return Ok(None);
        };
        let value = Json::parse(&text).map_err(|error| error.to_string())?;
        if DataReader::class_of(&value) != "IcebergHit" {
            return Ok(None);
        }

        let where_ = path.to_string_lossy();
        SinkingLoaders::read_iceberg_hit(&value, &where_)
            .map(|hit| Some(Arc::new(hit)))
            .map_err(|error| error.to_string())
    }

    fn is_file(scenario: &str) -> bool {
        scenario.ends_with(".json")
    }

    /// No path out of the folder it is looked for in.
    pub fn is_plain(name: &str) -> bool {
        !name.is_empty()
            && name
                .chars()
                .all(|glyph| glyph.is_ascii_alphanumeric() || glyph == '_' || glyph == '-')
    }

    /// BotProfile.ForTier.
    fn has_tier(&self, match_rules: &MatchRules) -> bool {
        Self::is_plain(&self.bot_tier)
            && Path::new(&match_rules.data_root)
                .join("bots")
                .join(format!("{}.json", self.bot_tier))
                .is_file()
    }

    fn fleet_names(&self, match_rules: &MatchRules) -> String {
        self.fleet_of(match_rules).names().join(", ")
    }
}
