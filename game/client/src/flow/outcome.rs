//! What the match shown has told: out, won, its results, its place in the logbook.

use super::watching::WatchedFrom;
use super::{Effect, Flow, State, Under, AHEAD_SETTLES};
use crate::match_order::{Control, Kind};
use crate::seen::Ending;
use shell::logbook::{Entry, Honour, Played};
use shell::match_results::{
    OutModel, ResultsAction, ResultsModel, ResultsPress, ResultsScreen, WinModel,
};
use shell::pause_menu::PauseChoice;
use std::sync::Arc;

/// A match newly made, or none, has told nothing: `Outcome::default()`.
#[derive(Default)]
pub(super) struct Outcome {
    pub screen: ResultsScreen,
    out: Option<Arc<OutModel>>,
    /// ADR 0107.
    win: Option<Arc<WinModel>>,
    /// ADR 0108.
    skipping: bool,
    results: Option<Arc<ResultsModel>>,
    /// The match is entered in the logbook; the honours it earned.
    logged: bool,
    earned: Vec<Honour>,
}

impl Outcome {
    /// The out's or the win's: it has the pointer.
    pub fn plate_up(&self) -> bool {
        self.screen.out_up() || self.screen.won_up()
    }
}

impl Flow {
    pub fn results_screen(&self) -> &ResultsScreen {
        &self.outcome.screen
    }

    pub fn results(&self) -> Option<&Arc<ResultsModel>> {
        self.outcome.results.as_ref()
    }

    pub fn out(&self) -> Option<&Arc<OutModel>> {
        self.outcome.out.as_ref()
    }

    pub fn win(&self) -> Option<&Arc<WinModel>> {
        self.outcome.win.as_ref()
    }

    /// The out's, the win's or the results' words, a pause over them or not.
    pub fn plate_up(&self) -> bool {
        let results = matches!(self.state, State::Results | State::Making { rematch: true });
        results || self.outcome.plate_up()
    }

    pub fn skipping(&self) -> bool {
        self.outcome.skipping
    }

    /// Once a frame while there is a match: what of it is new to the screens.
    pub(super) fn hear(&mut self, ending: &Ending) -> Vec<Effect> {
        let on_screen = matches!(
            self.state,
            State::Playing
                | State::Paused
                | State::Photo
                | State::Settings {
                    under: Under::Pause
                }
        );
        if !on_screen {
            return Vec::new();
        }
        if let (Some(entry), false) = (&ending.entry, self.outcome.logged) {
            self.log(entry);
        }
        let now = self.now;
        let told = &mut self.outcome;
        let (was_out, was_won) = (told.screen.out_up(), told.screen.won_up());
        told.screen.update(now, ending.out_due, ending.over);
        told.screen.offer_win(now, ending.won && !ending.over);
        if ending.out.is_some() {
            told.out.clone_from(&ending.out);
        }
        if ending.win.is_some() {
            told.win.clone_from(&ending.win);
        }
        let mut effects = Vec::new();
        if self.state == State::Playing {
            // A plate has the pointer while it stands, and the win's the seat; the match plays on.
            if told.screen.out_up() && !was_out {
                effects.push(Effect::GrabCursor(false));
            }
            if told.screen.won_up() && !was_won {
                effects.extend([
                    Effect::Control(Control::Hold(true)),
                    Effect::GrabCursor(false),
                ]);
            }
        }
        if ending.over && !matches!(self.state, State::Settings { .. }) {
            effects.extend(self.over(ending));
        }
        effects
    }

    fn over(&mut self, ending: &Ending) -> Vec<Effect> {
        let results = ending.results.as_ref();
        self.outcome.results = results.map(|results| self.honoured(results));
        self.outcome.skipping = false;
        let recorded = self.kind().is_some_and(Kind::records);
        self.replay = ending.replay.clone().filter(|_| recorded);
        self.state = State::Results;
        if self.kind().is_some_and(Kind::rematches) {
            // Play again's match, of the next seed drawn: its sinking baked behind the results.
            self.ahead_due = Some(self.now + AHEAD_SETTLES);
        }
        vec![
            Effect::Control(Control::Pause(false)),
            Effect::Control(Control::Hold(true)),
            Effect::GrabCursor(false),
        ]
    }

