//! A room's match as its host chose it (ADR 0118 item 3); a host's choices are hostile input.

use crate::server_rules::ServerRules;
use indexmap::IndexMap;
use sim::ai::bot_profile::BotProfile;
use sim::fleet::Fleet;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use std::path::Path;
use std::sync::Arc;

/// The online part of `MatchChoices`: the seed is the server's, watching each member's, no hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomChoices {
    /// "" for the scenario's, else the match rules' own.
    pub ship: String,
    /// "" for her open sea.
    pub scenario: String,
    /// "" for the match rules'.
    pub bot_tier: String,
    /// Bots on those nobody plays; 0 for as near the match rules' as she takes.
    pub seats: i32,
    /// Her sinking on the match data's fast_clock.
    pub fast: bool,
    pub bonuses: bool,
    /// ADR 0006: a host may ask, and the server refuses it, as none plays online.
    pub crowd: bool,
    /// Only travels: each end draws it, and no digest knows it.
    pub time: String,
}

/// As `drawing::dusk::CODES` (a test holds them alike).
pub const TIMES: [&str; 3] = ["afternoon", "dusk", "night"];

/// A name is looked up in lists, never made a path.
pub fn is_name(name: &str) -> bool {
    name.len() <= RoomChoices::NAME_LENGTH && MatchChoices::is_plain(name)
}

impl Default for RoomChoices {
    /// As `MatchChoices::new()`.
    fn default() -> Self {
        RoomChoices {
            ship: String::new(),
            scenario: String::new(),
            bot_tier: String::new(),
            seats: 0,
            fast: false,
            bonuses: true,
            crowd: false,
            time: TIMES[0].to_string(),
        }
    }
}

impl RoomChoices {
    pub const NAME_LENGTH: usize = 32;

    pub fn of(choices: &MatchChoices) -> RoomChoices {
        RoomChoices {
            ship: choices.ship.clone(),
            scenario: choices.scenario.clone(),
            bot_tier: choices.bot_tier.clone(),
            seats: choices.seats,
            fast: choices.fast,
            bonuses: choices.bonuses,
            crowd: choices.crowd,
            ..RoomChoices::default()
        }
    }

    /// A room's until its host chooses, and a quick game's but for its ship.
    pub fn standard(server_rules: &ServerRules) -> RoomChoices {
        RoomChoices {
            fast: server_rules.fast,
            bonuses: server_rules.bonuses,
            time: server_rules.time_of_day.clone(),
            ..RoomChoices::default()
        }
    }

    /// Made over `over`, whose ships and scenarios, read once, every match shares.
    pub fn choices(&self, over: &MatchChoices, match_seed: i64) -> MatchChoices {
        let mut made = over.with_seed(&match_seed.to_string());
        made.ship.clone_from(&self.ship);
        made.scenario.clone_from(&self.scenario);
        made.bot_tier.clone_from(&self.bot_tier);
        made.seats = self.seats;
        made.fast = self.fast;
        made.bonuses = self.bonuses;
        made.crowd = self.crowd;
        made.watch = false;
        made.hit.clear();
        made
    }

    /// As the offline menu makes it; the client holds it to BEGIN's match hash.
    pub fn config(
        &self,
        match_rules: &Arc<MatchRules>,
        over: &MatchChoices,
        match_seed: i64,
    ) -> Result<Arc<MatchConfig>, String> {
        if !TIMES.contains(&self.time.as_str()) {
            return Err(format!("no time of day called {}", self.time));
        }

        let mut made = self.choices(over, match_seed);
        let problems = made.problems(match_rules);
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }

        let config = made
            .config(match_rules, None)
            .ok_or_else(|| "no match of these choices".to_string())?;
        let problems = config.problems();
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }

        Ok(config)
    }
}

/// What a server's rooms may play: the ships, scenarios and bot tiers it read at its start.
pub struct RoomOffer {
    match_rules: Arc<MatchRules>,
    /// The match rules' own among them.
    ships: Vec<String>,
    scenarios: Vec<String>,
    /// Each read without a problem.
    profiles: IndexMap<String, Arc<BotProfile>>,
    /// Each ship and scenario read once.
    over: MatchChoices,
}

