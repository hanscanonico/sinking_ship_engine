//! The game round the matches: which screen is up and what a press asks of the window. [`Flow`]
//! is pure: [`Press`]es in, [`Effect`]s out for `play.rs`; every match recorded (ADR 0019).
//!
//! ```text
//!   Menu ──Play──▶ Making ──made──▶ Playing ──Esc──▶ Paused ──Resume──▶ Playing
//!    ▲  ╲                            │  ▲                │
//!    │   Settings/Credits            │  ├──Keep watching── out plate (out, the match on; Skip)
//!    │                               │  └──Continue── win's plate (won, played on; Results)
//!    │                               ▼ over
//!    └──────────Menu─────────── Results ──Again──▶ Making (rematch: the results stay up)
//!    │                               │ Watch replay
//!    ├──Replays──▶ Replays ──Watch──▶ Making ──made──▶ Replaying ──Esc──▶ where it came from
//!    │◀────────Back──────────┘
//!    └──Play online──▶ Online ──connected──▶ Room ──begun──▶ Joining ──made──▶ Playing (online)
//!                       ▲  ▲ Back to room (results) ─┘▲                  Esc: the pause, nothing
//!                       │  └── Leave room / Leave match, or the connection ended (said why)
//!                       └── Back: the menu
//! ```

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use shell::credits::{self, Kind};
use shell::main_menu::{MainMenu, MenuAction, MenuInput};
use shell::match_results::{
    OutModel, ResultsAction, ResultsModel, ResultsPress, ResultsScreen, WinModel,
};
use shell::pause_menu::{self, PauseAction, PauseChoice};
use shell::replays::{ReplayStore, ReplaysAction, ReplaysChoice, ReplaysMenu};
use shell::session::{SessionPoints, SessionTally, POINTS_FILE};
use shell::settings_menu::{SettingsAction, SettingsInput, SettingsMenu};
use shell::{GameSettings, KeyWords, Language};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::replay_file::ReplayFile;
use sim::replay_rules::ReplayRules;

use drawing::dusk::{self, TimeOfDay};
use net::room_choices::RoomChoices;
use net::{NetRules, ServerRules};
use shell::online_link::{self, Ask};
use shell::online_menu::{OnlineAction, OnlineInput, OnlineMenu};
use shell::room_screen::{RoomInput, RoomModel, RoomScreen, RoomShown};

use crate::bindings::{KeyBindings, KeyInput};
use crate::match_loop::{Ending, Recording};
use crate::online::{Phase, SessionAsk, SessionShown};

/// The folder the replays are kept in, in the settings folder.
pub const REPLAYS_FOLDER: &str = "replays";

/// Seconds a ship picked on the menu stands picked before she is dressed behind it: stepping
/// through the fleet dresses only the ship stopped on, not each one stepped over.
pub const SHIP_SETTLES: f64 = 0.25;

/// Seconds the menu's choices stand before the sinking of the match they make is baked ahead
/// of Play (ADR 0088): a ship stepped over or a seed half typed bakes nothing.
pub const AHEAD_SETTLES: f64 = 0.6;

/// How far the player's clock stands from UTC, in seconds (a replay's name and its row are
/// in the player's own time): the system's time zone on Windows, with its daylight saving
/// when in force; UTC elsewhere.
pub fn utc_offset_seconds() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            fields: [u16; 8],
        }
        #[repr(C)]
        struct TimeZoneInformation {
            bias: i32,
            standard_name: [u16; 32],
            standard_date: SystemTime,
            standard_bias: i32,
            daylight_name: [u16; 32],
            daylight_date: SystemTime,
            daylight_bias: i32,
        }
        extern "system" {
            fn GetTimeZoneInformation(info: *mut TimeZoneInformation) -> u32;
        }
        let mut info = TimeZoneInformation {
            bias: 0,
            standard_name: [0; 32],
            standard_date: SystemTime { fields: [0; 8] },
            standard_bias: 0,
            daylight_name: [0; 32],
            daylight_date: SystemTime { fields: [0; 8] },
            daylight_bias: 0,
        };
        // SAFETY: the struct is laid out as Windows' TIME_ZONE_INFORMATION, which the call
        // only fills in.
        let zone = unsafe { GetTimeZoneInformation(&mut info) };
        let bias = match zone {
            1 => info.bias + info.standard_bias,
            2 => info.bias + info.daylight_bias,
            0 => info.bias,
            _ => 0,
        };
        // UTC = local + bias, in minutes.
        -i64::from(bias) * 60
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// The folder the settings are kept in: `%APPDATA%/LastOneDry` (or `$XDG_CONFIG_HOME`, or
/// `~/.config`, `/LastOneDry`), else a `saves/` folder beside the game's executable.
pub fn settings_folder() -> PathBuf {
    let per_user = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    match per_user {
        Some(folder) if !folder.as_os_str().is_empty() => folder.join("LastOneDry"),
        _ => std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_default()
            .join("saves"),
    }
}

/// `assets/SOURCES.md` ([`crate::asset_path`]): the credits' register.
pub fn credits_register() -> PathBuf {
    crate::asset_path("SOURCES.md")
}

/// Which screen is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The main menu.
    Menu,
    /// The credits in the menu plate's place.
    Credits,
    /// The settings, over the menu or the pause.
    Settings {
        /// What they are over, and go back to.
        under: Under,
    },
    /// A match being made on its task. From the menu, the menu shows it baking (Play held);
    /// a rematch keeps the last match's results up, their hint saying so.
    Making {
        /// Made from the results (or the out plate): the session carries on.
        rematch: bool,
    },
    /// The match played (or watched).
    Playing,
    /// The match paused: it stands still under the pause.
    Paused,
    /// The match over: its results.
    Results,
    /// The replays kept, in the menu plate's place.
    Replays,
    /// A replay watched: nobody plays, its HUD up to its last tick.
    Replaying,
    /// The Online screen in the menu plate's place: a name, Quick game, Create, Join (ADR 0120).
    Online,
    /// A room on a server, waiting for its match.
    Room,
    /// The room's match being made here, the room still up: played once made.
    Joining,
}

/// Where a replay watched was chosen, and where leaving it goes back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchedFrom {
    /// The Replays screen: back to its list.
    List,
    /// The results of the match just ended (Watch replay): back to the menu.
    Results,
}

pub use crate::menus::ReplayPress;

/// The paces a replay may be watched at, times its own: its plate's button steps through
/// them and back to the first (ADR 0101).
pub const REPLAY_PACES: [f64; 3] = [1.0, 2.0, 4.0];

/// What the settings are opened over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    /// The main menu.
    Menu,
    /// The pause.
    Pause,
}

/// A press heard this frame: the shell's screens' inputs as the overlay returns them, and
/// the keys that are not the UI's.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    /// The main menu: a field changed or a button.
    Menu(MenuInput),
    /// The settings: a change, or Back.
    Settings(SettingsInput),
    /// The pause's buttons (Back is Resume).
    Pause(PauseChoice),
    /// The results' or the out plate's buttons and keys (R, Q, Esc on the plate).
    Results(ResultsPress),
    /// The credits' Back.
    CreditsBack,
    /// The replays' list: a row's Watch or Delete, or Back.
    Replays(ReplaysChoice),
    /// A replay's keys and buttons.
    Replay(ReplayPress),
    /// The pause key (Esc, or the window losing its focus), heard while the match is played.
    PauseKey,
    /// A click on the world while the pointer is free: take it for the look.
    Click,
    /// A key or mouse button pressed while a key's row of the settings waits for one.
    Bind(KeyInput),
    /// The Online screen: a field changed or a button.
    Online(OnlineInput),
    /// The room screen's buttons.
    Room(RoomInput),
}

/// What the window does for the flow.
#[derive(Clone)]
pub enum Effect {
    /// Begin making a match (`MatchLoop::begin_in`) of a config with the local player at a
    /// seat (-1: watched, every seat a bot), counted in a session's tally. A match shown
    /// already is kept on screen until this one is made, then replaced.
    StartMatch {
        /// The match.
        config: Arc<MatchConfig>,
        /// The seat played here, or -1.
        local_seat: i32,
        /// The session it is counted in (begun already).
        session: Option<Arc<Mutex<SessionTally>>>,
        /// Where its replay is recorded to (`MatchLoop::recording`); none for `--play`.
        recording: Option<Box<Recording>>,
    },
    /// Begin making a replay's match (`MatchLoop::begin_replay`): every seat fed from its
    /// log. A match shown already is kept on screen until this one is made, then replaced.
    WatchReplay {
        /// The match its choices make.
        config: Arc<MatchConfig>,
        /// The replay.
        replay: Arc<ReplayFile>,
    },
    /// Drop the match: the one being made, and the one ticking.
    StopMatch,
    /// Stand the match still (`Ticking::pause`) or let it go on.
    PauseMatch(bool),
    /// Step the match at so many times its own pace (`Ticking::set_pace`): a replay's.
    PaceMatch(f64),
    /// Step the match to its result unseen, as fast as it goes, or back at its pace
    /// (`Ticking::skip`, ADR 0108).
    SkipMatch(bool),
    /// Step the match no further: the winner's results asked for (`Ticking::finish`, ADR 0107).
    FinishMatch,
    /// Hold the local seat still (`Ticking::hold`, `Wish::held`) or give it back.
    HoldInput(bool),
    /// Take the pointer for the look, or give it back.
    GrabCursor(bool),
    /// The settings changed (`Flow::settings`): apply them — the look, the sun, the FPS
    /// readout; the window's mode and vsync too where `window`.
    ApplySettings {
        /// The window's mode may have changed.
        window: bool,
    },
    /// Draw this ship behind the menu (the menu's ship changed, or the menu came back over
    /// another): her config as the menu's choices make it.
    ShowShip(Arc<MatchConfig>),
    /// Bake this match's sinking ahead of Play, off the window's thread, in place of any baked
    /// ahead before (ADR 0088): the match Play makes of the same choices shares it.
    BakeAhead(Arc<MatchConfig>),
    /// Dial a server as the link says (`OnlineSession::dial`), in place of any session.
    Connect(shell::online_link::OnlineLink),
    /// Ask the session something: Start, Watch, Back to room, Leave.
    Session(SessionAsk),
    /// Drop the session (hung up already, or to be).
    HangUp,
    /// Make the match the session has begun (`OnlineSession::take_begun`), played from the
    /// window's keys at its seat, or by a playtest's bot.
    PlayOnline,
    /// Quit the game.
    Quit,
}

impl Effect {
    /// The match whose ship the window draws for this effect: a match's, a replay's, the
    /// menu's. None of the others draws one.
    pub fn shown(&self) -> Option<&Arc<MatchConfig>> {
        match self {
            Effect::StartMatch { config, .. }
            | Effect::WatchReplay { config, .. }
            | Effect::ShowShip(config) => Some(config),
            _ => None,
        }
    }
}

/// Where the flow finds its data and keeps its settings.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The game's data folder (`bots::data_root()`).
    pub data_root: PathBuf,
    /// The folder the settings are kept in ([`settings_folder`]).
    pub settings_folder: PathBuf,
    /// The credits' register ([`credits_register`]); none read is an empty register.
    pub credits: PathBuf,
    /// Where the seeds drawn for blank-seed matches start (a clock's reading: never the sim's).
    pub seed: u64,
    /// The system's language ([`system_language`]): what the game speaks until the player
    /// picks one.
    pub system_language: String,
}

/// The game round the matches: the screen up and the shell's models behind it.
pub struct Flow {
    state: State,
    data_root: PathBuf,
    rules: Arc<MatchRules>,
    lang: Language,
    keys: KeyWords,
    menu: MainMenu,
    settings: GameSettings,
    settings_path: PathBuf,
    settings_menu: SettingsMenu,
    bindings: KeyBindings,
    bindings_path: PathBuf,
    screen: ResultsScreen,
    session: Option<Arc<Mutex<SessionTally>>>,
    credits_path: PathBuf,
    credits: Vec<(Kind, String)>,
    /// The choices last played, for a rematch.
    last: Option<MatchChoices>,
    /// The match being made or played.
    config: Option<Arc<MatchConfig>>,
    out: Option<Arc<OutModel>>,
    /// The win's plate of the seat played, once it has won (ADR 0107).
    win: Option<Arc<WinModel>>,
    /// The match is stepped to its result unseen (Skip to result, ADR 0108).
    skipping: bool,
    results: Option<Arc<ResultsModel>>,
    /// The seed drawer's state (xorshift).
    seeds: u64,
    /// The time of the frame, in seconds: the results' press guard is read against it.
    now: f64,
    /// When the ship picked last on the menu is to be shown behind it ([`SHIP_SETTLES`]).
    ship_due: Option<f64>,
    /// The ships and scenarios read so far, in a blank choices' keeping: every match is made
    /// over them (`Flow::here`), so a ship is read once and two matches of the same choices
    /// play the very same ship, as sharing a sinking asks (`MatchConfig::share_sinking`).
    fleet: MatchChoices,
    /// The match whose sinking is baked ahead of Play (ADR 0088), and when the next is looked
    /// for ([`AHEAD_SETTLES`]).
    ahead: Option<Arc<MatchConfig>>,
    ahead_due: Option<f64>,
    /// The replays kept beside the settings, and how many of the newest.
    store: ReplayStore,
    keep_newest: i32,
    /// The replays' list as last listed.
    replays: ReplaysMenu,
    /// The replay of the match last ended, as its ending handed it in.
    replay: Option<Arc<ReplayFile>>,
    /// The replay being made or watched, and where it was chosen.
    watching: Option<(Arc<ReplayFile>, WatchedFrom)>,
    /// The replay watched stands still.
    replay_paused: bool,
    /// Which of [`REPLAY_PACES`] the replay watched is stepped at.
    replay_pace: usize,
    /// The replay being made stands still once made (`--replay --at`).
    replay_starts_paused: bool,
    /// The server's rules (the names it takes) and the net rules (ADR 0120), read once; the net
    /// rules `None` where the online data does not read, and the Online screen says so.
    server_rules: ServerRules,
    net_rules: Option<NetRules>,
    /// The Online screen, the room screen and what the room last showed.
    online_menu: OnlineMenu,
    room: RoomScreen,
    room_model: Option<RoomModel>,
    /// The host's choices on the room screen, as the offline menu's fields, and the roster's
    /// serial and note they were last made to agree with.
    room_menu: Option<MainMenu>,
    room_menu_mark: Option<(u64, String)>,
    /// The room's roster as the session last had it, and whether its match just ended here.
    roster: Option<(net::RoomRoster, bool)>,
    /// The match made or played is a server's, at this seat (-1: watched).
    online: Option<i32>,
    /// A playtest's host starts its room's match once so many play in it (`--start-at`).
    auto_start: Option<i32>,
}

