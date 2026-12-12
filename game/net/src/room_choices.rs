//! A room's match as its host chose it (ADR 0118 item 3): the offline game's `MatchChoices` as
//! they travel in CHOICES, ROSTER and BEGIN, and what a server offers of them (`RoomOffer`).

// Both ends make the match of a room's choices as the offline menu makes it, through
// `MatchChoices::config` on BEGIN's seed; the client holds its config to BEGIN's match hash.

// A host's choices are hostile input: a ship the server read at its start (its fleet's, or its
// match rules' own), one of her scenarios, a bot tier of its data, seats she takes and no fewer
// than the room's players; never a crowd. A name is looked up in lists, never made a path.

// The time of day only travels: each end draws it, and no digest knows it.

use crate::server_rules::ServerRules;
use indexmap::IndexMap;
use sim::ai::bot_profile::BotProfile;
use sim::fleet::Fleet;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use std::path::Path;
use std::sync::Arc;

/// What a room's match is played as: the online part of `MatchChoices`. Its seed is the
/// server's to draw, whether each member watches is their own (WATCH), and no hit travels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomChoices {
    /// The ship by name; "" for the scenario's, else the match rules' own.
    pub ship: String,
    /// One of her scenarios by name; "" for her open sea.
    pub scenario: String,
    /// A bot tier of the data by name; "" for the match rules'.
    pub bot_tier: String,
    /// The seat count, bots on those nobody plays; 0 for as near the match rules' as she takes.
    pub seats: i32,
    /// Her sinking on the match data's fast_clock.
    pub fast: bool,
    /// Whether bonuses come aboard as the match data's bonus rules bring them.
    pub bonuses: bool,
    /// A crowd's seats (ADR 0006): a host may ask, and the server refuses it, as none plays
    /// online.
    pub crowd: bool,
    /// The time of day every member draws the match in, by its code (`TIMES`).
    pub time: String,
}

/// The times of day by their codes, as `drawing::dusk::CODES` (a test holds them alike).
pub const TIMES: [&str; 3] = ["afternoon", "dusk", "night"];

/// Whether a name may travel and be looked up: a plain name (`MatchChoices::is_plain`) of
/// `RoomChoices::NAME_LENGTH` at most.
pub fn is_name(name: &str) -> bool {
    name.len() <= RoomChoices::NAME_LENGTH && MatchChoices::is_plain(name)
}

impl Default for RoomChoices {
    /// Every choice unmade, bonuses on, as `MatchChoices::new()`.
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
    /// The longest name (ship, scenario, bot tier) that travels.
    pub const NAME_LENGTH: usize = 32;

    /// The online part of a player's choices, as the offline menu picks them.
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

    /// The match rules' own match at a server's pace, bonuses and time of day: a room's until
    /// its host chooses, and a quick game's but for its ship.
    pub fn standard(server_rules: &ServerRules) -> RoomChoices {
        RoomChoices {
            fast: server_rules.fast,
            bonuses: server_rules.bonuses,
            time: server_rules.time_of_day.clone(),
            ..RoomChoices::default()
        }
    }

    /// The offline game's choices of these, on a seed, made over `over`: a `MatchChoices` whose
    /// ships and scenarios, read once, every match made over it shares.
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

    /// The match these choices make on a seed under the match rules, as the offline menu makes
    /// it; why not, where they make none or name a time of day not drawn.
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

/// What a server's rooms may play: the ships, scenarios and bot tiers it read at its start. It
/// checks a host's choices, and makes the match of a room's.
pub struct RoomOffer {
    match_rules: Arc<MatchRules>,
    /// The fleet's ships by name, the match rules' own among them.
    ships: Vec<String>,
    /// The scenarios of the data's `sinking` folder, each a plain name of one of the ships.
    scenarios: Vec<String>,
    /// Tier → its profile, each read without a problem.
    profiles: IndexMap<String, Arc<BotProfile>>,
    /// What every config is made over: each ship and scenario read once.
    over: MatchChoices,
}

impl RoomOffer {
    /// What a match rules' data offers: its fleet, the match rules' ship, its bot tiers.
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

    /// The ships a room may play, by name.
    pub fn ships(&self) -> &[String] {
        &self.ships
    }

    /// A bot tier's profile; `None` for a tier the data has none of, or one with problems.
    pub fn profile(&self, tier: &str) -> Option<Arc<BotProfile>> {
        self.profiles.get(tier).cloned()
    }

    /// The match a room's choices make on a seed, as both ends make it.
    pub fn config(
        &self,
        choices: &RoomChoices,
        match_seed: i64,
    ) -> Result<Arc<MatchConfig>, String> {
        choices.config(&self.match_rules, &self.over, match_seed)
    }

    /// Choices asked for a room of so many players, every unmade one made (the ship, her
    /// seats, the bot tier); why not, where the server plays no such match.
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

    /// The name of the match rules' own ship.
    fn own_ship(match_rules: &MatchRules) -> String {
        match_rules
            .ship
            .as_ref()
            .map(|ship| Fleet::name_of(ship).to_string())
            .unwrap_or_default()
    }

    /// The ship a scenario is of, as the fleet names it ("" for none); the match rules' own for
    /// no scenario.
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

    /// Whether a name is one of a ship's scenarios, as read at the start.
    fn is_scenario_of(&self, scenario: &str, ship: &str) -> bool {
        self.scenarios.iter().any(|known| known == scenario) && self.ship_of(scenario) == ship
    }

    /// The scenarios of the data's `sinking` folder, by name, that are a ship's of these.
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
