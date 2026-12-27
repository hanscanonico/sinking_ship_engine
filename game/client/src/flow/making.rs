//! The matches made of the choices, and what is made ahead of them.

use super::{Effect, Flow, OnMatch, State};
use crate::match_loop::{Control, Recording};
use crate::match_start::{Kind, Order};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_setup::MatchSetup;
use sim::sink_scenario::SinkScenario;
use std::sync::Arc;

impl Flow {
    /// To draw behind the menu; a seed of 1 where none is typed.
    pub fn menu_ship(&self) -> Vec<Effect> {
        let mut choices = self.menu.picked(false);
        if choices.seed_text.trim().is_empty() {
            choices = choices.with_seed("1");
        }
        config_of(&self.rules, &self.here(&choices))
            .map(|config| vec![Effect::ShowShip(config)])
            .unwrap_or_default()
    }

    pub fn config_over(&self, choices: &MatchChoices) -> Result<Arc<MatchConfig>, String> {
        config_of(&self.rules, &self.here(choices))
    }

    /// She is struck `seconds` into the match, by the hit her own data says is sure to sink her.
    pub fn struck_config(
        &self,
        choices: &MatchChoices,
        seconds: f64,
    ) -> Result<Arc<MatchConfig>, String> {
        let mut here = self.here(choices);
        let plain = config_of(&self.rules, &here)?;
        let sure = (plain.ship.structure.as_ref()).and_then(|s| s.sure_hit.as_ref());
        let mut hit = sure.ok_or("she has no sure hit")?.copy();
        Arc::make_mut(&mut hit).moment = seconds;
        let mut scenario = SinkScenario::clone(&plain.scenario.copy());
        scenario.explicit_hit = Some(hit);
        here.config(&self.rules, Some(&Arc::new(scenario)))
            .ok_or_else(|| "no match of these choices".to_string())
    }

    /// Over the ships read already (`Flow::fleet`).
    pub(super) fn here(&self, choices: &MatchChoices) -> MatchChoices {
        let mut here = self.fleet.with_seed("");
        for (field, value) in choices.fields() {
            here.set(&field, value);
        }
        here.fixtures = choices.fixtures.clone();
        here
    }

    /// The match Play (or Play again) would make now, its sinking baked ahead (ADR 0088).
    pub(super) fn bake_ahead(&mut self) -> Vec<Effect> {
        let choices = match (self.state, &self.last) {
            (State::Menu, _) => self.menu.picked(false),
            (State::Results, Some(last)) if self.kind().is_some_and(Kind::rematches) => {
                last.with_seed("")
            }
            _ => return Vec::new(),
        };
        let choices = if choices.seed_text.trim().is_empty() {
            choices.with_seed(&self.next_seed().to_string())
        } else {
            choices
        };
        let Ok(mut config) = config_of(&self.rules, &self.here(&choices)) else {
            return Vec::new();
        };
        if let (Some(ahead), Some(mine)) = (&self.ahead, Arc::get_mut(&mut config)) {
            if mine.share_sinking(Some(ahead)) {
                return Vec::new();
            }
        }
        // Her rule begun here, so that the match Play makes takes it however soon it comes.
        if config.choosing().is_none() {
            self.ahead = None;
            return Vec::new();
        }
        self.ahead = Some(Arc::clone(&config));
        vec![Effect::BakeAhead(config)]
    }

    /// `--play`: seat 0, no choices kept for Again.
    pub fn play_config(&mut self, config: Arc<MatchConfig>) -> Vec<Effect> {
        self.start(config, 0, false, None)
    }

    pub(super) fn play(&mut self, choices: MatchChoices, rematch: bool) -> Vec<Effect> {
        let choices = if choices.seed_text.trim().is_empty() {
            let seed = self.draw_seed();
            choices.with_seed(&seed.to_string())
        } else {
            choices
        };
        let mut config = match config_of(&self.rules, &self.here(&choices)) {
            Ok(config) => config,
            Err(why) => {
                let mut effects = self.back_to_menu();
                self.menu.problem = why;
                effects.push(Effect::GrabCursor(false));
                return effects;
            }
        };
        // The sinking baked ahead is this match's where they sink alike on the same seed.
        self.ahead_due = None;
        if let (Some(ahead), Some(mine)) = (self.ahead.take(), Arc::get_mut(&mut config)) {
            mine.share_sinking(Some(&ahead));
        }
        let seat = if choices.watch { -1 } else { 0 };
        let recording = Recording {
            choices: choices.clone(),
            rules: Arc::clone(&self.rules),
            store: self.store.clone(),
            keep_newest: self.keep_newest,
        };
        self.last = Some(choices);
        self.start(config, seat, rematch, Some(Box::new(recording)))
    }

    fn start(
        &mut self,
        config: Arc<MatchConfig>,
        seat: i32,
        rematch: bool,
        recording: Option<Box<Recording>>,
    ) -> Vec<Effect> {
        if let Some(session) = &self.session {
            let mut tally = session.lock().unwrap_or_else(|e| e.into_inner());
            tally.begin(config.seats, rematch);
        }
        self.config = Some(Arc::clone(&config));
        self.on = Some(OnMatch::Here { seat });
        self.state = State::Making { rematch };
        if !rematch {
            self.menu.set_baking(&self.lang, true);
        }
        let mut effects = Vec::new();
        if rematch {
            // The match shown goes on behind the results or the out plate: its seat stands.
            effects.push(Effect::Control(Control::Hold(true)));
        }
        effects.push(Effect::StartMatch(Order::Played {
            config,
            seat,
            session: self.session.clone(),
            recording,
        }));
        effects
    }

    /// Xorshift64*, drawn here where a clock may be read, never in the sim.
    fn draw_seed(&mut self) -> u32 {
        let (seed, state) = self.seed_after();
        self.seeds = state;
        seed
    }

    /// Not drawn yet: what is baked ahead for.
    fn next_seed(&self) -> u32 {
        self.seed_after().0
    }

    fn seed_after(&self) -> (u32, u64) {
        let mut x = self.seeds;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let seed = (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as u32 % (i32::MAX as u32) + 1;
        (seed, x)
    }
}

/// Its problems a line each, as the menu shows them.
pub fn config_of(
    rules: &Arc<MatchRules>,
    choices: &MatchChoices,
) -> Result<Arc<MatchConfig>, String> {
    MatchSetup::config(rules, choices).map_err(|problems| problems.join("\n"))
}