    /// The results with the day's standing and the honours this match earned said under her fate.
    fn honoured(&self, results: &Arc<ResultsModel>) -> Arc<ResultsModel> {
        let mut said = Vec::new();
        // A day played before stays remembered in a room, whose match is not its.
        let of_the_day = self.outcome.logged && !self.is_online();
        let day = self.daily.filter(|_| of_the_day);
        if let Some((place, _)) = day.and_then(|day| self.logbook.daily_best(day)) {
            said.push(shell::f!(
                self.lang,
                "Today's sinking · best %s · %s day running",
                self.lang.ordinal(place).as_str(),
                self.lang.ordinal(self.logbook.daily_run as i32).as_str()
            ));
        }
        let earned = &self.outcome.earned;
        if !earned.is_empty() {
            let names = earned.iter().map(|honour| self.lang.t(honour.words().0));
            let names = names.collect::<Vec<_>>().join(", ");
            said.push(shell::f!(self.lang, "Entered in your logbook: %s", names));
        }
        if said.is_empty() {
            return Arc::clone(results);
        }
        Arc::new(ResultsModel {
            fate: format!("{}\n{}", results.fate, said.join("\n")),
            ..ResultsModel::clone(results)
        })
    }

    /// The match's place in the logbook, once: a seat played here or online, never a bot's show.
    fn log(&mut self, entry: &Entry) {
        let online = match self.kind() {
            Some(Kind::Played) => false,
            Some(Kind::Online) => true,
            _ => return,
        };
        let played = Played {
            night: self.night,
            online,
            daily: self.daily.filter(|_| !online),
        };
        self.outcome.logged = true;
        self.outcome.earned = self.logbook.enter(entry, played, self.menu.ship_names());
        if let Err(why) = self.logbook.save(&self.logbook_path) {
            log::warn!("the logbook is not kept: {why}");
        }
    }

    /// The out plate comes back with it, to say how far the skip has got and to stop it.
    pub(super) fn skip_from_pause(&mut self) -> Vec<Effect> {
        let mut effects = self.pause_press(PauseChoice::Resume);
        self.outcome.screen.reopen_out(self.now);
        self.outcome.skipping = true;
        effects.extend([
            Effect::Control(Control::Skip(true)),
            Effect::GrabCursor(false),
        ]);
        effects
    }

    /// Online, Again is Back to room and Menu leaves the room; nothing is skipped or replayed.
    pub(super) fn results_press(&mut self, press: ResultsPress) -> Vec<Effect> {
        let online = self.is_online();
        let baking = !online && self.baking();
        let playable = !online && !baking && self.replay_playable();
        let screen = &mut self.outcome.screen;
        let unoffered = matches!(press, ResultsPress::Again | ResultsPress::Skip);
        if online && unoffered && screen.out_up() {
            return Vec::new();
        }
        let Some(action) = screen.press(self.now, press, playable, baking) else {
            return Vec::new();
        };
        match action {
            ResultsAction::Again if online => self.back_to_room(),
            ResultsAction::Menu if online => self.leave(),
            ResultsAction::Again => match self.last.clone() {
                Some(choices) => {
                    self.daily = None;
                    self.play(choices.with_seed(""), true)
                }
                None => self.back_to_menu(),
            },
            ResultsAction::Menu => self.back_to_menu(),
            ResultsAction::Quit => vec![Effect::Quit],
            ResultsAction::Watch => {
                let skipped = std::mem::take(&mut self.outcome.skipping);
                let stop = skipped.then_some(Effect::Control(Control::Skip(false)));
                stop.into_iter().chain([Effect::GrabCursor(true)]).collect()
            }
            ResultsAction::Skip => {
                self.outcome.skipping = true;
                vec![Effect::Control(Control::Skip(true))]
            }
            ResultsAction::Continue => vec![
                Effect::Control(Control::Hold(false)),
                Effect::GrabCursor(true),
            ],
            // The results come with the ending that says nothing more is stepped.
            ResultsAction::Results => vec![Effect::Control(Control::Finish)],
            ResultsAction::WatchReplay => match self.replay.clone() {
                Some(replay) => self.watch(replay, WatchedFrom::Results, None),
                None => Vec::new(),
            },
        }
    }
}
