//! A match made ready to step alike by every host: its config, her shapes, its seats (ADR 0125).

use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_input_source::BotInputSource;
use crate::ai::bot_profile::BotProfile;
use crate::crowd;
use crate::input_source::InputSource;
use crate::match_choices::MatchChoices;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchRules;
use crate::match_runner::MatchRunner;
use crate::match_sim::MatchSim;
use crate::shape_warmer::{Rest, ShapeWarmer};
use crate::shared::Shared;
use crate::spread::{InOrder, Spread};
use std::sync::{Arc, Mutex};

/// Her shapes built before their first readers ask (ADRs 0060, 0084): the match plays the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warm {
    /// Her first minutes now; the rest handed back (`Ready::rest`) for the host to build aside.
    Ahead,
    /// The rest built too, on the making thread: a host with no thread to give it.
    Whole,
    /// Left to their first readers, on their ticks.
    Cold,
}

impl Warm {
    /// `bots`: her bots' shapes too, for a match that makes bots.
    pub fn shapes_of(self, sim: &MatchSim, bots: bool) -> Option<Rest> {
        if self == Warm::Cold {
            return None;
        }

        let rest = ShapeWarmer::ahead(sim, !bots, ShapeWarmer::AHEAD_TICKS)?;
        if self == Warm::Ahead {
            return Some(rest);
        }

        rest.warm(None);
        rest.take_in();
        None
    }
}

/// Built in seat order on the making thread, after every bot's floors are made.
pub type Wrap<'w> = Box<dyn FnMut(i32, BotInputSource) -> Box<dyn InputSource> + 'w>;

/// The seat plan: every seat a bot of the match's tier unless given; warmed ahead, made in turn.
pub struct MatchSetup<'w> {
    given: Vec<(i32, Box<dyn InputSource>)>,
    wrap: Option<Wrap<'w>>,
    profile: Option<Arc<BotProfile>>,
    warm: Warm,
    spread: Arc<dyn Spread>,
}

pub struct Ready {
    pub runner: MatchRunner,
    /// `Warm::Ahead`'s: built on any thread during play, taken in before her step of `Rest::by`.
    pub rest: Option<Rest>,
}

impl<'w> MatchSetup<'w> {
    pub fn bots() -> Self {
        MatchSetup {
            given: Vec::new(),
            wrap: None,
            profile: None,
            warm: Warm::Ahead,
            spread: Arc::new(InOrder),
        }
    }

    /// Every seat's source, in seat order: a replay's.
    pub fn given(sources: Vec<Box<dyn InputSource>>) -> Self {
        let mut setup = Self::bots();
        setup.given = (0..).zip(sources).collect();
        setup
    }

    pub fn seat(mut self, seat: i32, source: Box<dyn InputSource>) -> Self {
        self.given.push((seat, source));
        self
    }

    /// Every bot made goes through `wrap`, given its seat.
    pub fn wrap(
        mut self,
        wrap: impl FnMut(i32, BotInputSource) -> Box<dyn InputSource> + 'w,
    ) -> Self {
        self.wrap = Some(Box::new(wrap));
        self
    }

    /// Else the match's tier, read from her data.
    pub fn profile(mut self, profile: Arc<BotProfile>) -> Self {
        self.profile = Some(profile);
        self
    }

    pub fn warm(mut self, warm: Warm) -> Self {
        self.warm = warm;
        self
    }

    /// Makes the bots' floors, then steps the seats; gathered by seat, any spread plays alike.
    pub fn spread(mut self, spread: Arc<dyn Spread>) -> Self {
        self.spread = spread;
        self
    }

    pub fn make(self, config: &Arc<MatchConfig>) -> Ready {
        self.make_on(MatchSim::create(config))
    }

    /// Over a sim made elsewhere: one jumped to, or made and warmed off a server's beat.
    pub fn make_on(mut self, sim: MatchSim) -> Ready {
        let config = Arc::clone(&sim.config);
        let bots: Vec<i32> = (0..config.seats)
            .filter(|seat| !self.given.iter().any(|(given, _)| given == seat))
            .collect();
        let rest = self.warm.shapes_of(&sim, !bots.is_empty());
        let mut floors = self.floors(&config, &bots).into_iter();
        let profile = if bots.is_empty() {
            None
        } else {
            Some(self.profile.take().unwrap_or_else(|| {
                Arc::new(
                    BotProfile::for_tier(&config.data_root, &config.bot_tier)
                        .expect("the bot profiles")
                        .expect("the match's bot tier"),
                )
            }))
        };
        let sources = (0..config.seats)
            .map(|seat| {
                if let Some(at) = self.given.iter().position(|(given, _)| *given == seat) {
                    return self.given.swap_remove(at).1;
                }

                let bot = BotInputSource::new(
                    seat,
                    Arc::clone(profile.as_ref().expect("a bot's profile")),
                    Arc::clone(&config),
                    floors.next(),
                );
                match self.wrap.as_mut() {
                    Some(wrap) => wrap(seat, bot),
                    None => Box::new(bot),
                }
            })
            .collect();
        let mut runner = MatchRunner::new(sim, sources);
        runner.set_spread(self.spread);
        Ready { runner, rest }
    }

    fn floors(&self, config: &Arc<MatchConfig>, bots: &[i32]) -> Vec<Shared<BotFloors>> {
        if bots.is_empty() {
            return Vec::new();
        }

        // Her decks' walk graph built once, here, before the copies side by side (ADR 0010).
        BotInputSource::decks_like(config);
        let made: Vec<Mutex<Option<Shared<BotFloors>>>> =
            bots.iter().map(|_| Mutex::new(None)).collect();
        self.spread.each_of(bots.len(), &|at| {
            let floors = BotInputSource::floors_of(config);
            *made[at].lock().unwrap_or_else(|e| e.into_inner()) = Some(floors);
        });
        made.into_iter()
            .map(|floors| {
                floors
                    .into_inner()
                    .unwrap_or_else(|e| e.into_inner())
                    .expect("a bot's floors")
            })
            .collect()
    }

    /// Crowd mode from seats alone (ADR 0006): a crowd's replay keeps it.
    pub fn chosen(choices: &MatchChoices) -> MatchChoices {
        let mut chosen = choices.clone();
        chosen.crowd |= chosen.seats >= crowd::FEWEST;
        chosen
    }

    /// Every reason it cannot be made, else the config of these choices.
    pub fn config(
        match_rules: &Arc<MatchRules>,
        choices: &MatchChoices,
    ) -> Result<Arc<MatchConfig>, Vec<String>> {
        let mut chosen = Self::chosen(choices);
        let problems = chosen.problems(match_rules);
        if !problems.is_empty() {
            return Err(problems);
        }

        let config = chosen
            .config(match_rules, None)
            .ok_or_else(|| vec!["no match of these choices".to_string()])?;
        let problems = config.problems();
        if problems.is_empty() {
            Ok(config)
        } else {
            Err(problems)
        }
    }
}
