//! The replays kept, and the one watched.

use super::{Effect, Flow, OnMatch, State};
use crate::local_time::utc_offset_seconds;
use crate::match_loop::build_id;
use crate::match_order::{At, Control, Order};
use crate::menus::ReplayPress;
use crate::replay_memory::Remembered;
use shell::replays::{ReplaysAction, ReplaysChoice, ReplaysMenu};
use sim::replay_file::ReplayFile;
use sim::replayed::Replay;
use std::sync::Arc;

/// Where leaving a replay goes back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchedFrom {
    List,
    /// Watch replay on the results: back to the menu.
    Results,
}

#[derive(Clone, Debug)]
pub(super) struct Watching {
    file: Arc<ReplayFile>,
    from: WatchedFrom,
    paused: bool,
    /// Into [`REPLAY_PACES`].
    pace: usize,
    /// Being made again at another moment, the one before still shown (ADR 0199).
    seeking: bool,
    /// Where it stood as it was stepped: a seek steps on from the nearest (ADR 0202).
    kept: Remembered,
}

/// Times its own pace; the plate's button steps through them (ADR 0101).
const REPLAY_PACES: [f64; 3] = [1.0, 2.0, 4.0];

impl Flow {
    pub fn replays(&self) -> &ReplaysMenu {
        &self.replays
    }

    #[cfg(test)]
    pub fn replay_store(&self) -> &shell::replays::ReplayStore {
        &self.store
    }

    fn watched(&self) -> Option<&Watching> {
        match &self.on {
            Some(OnMatch::Replay(watching)) => Some(watching),
            _ => None,
        }
    }

    fn watched_mut(&mut self) -> Option<&mut Watching> {
        match &mut self.on {
            Some(OnMatch::Replay(watching)) => Some(watching),
            _ => None,
        }
    }

    /// Once its match is asked for.
    pub fn watching(&self) -> Option<&Arc<ReplayFile>> {
        self.watched().map(|watching| &watching.file)
    }

    pub fn watched_from(&self) -> Option<WatchedFrom> {
        self.watched().map(|watching| watching.from)
    }

    pub fn replay_paused(&self) -> bool {
        self.watched().is_some_and(|watching| watching.paused)
    }

    pub fn replay_pace(&self) -> f64 {
        REPLAY_PACES[self.watched().map_or(0, |watching| watching.pace)]
    }

    /// A replay being made again at the moment asked, the one before still up.
    pub fn seeking(&self) -> bool {
        self.watched().is_some_and(|watching| watching.seeking)
    }

    pub(super) fn list_press(&mut self, choice: ReplaysChoice) -> Vec<Effect> {
        match self.replays.choose(&self.store, choice) {
            Some(ReplaysAction::Watch(path)) => match self.store.load(&path) {
                Some(file) => return self.watch(Arc::new(file), WatchedFrom::List, None),
                None => self.relist(),
            },
            Some(ReplaysAction::Relist) => self.relist(),
            Some(ReplaysAction::Close) => self.state = State::Menu,
            None => {}
        }
        Vec::new()
    }

    pub(super) fn replay_press(&mut self, press: ReplayPress) -> Vec<Effect> {
        let Some(watching) = self.watched_mut() else {
            return Vec::new();
        };
        match press {
            ReplayPress::Pause => {
                watching.paused = !watching.paused;
                vec![Effect::Control(Control::Pause(watching.paused))]
            }
            ReplayPress::Pace => {
                watching.pace = (watching.pace + 1) % REPLAY_PACES.len();
                vec![Effect::Control(Control::Pace(REPLAY_PACES[watching.pace]))]
            }
            ReplayPress::Seek { tick, seat } => self.seek(tick, seat),
            ReplayPress::Again { seat } => {
                watching.paused = false;
                self.seek(0, seat)
            }
            ReplayPress::Photo => self.take_photo(),
            ReplayPress::Leave => {
                let from = watching.from;
                let mut effects = self.back_to_menu();
                if from == WatchedFrom::List {
                    self.relist();
                    self.state = State::Replays;
                }
                effects.push(Effect::GrabCursor(false));
                effects
            }
        }
    }