impl Flow {
    /// The flow at the main menu: the match rules read, the settings read from their folder
    /// (the defaults where there are none), the language they name, the menu over the data's
    /// match.
    pub fn new(setup: Setup) -> Result<Flow, String> {
        let root = setup.data_root.to_string_lossy().into_owned();
        let rules =
            Arc::new(MatchRules::load(&root, MatchRules::DEFAULT_PATH).map_err(|e| e.to_string())?);
        let settings_path = GameSettings::path_in(&setup.settings_folder);
        let settings = GameSettings::read(&settings_path);
        let lang = language_of(&settings, &setup.system_language, &setup.data_root);
        let bindings_path = KeyBindings::path_in(&setup.settings_folder);
        let bindings = KeyBindings::read(&bindings_path);
        let keys = bindings.words(&lang);
        // The ships the menu reads to list them are the fleet's kept ones (`Flow::fleet`).
        let fleet = MatchChoices::new();
        let menu = MainMenu::new(&setup.data_root, &rules, &fleet, settings.time_of_day());
        let session = setup.data_root.join(POINTS_FILE).exists().then(|| {
            Arc::new(Mutex::new(SessionTally::new(SessionPoints::load(
                &setup.data_root,
            ))))
        });
        let keep_newest = ReplayRules::load_default(&root)
            .unwrap_or_default()
            .keep_newest;
        // Bad online data costs online play, never the offline game (as the replay rules).
        let online_data = ServerRules::load_default(&root)
            .and_then(|server| NetRules::load_default(&root).map(|net| (server, net)));
        let (server_rules, net_rules) = match online_data {
            Ok((server, net)) => (server, Some(net)),
            Err(why) => {
                log::warn!("online: the online data does not read: {why}");
                (ServerRules::default(), None)
            }
        };
        let server = match settings.server_url.trim() {
            "" => online_link::first_server(&server_rules),
            kept => kept.to_string(),
        };
        Ok(Flow {
            online_menu: OnlineMenu::new(&server, &settings.player_name),
            server_rules,
            net_rules,
            room: RoomScreen::new(),
            room_model: None,
            room_menu: None,
            room_menu_mark: None,
            roster: None,
            online: None,
            auto_start: None,
            store: ReplayStore::new(setup.settings_folder.join(REPLAYS_FOLDER)),
            keep_newest,
            replays: ReplaysMenu {
                rows: Vec::new(),
                empty: String::new(),
            },
            replay: None,
            watching: None,
            replay_paused: false,
            replay_pace: 0,
            replay_starts_paused: false,
            state: State::Menu,
            data_root: setup.data_root,
            rules,
            lang,
            keys,
            menu,
            settings,
            settings_path,
            settings_menu: SettingsMenu::open(0),
            bindings,
            bindings_path,
            screen: ResultsScreen::new(),
            session,
            credits_path: setup.credits,
            credits: Vec::new(),
            last: None,
            config: None,
            out: None,
            win: None,
            skipping: false,
            results: None,
            seeds: setup.seed | 1,
            now: 0.0,
            ship_due: None,
            fleet,
            ahead: None,
            ahead_due: Some(AHEAD_SETTLES),
        })
    }

    /// The screen up.
    pub fn state(&self) -> State {
        self.state
    }

    /// The language the screens speak.
    pub fn lang(&self) -> &Language {
        &self.lang
    }

    /// The keys as the hints name them.
    pub fn keys(&self) -> &KeyWords {
        &self.keys
    }

    /// The main menu's fields.
    pub fn menu(&self) -> &MainMenu {
        &self.menu
    }

    /// The settings as they stand.
    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    /// The keys the local seat plays with, as the player bound them.
    pub fn bindings(&self) -> &KeyBindings {
        &self.bindings
    }

    /// The ship the menu offers, to draw behind it: her config as the menu's choices stand
    /// (a seed of 1 where none is typed); nothing where they make no match.
    pub fn menu_ship(&self) -> Vec<Effect> {
        let mut choices = self.menu.picked(false);
        if choices.seed_text.trim().is_empty() {
            choices = choices.with_seed("1");
        }
        config_of(&self.rules, &self.here(&choices))
            .map(|config| vec![Effect::ShowShip(config)])
            .unwrap_or_default()
    }

    /// The match choices make under the flow's rules ([`config_of`]), over the ships it has
    /// read already.
    pub fn config_over(&self, choices: &MatchChoices) -> Result<Arc<MatchConfig>, String> {
        config_of(&self.rules, &self.here(choices))
    }

    /// Choices made over the ships the flow has read already (`Flow::fleet`).
    fn here(&self, choices: &MatchChoices) -> MatchChoices {
        let mut here = self.fleet.with_seed("");
        for (field, value) in choices.fields() {
            here.set(&field, value);
        }
        here.fixtures = choices.fixtures.clone();
        here
    }

    /// The match Play would make now, its sinking to be baked ahead (ADR 0088): of the menu's
    /// choices, or behind the results of the last played (Play again), with the seed typed or
    /// the next to be drawn. Nothing where its sinking is the one baked ahead already.
    fn bake_ahead(&mut self) -> Vec<Effect> {
        let choices = match (self.state, &self.last) {
            (State::Menu, _) => self.menu.picked(false),
            (State::Results, Some(last)) if self.online.is_none() => last.with_seed(""),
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

    /// The settings screen's page and the key row waiting.
    pub fn settings_menu(&self) -> &SettingsMenu {
        &self.settings_menu
    }

    /// The results screen: which of the results and the out plate is up, and since when.
    pub fn results_screen(&self) -> &ResultsScreen {
        &self.screen
    }

    /// The results of the match over, once it is.
    pub fn results(&self) -> Option<&Arc<ResultsModel>> {
        self.results.as_ref()
    }

    /// The out plate of the seat played, once it is out.
    pub fn out(&self) -> Option<&Arc<OutModel>> {
        self.out.as_ref()
    }

    /// The win's plate of the seat played, once it has won (ADR 0107).
    pub fn win(&self) -> Option<&Arc<WinModel>> {
        self.win.as_ref()
    }

    /// Whether the match is being stepped to its result unseen (ADR 0108).
    pub fn skipping(&self) -> bool {
        self.skipping
    }

    /// The match being made or played.
    pub fn config(&self) -> Option<&Arc<MatchConfig>> {
        self.config.as_ref()
    }

    /// The credits' lines, read as they were opened.
    pub fn credits(&self) -> &[(Kind, String)] {
        &self.credits
    }

    /// The replays' list, as listed when it was opened or last changed.
    pub fn replays(&self) -> &ReplaysMenu {
        &self.replays
    }

    /// Where the replays are kept.
    #[cfg(test)]
    pub fn replay_store(&self) -> &ReplayStore {
        &self.store
    }

    /// The replay watched (or being made to be), once its match is asked for.
    pub fn watching(&self) -> Option<&Arc<ReplayFile>> {
        self.watching.as_ref().map(|(replay, _)| replay)
    }

    /// Where the replay watched was chosen: where leaving it goes back to.
    pub fn watched_from(&self) -> Option<WatchedFrom> {
        self.watching.as_ref().map(|(_, from)| *from)
    }

    /// The replay watched stands still.
    pub fn replay_paused(&self) -> bool {
        self.replay_paused
    }

    /// How many times its own pace the replay watched is stepped at.
    pub fn replay_pace(&self) -> f64 {
        REPLAY_PACES[self.replay_pace]
    }

    /// The match just ended can be watched again: its replay was recorded and kept.
    pub fn replay_playable(&self) -> bool {
        self.replay.is_some()
    }

    /// The match rules the menu's choices answer to (a server's must be the same).
    pub fn rules(&self) -> &Arc<MatchRules> {
        &self.rules
    }

    /// The game's data folder.
    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    /// The frame's time, in seconds, as [`Flow::update`] last had it.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// The next match is being made.
    pub fn baking(&self) -> bool {
        matches!(self.state, State::Making { .. })
    }

    /// Whether the pause is up (the pause's own `shown`: paused, out of the menu).
    #[cfg(test)]
    pub fn paused(&self) -> bool {
        pause_menu::shown(self.state == State::Paused, false, false)
    }

    /// The pause's words: online, the overlay that pauses nothing.
    pub fn pause_model(&self) -> pause_menu::PauseModel {
        if let Some(seat) = self.online {
            let seats = shell::Seats {
                local: seat,
                names: None,
                online: true,
            };
            return pause_menu::online_model(&shell::Words::new(&self.lang, &self.keys, &seats));
        }
        let seats = shell::Seats::offline();
        pause_menu::model(&shell::Words::new(&self.lang, &self.keys, &seats))
    }

    /// The Online screen's fields.
    pub fn online_menu(&self) -> &OnlineMenu {
        &self.online_menu
    }

    /// The room as it shows this frame, while its screen is up.
    pub fn room_model(&self) -> Option<&RoomModel> {
        self.room_model.as_ref()
    }

    /// The room's choices as the host changes them, while the room screen lets them.
    pub fn room_menu(&self) -> Option<&MainMenu> {
        self.room_menu
            .as_ref()
            .filter(|_| self.room_model.as_ref().is_some_and(|m| m.choosing))
    }

    /// The server's rules, as the Online screen holds names to them.
    pub fn server_rules(&self) -> &ServerRules {
        &self.server_rules
    }

    /// The match made, played or ended is a server's (ADR 0120): no pause, no skip, no replay.
    pub fn is_online(&self) -> bool {
        self.online.is_some()
    }

    /// The net rules every online match is played to; `None` where they do not read.
    pub fn net_rules(&self) -> Option<&NetRules> {
        self.net_rules.as_ref()
    }

    /// Plays on the server at this address from now on (`--server URL`): a problem the Online
    /// screen says where it is none.
    pub fn set_server(&mut self, url: &str) {
        self.online_menu.server = url.to_string();
    }

    /// A playtest's host starts its room's match once so many play in it (`--start-at N`).
    pub fn auto_start(&mut self, players: i32) {
        self.auto_start = Some(players.max(1));
    }

    /// Straight onto a server (`--online`, a playtest's `online`): the Online screen opened
    /// and its choice made, under a name (the one kept where none).
    pub fn go_online(&mut self, ask: Ask, name: Option<&str>) -> Vec<Effect> {
        self.open_online("", "");
        if let Some(name) = name {
            self.online_menu.name = name.to_string();
        }
        let input = match ask {
            Ask::Quick => OnlineInput::Quick,
            Ask::Create => OnlineInput::Create,
            Ask::Join(code) => {
                self.online_menu.slots.set(&code);
                OnlineInput::Join
            }
        };
        self.press(Press::Online(input))
    }

    /// Whether a match is on screen (made and drawn): playing, paused, over, or its settings.
    pub fn in_match(&self) -> bool {
        matches!(
            self.state,
            State::Playing
                | State::Paused
                | State::Results
                | State::Replaying
                | State::Making { rematch: true }
                | State::Settings {
                    under: Under::Pause
                }
        )
    }

    /// Once a frame while a session is up (after [`Flow::update`]): the room shown, its match
    /// begun taken up, or the session's end said on the Online screen.
    pub fn session(&mut self, shown: &SessionShown) -> Vec<Effect> {
        self.roster = shown.roster.clone().map(|r| (r, shown.just_ended));
        let on_line = self.on_line();
        let mut effects = Vec::new();
        match &shown.phase {
            Phase::Ended { note, rejoin } => {
                effects.push(Effect::HangUp);
                if on_line {
                    let note = note.map(|n| n.said(&self.lang)).unwrap_or_default();
                    effects.extend(self.onto_online_screen(&note, rejoin));
                }
                return effects;
            }
            Phase::Begun(seat) if on_line && self.taking_matches() => {
                if self.state == State::Results {
                    // The next match begun as the last one's results stood: on to it.
                    effects.extend(self.back_to_menu());
                }
                self.state = State::Joining;
                self.online = Some(*seat);
                effects.push(Effect::PlayOnline);
                return effects;
            }
            Phase::Room | Phase::Baking if self.state == State::Online => {
                self.state = State::Room;
                self.room = RoomScreen::new();
                self.online_menu.busy = false;
                self.online_menu.status.clear();
            }
            _ => {}
        }
        self.room_model = None;
        if let (State::Room | State::Joining, Some(roster)) = (self.state, &shown.roster) {
            let note = shown.note.map(|n| n.said(&self.lang)).unwrap_or_default();
            let baking = matches!(shown.phase, Phase::Baking | Phase::Begun(_));
            let room = RoomShown {
                roster,
                serial: shown.serial,
                note: &note,
                just_ended: shown.just_ended,
                beginning: baking || self.state == State::Joining,
                heard_ms: shown.heard_ms,
                now_ms: shown.now_ms,
            };
            let (mut model, start_now) = self.room.show(&room, &self.lang);
            if baking && model.note.is_empty() {
                model.note = self.lang.t(shell::match_results::WORKING);
            }
            let seated = i32::try_from(roster.seated().len()).unwrap_or(i32::MAX);
            let auto = self.auto_start.is_some_and(|n| seated >= n) && model.start_enabled;
            if start_now || (auto && self.room.start(roster, shown.just_ended)) {
                effects.push(Effect::Session(SessionAsk::Start));
            }
            if model.choosing {
                self.agree_room_menu(&roster.choices, (shown.serial, note));
            }
            self.room_model = Some(model);
        }
        effects
    }

    /// Whether the screen up is one of a session's: the Online screen while it connects, the
    /// room, or a server's match.
    fn on_line(&self) -> bool {
        matches!(self.state, State::Online | State::Room | State::Joining)
            || (self.online.is_some() && (self.in_match() || self.state == State::Results))
    }

    /// Whether a match the server begins is taken up now: not while one is played here.
    fn taking_matches(&self) -> bool {
        matches!(self.state, State::Online | State::Room | State::Results)
    }

    /// The Online screen, saying a note (and offering a room to rejoin): the match shown, if
    /// any, dropped.
    fn onto_online_screen(&mut self, note: &str, rejoin: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.config.is_some() || self.in_match() || self.state == State::Joining {
            effects = self.back_to_menu();
        }
        self.open_online(note, rejoin);
        effects
    }

    /// The host's fields made the room's choices again where the server has answered (a new
    /// roster, or a refusal) with others than they hold: what the room plays is what shows.
    fn agree_room_menu(&mut self, choices: &RoomChoices, mark: (u64, String)) {
        if self.room_menu.is_some() && self.room_menu_mark.as_ref() == Some(&mark) {
            return;
        }
        self.room_menu_mark = Some(mark);
        if self.room_menu.as_ref().map(room_choices_of) == Some(choices.clone()) {
            return;
        }
        // The main menu's fields, read once at the start: no file is read here.
        let time = dusk::parse(Some(&choices.time)).unwrap_or(TimeOfDay::Afternoon);
        let made = choices.choices(&self.fleet, 0);
        let menu = self.room_menu.get_or_insert_with(|| self.menu.clone());
        menu.agree(&made, time);
    }

    fn open_online(&mut self, note: &str, rejoin: &str) {
        self.state = State::Online;
        self.online = None;
        self.room_model = None;
        self.room_menu = None;
        self.room_menu_mark = None;
        let no_data = self.lang.t(online_link::NO_DATA);
        let note = match self.net_rules {
            None if note.is_empty() => &no_data,
            _ => note,
        };
        self.online_menu.open(note, rejoin);
    }

    /// Leaves the room and the server, for the Online screen.
    fn leave(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::Session(SessionAsk::Leave)];
        effects.extend(self.onto_online_screen("", ""));
        effects
    }

    /// From a server's match's results back to its room: the match dropped, the session on.
    fn back_to_room(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::Session(SessionAsk::BackToRoom)];
        effects.extend(self.back_to_menu());
        self.state = State::Room;
        self.room = RoomScreen::new();
        effects
    }