impl RoomOffer {
    pub fn new(match_rules: &Arc<MatchRules>) -> RoomOffer {
        let mut ships = Fleet::new(&match_rules.data_root, None).names();
        let own = Self::own_ship(match_rules);
        if !own.is_empty() && !ships.contains(&own) {
            ships.push(own);
        }

        let mut tiers = BotProfile::tiers(&match_rules.data_root).unwrap_or_default();
        if !tiers.contains(&match_rules.bot_tier) {
            tiers.push(match_rules.bot_tier.clone());
        }

        let scenarios = Self::scenarios_of(match_rules, &ships);
        let mut profiles = IndexMap::new();
        for tier in tiers {
            if let Ok(Some(profile)) = BotProfile::for_tier(&match_rules.data_root, &tier) {
                if profile.problems().is_empty() {
                    profiles.insert(tier, Arc::new(profile));
                }
            }
        }

        RoomOffer {
            match_rules: Arc::clone(match_rules),
            ships,
            scenarios,
            profiles,
            over: MatchChoices::new(),
        }
    }

    pub fn ships(&self) -> &[String] {
        &self.ships
    }

    /// `None` for a tier the data has none of, or one with problems.
    pub fn profile(&self, tier: &str) -> Option<Arc<BotProfile>> {
        self.profiles.get(tier).cloned()
    }

    pub fn config(
        &self,
        choices: &RoomChoices,
        match_seed: i64,
    ) -> Result<Arc<MatchConfig>, String> {
        choices.config(&self.match_rules, &self.over, match_seed)
    }

    /// Every unmade choice made; why not, where the server plays no such match.
    pub fn check(&self, asked: &RoomChoices, players: i32) -> Result<RoomChoices, String> {
        if asked.crowd {
            return Err("a crowd plays offline only".to_string());
        }

        let mut filled = asked.clone();
        if filled.ship.is_empty() {
            filled.ship = self.ship_of(&filled.scenario);
        }

        if !self.ships.contains(&filled.ship) {
            return Err(format!("no ship called {}", filled.ship));
        }

        if !filled.scenario.is_empty() && !self.is_scenario_of(&filled.scenario, &filled.ship) {
            return Err(format!(
                "{} is no scenario of {}",
                filled.scenario, filled.ship
            ));
        }

        if filled.bot_tier.is_empty() {
            filled.bot_tier.clone_from(&self.match_rules.bot_tier);
        }

        if filled.time.is_empty() {
            filled.time = TIMES[0].to_string();
        }

        if !TIMES.contains(&filled.time.as_str()) {
            return Err(format!("no time of day called {}", filled.time));
        }

        if !self.profiles.contains_key(&filled.bot_tier) {
            return Err(format!("no bot tier called {}", filled.bot_tier));
        }

        let layout = self
            .over
            .layout(&self.match_rules, &filled.ship)
            .ok()
            .flatten()
            .ok_or_else(|| format!("{} does not read", filled.ship))?;
        if filled.seats == 0 {
            filled.seats = layout.seats_near(self.match_rules.seats);
        }

        if filled.seats < layout.min_seats || filled.seats > layout.max_seats.min(0xFF) {
            return Err(format!(
                "{} takes {} to {} seats, not {}",
                filled.ship, layout.min_seats, layout.max_seats, filled.seats
            ));
        }

        if filled.seats < players {
            return Err(format!("{} seats for {players} players", filled.seats));
        }

        let problems = filled.choices(&self.over, 0).problems(&self.match_rules);
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }

        Ok(filled)
    }

    fn own_ship(match_rules: &MatchRules) -> String {
        match_rules
            .ship
            .as_ref()
            .map(|ship| Fleet::name_of(ship).to_string())
            .unwrap_or_default()
    }

    /// "" for none; the match rules' own for no scenario.
    fn ship_of(&self, scenario: &str) -> String {
        if scenario.is_empty() {
            return Self::own_ship(&self.match_rules);
        }

        self.ships
            .iter()
            .find(|ship| scenario.starts_with(&format!("{ship}_")))
            .cloned()
            .unwrap_or_default()
    }

    fn is_scenario_of(&self, scenario: &str, ship: &str) -> bool {
        self.scenarios.iter().any(|known| known == scenario) && self.ship_of(scenario) == ship
    }

    fn scenarios_of(match_rules: &MatchRules, ships: &[String]) -> Vec<String> {
        let folder = Path::new(&match_rules.data_root).join(Fleet::SCENARIOS);
        let Ok(entries) = std::fs::read_dir(folder) else {
            return Vec::new();
        };

        let mut scenarios: Vec<String> = entries
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let json = path
                    .extension()
                    .is_some_and(|extension| extension == "json");
                let name = path.file_stem()?.to_str()?.to_string();
                (json && path.is_file() && is_name(&name)).then_some(name)
            })
            .filter(|name| {
                ships
                    .iter()
                    .any(|ship| name.starts_with(&format!("{ship}_")))
            })
            .collect();
        scenarios.sort();
        scenarios
    }
}
