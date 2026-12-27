//! What to play, how it opens, and what may be asked of it as it runs.

use crate::replay_memory::Remembered;
use crate::wish::Wish;
use net::RemoteMatch;
use shell::replays::ReplayStore;
use shell::session::SessionTally;
use shell::{KeyWords, Language};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::replayed::Replay;
use sim::sim_event::SimEvent;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A seat played here, by the keys or a playtest's bot.
    Played,
    /// Every seat a bot's (the menu's Watch).
    Watched,
    Replay,
    /// A server's (ADR 0120).
    Online,
    /// A shot of the intro (ADR 0344): its cast walks as the reel says.
    Staged,
}

impl Kind {
    /// A local seat of -1 watches.
    pub fn of_seat(seat: i32) -> Kind {
        if seat < 0 {
            Kind::Watched
        } else {
            Kind::Played
        }
    }

    /// What a running match of this kind may be asked (ADR 0132).
    pub fn allows(self, control: &Control) -> bool {
        match control {
            Control::Pause(_) => self.pauses_the_match(),
            // A server's keeps its own pace.
            Control::Pace(_) => self != Kind::Online,
            // A replay ends at its log, a server's match is not stepped here (ADR 0108).
            Control::Skip(_) => matches!(self, Kind::Played | Kind::Watched),
            Control::Finish | Control::Hold(_) | Control::Speak(_) => true,
            Control::Snapshot(_) => self.records(),
        }
    }

    /// A replay is one already; an online match's log is the server's (ADR 0120).
    pub fn records(self) -> bool {
        matches!(self, Kind::Played | Kind::Watched)
    }

    /// Times its own pace where a run asks `asked` (`--speed`): a server's is 1x (ADR 0118 item 6).
    pub fn speed(self, asked: f64) -> f64 {
        if self == Kind::Online {
            1.0
        } else {
            asked
        }
    }

    /// A watcher's eye flies free; a replay's is in a seat's eyes.
    pub(crate) fn eye_starts_free(self, local_seat: i32) -> bool {
        local_seat < 0 && self != Kind::Replay
    }

    /// Esc stops it under the pause menu; online nothing stands still (ADR 0120).
    pub fn pauses_the_match(self) -> bool {
        self != Kind::Online
    }

    /// Its screens are a server's room's: leaving it leaves the room, Again goes back to it.
    pub fn in_a_room(self) -> bool {
        self == Kind::Online
    }

    /// Play again makes the same choices' next match here, its sinking baked behind the results.
    pub fn rematches(self) -> bool {
        matches!(self, Kind::Played | Kind::Watched)
    }

    /// The seat stands even as the pause menu resumes: a server's watcher plays none.
    pub fn holds_seat(self, local_seat: i32) -> bool {
        self == Kind::Online && local_seat < 0
    }
}

/// Where a replay opens: stepped to `tick`, in `seat`'s eyes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct At {
    pub tick: i32,
    pub seat: i32,
    pub paused: bool,
}

impl At {
    /// `--at` and `--seat`: standing still where a moment was argued, else from its start.
    pub fn argued(seconds: Option<f64>, seat: Option<usize>) -> At {
        let rate = f64::from(sim::ticks::Ticks::RATE);
        At {
            tick: (seconds.unwrap_or(0.0) * rate).round() as i32,
            seat: i32::try_from(seat.unwrap_or(0)).unwrap_or(i32::MAX),
            paused: seconds.is_some(),
        }
    }
}

/// What to play, as the flow (or the session, online) decides it once.
pub enum Order {
    /// A seat of -1 watches; `recording` none for `--play` (ADR 0019 item 5).
    Played {
        config: Arc<MatchConfig>,
        seat: i32,
        session: Option<Arc<Mutex<SessionTally>>>,
        recording: Option<Box<Recording>>,
    },
    /// No `at`: from its start, in seat 0's eyes. `kept`: what its seeks step on from.
    Replay {
        replay: Replay,
        at: Option<At>,
        kept: Remembered,
    },
    Online(Box<Online>),
    Staged {
        config: Arc<MatchConfig>,
        staged: Staged,
    },
}

type Make = dyn FnOnce(&Arc<MatchConfig>) -> MatchRunner + Send;

/// A shot of the intro: its match made at its first tick, and stepped its own way.
pub struct Staged {
    pub made: Box<Make>,
    pub step: fn(&mut MatchRunner) -> Vec<SimEvent>,
}

/// `RoomClient::play`'s match, its seat's frames chosen already.
pub struct Online {
    pub played: RemoteMatch,
    pub wish: Arc<Mutex<Wish>>,
    pub names: Vec<String>,
    pub correction_time: f64,
}

impl Order {
    pub fn config(&self) -> &Arc<MatchConfig> {
        match self {
            Order::Played { config, .. } | Order::Staged { config, .. } => config,
            Order::Replay { replay, .. } => replay.config(),
            Order::Online(online) => &online.played.client.config,
        }
    }

    /// -1 for a replay, every seat its log's.
    pub fn local_seat(&self) -> i32 {
        match self {
            Order::Played { seat, .. } => *seat,
            Order::Replay { .. } | Order::Staged { .. } => -1,
            Order::Online(online) => online.played.client.seat,
        }
    }
}

/// A replay is rebuilt from `choices`.
#[derive(Clone, Debug)]
pub struct Recording {
    pub choices: MatchChoices,
    pub rules: Arc<MatchRules>,
    pub store: ReplayStore,
    pub keep_newest: i32,
}

/// What the window asks of a running match (ADR 0132); its kind says which it may be asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Pause(bool),
    /// Times the pace it was started at, from its next tick (ADR 0101).
    Pace(f64),
    /// Skip to result (ADR 0108): as fast as the CPU goes, unseen and unheard.
    Skip(bool),
    /// The winner's results asked for in the epilogue (ADR 0107): stepped no further.
    Finish,
    /// `Wish::held`.
    Hold(bool),
    /// The settings' language and keys, from its next step.
    Speak(Box<(Language, KeyWords)>),
    /// The match so far written there as a replay (ADR 0205).
    Snapshot(std::path::PathBuf),
}