    fn online_input(&mut self, input: OnlineInput) -> Vec<Effect> {
        let action = self
            .online_menu
            .input(input, &self.server_rules, &self.lang);
        match action {
            Some(OnlineAction::Connect(_)) if self.net_rules.is_none() => {
                self.online_menu
                    .open(&self.lang.t(online_link::NO_DATA), "");
                Vec::new()
            }
            Some(OnlineAction::Connect(link)) => {
                self.settings.player_name.clone_from(&link.player_name);
                // The rules' own server is kept as "": a later default follows it.
                let own = link.server_url == online_link::first_server(&self.server_rules);
                self.settings.server_url = if own {
                    String::new()
                } else {
                    link.server_url.clone()
                };
                self.save_settings();
                self.online_menu.connecting(&self.lang);
                vec![Effect::Connect(link)]
            }
            Some(OnlineAction::GiveUp) => vec![Effect::HangUp],
            Some(OnlineAction::Close) => {
                self.state = State::Menu;
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    fn room_input(&mut self, input: RoomInput) -> Vec<Effect> {
        match input {
            RoomInput::Start => {
                let asked = self
                    .roster
                    .as_ref()
                    .is_some_and(|(roster, ended)| self.room.start(roster, *ended));
                if asked {
                    vec![Effect::Session(SessionAsk::Start)]
                } else {
                    Vec::new()
                }
            }
            RoomInput::Watch(on) => vec![Effect::Session(SessionAsk::Watch(on))],
            RoomInput::Choose(input) => self.choose(input),
            RoomInput::Leave => self.leave(),
        }
    }

    /// A field of the host's choices changed: the room asked to play them, where they changed.
    /// Only the match's own fields count (no seed, Play or Watch here).
    fn choose(&mut self, input: MenuInput) -> Vec<Effect> {
        use MenuInput::{Bonuses, Fast, Seats, Ship, Tier, Time};
        let choosing = self.room_model.as_ref().is_some_and(|m| m.choosing);
        let Some(menu) = self.room_menu.as_mut().filter(|_| choosing) else {
            return Vec::new();
        };
        if !matches!(
            input,
            Ship(_) | Seats(_) | Tier(_) | Fast(_) | Bonuses(_) | Time(_)
        ) {
            return Vec::new();
        }
        let before = room_choices_of(menu);
        // The time picked is the room's, not the player's: PickTime is not saved here.
        menu.input(&self.rules, input);
        let after = room_choices_of(menu);
        if after == before {
            return Vec::new();
        }
        vec![Effect::Session(SessionAsk::Choose(after))]
    }

    /// Once a frame, at the frame's time in seconds, with how the match shown stands towards
    /// its end (none out of a match): the out plate up as the seat goes out, the results as
    /// the match is over.
    pub fn update(&mut self, now: f64, ending: Option<&Ending>) -> Vec<Effect> {
        self.now = now;
        let mut effects = Vec::new();
        if self.ship_due.is_some_and(|due| now >= due) {
            self.ship_due = None;
            // Behind the menu only: a match made since has her ship already.
            if self.config.is_none() {
                effects.extend(self.menu_ship());
            }
        }
        if self.ahead_due.is_some_and(|due| now >= due) {
            self.ahead_due = None;
            effects.extend(self.bake_ahead());
        }
        let Some(ending) = ending else {
            return effects;
        };
        if !matches!(
            self.state,
            State::Playing
                | State::Paused
                | State::Settings {
                    under: Under::Pause
                }
        ) {
            return effects;
        }
        let was_out = self.screen.out_up();
        let ending = &if self.online.is_some() {
            // Nothing is skipped online: the out plate offers no skip, the results no replay.
            Ending {
                replay: None,
                ..ending.clone()
            }
        } else {
            ending.clone()
        };
        let was_won = self.screen.won_up();
        self.screen.update(now, ending.out_due, ending.over);
        self.screen.offer_win(now, ending.won && !ending.over);
        if ending.out.is_some() {
            self.out = ending.out.clone();
        }
        if ending.win.is_some() {
            self.win = ending.win.clone();
        }
        if self.screen.out_up() && !was_out && self.state == State::Playing {
            // The out plate has the pointer while it stands; the match plays on.
            effects.push(Effect::GrabCursor(false));
        }
        if self.screen.won_up() && !was_won && self.state == State::Playing {
            // The win's plate has the pointer, the seat standing, while the match plays on.
            effects.extend([Effect::HoldInput(true), Effect::GrabCursor(false)]);
        }
        if ending.over && matches!(self.state, State::Playing | State::Paused) {
            self.results = ending.results.clone();
            self.replay = ending.replay.clone();
            self.skipping = false;
            self.state = State::Results;
            if self.online.is_none() {
                // Play again's match, of the next seed drawn: its sinking baked behind the results.
                self.ahead_due = Some(now + AHEAD_SETTLES);
            }
            effects.extend([
                Effect::PauseMatch(false),
                Effect::HoldInput(true),
                Effect::GrabCursor(false),
            ]);
        }
        effects
    }

    /// The match asked for is made (or failed to be): played from now on. A match made for
    /// nothing (the flow has left for the menu) is stopped.
    pub fn made(&mut self, made: Result<(), String>) -> Vec<Effect> {
        if self.state == State::Joining {
            return self.joined(made);
        }
        if !self.baking() {
            return vec![Effect::StopMatch];
        }
        if let Err(why) = made {
            let mut effects = self.back_to_menu();
            self.menu.problem = why;
            effects.push(Effect::GrabCursor(false));
            return effects;
        }
        self.screen = ResultsScreen::new();
        self.out = None;
        self.win = None;
        self.skipping = false;
        self.results = None;
        self.menu.set_baking(&self.lang, false);
        if self.watching.is_some() {
            // Nobody plays a replay: the pointer stays free for its plate.
            self.state = State::Replaying;
            self.replay_paused = std::mem::take(&mut self.replay_starts_paused);
            return vec![
                Effect::PauseMatch(self.replay_paused),
                Effect::HoldInput(true),
                Effect::GrabCursor(false),
            ];
        }
        self.state = State::Playing;
        vec![
            Effect::PauseMatch(false),
            Effect::HoldInput(false),
            Effect::GrabCursor(true),
        ]
    }

    /// A server's match made (ADR 0120): played, nothing paused; one that could not be leaves
    /// the room, saying why.
    fn joined(&mut self, made: Result<(), String>) -> Vec<Effect> {
        if let Err(why) = made {
            let mut effects = self.leave();
            self.online_menu.open(&why, "");
            effects.push(Effect::GrabCursor(false));
            return effects;
        }
        self.screen = ResultsScreen::new();
        self.out = None;
        self.win = None;
        self.skipping = false;
        self.results = None;
        self.room_model = None;
        self.state = State::Playing;
        vec![
            Effect::PauseMatch(false),
            Effect::HoldInput(self.online.is_some_and(|seat| seat < 0)),
            Effect::GrabCursor(true),
        ]
    }

    /// The match thread died (a panic in a tick, its report written): the match is dropped and
    /// the menu says so. Nothing out of a match.
    pub fn failed(&mut self, caught: &crate::crash::Caught) -> Vec<Effect> {
        if !self.in_match() && self.state != State::Joining {
            return Vec::new();
        }
        let online = self.online.is_some() || self.state == State::Joining;
        let mut effects = self.back_to_menu();
        if online {
            effects.insert(0, Effect::Session(SessionAsk::Leave));
        }
        self.menu.problem = match &caught.report {
            Some(path) => format!(
                "{}\n{}",
                self.lang.t("The match stopped on an error. Its report:"),
                path.display()
            ),
            None => format!(
                "{} {}",
                self.lang.t("The match stopped on an error:"),
                caught.text
            ),
        };
        effects.push(Effect::GrabCursor(false));
        effects
    }

    /// A press heard this frame: what it asks of the window.
    pub fn press(&mut self, press: Press) -> Vec<Effect> {
        match (self.state, press) {
            (State::Menu, Press::Menu(input)) => {
                let ship = self.menu.ship;
                let effects = match self.menu.input(&self.rules, input) {
                    Some(action) => self.menu_action(action),
                    None => Vec::new(),
                };
                if self.menu.ship != ship && self.state == State::Menu {
                    self.ship_due = Some(self.now + SHIP_SETTLES);
                }
                if self.state == State::Menu {
                    // Whatever was pressed may have changed the match Play makes.
                    self.ahead_due = Some(self.now + AHEAD_SETTLES);
                }
                effects
            }
            (State::Credits, Press::CreditsBack) => {
                self.state = State::Menu;
                Vec::new()
            }
            (State::Replays, Press::Replays(choice)) => {
                match self.replays.choose(&self.store, choice) {
                    Some(ReplaysAction::Watch(path)) => match self.store.load(&path) {
                        Some(file) => self.watch(Arc::new(file), WatchedFrom::List),
                        None => {
                            self.relist();
                            Vec::new()
                        }
                    },
                    Some(ReplaysAction::Relist) => {
                        self.relist();
                        Vec::new()
                    }
                    Some(ReplaysAction::Close) => {
                        self.state = State::Menu;
                        Vec::new()
                    }
                    None => Vec::new(),
                }
            }
            (State::Replaying, Press::Replay(ReplayPress::Pause)) => {
                self.replay_paused = !self.replay_paused;
                vec![Effect::PauseMatch(self.replay_paused)]
            }
            (State::Replaying, Press::Replay(ReplayPress::Pace)) => {
                self.replay_pace = (self.replay_pace + 1) % REPLAY_PACES.len();
                vec![Effect::PaceMatch(self.replay_pace())]
            }
            (State::Replaying, Press::Replay(ReplayPress::Leave)) => {
                let from = self.watching.take().map(|(_, from)| from);
                self.replay_paused = false;
                self.replay_pace = 0;
                let mut effects = self.back_to_menu();
                if from == Some(WatchedFrom::List) {
                    self.relist();
                    self.state = State::Replays;
                }
                effects.push(Effect::GrabCursor(false));
                effects
            }
            (State::Settings { under }, Press::Settings(input)) => {
                self.settings_input(under, input)
            }
            (State::Settings { under }, Press::Bind(input)) => {
                let Some(action) = self.settings_menu.rebinding.clone() else {
                    return Vec::new();
                };
                let clashes = self.bindings.clashes_in_replays(&action, input);
                let bound = self.bindings.bind(&action, input);
                if bound {
                    self.keys = self.bindings.words(&self.lang);
                }
                self.settings_input(under, SettingsInput::Heard { bound, clashes })
            }
            (State::Online, Press::Online(input)) => self.online_input(input),
            (State::Room | State::Joining, Press::Room(input)) => self.room_input(input),
            (State::Playing, Press::PauseKey) => {
                if self.screen.out_up() || self.screen.won_up() {
                    return self.results_press(ResultsPress::Pause);
                }
                if self.screen.won() {
                    // Played on past the win, Esc brings its plate back for the results.
                    self.screen.reopen_win(self.now);
                    return vec![Effect::HoldInput(true), Effect::GrabCursor(false)];
                }
                self.state = State::Paused;
                if self.online.is_some() {
                    // A server's match goes on under its pause: the seat only stands.
                    return vec![Effect::HoldInput(true), Effect::GrabCursor(false)];
                }
                vec![
                    Effect::PauseMatch(true),
                    Effect::HoldInput(true),
                    Effect::GrabCursor(false),
                ]
            }
            (State::Playing, Press::Click) if !self.screen.out_up() && !self.screen.won_up() => {
                vec![Effect::GrabCursor(true)]
            }
            (State::Paused, Press::Pause(choice)) => match pause_menu::choose(choice) {
                PauseAction::Resume if self.online.is_some() => {
                    self.state = State::Playing;
                    vec![
                        Effect::HoldInput(self.online.is_some_and(|seat| seat < 0)),
                        Effect::GrabCursor(true),
                    ]
                }
                PauseAction::ToMenu if self.online.is_some() => self.leave(),
                PauseAction::Resume => {
                    self.state = State::Playing;
                    vec![
                        Effect::PauseMatch(false),
                        Effect::HoldInput(false),
                        Effect::GrabCursor(true),
                    ]
                }
                PauseAction::ToMenu => self.back_to_menu(),
                PauseAction::OpenSettings => {
                    self.open_settings(Under::Pause);
                    Vec::new()
                }
                PauseAction::Quit => vec![Effect::Quit],
            },
            (
                State::Playing | State::Results | State::Making { rematch: true },
                Press::Results(p),
            ) => self.results_press(p),
            _ => Vec::new(),
        }
    }

    fn menu_action(&mut self, action: MenuAction) -> Vec<Effect> {
        match action {
            MenuAction::Play(choices) => self.play(choices, false),
            MenuAction::PickTime(time) => {
                self.settings.time_of_day = drawing::dusk::code(time).to_string();
                self.save_settings();
                vec![Effect::ApplySettings { window: false }]
            }
            MenuAction::OpenSettings => {
                self.open_settings(Under::Menu);
                Vec::new()
            }
            MenuAction::OpenCredits => {
                let register = std::fs::read_to_string(&self.credits_path).unwrap_or_default();
                self.credits = credits::lines(&self.lang, &register);
                self.state = State::Credits;
                Vec::new()
            }
            MenuAction::OpenReplays => {
                self.relist();
                self.state = State::Replays;
                Vec::new()
            }
            MenuAction::OpenOnline => {
                self.open_online("", "");
                Vec::new()
            }
            MenuAction::Quit => vec![Effect::Quit],
        }
    }

    fn open_settings(&mut self, under: Under) {
        self.settings_menu = SettingsMenu::open(self.settings_menu.page);
        self.state = State::Settings { under };
    }

    fn settings_input(&mut self, under: Under, input: SettingsInput) -> Vec<Effect> {
        match self.settings_menu.input(&mut self.settings, input) {
            Some(SettingsAction::Apply { window }) => vec![Effect::ApplySettings { window }],
            Some(SettingsAction::UseLanguage(code)) => {
                self.lang = Language::load(&code, &self.data_root);
                self.keys = self.bindings.words(&self.lang);
                vec![Effect::ApplySettings { window: false }]
            }
            Some(SettingsAction::Close) => {
                self.save_settings();
                self.save_bindings();
                self.state = match under {
                    Under::Menu => State::Menu,
                    Under::Pause => State::Paused,
                };
                Vec::new()
            }
            Some(SettingsAction::ResetKeys) => {
                self.bindings.reset();
                self.keys = self.bindings.words(&self.lang);
                Vec::new()
            }
            // The row waiting is the settings screen's; the overlay hands the key in (Bind).
            Some(SettingsAction::Listen(_) | SettingsAction::StopListening) | None => Vec::new(),
        }
    }

    fn results_press(&mut self, press: ResultsPress) -> Vec<Effect> {
        let baking = self.baking();
        let playable = self.replay_playable() && !baking;
        if self.online.is_some() {
            // Online, Again is Back to room and Menu leaves the room; nothing is skipped.
            return match self.screen.press(self.now, press, false, false) {
                Some(ResultsAction::Again) if self.state == State::Results => self.back_to_room(),
                Some(ResultsAction::Menu) => self.leave(),
                Some(ResultsAction::Quit) => vec![Effect::Quit],
                Some(ResultsAction::Watch) => vec![Effect::GrabCursor(true)],
                Some(ResultsAction::Continue) => {
                    vec![Effect::HoldInput(false), Effect::GrabCursor(true)]
                }
                Some(ResultsAction::Results) => vec![Effect::FinishMatch],
                _ => Vec::new(),
            };
        }
        match self.screen.press(self.now, press, playable, baking) {
            Some(ResultsAction::Again) => match self.last.clone() {
                Some(choices) => self.play(choices.with_seed(""), true),
                None => self.back_to_menu(),
            },
            Some(ResultsAction::Menu) => self.back_to_menu(),
            Some(ResultsAction::Quit) => vec![Effect::Quit],
            Some(ResultsAction::Watch) if self.skipping => {
                self.skipping = false;
                vec![Effect::SkipMatch(false), Effect::GrabCursor(true)]
            }
            Some(ResultsAction::Watch) => vec![Effect::GrabCursor(true)],
            Some(ResultsAction::Skip) => {
                self.skipping = true;
                vec![Effect::SkipMatch(true)]
            }
            Some(ResultsAction::Continue) => {
                vec![Effect::HoldInput(false), Effect::GrabCursor(true)]
            }
            // The results come with the ending that says nothing more is stepped.
            Some(ResultsAction::Results) => vec![Effect::FinishMatch],
            Some(ResultsAction::WatchReplay) => match self.replay.clone() {
                Some(replay) => self.watch(replay, WatchedFrom::Results),
                None => Vec::new(),
            },
            None => Vec::new(),
        }
    }

    /// The replays' list read again from the store.
    fn relist(&mut self) {
        self.replays = ReplaysMenu::list(
            &self.lang,
            &self.store,
            &self.rules,
            self.keep_newest,
            utc_offset_seconds(),
        );
    }

    /// Watches a replay, its match made from its choices and played from its log; from the
    /// results, they stay up while it is made. One that no longer makes its match is not watched.
    fn watch(&mut self, replay: Arc<ReplayFile>, from: WatchedFrom) -> Vec<Effect> {
        let mut file = (*replay).clone();
        // Over the ships read already, as a match played is (`Flow::here`).
        file.choices = file.choices.as_ref().map(|choices| self.here(choices));
        if !file.playable(&self.rules) {
            return Vec::new();
        }
        let Some(mut config) = file.config(&self.rules) else {
            return Vec::new();
        };
        // From the results it is the match just played: its sinking is not baked again.
        if let (Some(played), Some(mine)) = (&self.config, Arc::get_mut(&mut config)) {
            mine.share_sinking(Some(played));
        }
        self.watching = Some((Arc::clone(&replay), from));
        self.replay_paused = false;
        self.replay_pace = 0;
        self.config = Some(Arc::clone(&config));
        let mut effects = Vec::new();
        match from {
            WatchedFrom::List => {
                self.state = State::Making { rematch: false };
                self.menu.set_baking(&self.lang, true);
            }
            WatchedFrom::Results => {
                self.state = State::Making { rematch: true };
                effects.push(Effect::HoldInput(true));
            }
        }
        effects.push(Effect::WatchReplay { config, replay });
        effects
    }

    /// Straight into a replay read from a file (`--replay FILE`), as if chosen on the list
    /// (leaving it shows the list), standing still once made where `paused`. Why not, where
    /// the file is no replay or no longer makes its match.
    pub fn watch_file(&mut self, bytes: &[u8], paused: bool) -> Result<Vec<Effect>, String> {
        let replay = ReplayFile::from_bytes(bytes, "").ok_or("not a replay this game reads")?;
        let effects = self.watch(Arc::new(replay), WatchedFrom::List);
        if effects.is_empty() {
            return Err("its match can no longer be made from today's data".into());
        }
        self.replay_starts_paused = paused;
        Ok(effects)
    }

    /// Plays choices: a blank seed drawn fresh, the session begun, the match asked for.
    /// Straight into a match of a config made already, the local player at seat 0 (`--play`): no
    /// choices kept for Again.
    pub fn play_config(&mut self, config: Arc<MatchConfig>) -> Vec<Effect> {
        if let Some(session) = &self.session {
            let mut tally = session.lock().unwrap_or_else(|e| e.into_inner());
            tally.begin(config.seats, false);
        }
        self.config = Some(Arc::clone(&config));
        self.watching = None;
        self.state = State::Making { rematch: false };
        self.menu.set_baking(&self.lang, true);
        vec![Effect::StartMatch {
            config,
            local_seat: 0,
            session: self.session.clone(),
            recording: None,
        }]
    }

    fn play(&mut self, choices: MatchChoices, rematch: bool) -> Vec<Effect> {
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
        if let Some(session) = &self.session {
            let mut tally = session.lock().unwrap_or_else(|e| e.into_inner());
            tally.begin(config.seats, rematch);
        }
        let local_seat = if choices.watch { -1 } else { 0 };
        let recording = Recording {
            choices: choices.clone(),
            rules: Arc::clone(&self.rules),
            store: self.store.clone(),
            keep_newest: self.keep_newest,
        };
        self.last = Some(choices);
        self.config = Some(Arc::clone(&config));
        self.watching = None;
        self.state = State::Making { rematch };
        if !rematch {
            self.menu.set_baking(&self.lang, true);
        }
        let mut effects = Vec::new();
        if rematch {
            // The match shown goes on behind the results or the out plate: its seat stands.
            effects.push(Effect::HoldInput(true));
        }
        effects.push(Effect::StartMatch {
            config,
            local_seat,
            session: self.session.clone(),
            recording: Some(Box::new(recording)),
        });
        effects
    }

    fn back_to_menu(&mut self) -> Vec<Effect> {
        self.state = State::Menu;
        self.online = None;
        self.room_model = None;
        self.watching = None;
        self.replay_paused = false;
        self.replay_pace = 0;
        self.screen = ResultsScreen::new();
        self.out = None;
        self.win = None;
        self.skipping = false;
        self.results = None;
        let shown = self.config.take();
        self.menu.set_baking(&self.lang, false);
        self.ahead_due = Some(self.now + AHEAD_SETTLES);
        let mut effects = vec![Effect::StopMatch, Effect::GrabCursor(false)];
        // The match's ship stays drawn behind the menu unless the menu offers another.
        let offered = self.menu.picked_layout().map(|l| l.resource_name.as_str());
        if shown.is_some_and(|c| Some(c.ship.resource_name.as_str()) != offered) {
            effects.extend(self.menu_ship());
        }
        effects
    }

    fn save_settings(&mut self) {
        if let Err(why) = self.settings.save(&self.settings_path) {
            log::warn!(
                "the settings could not be saved to {}: {why}",
                self.settings_path.display()
            );
        }
    }

    /// Saves the keys: no file written for the game's own where there was none.
    fn save_bindings(&self) {
        if self.bindings.is_default() && !self.bindings_path.exists() {
            return;
        }
        if let Err(why) = self.bindings.save(&self.bindings_path) {
            log::warn!(
                "the keys could not be saved to {}: {why}",
                self.bindings_path.display()
            );
        }
    }

    /// A seed for a blank-seed match (xorshift64*): drawn here, where a clock may be read.
    fn draw_seed(&mut self) -> u32 {
        let (seed, state) = self.seed_after();
        self.seeds = state;
        seed
    }

    /// The seed the next blank-seed match will draw, not drawn yet: what is baked ahead for.
    fn next_seed(&self) -> u32 {
        self.seed_after().0
    }

    /// The next seed and the drawer's state once it is drawn.
    fn seed_after(&self) -> (u32, u64) {
        let mut x = self.seeds;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let seed = (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as u32 % (i32::MAX as u32) + 1;
        (seed, x)
    }
}

/// The language the settings name, else the system's (`shell::language::chosen`): one on
/// offer, else English.
fn language_of(settings: &GameSettings, system: &str, data_root: &Path) -> Language {
    let code = shell::language::chosen("", &settings.language, system);
    Language::load(&code, data_root)
}

/// The system's language as a code (`fr-FR`), or "" where it says none: the user's locale
/// on Windows, `LC_ALL`, `LC_MESSAGES` or `LANG` elsewhere.
pub fn system_language() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultLocaleName(name: *mut u16, size: i32) -> i32;
        }
        let mut name = [0u16; 85];
        // SAFETY: the buffer holds LOCALE_NAME_MAX_LENGTH (85) UTF-16 units, as the call asks.
        let written = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        let len = usize::try_from(written).unwrap_or(0).saturating_sub(1);
        String::from_utf16_lossy(&name[..len.min(name.len())])
    }
    #[cfg(not(windows))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.is_empty())
            .unwrap_or_default()
    }
}