    /// Its match made, or made again where it was sought: shown as it stood; none for no replay.
    pub(super) fn replay_made(&mut self) -> Option<Vec<Effect>> {
        let watching = self.watched_mut()?;
        watching.seeking = false;
        let (paused, pace) = (watching.paused, REPLAY_PACES[watching.pace]);
        self.state = State::Replaying;
        // Nobody plays a replay: the pointer stays free for its plate.
        Some(vec![
            Effect::Control(Control::Pause(paused)),
            Effect::Control(Control::Pace(pace)),
            Effect::Control(Control::Hold(true)),
            Effect::GrabCursor(false),
        ])
    }

    pub(super) fn relist(&mut self) {
        self.replays = ReplaysMenu::list(
            &self.lang,
            &self.store,
            &self.rules,
            self.keep_newest,
            utc_offset_seconds(),
        );
    }

    /// From the results, they stay up while it is made; none where it no longer makes its match.
    pub(super) fn watch(
        &mut self,
        replay: Arc<ReplayFile>,
        from: WatchedFrom,
        at: Option<At>,
    ) -> Vec<Effect> {
        self.watch_on(replay, from, at, Remembered::default())
    }

    /// `kept`: what the replay it takes the place of stepped through, or nothing yet.
    fn watch_on(
        &mut self,
        replay: Arc<ReplayFile>,
        from: WatchedFrom,
        at: Option<At>,
        kept: Remembered,
    ) -> Vec<Effect> {
        let mut file = (*replay).clone();
        // Over the ships read already, as a match played is (`Flow::here`).
        file.choices = file.choices.as_ref().map(|choices| self.here(choices));
        let mut opened = match Replay::open(file, &self.rules, &build_id()) {
            Ok(opened) => opened,
            Err(why) => {
                log::warn!("a replay cannot be watched: {why:?}");
                return Vec::new();
            }
        };
        // From the results it is the match just played: its sinking is not baked again.
        if let Some(played) = &self.config {
            opened.share_sinking(played);
        }
        self.on = Some(OnMatch::Replay(Watching {
            file: Arc::clone(&replay),
            from,
            // `--replay --at`: standing still once made.
            paused: at.is_some_and(|at| at.paused),
            pace: 0,
            seeking: false,
            kept: Arc::clone(&kept),
        }));
        self.config = Some(Arc::clone(opened.config()));
        let mut effects = Vec::new();
        match from {
            WatchedFrom::List => {
                self.state = State::Making { rematch: false };
                self.menu.set_baking(&self.lang, true);
            }
            WatchedFrom::Results => {
                self.state = State::Making { rematch: true };
                effects.push(Effect::Control(Control::Hold(true)));
            }
        }
        let replay = opened;
        effects.push(Effect::StartMatch(Order::Replay { replay, at, kept }));
        effects
    }

    /// The replay made again and stepped to `tick`: its pace, its pause and its eyes kept.
    fn seek(&mut self, tick: i32, seat: i32) -> Vec<Effect> {
        let Some(watching) = self.watched().cloned().filter(|w| !w.seeking) else {
            return Vec::new();
        };
        let at = At {
            tick: tick.max(0),
            seat: seat.max(0),
            paused: watching.paused,
        };
        let state = self.state;
        let (file, kept) = (Arc::clone(&watching.file), Arc::clone(&watching.kept));
        let effects = self.watch_on(file, watching.from, Some(at), kept);
        if effects.is_empty() {
            return effects;
        }
        // The one before stays up, and its plate: no menu, no results.
        self.state = state;
        self.menu.set_baking(&self.lang, false);
        if let Some(again) = self.watched_mut() {
            again.pace = watching.pace;
            again.seeking = true;
        }
        let starts = |effect: &Effect| matches!(effect, Effect::StartMatch(_));
        effects.into_iter().filter(starts).collect()
    }

    /// `--replay FILE`, as if chosen on the list (leaving it shows the list).
    pub fn watch_file(&mut self, bytes: &[u8], at: At) -> Result<Vec<Effect>, String> {
        let replay = ReplayFile::from_bytes(bytes, "").ok_or("not a replay this game reads")?;
        let effects = self.watch(Arc::new(replay), WatchedFrom::List, Some(at));
        if effects.is_empty() {
            return Err("its match can no longer be made from today's data".into());
        }
        Ok(effects)
    }
}