/// The match choices make: their config under the rules, or a crowd's (ADR 0006) where they
/// ask for more seats than any ship of her data takes — her match at her own most seats,
/// then crowded.
pub fn config_of(
    rules: &Arc<MatchRules>,
    choices: &MatchChoices,
) -> Result<Arc<MatchConfig>, String> {
    let mut chosen = choices.clone();
    let seats = chosen.seats;
    let crowd = seats >= sim::crowd::FEWEST;
    if crowd {
        chosen.seats = 0;
    }
    let problems = chosen.problems(rules);
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let mut config = chosen
        .config(rules, None)
        .ok_or_else(|| "no match of these choices".to_string())?;
    if crowd {
        chosen.seats = config.ship.max_seats;
        let own = chosen
            .config(rules, None)
            .ok_or_else(|| "no match of these choices".to_string())?;
        config = Arc::new(
            sim::crowd::crowd_config(&own, seats)
                .ok_or_else(|| format!("no crowd of {seats} on {}", chosen.ship))?,
        );
    }
    let problems = config.problems();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    Ok(config)
}

/// The room's choices as the offline menu's fields stand, the time of day among them.
fn room_choices_of(menu: &MainMenu) -> RoomChoices {
    RoomChoices {
        time: dusk::code(menu.time).to_string(),
        ..RoomChoices::of(&menu.picked(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shell::match_results::PRESS_GUARD;
    use shell::settings_menu::Setting;

    /// A settings folder of a test's own, emptied.
    fn temp_folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("last_one_dry-flow-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn flow(folder: &Path) -> Flow {
        Flow::new(Setup {
            data_root: PathBuf::from(bots::data_root()),
            settings_folder: folder.to_path_buf(),
            credits: credits_register(),
            seed: 1701,
            system_language: String::new(),
        })
        .expect("the flow")
    }

    fn has(effects: &[Effect], wanted: fn(&Effect) -> bool) -> bool {
        effects.iter().any(wanted)
    }

    /// The config a press asked for, and its seat.
    fn started(effects: &[Effect]) -> (Arc<MatchConfig>, i32) {
        effects
            .iter()
            .find_map(|effect| match effect {
                Effect::StartMatch {
                    config, local_seat, ..
                } => Some((Arc::clone(config), *local_seat)),
                _ => None,
            })
            .expect("a match started")
    }

    fn over() -> Ending {
        Ending {
            over: true,
            out_due: false,
            out: None,
            results: Some(Arc::new(ResultsModel {
                title: "You were the last one dry".into(),
                headings: vec!["Place".into()],
                rows: Vec::new(),
                fate: String::new(),
                session: None,
                hint: String::new(),
            })),
            ..Ending::default()
        }
    }

    /// The match whose sinking the effects ask to be baked ahead, if any.
    fn ahead(effects: &[Effect]) -> Option<Arc<MatchConfig>> {
        effects.iter().find_map(|effect| match effect {
            Effect::BakeAhead(config) => Some(Arc::clone(config)),
            _ => None,
        })
    }

    /// A ship the menu read to list her is the very one her matches are made of: the menu's
    /// ship shown, the match argued and the match Play makes read no file again (ADR 0090).
    #[test]
    fn a_ship_the_menu_listed_is_the_one_her_matches_are_made_of() {
        let folder = temp_folder("fleet");
        let mut flow = flow(&folder);
        let count = flow.menu().ships(flow.lang()).shown.len();
        assert!(count > 1, "a fleet of several");
        let mut now = 1.0;
        for ship in 0..count {
            flow.update(now, None);
            flow.press(Press::Menu(MenuInput::Ship(ship)));
            let listed = Arc::clone(flow.menu().picked_layout().expect("she reads"));
            let shown = flow.menu_ship().first().and_then(Effect::shown).cloned();
            let shown = shown.expect("the menu's ship");
            assert!(
                Arc::ptr_eq(&shown.ship, &listed),
                "{}: the menu's ship read again",
                listed.resource_name
            );
            let mut argued = MatchChoices::new();
            argued.ship = listed.resource_name.clone();
            argued.seed_text = "7".into();
            let argued = flow.config_over(&argued).expect("a match of her");
            assert!(Arc::ptr_eq(&argued.ship, &listed), "the match argued");
            now += 1.0;
        }
        flow.update(now, None);
        let listed = Arc::clone(flow.menu().picked_layout().expect("she reads"));
        let (played, _) = started(&flow.press(Press::Menu(MenuInput::Play)));
        assert!(Arc::ptr_eq(&played.ship, &listed), "the match Play makes");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The sinking of the match Play would make is baked ahead once the menu's choices have
    /// stood a while, and behind the results Play again's (ADR 0088): the match then made
    /// shares its rule. What never touches her sinking bakes nothing anew.
    #[test]
    fn the_sinking_of_the_match_play_makes_is_baked_ahead() {
        let folder = temp_folder("ahead");
        let mut flow = flow(&folder);
        assert!(ahead(&flow.update(AHEAD_SETTLES * 0.5, None)).is_none());
        let first = ahead(&flow.update(AHEAD_SETTLES, None)).expect("the menu's own match");
        assert!(first.choosing().is_some(), "its rule begun");
        assert!(ahead(&flow.update(1.0, None)).is_none(), "once");

        // Another ship picked: hers once she has stood picked, on the seed still to be drawn.
        let tug = flow
            .menu()
            .ships(flow.lang())
            .shown
            .iter()
            .position(|name| name.to_lowercase().contains("tug"))
            .expect("the tug in the fleet");
        let mut now = 2.0;
        flow.update(now, None);
        flow.press(Press::Menu(MenuInput::Ship(tug)));
        assert!(ahead(&flow.update(now + AHEAD_SETTLES * 0.5, None)).is_none());
        now += AHEAD_SETTLES;
        let hers = ahead(&flow.update(now, None)).expect("the tug's");
        assert_eq!(
            hers.ship.resource_name,
            flow.menu().picked_layout().unwrap().resource_name
        );
        assert_eq!(hers.match_seed, first.match_seed, "no seed drawn yet");
        flow.press(Press::Menu(MenuInput::Bonuses(false)));
        now += AHEAD_SETTLES;
        assert!(
            ahead(&flow.update(now, None)).is_none(),
            "bonuses never touch her sinking"
        );

        // A seed typed is baked for as typed; blank again, the next to be drawn.
        flow.press(Press::Menu(MenuInput::Seed("77".into())));
        now += AHEAD_SETTLES;
        let typed = ahead(&flow.update(now, None)).expect("the seed typed");
        assert_eq!(typed.match_seed, 77);
        flow.press(Press::Menu(MenuInput::Seed(String::new())));
        now += AHEAD_SETTLES;
        let hers = ahead(&flow.update(now, None)).expect("the seed blank again");
        assert_eq!(hers.match_seed, first.match_seed);

        // Play: the match made shares the rule baked ahead.
        let (config, _) = started(&flow.press(Press::Menu(MenuInput::Play)));
        assert_eq!(config.match_seed, hers.match_seed, "the seed baked for");
        assert!(config.same_sinking(Some(&hers)), "one rule, baked once");
        assert!(!config.same_sinking(Some(&typed)));

        // Behind the results, Play again's: the next seed's.
        flow.made(Ok(()));
        now += 60.0;
        assert!(ahead(&flow.update(now, Some(&over()))).is_none());
        now += AHEAD_SETTLES.max(PRESS_GUARD);
        let next = ahead(&flow.update(now, Some(&over()))).expect("Play again's");
        assert_ne!(next.match_seed, config.match_seed);
        let (again, _) = started(&flow.press(Press::Results(ResultsPress::Again)));
        assert!(again.same_sinking(Some(&next)));
    }

    #[test]
    fn menu_play_pause_resume_results_again_and_back_to_the_menu() {
        let folder = temp_folder("round");
        let mut flow = flow(&folder);
        assert_eq!(flow.state(), State::Menu);
        let mut now = 0.0;
        assert!(flow.update(now, None).is_empty());

        // Play the tug: the menu bakes, a match of her is asked for, seat 0 played.
        let tug = flow
            .menu()
            .ships(flow.lang())
            .shown
            .iter()
            .position(|name| name.to_lowercase().contains("tug"))
            .expect("the tug in the fleet");
        let picked = flow.press(Press::Menu(MenuInput::Ship(tug)));
        assert!(
            picked.iter().all(|e| matches!(e, Effect::ShowShip(_))),
            "a ship picked is only shown"
        );
        let effects = flow.press(Press::Menu(MenuInput::Play));
        let (config, seat) = started(&effects);
        assert_eq!(seat, 0);
        assert_eq!(
            config.ship.resource_name,
            flow.menu().picked_layout().unwrap().resource_name
        );
        assert!(config.match_seed > 0, "a blank seed is drawn");
        assert_eq!(flow.state(), State::Making { rematch: false });
        assert!(flow.menu().baking, "the menu holds Play while it bakes");
        assert!(
            flow.press(Press::Menu(MenuInput::Play)).is_empty(),
            "Play is held while baking"
        );

        // Made: played, the pointer taken, the seat given back.
        let effects = flow.made(Ok(()));
        assert_eq!(flow.state(), State::Playing);
        assert!(!flow.menu().baking);
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
        assert!(has(&effects, |e| matches!(e, Effect::HoldInput(false))));
        let going = Ending::default();
        now += 1.0;
        assert!(flow.update(now, Some(&going)).is_empty());

        // Esc pauses: the match stands still, the seat held, the pointer free.
        let effects = flow.press(Press::PauseKey);
        assert_eq!(flow.state(), State::Paused);
        assert!(flow.paused());
        assert!(has(&effects, |e| matches!(e, Effect::PauseMatch(true))));
        assert!(has(&effects, |e| matches!(e, Effect::HoldInput(true))));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(
            flow.press(Press::PauseKey).is_empty(),
            "Esc on the pause is its own Back (Resume), not the key again"
        );
        let effects = flow.press(Press::Pause(PauseChoice::Resume));
        assert_eq!(flow.state(), State::Playing);
        assert!(has(&effects, |e| matches!(e, Effect::PauseMatch(false))));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));

        // The match over: the results, the pointer free, the seat held.
        now += 60.0;
        let effects = flow.update(now, Some(&over()));
        assert_eq!(flow.state(), State::Results);
        assert!(flow.results_screen().shown());
        assert!(flow.results().is_some());
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(has(&effects, |e| matches!(e, Effect::HoldInput(true))));
        assert!(
            flow.press(Press::Results(ResultsPress::Again)).is_empty(),
            "the press guard holds a press mashed as the results come up"
        );

        // Again: the same choices on a fresh seed, the results up while it bakes.
        now += PRESS_GUARD;
        flow.update(now, Some(&over()));
        let effects = flow.press(Press::Results(ResultsPress::Again));
        let (again, seat) = started(&effects);
        assert_eq!(seat, 0);
        assert_eq!(again.ship.resource_name, config.ship.resource_name);
        assert_ne!(again.match_seed, config.match_seed, "a fresh seed");
        assert_eq!(flow.state(), State::Making { rematch: true });
        assert!(flow.in_match() && flow.results_screen().shown());
        assert!(
            flow.press(Press::Results(ResultsPress::Again)).is_empty(),
            "no second Again while baking"
        );
        flow.made(Ok(()));
        assert_eq!(flow.state(), State::Playing);
        assert!(
            !flow.results_screen().shown(),
            "a new match, its results down"
        );
        assert!(flow.results().is_none());

        // Over again, then back to the menu: the match stopped.
        now += 60.0;
        flow.update(now, Some(&over()));
        now += PRESS_GUARD;
        flow.update(now, Some(&over()));
        let effects = flow.press(Press::Results(ResultsPress::Menu));
        assert_eq!(flow.state(), State::Menu);
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));

        // From the pause too.
        let effects = flow.press(Press::Menu(MenuInput::Watch));
        assert_eq!(started(&effects).1, -1, "watched: nobody's seat");
        flow.made(Ok(()));
        flow.press(Press::PauseKey);
        let effects = flow.press(Press::Pause(PauseChoice::Menu));
        assert_eq!(flow.state(), State::Menu);
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
        assert!(has(
            &flow.press(Press::Menu(MenuInput::Quit)),
            |e| matches!(e, Effect::Quit)
        ));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_out_plate_takes_the_pointer_and_esc_watches_on() {
        let folder = temp_folder("out");
        let mut flow = flow(&folder);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        let out = Ending {
            over: false,
            out_due: true,
            out: Some(Arc::new(OutModel {
                title: "Overboard".into(),
                hint: String::new(),
            })),
            ..Ending::default()
        };
        let effects = flow.update(1.0, Some(&out));
        assert!(flow.results_screen().out_up());
        assert!(flow.out().is_some());
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(
            flow.press(Press::Click).is_empty(),
            "the plate has the pointer"
        );
        flow.update(1.0 + PRESS_GUARD, Some(&out));
        let effects = flow.press(Press::PauseKey);
        assert_eq!(flow.state(), State::Playing, "Esc on the plate watches on");
        assert!(!flow.results_screen().out_up());
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The out plate's Skip to result (ADR 0108): the match stepped unseen, the plate staying
    /// up for how far it has got; Keep watching goes back to its pace, and the results end it.
    #[test]
    fn the_out_plate_skips_to_the_result() {
        let folder = temp_folder("skip");
        let mut flow = flow(&folder);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        let out = Ending {
            out_due: true,
            out: Some(Arc::new(OutModel {
                title: "Overboard".into(),
                hint: String::new(),
            })),
            ..Ending::default()
        };
        flow.update(1.0, Some(&out));
        assert!(
            flow.press(Press::Results(ResultsPress::Skip)).is_empty(),
            "the press guard holds"
        );
        flow.update(1.0 + PRESS_GUARD, Some(&out));
        let effects = flow.press(Press::Results(ResultsPress::Skip));
        assert!(has(&effects, |e| matches!(e, Effect::SkipMatch(true))));
        assert!(
            flow.skipping() && flow.results_screen().out_up(),
            "up as it skips"
        );
        let effects = flow.press(Press::Results(ResultsPress::Pause));
        assert!(has(&effects, |e| matches!(e, Effect::SkipMatch(false))));
        assert!(!flow.skipping() && !flow.results_screen().out_up());

        // A fresh match's plate, skipped to its results.
        flow.press(Press::PauseKey);
        flow.press(Press::Pause(PauseChoice::Menu));
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        flow.update(10.0, Some(&out));
        flow.update(10.0 + PRESS_GUARD + 0.01, Some(&out));
        flow.press(Press::Results(ResultsPress::Skip));
        assert!(flow.skipping());
        flow.update(12.0, Some(&over()));
        assert_eq!(flow.state(), State::Results, "the result, skipped to");
        assert!(!flow.skipping());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The win's plate (ADR 0107): up as the seat played wins, the seat held and the pointer
    /// freed; Continue plays on, Esc brings it back, Results (or R) stops the match, and the
    /// results come with the ending that says it stopped.
    #[test]
    fn the_win_plate_offers_continue_and_results() {
        let folder = temp_folder("won");
        let mut flow = flow(&folder);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        let won = Ending {
            decided: true,
            won: true,
            win: Some(Arc::new(WinModel {
                title: "You won".into(),
                line: String::new(),
                hint: String::new(),
            })),
            results: over().results,
            ..Ending::default()
        };
        let effects = flow.update(1.0, Some(&won));
        assert!(flow.results_screen().won_up() && flow.win().is_some());
        assert!(has(&effects, |e| matches!(e, Effect::HoldInput(true))));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(
            flow.press(Press::Click).is_empty(),
            "the plate has the pointer"
        );
        assert!(
            flow.press(Press::PauseKey).is_empty(),
            "the press guard holds"
        );
        let mut now = 1.0 + PRESS_GUARD;
        flow.update(now, Some(&won));
        let effects = flow.press(Press::Results(ResultsPress::Continue));
        assert!(has(&effects, |e| matches!(e, Effect::HoldInput(false))));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
        assert!(!flow.results_screen().won_up() && flow.results_screen().won());
        now += 5.0;
        flow.update(now, Some(&won));
        assert!(!flow.results_screen().won_up(), "offered once a match");
        assert_eq!(flow.state(), State::Playing, "played on");

        // Esc brings it back, not the pause; R is its Results.
        let effects = flow.press(Press::PauseKey);
        assert!(flow.results_screen().won_up() && flow.state() == State::Playing);
        assert!(has(&effects, |e| matches!(e, Effect::HoldInput(true))));
        now += PRESS_GUARD;
        flow.update(now, Some(&won));
        let effects = flow.press(Press::Results(ResultsPress::Again));
        assert!(has(&effects, |e| matches!(e, Effect::FinishMatch)));
        assert_eq!(flow.state(), State::Playing, "until the match has stopped");
        let stopped = Ending {
            over: true,
            ..won.clone()
        };
        flow.update(now + 0.05, Some(&stopped));
        assert_eq!(flow.state(), State::Results);
        assert!(flow.results().is_some(), "the results made at the win");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn settings_changed_are_saved_and_read_back() {
        let folder = temp_folder("settings");
        let mut flow = flow(&folder);
        assert_eq!(*flow.settings(), GameSettings::default(), "none saved yet");
        assert!(flow.press(Press::Menu(MenuInput::Settings)).is_empty());
        assert_eq!(flow.state(), State::Settings { under: Under::Menu });
        let effects = flow.press(Press::Settings(SettingsInput::Slider(Setting::Fov, 101.4)));
        assert!(has(&effects, |e| matches!(
            e,
            Effect::ApplySettings { window: false }
        )));
        flow.press(Press::Settings(SettingsInput::Toggle(
            Setting::InvertY,
            true,
        )));
        let effects = flow.press(Press::Settings(SettingsInput::List(Setting::Window, 0)));
        assert!(has(&effects, |e| matches!(
            e,
            Effect::ApplySettings { window: true }
        )));
        assert!(
            !GameSettings::path_in(&folder).exists(),
            "kept as they change, saved as the screen closes"
        );
        flow.press(Press::Settings(SettingsInput::Back));
        assert_eq!(flow.state(), State::Menu);
        let read = GameSettings::read(&GameSettings::path_in(&folder));
        assert_eq!(read.fov_deg, 101.0);
        assert!(read.invert_y);
        assert_eq!(read.window, shell::game_settings::Window::Windowed);
        assert_eq!(read, *flow.settings());

        // The time of day picked on the menu is saved at once; a new flow reads it all back.
        flow.press(Press::Menu(MenuInput::Time(1)));
        let again = self::flow(&folder);
        assert_eq!(again.settings().time_of_day, "dusk");
        assert_eq!(again.settings().fov_deg, 101.0);
        assert_eq!(again.menu().time, drawing::dusk::TimeOfDay::Dusk);

        // From the pause, Back goes back to the pause.
        let mut flow = again;
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        flow.press(Press::PauseKey);
        flow.press(Press::Pause(PauseChoice::Settings));
        assert_eq!(
            flow.state(),
            State::Settings {
                under: Under::Pause
            }
        );
        flow.press(Press::Settings(SettingsInput::Back));
        assert_eq!(flow.state(), State::Paused);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_match_thread_that_died_returns_to_the_menu_saying_so() {
        let folder = temp_folder("failed");
        let mut flow = flow(&folder);
        let caught = crate::crash::Caught {
            text: "the sea came in".into(),
            report: Some(PathBuf::from("crash-2026-12-09_14-05-03.txt")),
        };
        assert!(flow.failed(&caught).is_empty(), "nothing out of a match");
        flow.press(Press::Menu(MenuInput::Seed("7".into())));
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        assert_eq!(flow.state(), State::Playing);
        let effects = flow.failed(&caught);
        assert_eq!(flow.state(), State::Menu);
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(flow
            .menu()
            .problem
            .contains("crash-2026-12-09_14-05-03.txt"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// `main`'s match of `--ship --seed --seats` is made here now, as `bots::config` made it.
    #[test]
    fn the_command_lines_match_is_the_one_bots_config_made() {
        let folder = temp_folder("argued");
        let flow = flow(&folder);
        for (ship, seed, seats) in [("tug", 7, 6), ("steamer", 1701, 8)] {
            let mut choices = MatchChoices::new();
            choices.ship = ship.into();
            choices.seed_text = seed.to_string();
            choices.seats = seats as i32;
            let ours = config_of(flow.rules(), &choices).expect("a match");
            let theirs = bots::config(ship, seed, seats);
            assert_eq!(ours.data_hash(), theirs.data_hash(), "{ship}");
            assert_eq!(
                (ours.match_seed, ours.seats, ours.humans, &ours.bot_tier),
                (
                    theirs.match_seed,
                    theirs.seats,
                    theirs.humans,
                    &theirs.bot_tier
                ),
                "{ship}"
            );
            assert_eq!(ours.bonus_rules.is_some(), theirs.bonus_rules.is_some());
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn credits_open_and_close() {
        let folder = temp_folder("credits");
        let mut flow = flow(&folder);
        flow.press(Press::Menu(MenuInput::Credits));
        assert_eq!(flow.state(), State::Credits);
        assert!(flow.credits().len() > 2, "the register read");
        flow.press(Press::CreditsBack);
        assert_eq!(flow.state(), State::Menu);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A bot match on the tug, asked for by the flow, made and stepped as the match thread
    /// steps it to its end: its results made there, in `Seen`, and up on the flow.
    #[test]
    fn a_played_match_ends_in_its_results_through_the_match_thread() {
        let folder = temp_folder("played");
        let mut flow = flow(&folder);
        let tug = flow
            .menu()
            .ships(flow.lang())
            .shown
            .iter()
            .position(|name| name.to_lowercase().contains("tug"))
            .expect("the tug");
        flow.press(Press::Menu(MenuInput::Ship(tug)));
        flow.press(Press::Menu(MenuInput::Fast(true)));
        flow.press(Press::Menu(MenuInput::Seed("1701".into())));
        let effects = flow.press(Press::Menu(MenuInput::Play));
        let (config, local_seat, session) = effects
            .into_iter()
            .find_map(|effect| match effect {
                Effect::StartMatch {
                    config,
                    local_seat,
                    session,
                    ..
                } => Some((config, local_seat, session)),
                _ => None,
            })
            .expect("a match asked for");
        assert_eq!(config.match_seed, 1701, "the seed typed");
        let pool = Arc::new(shoal_jobs::JobPool::new(2));
        let mut game = crate::match_loop::MatchLoop::begin_in(
            Arc::clone(&config),
            pool,
            local_seat,
            session.clone(),
        )
        .wait()
        .expect("the match made");
        flow.made(Ok(()));
        // The seat played stands still (no wish): it goes out, and the out plate is offered.
        let mut out_offered = false;
        let max_ticks = 30 * 60 * 20;
        let mut now = 0.0;
        while !game.done() && game.now.tick < max_ticks {
            game.step();
            now += sim::ticks::Ticks::SECONDS_PER_TICK;
            flow.update(now, Some(&game.now.ending));
            out_offered |= flow.results_screen().out_up();
        }
        assert!(game.done(), "the match ends within {max_ticks} ticks");
        assert!(
            game.runner().is_decided(),
            "at its result: the seat played out, nobody plays on (ADR 0107)"
        );
        let ending = &game.now.ending;
        assert!(ending.over && !ending.out_due);
        let results = ending
            .results
            .as_ref()
            .expect("the results made at its end");
        assert_eq!(results.rows.len(), config.seats as usize);
        assert_eq!(results.rows.iter().filter(|row| row.local).count(), 1);
        assert!(!results.title.is_empty());
        assert!(results.fate.starts_with("Tug"), "{}", results.fate);
        assert_eq!(flow.state(), State::Results);
        assert!(Arc::ptr_eq(flow.results().unwrap(), results));
        if ending.out.is_some() {
            assert!(out_offered, "the out plate was up while the match went on");
        }
        let tally = session.expect("the data has session points");
        assert_eq!(tally.lock().unwrap().matches(), 1, "counted once");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The ship a ShowShip among effects asks for.
    fn shown(effects: &[Effect]) -> Option<Arc<MatchConfig>> {
        effects.iter().find_map(|effect| match effect {
            Effect::ShowShip(config) => Some(Arc::clone(config)),
            _ => None,
        })
    }

    fn ship_named(flow: &Flow, like: &str) -> usize {
        flow.menu()
            .ships(flow.lang())
            .shown
            .iter()
            .position(|name| name.to_lowercase().contains(like))
            .unwrap_or_else(|| panic!("{like} in the fleet"))
    }

    #[test]
    fn a_ship_played_before_she_settles_is_never_shown_behind_the_match() {
        let folder = temp_folder("settle");
        let mut flow = flow(&folder);
        let tug = ship_named(&flow, "tug");
        let trawler = ship_named(&flow, "trawler");
        let picked = if flow.menu().ship == tug {
            trawler
        } else {
            tug
        };
        flow.press(Press::Menu(MenuInput::Ship(picked)));
        let (config, _) = started(&flow.press(Press::Menu(MenuInput::Play)));
        assert_eq!(
            config.ship.resource_name,
            flow.menu().picked_layout().unwrap().resource_name
        );
        assert!(shown(&flow.update(SHIP_SETTLES * 2.0, None)).is_none());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_menu_shows_the_ship_it_offers() {
        let folder = temp_folder("show");
        let mut flow = flow(&folder);
        let start = shown(&flow.menu_ship()).expect("the menu's ship at the start");
        let offered = |flow: &Flow| flow.menu().picked_layout().unwrap().resource_name.clone();
        assert_eq!(start.ship.resource_name, offered(&flow));

        // Another ship picked: hers shown, as the menu's choices make her.
        let other = if offered(&flow).to_lowercase().contains("tug") {
            ship_named(&flow, "trawler")
        } else {
            ship_named(&flow, "tug")
        };
        // Stepped over on the way (picked, then another picked before she settles): never
        // shown; the one stopped on shown once she has stood SHIP_SETTLES.
        let passed = ship_named(&flow, "barque");
        assert!(shown(&flow.press(Press::Menu(MenuInput::Ship(passed)))).is_none());
        assert!(shown(&flow.update(0.1, None)).is_none());
        let effects = flow.press(Press::Menu(MenuInput::Ship(other)));
        assert!(
            shown(&effects).is_none(),
            "not yet: she may be stepped over"
        );
        assert!(shown(&flow.update(0.1 + SHIP_SETTLES * 0.5, None)).is_none());
        let picked = shown(&flow.update(0.1 + SHIP_SETTLES, None)).expect("she settled");
        assert_eq!(picked.ship.resource_name, offered(&flow));
        assert_ne!(picked.ship.resource_name, start.ship.resource_name);
        assert_eq!(picked.seats, flow.menu().picked(false).seats);
        assert!(shown(&flow.update(1.0, None)).is_none(), "shown once");

        // The same ship again, or her seats, or the menu's other fields: nothing to redraw.
        assert!(shown(&flow.press(Press::Menu(MenuInput::Ship(other)))).is_none());
        assert!(shown(&flow.update(2.0, None)).is_none());
        assert!(shown(&flow.press(Press::Menu(MenuInput::Seats(0)))).is_none());
        assert!(shown(&flow.press(Press::Menu(MenuInput::Fast(true)))).is_none());

        // Played and left: her ship is the menu's, still drawn.
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        flow.press(Press::PauseKey);
        let effects = flow.press(Press::Pause(PauseChoice::Menu));
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
        assert!(shown(&effects).is_none(), "her ship is the menu's");

        // A match of another ship (--play) left for the menu: the menu's ship drawn again.
        let mut titanic = MatchChoices::new().with_seed("7");
        titanic.ship = "titanic".into();
        titanic.seats = 8;
        let config = config_of(flow.rules(), &titanic).expect("the titanic");
        flow.play_config(config);
        flow.made(Ok(()));
        flow.press(Press::PauseKey);
        let effects = flow.press(Press::Pause(PauseChoice::Menu));
        let back = shown(&effects).expect("the menu's ship again");
        assert_eq!(back.ship.resource_name, offered(&flow));
        let stop = effects
            .iter()
            .position(|e| matches!(e, Effect::StopMatch))
            .unwrap();
        let show = effects
            .iter()
            .position(|e| matches!(e, Effect::ShowShip(_)))
            .unwrap();
        assert!(stop < show, "the match dropped before she is redrawn");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_key_row_binds_the_next_key_heard_and_the_keys_are_kept() {
        use crate::bindings::KeyInput;
        use shoal_app::KeyCode;

        let folder = temp_folder("keys");
        let mut flow = flow(&folder);
        assert!(flow.bindings().is_default());
        flow.press(Press::Menu(MenuInput::Settings));
        let j = KeyInput::Key(KeyCode::KeyJ);
        assert!(flow.press(Press::Bind(j)).is_empty(), "no row waits");
        assert!(flow.bindings().is_default());

        flow.press(Press::Settings(SettingsInput::Listen("jump".into())));
        assert_eq!(flow.settings_menu().rebinding.as_deref(), Some("jump"));
        flow.press(Press::Bind(j));
        assert_eq!(
            flow.settings_menu().rebinding,
            None,
            "bound: it stops waiting"
        );
        assert_eq!(flow.bindings().shown("jump"), Some(j));
        assert_eq!(flow.keys().word("jump"), "J", "the hints say it");

        // Escape cannot be bound: the row waits on, and Back stops it.
        flow.press(Press::Settings(SettingsInput::Listen("grab".into())));
        flow.press(Press::Bind(KeyInput::Key(KeyCode::Escape)));
        assert_eq!(flow.settings_menu().rebinding.as_deref(), Some("grab"));
        flow.press(Press::Settings(SettingsInput::Back));
        assert_eq!(flow.settings_menu().rebinding, None);
        assert!(
            matches!(flow.state(), State::Settings { .. }),
            "Back stopped the wait"
        );

        // Closed: saved, and read back by the next run.
        flow.press(Press::Settings(SettingsInput::Back));
        assert_eq!(flow.state(), State::Menu);
        let again = self::flow(&folder);
        assert_eq!(again.bindings().shown("jump"), Some(j));
        assert_eq!(again.keys().word("jump"), "J");

        // Reset: the game's keys.
        let mut flow = again;
        flow.press(Press::Menu(MenuInput::Settings));
        flow.press(Press::Settings(SettingsInput::ResetKeys));
        assert!(flow.bindings().is_default());
        assert_eq!(
            flow.keys().word("jump"),
            KeyWords::keyboard(flow.lang()).word("jump")
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_crowd_is_made_past_her_own_seats() {
        let folder = temp_folder("crowd");
        let flow = flow(&folder);
        let mut choices = MatchChoices::new().with_seed("7");
        choices.ship = "titanic".into();
        choices.seats = 64;
        let config = config_of(flow.rules(), &choices).expect("a crowd");
        assert_eq!(config.seats, 64);
        assert!(config.ship.max_seats >= 64);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The match and the recording a StartMatch among effects asks for.
    fn asked(effects: Vec<Effect>) -> (Arc<MatchConfig>, i32, Option<Recording>) {
        effects
            .into_iter()
            .find_map(|effect| match effect {
                Effect::StartMatch {
                    config,
                    local_seat,
                    recording,
                    ..
                } => Some((config, local_seat, recording.map(|r| *r))),
                _ => None,
            })
            .expect("a match asked for")
    }

    /// The replay a WatchReplay among effects asks for, and the match it is made on.
    fn watched(effects: &[Effect]) -> (Arc<MatchConfig>, Arc<ReplayFile>) {
        effects
            .iter()
            .find_map(|effect| match effect {
                Effect::WatchReplay { config, replay } => {
                    Some((Arc::clone(config), Arc::clone(replay)))
                }
                _ => None,
            })
            .expect("a replay asked for")
    }

    /// A replay stepped to its end on this thread, as the match thread steps it.
    fn replayed(config: &Arc<MatchConfig>, replay: &ReplayFile) -> MatchLoop {
        let mut game = MatchLoop::replaying(config, replay);
        while !game.done() {
            game.step();
        }
        game
    }

    use crate::match_loop::MatchLoop;

    /// A match played on the tug to its end: recorded, offered on the results and watched again
    /// from its log to the same end, tick for tick; then the menu's Replays: Watch, Esc, Delete, Back.
    #[test]
    fn a_match_played_is_kept_and_its_replay_plays_it_again() {
        let folder = temp_folder("replayed");
        let mut flow = flow(&folder);
        let tug = ship_named(&flow, "tug");
        flow.press(Press::Menu(MenuInput::Ship(tug)));
        flow.press(Press::Menu(MenuInput::Fast(true)));
        flow.press(Press::Menu(MenuInput::Seed("1701".into())));
        let (config, local_seat, recording) = asked(flow.press(Press::Menu(MenuInput::Play)));
        let recording = recording.expect("a match played is recorded");
        assert_eq!(recording.store.folder, folder.join(REPLAYS_FOLDER));
        assert_eq!(recording.keep_newest, 20, "the replay data's newest kept");
        let pool = Arc::new(shoal_jobs::JobPool::new(2));
        let mut game = MatchLoop::begin_in(Arc::clone(&config), pool, local_seat, None)
            .wait()
            .expect("the match made");
        game.recording = Some(recording);
        flow.made(Ok(()));
        let mut now = 0.0;
        while !game.done() && game.now.tick < 30 * 60 * 20 {
            game.step();
            now += sim::ticks::Ticks::SECONDS_PER_TICK;
            flow.update(now, Some(&game.now.ending));
        }
        assert!(game.done() && game.runner().is_decided(), "the match ends");
        assert_eq!(flow.state(), State::Results);
        let kept = game
            .now
            .ending
            .replay
            .clone()
            .expect("recorded as it ended");
        assert!(kept.ended);
        assert_eq!(kept.winner, game.runner().sim.state.winner());
        assert!(flow.replay_playable(), "the results offer it");
        assert_eq!(
            flow.replay_store().list().len(),
            1,
            "saved beside the settings"
        );
        let (end_tick, digest) = (game.runner().tick(), game.runner().digest.hex().to_string());
        drop(game);
        assert_eq!(flow.replay_store().list().len(), 1, "recorded once");

        // Watch replay, from the results: the match the replay's choices make, its log.
        now += PRESS_GUARD + 0.1;
        flow.update(now, None);
        let effects = flow.press(Press::Results(ResultsPress::WatchReplay));
        let (replay_config, replay) = watched(&effects);
        assert!(Arc::ptr_eq(&replay, &kept));
        assert_eq!(replay_config.match_seed, 1701);
        assert!(
            replay_config.same_sinking(Some(&config)),
            "the sinking of the match just played, not baked again"
        );
        assert_eq!(flow.state(), State::Making { rematch: true });
        assert!(
            flow.press(Press::Results(ResultsPress::WatchReplay))
                .is_empty(),
            "not twice while it is made"
        );

        // Its eyes start in seat 0's, and step round every seat, out or not.
        let mut again = MatchLoop::replaying(&replay_config, &replay);
        assert!(again.is_replay() && again.local_seat < 0);
        assert_eq!(again.now.eyes, 0);
        let seats = replay_config.seats;
        again.wish.lock().unwrap().cycle = -1;
        again.step();
        assert_eq!(again.now.eyes, seats - 1, "back from seat 0 to the last");
        again.wish.lock().unwrap().cycle = 1;
        again.step();
        assert_eq!(again.now.eyes, 0);
        assert!(again.now.hud.is_some(), "its HUD up");
        while !again.done() {
            again.step();
        }
        assert!(again.done(), "the replay ends as the match did");
        assert!(again.runner().is_decided(), "at its result");
        assert_eq!(again.runner().tick(), end_tick);
        assert_eq!(
            again.runner().digest.hex(),
            digest,
            "the same match, tick for tick"
        );
        assert!(
            again.now.hud.as_ref().is_some_and(|hud| hud.over_replay),
            "a replay keeps its HUD up to its last tick"
        );
        // Standing at its end, Q / E still move the eyes.
        again.wish.lock().unwrap().cycle = 1;
        assert!(again.look_again());
        assert_eq!(again.now.eyes, 1);
        assert!(!again.look_again(), "nothing more asked");
        drop(again);
        assert_eq!(
            flow.replay_store().list().len(),
            1,
            "a replay is not recorded"
        );

        // Made: watched, nobody playing; the match's end brings no results.
        let effects = flow.made(Ok(()));
        assert_eq!(flow.state(), State::Replaying);
        assert!(flow.in_match());
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        let ended = Ending {
            over: true,
            ..Ending::default()
        };
        assert!(flow.update(now, Some(&ended)).is_empty());
        assert_eq!(flow.state(), State::Replaying);
        let effects = flow.press(Press::Replay(ReplayPress::Pause));
        assert!(has(&effects, |e| matches!(e, Effect::PauseMatch(true))));
        assert!(flow.replay_paused());
        let effects = flow.press(Press::Replay(ReplayPress::Pause));
        assert!(has(&effects, |e| matches!(e, Effect::PauseMatch(false))));

        // Its pace: twice, four times, and its own again.
        assert_eq!(flow.replay_pace(), 1.0);
        for pace in [2.0, 4.0, 1.0, 2.0] {
            let effects = flow.press(Press::Replay(ReplayPress::Pace));
            let asked = effects.iter().find_map(|e| match e {
                Effect::PaceMatch(asked) => Some(*asked),
                _ => None,
            });
            assert_eq!(asked, Some(pace));
            assert_eq!(flow.replay_pace(), pace);
        }

        // Left: from the results, back to the menu.
        let effects = flow.press(Press::Replay(ReplayPress::Leave));
        assert_eq!(flow.state(), State::Menu);
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
        assert_eq!(flow.replay_pace(), 1.0, "the next replay at its own pace");

        // The menu's Replays: the list, newest first, in the reference's words.
        assert!(flow.press(Press::Menu(MenuInput::Replays)).is_empty());
        assert_eq!(flow.state(), State::Replays);
        let rows = &flow.replays().rows;
        assert_eq!(rows.len(), 1);
        assert!(rows[0].watchable);
        assert!(rows[0].head.starts_with("Tug"), "{}", rows[0].head);
        assert!(
            rows[0].head.ends_with(" won") || rows[0].head.ends_with("The sea won"),
            "{}",
            rows[0].head
        );
        assert!(rows[0].sub.contains("Seed 1701"), "{}", rows[0].sub);

        // Watch: the menu bakes it; Esc goes back to the list.
        let effects = flow.press(Press::Replays(ReplaysChoice::Watch(0)));
        let (listed_config, listed) = watched(&effects);
        assert_eq!(listed.match_seed, 1701);
        assert_eq!(flow.state(), State::Making { rematch: false });
        assert!(flow.menu().baking);
        let game = replayed(&listed_config, &listed);
        assert_eq!(
            game.runner().digest.hex(),
            digest,
            "read back, the same match"
        );
        flow.made(Ok(()));
        assert_eq!(flow.state(), State::Replaying);
        assert_eq!(flow.watched_from(), Some(WatchedFrom::List));
        let effects = flow.press(Press::Replay(ReplayPress::Leave));
        assert_eq!(flow.state(), State::Replays, "back to the list");
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));

        // Delete, then Back.
        flow.press(Press::Replays(ReplaysChoice::Delete(0)));
        assert!(flow.replays().rows.is_empty());
        assert!(flow.replay_store().list().is_empty());
        assert!(!flow.replays().empty.is_empty(), "the line for none");
        flow.press(Press::Replays(ReplaysChoice::Back));
        assert_eq!(flow.state(), State::Menu);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A watched match left a few hundred ticks in is kept as it stood, unfinished, and its
    /// replay plays to where it was left, the same match.
    #[test]
    fn a_match_left_early_is_kept_and_replays_to_where_it_stood() {
        let folder = temp_folder("left");
        let mut flow = flow(&folder);
        let steamer = ship_named(&flow, "steamer");
        flow.press(Press::Menu(MenuInput::Ship(steamer)));
        flow.press(Press::Menu(MenuInput::Seed("42".into())));
        let (config, local_seat, recording) = asked(flow.press(Press::Menu(MenuInput::Watch)));
        assert_eq!(local_seat, -1, "watched");
        let pool = Arc::new(shoal_jobs::JobPool::new(2));
        let mut game = MatchLoop::begin_in(config, pool, local_seat, None)
            .wait()
            .expect("the match made");
        game.recording = recording;
        flow.made(Ok(()));
        for _ in 0..300 {
            game.step();
        }
        let (left_at, digest) = (game.runner().tick(), game.runner().digest.hex().to_string());
        assert!(!game.runner().is_over());
        flow.press(Press::PauseKey);
        let effects = flow.press(Press::Pause(PauseChoice::Menu));
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
        drop(game); // What StopMatch does to the match thread.

        flow.press(Press::Menu(MenuInput::Replays));
        let rows = &flow.replays().rows;
        assert_eq!(rows.len(), 1);
        assert!(
            rows[0].head.ends_with("Left unfinished"),
            "{}",
            rows[0].head
        );
        let effects = flow.press(Press::Replays(ReplaysChoice::Watch(0)));
        let (config, replay) = watched(&effects);
        assert!(replay.choices.as_ref().unwrap().watch);
        let game = replayed(&config, &replay);
        assert!(game.done() && !game.runner().is_over(), "to its log's end");
        assert_eq!(game.runner().tick(), left_at);
        assert_eq!(
            game.runner().digest.hex(),
            digest,
            "the same match, tick for tick"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The replays kept are the newest so many: the oldest pruned as one more is saved.
    #[test]
    fn the_replays_kept_are_the_newest_so_many() {
        let folder = temp_folder("kept");
        let flow = flow(&folder);
        let pool = Arc::new(shoal_jobs::JobPool::new(2));
        let mut saved = Vec::new();
        for seed in ["1", "2", "3"] {
            let mut choices = MatchChoices::new().with_seed(seed);
            choices.ship = "tug".into();
            choices.watch = true;
            let config = config_of(flow.rules(), &choices).expect("the tug");
            let mut game = MatchLoop::begin_in(config, Arc::clone(&pool), -1, None)
                .wait()
                .expect("the match made");
            game.recording = Some(Recording {
                choices,
                rules: Arc::clone(flow.rules()),
                store: flow.replay_store().clone(),
                keep_newest: 2,
            });
            for _ in 0..30 {
                game.step();
            }
            let file = game.record().expect("kept");
            assert_eq!(file.ticks, 30);
            saved.push(flow.replay_store().list()[0].clone());
        }
        let kept = flow.replay_store().list();
        assert_eq!(kept.len(), 2, "the newest two");
        assert_eq!(kept[0], saved[2], "the last saved, first");
        assert!(!kept.contains(&saved[0]), "the oldest gone");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// How a session stands, for the online flow's tests: in a room this player hosts.
    fn in_room(phase: Phase) -> SessionShown {
        use net::room_roster::Player;
        SessionShown {
            phase,
            roster: Some(net::RoomRoster {
                code: "KXRT".into(),
                players: vec![Player::new("Ada", true, false, false)],
                you: 0,
                choices: RoomChoices {
                    seats: 4,
                    ..RoomChoices::default()
                },
                ..net::RoomRoster::default()
            }),
            serial: 1,
            note: None,
            heard_ms: 0,
            now_ms: 0,
            just_ended: false,
        }
    }

    #[test]
    fn play_online_connects_only_under_a_name_the_server_takes() {
        let folder = temp_folder("online-name");
        let mut flow = flow(&folder);
        flow.press(Press::Menu(MenuInput::Online));
        assert_eq!(flow.state(), State::Online);
        assert!(flow.press(Press::Online(OnlineInput::Quick)).is_empty());
        assert!(flow.online_menu().problem, "no name yet");
        flow.press(Press::Online(OnlineInput::Name("Ada".into())));
        let effects = flow.press(Press::Online(OnlineInput::Quick));
        let [Effect::Connect(link)] = effects.as_slice() else {
            panic!("connects");
        };
        assert_eq!(link.ask, Ask::Quick);
        assert_eq!(
            link.server_url,
            online_link::first_server(flow.server_rules())
        );
        assert!(flow.online_menu().busy);
        assert_eq!(flow.settings().player_name, "Ada", "kept for the next run");
        let effects = flow.press(Press::Online(OnlineInput::Back));
        assert!(
            has(&effects, |e| matches!(e, Effect::HangUp)),
            "Back gives up"
        );
        flow.press(Press::Online(OnlineInput::Back));
        assert_eq!(flow.state(), State::Menu);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The server typed on the Online screen is played on and kept for the next run; without
    /// its online data the game says so there and dials nothing, offline as before.
    #[test]
    fn the_server_typed_is_kept_and_online_needs_its_data() {
        let folder = temp_folder("online-server");
        let lan = "ws://192.168.1.20:47923";
        let mut first = flow(&folder);
        first.press(Press::Menu(MenuInput::Online));
        first.press(Press::Online(OnlineInput::Name("Ada".into())));
        first.press(Press::Online(OnlineInput::Server(lan.into())));
        let effects = first.press(Press::Online(OnlineInput::Quick));
        let [Effect::Connect(link)] = effects.as_slice() else {
            panic!("connects");
        };
        assert_eq!(link.server_url, lan);
        assert_eq!(first.settings().server_url, lan);
        assert_eq!(flow(&folder).online_menu().server, lan, "kept");

        let mut bare = flow(&folder);
        bare.net_rules = None;
        bare.press(Press::Menu(MenuInput::Online));
        let said = "This game's online data does not read: reinstall it.";
        assert_eq!(bare.online_menu().status, said);
        bare.press(Press::Online(OnlineInput::Name("Ada".into())));
        let effects = bare.press(Press::Online(OnlineInput::Quick));
        assert!(!has(&effects, |e| matches!(e, Effect::Connect(_))));
        assert_eq!(bare.online_menu().status, said);
        bare.press(Press::Online(OnlineInput::Back));
        assert_eq!(bare.state(), State::Menu, "the offline game as before");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A room, its match begun and played without a pause, its results back to the room.
    #[test]
    fn an_online_match_goes_from_the_room_and_back_to_it() {
        let folder = temp_folder("online-room");
        let mut flow = flow(&folder);
        flow.set_server("ws://127.0.0.1:47923/ws");
        let effects = flow.go_online(Ask::Create, Some("Ada"));
        assert!(has(&effects, |e| matches!(e, Effect::Connect(_))));
        flow.session(&in_room(Phase::Connecting));
        assert_eq!(flow.state(), State::Online, "still connecting");
        flow.session(&in_room(Phase::Room));
        assert_eq!(flow.state(), State::Room);
        let model = flow.room_model().expect("the room shown");
        assert_eq!(model.code, "KXRT");
        assert!(model.start_enabled);
        let start = flow.press(Press::Room(RoomInput::Start));
        assert!(has(&start, |e| matches!(
            e,
            Effect::Session(SessionAsk::Start)
        )));
        assert!(flow.press(Press::Room(RoomInput::Start)).is_empty(), "once");

        flow.session(&in_room(Phase::Baking));
        assert_eq!(flow.state(), State::Room, "baked here first");
        let begun = flow.session(&in_room(Phase::Begun(0)));
        assert!(has(&begun, |e| matches!(e, Effect::PlayOnline)));
        assert_eq!(flow.state(), State::Joining);
        let made = flow.made(Ok(()));
        assert_eq!(flow.state(), State::Playing);
        assert!(flow.is_online());
        assert!(!has(&made, |e| matches!(e, Effect::PauseMatch(true))));

        // Esc: the overlay, the match going on under it.
        let paused = flow.press(Press::PauseKey);
        assert_eq!(flow.state(), State::Paused);
        assert!(!has(&paused, |e| matches!(e, Effect::PauseMatch(_))));
        assert_eq!(flow.pause_model().title, "Still playing");
        assert_eq!(flow.pause_model().leave, "Leave match");
        assert!(
            flow.pause_model().controls.contains("Esc menu"),
            "nothing pauses"
        );
        let resumed = flow.press(Press::Pause(PauseChoice::Resume));
        assert_eq!(flow.state(), State::Playing);
        assert!(!has(&resumed, |e| matches!(e, Effect::PauseMatch(_))));

        let over = Ending {
            over: true,
            decided: true,
            ..Ending::default()
        };
        flow.update(10.0, Some(&over));
        assert_eq!(flow.state(), State::Results);
        assert!(!flow.replay_playable(), "nothing recorded");
        flow.update(10.0 + PRESS_GUARD + 0.1, Some(&over));
        assert!(flow.press(Press::Results(ResultsPress::Skip)).is_empty());
        let back = flow.press(Press::Results(ResultsPress::Again));
        assert!(has(&back, |e| matches!(
            e,
            Effect::Session(SessionAsk::BackToRoom)
        )));
        assert!(has(&back, |e| matches!(e, Effect::StopMatch)));
        assert_eq!(flow.state(), State::Room);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The host changes the room's match on the offline menu's fields, each change asked of
    /// the server; a refusal puts the fields back as the room plays; a guest has none.
    #[test]
    fn a_hosts_choices_are_asked_of_the_room_and_a_guest_only_reads_them() {
        let folder = temp_folder("online-choices");
        let mut flow = flow(&folder);
        flow.go_online(Ask::Create, Some("Ada"));
        flow.session(&in_room(Phase::Room));
        assert!(flow.room_model().is_some_and(|m| m.choosing));
        let asked = |effects: Vec<Effect>| {
            effects.into_iter().find_map(|e| match e {
                Effect::Session(SessionAsk::Choose(asked)) => Some(asked),
                _ => None,
            })
        };
        let fast = asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Fast(true)))))
            .expect("asked");
        assert!(fast.fast);
        assert_eq!(fast.seats, 4, "the room's seats, as its roster has them");
        assert_eq!(fast.time, "afternoon");
        let saved = flow.settings().time_of_day.clone();
        let night =
            asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Time(2))))).expect("asked");
        assert_eq!(night.time, "night");
        assert!(night.fast, "the fields kept");
        assert_eq!(flow.settings().time_of_day, saved, "the room's, not saved");
        assert!(
            asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Time(2))))).is_none(),
            "nothing changed, nothing asked"
        );
        assert!(asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Play)))).is_none());

        // Refused: the fields are the room's again.
        let refused = SessionShown {
            note: Some(crate::online::Note::Refused(net::Refusal::Choices as i32)),
            ..in_room(Phase::Room)
        };
        flow.session(&refused);
        let menu = flow.room_menu().expect("the host's fields");
        assert!(!menu.fast);
        assert_eq!(menu.time, TimeOfDay::Afternoon);
        assert!(flow
            .room_model()
            .is_some_and(|m| m.note == "The server does not take these choices: choose others."));

        // A guest reads them only.
        let mut guest = in_room(Phase::Room);
        if let Some(roster) = &mut guest.roster {
            roster
                .players
                .push(net::room_roster::Player::new("Bea", false, false, false));
            roster.you = 1;
        }
        guest.serial = 2;
        flow.session(&guest);
        let model = flow.room_model().expect("the room shown");
        assert!(!model.choosing);
        assert_eq!(model.choices[0].0, "Ship");
        assert!(flow.room_menu().is_none());
        assert!(asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Fast(true))))).is_none());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn leaving_a_match_or_losing_the_server_ends_on_the_online_screen() {
        let folder = temp_folder("online-end");
        let mut flow = flow(&folder);
        flow.go_online(Ask::Quick, Some("Ada"));
        flow.session(&in_room(Phase::Room));
        flow.session(&in_room(Phase::Begun(0)));
        flow.made(Ok(()));
        flow.press(Press::PauseKey);
        let left = flow.press(Press::Pause(PauseChoice::Menu));
        assert!(has(&left, |e| matches!(
            e,
            Effect::Session(SessionAsk::Leave)
        )));
        assert!(has(&left, |e| matches!(e, Effect::StopMatch)));
        assert_eq!(flow.state(), State::Online);
        assert!(!flow.is_online());

        // Back in a match, the connection drops: said once, its room offered back.
        flow.go_online(Ask::Quick, Some("Ada"));
        flow.session(&in_room(Phase::Room));
        flow.session(&in_room(Phase::Begun(1)));
        flow.made(Ok(()));
        let ended = Phase::Ended {
            note: Some(crate::online::Note::Lost),
            rejoin: "KXRT".into(),
        };
        let effects = flow.session(&in_room(ended));
        assert!(has(&effects, |e| matches!(e, Effect::HangUp)));
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
        assert_eq!(flow.state(), State::Online);
        let menu = flow.online_menu();
        assert_eq!(menu.status, "The connection to the server was lost.");
        assert_eq!(menu.rejoin, "KXRT");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
