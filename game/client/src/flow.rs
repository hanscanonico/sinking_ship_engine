//! The screens round the matches, pure: [`Press`]es in, [`Effect`]s out; all recorded (ADR 0019).
//! ```text
//!   Intro ──over, or any key──▶ Menu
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

use shell::credits;
use shell::daily::{self, Daily};
use shell::lessons::Lessons;
use shell::logbook::{Entry, Honour, Logbook, Played};
use shell::main_menu::{MainMenu, MenuAction, MenuInput};
use shell::match_results::{
    OutModel, ResultsAction, ResultsModel, ResultsPress, ResultsScreen, WinModel,
};
use shell::pause_menu::{self, PauseAction, PauseChoice};
use shell::replays::{ReplayStore, ReplaysAction, ReplaysChoice, ReplaysMenu};
use shell::session::{SessionPoints, SessionTally, POINTS_FILE};
use shell::settings_menu::{SettingsAction, SettingsInput, SettingsMenu};
use shell::{GameSettings, KeyWords, Language};

use crate::replay_memory::Remembered;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_setup::MatchSetup;
use sim::replay_file::ReplayFile;
use sim::replay_rules::ReplayRules;
use sim::replayed::Replay;
use sim::sink_scenario::SinkScenario;

use drawing::dusk::{self, TimeOfDay};
use net::room_choices::RoomChoices;
use net::{NetRules, ServerRules};
use shell::online_link::{self, Ask};
use shell::online_menu::{OnlineAction, OnlineInput, OnlineMenu};
use shell::room_screen::{RoomInput, RoomModel, RoomScreen, RoomShown};

use crate::bindings::{KeyBindings, KeyInput};
use crate::intro::Film;
use crate::match_loop::{build_id, Control, Ending, Recording};
use crate::match_start::{At, Kind, Order};
use crate::online::{Phase, SessionAsk, SessionShown};

/// In the settings folder.
pub const REPLAYS_FOLDER: &str = "replays";

/// Seconds a pick stands before she is dressed: stepping the fleet dresses only the one stopped on.
pub const SHIP_SETTLES: f64 = 0.25;

/// Seconds the choices stand before their sinking is baked ahead of Play (ADR 0088).
pub const AHEAD_SETTLES: f64 = 0.6;

/// For replays' names, in the player's own time; UTC off Windows.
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
        // SAFETY: laid out as Windows' TIME_ZONE_INFORMATION, which the call only fills in.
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

/// In the settings folder, where there is no desktop or the settings are a playtest's.
pub const PHOTOS_FOLDER: &str = "photos";
/// Seconds a picture's line says where it went.
const PHOTO_SAID: f64 = 4.0;

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// Named by when, to the millisecond: two in a second are two files, sorted as taken.
fn photo_name(unix_ms: i64, offset_seconds: i64) -> String {
    let at = shell::replays::Stamp::of_unix(unix_ms.div_euclid(1000), offset_seconds);
    format!(
        "last-one-dry_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}.png",
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute,
        at.second,
        unix_ms.rem_euclid(1000)
    )
}

/// The player's photos go on their desktop; a playtest's stay in its own folder.
pub fn photos_folder(settings: &Path) -> PathBuf {
    let in_settings = settings.join(PHOTOS_FOLDER);
    if settings != settings_folder() {
        return in_settings;
    }
    desktop().unwrap_or(in_settings)
}

fn desktop() -> Option<PathBuf> {
    // OneDrive's backup moves the desktop out of the profile.
    ["USERPROFILE", "OneDrive", "HOME"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|home| PathBuf::from(home).join("Desktop"))
        .find(|desk| desk.is_dir())
}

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

pub fn credits_register() -> PathBuf {
    crate::asset_path("CREDITS.md")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Menu,
    Credits,
    Settings {
        under: Under,
    },
    /// A match being made on its task; a rematch keeps the last results up.
    Making {
        /// Made from the results (or the out plate): the session carries on.
        rematch: bool,
    },
    /// Played or watched.
    Playing,
    Paused,
    /// The match held, its HUD off, the eye flown free to frame a picture (ADR 0186).
    Photo,
    Results,
    Replays,
    Replaying,
    /// ADR 0120.
    Online,
    /// On a server, waiting for its match.
    Room,
    /// The room's match being made here, the room still up.
    Joining,
    /// The film before the menu (ADR 0344).
    Intro,
}

/// Where leaving a replay goes back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchedFrom {
    List,
    /// Watch replay on the results: back to the menu.
    Results,
}

/// The match asked for, then shown, as one value (ADR 0144): its kind says what it may do.
#[derive(Clone, Debug)]
enum OnMatch {
    /// From the menu or `--play`; a seat of -1 watches.
    Here {
        seat: i32,
    },
    Replay(Watching),
    /// A server's (ADR 0120), at this seat, -1 watched.
    Online {
        seat: i32,
    },
}

#[derive(Clone, Debug)]
struct Watching {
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

impl OnMatch {
    fn kind(&self) -> Kind {
        match self {
            OnMatch::Here { seat } => Kind::of_seat(*seat),
            OnMatch::Replay(_) => Kind::Replay,
            OnMatch::Online { .. } => Kind::Online,
        }
    }

    /// -1 for a replay, every seat its log's.
    fn seat(&self) -> i32 {
        match self {
            OnMatch::Here { seat } | OnMatch::Online { seat } => *seat,
            OnMatch::Replay(_) => -1,
        }
    }

    fn holds_seat(&self) -> bool {
        self.kind().holds_seat(self.seat())
    }
}

pub use crate::menus::ReplayPress;

/// Times its own pace; the plate's button steps through them (ADR 0101).
pub const REPLAY_PACES: [f64; 3] = [1.0, 2.0, 4.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    Menu,
    Pause,
}

/// The screens' inputs as the overlay returns them, and the keys that are not the UI's.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Menu(MenuInput),
    Settings(SettingsInput),
    Pause(PauseChoice),
    /// The pause's Menu or Quit pressed: asked first (ADR 0214).
    AskLeave(PauseChoice),
    Stay,
    Results(ResultsPress),
    CreditsBack,
    Replays(ReplaysChoice),
    Replay(ReplayPress),
    /// Esc, or the window losing its focus, while the match is played.
    PauseKey,
    /// On the world while the pointer is free: take it for the look.
    Click,
    /// The photo mode's shutter.
    Shutter,
    /// While a key's row of the settings waits for one.
    Bind(KeyInput),
    /// While a row of the settings' gamepad page waits for a button.
    BindPad(shoal_app::PadButton),
    Online(OnlineInput),
    Room(RoomInput),
    /// The intro over, or any key during it.
    SkipIntro,
}

pub enum Effect {
    /// `MatchStart`; a match shown already stays on screen until this one is made.
    StartMatch(Order),
    /// The one being made, and the one ticking.
    StopMatch,
    /// To the one ticking, whose kind refuses what it may not have (ADR 0132).
    Control(Control),
    GrabCursor(bool),
    /// The look, the sun, the FPS readout; the window's mode and vsync too where `window`.
    ApplySettings {
        window: bool,
    },
    /// Behind the menu.
    ShowShip(Arc<MatchConfig>),
    /// Off the window's thread (ADR 0088): the match Play makes of the same choices shares it.
    BakeAhead(Arc<MatchConfig>),
    /// In place of any session.
    Connect(shell::online_link::OnlineLink),
    Session(SessionAsk),
    /// The next frame saved there as a PNG, nothing over the picture.
    Photo(PathBuf),
    /// Hung up already, or to be.
    HangUp,
    /// `OnlineSession::take_begun`.
    PlayOnline,
    /// In the menu's place until `StopMatch`.
    PlayIntro(Box<Film>),
    Quit,
}

impl Effect {
    /// The match whose ship the window draws for this effect, if any.
    pub fn shown(&self) -> Option<&Arc<MatchConfig>> {
        match self {
            Effect::StartMatch(order) => Some(order.config()),
            Effect::ShowShip(config) => Some(config),
            Effect::PlayIntro(film) => Some(&film.config),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Setup {
    pub data_root: PathBuf,
    pub settings_folder: PathBuf,
    pub photos: PathBuf,
    /// None read is an empty register.
    pub credits: PathBuf,
    /// Where blank-seed matches' seeds start: a clock's reading, never the sim's.
    pub seed: u64,
    /// Spoken until the player picks one.
    pub system_language: String,
}

pub struct Flow {
    state: State,
    data_root: PathBuf,
    rules: Arc<MatchRules>,
    lang: Language,
    /// Of the device last touched.
    keys: KeyWords,
    /// The pad in hand, if it is the device last touched.
    pad: Option<shoal_app::PadFamily>,
    /// The pause up was opened by the pad being pulled out, and says so (ADR 0212).
    pad_gone: bool,
    /// The pause's Menu or Quit, waiting for its yes.
    asking: Option<PauseChoice>,
    menu: MainMenu,
    settings: GameSettings,
    settings_path: PathBuf,
    settings_menu: SettingsMenu,
    bindings: KeyBindings,
    bindings_path: PathBuf,
    screen: ResultsScreen,
    session: Option<Arc<Mutex<SessionTally>>>,
    credits_path: PathBuf,
    /// The credits or the logbook, whichever was opened last, under `page`.
    credits: Vec<(credits::Kind, String)>,
    page: &'static str,
    logbook: Logbook,
    logbook_path: PathBuf,
    photos: PathBuf,
    /// When the last picture was taken, and where to.
    photo: Option<(f64, PathBuf)>,
    /// The match shown is entered in the logbook; the honours it earned.
    logged: bool,
    earned: Vec<Honour>,
    night: bool,
    /// The day whose sinking the match played is, if it is one (ADR 0190).
    daily: Option<u32>,
    /// For a rematch.
    last: Option<MatchChoices>,
    lessons: Lessons,
    config: Option<Arc<MatchConfig>>,
    out: Option<Arc<OutModel>>,
    /// ADR 0107.
    win: Option<Arc<WinModel>>,
    /// ADR 0108.
    skipping: bool,
    results: Option<Arc<ResultsModel>>,
    /// Xorshift.
    seeds: u64,
    /// Seconds; the results' press guard is read against it.
    now: f64,
    ship_due: Option<f64>,
    /// Every match is made over it, so two of the same choices share one ship and her sinking.
    fleet: MatchChoices,
    /// ADR 0088.
    ahead: Option<Arc<MatchConfig>>,
    ahead_due: Option<f64>,
    store: ReplayStore,
    keep_newest: i32,
    replays: ReplaysMenu,
    /// Of the match last ended.
    replay: Option<Arc<ReplayFile>>,
    on: Option<OnMatch>,
    server_rules: ServerRules,
    /// None where the online data does not read (ADR 0120); the Online screen says so.
    net_rules: Option<NetRules>,
    online_menu: OnlineMenu,
    room: RoomScreen,
    room_model: Option<RoomModel>,
    room_menu: Option<MainMenu>,
    /// The roster's serial and note the host's choices were last made to agree with.
    room_menu_mark: Option<(u64, String)>,
    /// And whether its match just ended here.
    roster: Option<(net::RoomRoster, bool)>,
    /// `--start-at`: a playtest's host starts once so many play.
    auto_start: Option<i32>,
}

impl Flow {
    pub fn new(setup: Setup) -> Result<Flow, String> {
        let root = setup.data_root.to_string_lossy().into_owned();
        let rules =
            Arc::new(MatchRules::load(&root, MatchRules::DEFAULT_PATH).map_err(|e| e.to_string())?);
        let settings_path = GameSettings::path_in(&setup.settings_folder);
        let logbook_path = Logbook::path_in(&setup.settings_folder);
        let photos = setup.photos.clone();
        let settings = GameSettings::read(&settings_path);
        let lang = language_of(&settings, &setup.system_language, &setup.data_root);
        let bindings_path = KeyBindings::path_in(&setup.settings_folder);
        let bindings = KeyBindings::read(&bindings_path);
        let keys = bindings.words(&lang);
        // The ships the menu reads to list them are the fleet's kept ones.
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
            auto_start: None,
            store: ReplayStore::new(setup.settings_folder.join(REPLAYS_FOLDER)),
            keep_newest,
            replays: ReplaysMenu {
                rows: Vec::new(),
                empty: String::new(),
            },
            replay: None,
            on: None,
            state: State::Menu,
            data_root: setup.data_root,
            rules,
            lang,
            keys,
            pad: None,
            pad_gone: false,
            asking: None,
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
            page: "Credits",
            logbook: Logbook::read(&logbook_path),
            logbook_path,
            photos,
            photo: None,
            logged: false,
            earned: Vec::new(),
            night: false,
            daily: None,
            last: None,
            lessons: Lessons::default(),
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

    pub fn state(&self) -> State {
        self.state
    }

    pub fn lang(&self) -> &Language {
        &self.lang
    }

    pub fn keys(&self) -> &KeyWords {
        &self.keys
    }

    /// The hints say the keys of the device last touched.
    pub fn in_hand(&mut self, pad: Option<shoal_app::PadFamily>) {
        if pad != self.pad {
            self.pad = pad;
            self.say_keys();
        }
    }

    /// The pad in hand pulled out: a match being played is paused as its key would (ADR 0212).
    pub fn pad_lost(&mut self) -> Vec<Effect> {
        let plate = self.screen.out_up() || self.screen.won_up() || self.screen.won();
        if self.state != State::Playing || plate {
            return Vec::new();
        }
        let effects = self.press(Press::PauseKey);
        self.pad_gone = self.state == State::Paused;
        effects
    }

    /// The player's own seat watched for what a new player is yet to do.
    pub fn teach(&mut self, shown: &crate::match_loop::Shown) {
        let now = &shown.now;
        // Whatever eyes are looked through: once it is out they are another's, and the tip must go.
        let Some(config) = now.config.as_ref().filter(|_| shown.local_seat >= 0) else {
            return;
        };
        if self.state == State::Playing
            && self.lessons.see(
                &mut self.settings.learned,
                &now.snapshot,
                shown.local_seat,
                config.countdown_ticks,
                &now.rules,
            )
        {
            self.save_settings();
        }
    }

    /// The tip up, and whether it was just done.
    pub fn lesson(&self) -> Option<(String, bool)> {
        let (lesson, done) = self.lessons.up()?;
        let plates = self.screen.out_up() || self.screen.won_up() || self.screen.won();
        if self.state != State::Playing || plates {
            return None;
        }
        let seats = shell::Seats::offline();
        let words = shell::Words::new(&self.lang, &self.keys, &seats);
        Some((words.lesson(lesson), done))
    }

    fn say_keys(&mut self) {
        self.keys = match self.pad {
            Some(family) => self.bindings.pad.words(&self.lang, family),
            None => self.bindings.words(&self.lang),
        };
        if self.pad.is_some() && self.settings.swap_sticks {
            let stick = self.lang.t("Right stick");
            for way in ["move_up", "move_down", "move_left", "move_right"] {
                self.keys.set(way, &stick, &stick);
            }
        }
    }

    pub fn menu(&self) -> &MainMenu {
        &self.menu
    }

    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    /// What quality left to the game is on this GPU and window (ADR 0560); a new time is saved.
    pub fn suit_gpu(&mut self, r: &shoal_render::Renderer) {
        let (width, height) = r.size();
        let timed = self.settings.timed_gpu.clone();
        self.settings.suit(&r.ctx.info.name, width * height, || {
            shoal_render::pass_ms(&r.ctx).unwrap_or(drawing::graphics_quality::TOO_SLOW)
        });
        log::info!(
            "graphics: {:?} suits {:?} at {width}x{height}; drawn on {:?}",
            self.settings.automatic,
            self.settings.timed_gpu,
            self.settings.preset()
        );
        if self.settings.timed_gpu != timed {
            self.save_settings();
        }
    }

    pub fn bindings(&self) -> &KeyBindings {
        &self.bindings
    }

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

    /// The film before the menu, which the end of it or any key comes to (ADR 0344).
    pub fn play_intro(&mut self, film: Film) -> Vec<Effect> {
        self.state = State::Intro;
        vec![Effect::PlayIntro(Box::new(film)), Effect::GrabCursor(true)]
    }

    /// Over the ships read already (`Flow::fleet`).
    fn here(&self, choices: &MatchChoices) -> MatchChoices {
        let mut here = self.fleet.with_seed("");
        for (field, value) in choices.fields() {
            here.set(&field, value);
        }
        here.fixtures = choices.fixtures.clone();
        here
    }

    /// The match Play (or Play again) would make now, its sinking baked ahead (ADR 0088).
    fn bake_ahead(&mut self) -> Vec<Effect> {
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

    pub fn settings_menu(&self) -> &SettingsMenu {
        &self.settings_menu
    }

    pub fn results_screen(&self) -> &ResultsScreen {
        &self.screen
    }

    pub fn results(&self) -> Option<&Arc<ResultsModel>> {
        self.results.as_ref()
    }

    pub fn out(&self) -> Option<&Arc<OutModel>> {
        self.out.as_ref()
    }

    pub fn win(&self) -> Option<&Arc<WinModel>> {
        self.win.as_ref()
    }

    pub fn skipping(&self) -> bool {
        self.skipping
    }

    pub fn config(&self) -> Option<&Arc<MatchConfig>> {
        self.config.as_ref()
    }

    /// The credits' screen as it was opened: its title in English and its lines.
    pub fn page(&self) -> (&str, &[(credits::Kind, String)]) {
        (self.page, &self.credits)
    }

    /// The results with the day's standing and the honours this match earned said under her fate.
    fn honoured(&self, results: &Arc<ResultsModel>) -> Arc<ResultsModel> {
        let mut said = Vec::new();
        let day = self.daily.filter(|_| self.logged);
        if let Some((place, _)) = day.and_then(|day| self.logbook.daily_best(day)) {
            said.push(shell::f!(
                self.lang,
                "Today's sinking · best %s · %s day running",
                self.lang.ordinal(place).as_str(),
                self.lang.ordinal(self.logbook.daily_run as i32).as_str()
            ));
        }
        if !self.earned.is_empty() {
            let names: Vec<String> = self
                .earned
                .iter()
                .map(|honour| self.lang.t(honour.words().0))
                .collect();
            let names = names.join(", ");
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

    /// Whether the match shown is drawn at night, as the window has it.
    pub fn at_night(&mut self, night: bool) {
        self.night = night;
    }

    /// The match's place in the logbook, once: a seat played here or online, never a bot's show.
    fn log(&mut self, entry: &Entry) {
        let online = match self.kind() {
            Some(Kind::Played) => false,
            Some(Kind::Online) => true,
            _ => return,
        };
        self.logged = true;
        let played = Played {
            night: self.night,
            online,
            daily: self.daily.filter(|_| !online),
        };
        self.earned = self.logbook.enter(entry, played, self.menu.ship_names());
        if let Err(why) = self.logbook.save(&self.logbook_path) {
            log::warn!("the logbook is not kept: {why}");
        }
    }

    pub fn replays(&self) -> &ReplaysMenu {
        &self.replays
    }

    #[cfg(test)]
    pub fn replay_store(&self) -> &ReplayStore {
        &self.store
    }

    /// Asked for or shown; none out of a match.
    fn kind(&self) -> Option<Kind> {
        self.on.as_ref().map(OnMatch::kind)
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

    /// The replay being watched, as it was opened.
    pub fn watched_file(&self) -> Option<&Arc<ReplayFile>> {
        self.watched().map(|watching| &watching.file)
    }

    pub fn replay_paused(&self) -> bool {
        self.watched().is_some_and(|watching| watching.paused)
    }

    pub fn replay_pace(&self) -> f64 {
        REPLAY_PACES[self.watched().map_or(0, |watching| watching.pace)]
    }

    /// The match just ended was recorded and kept.
    pub fn replay_playable(&self) -> bool {
        self.replay.is_some()
    }

    /// A server's must be the same.
    pub fn rules(&self) -> &Arc<MatchRules> {
        &self.rules
    }

    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    /// Seconds, as [`Flow::update`] last had it.
    pub fn now(&self) -> f64 {
        self.now
    }

    pub fn baking(&self) -> bool {
        matches!(self.state, State::Making { .. }) || self.seeking()
    }

    /// A replay being made again at the moment asked, the one before still up.
    pub fn seeking(&self) -> bool {
        self.watched().is_some_and(|watching| watching.seeking)
    }

    #[cfg(test)]
    pub fn paused(&self) -> bool {
        pause_menu::shown(self.state == State::Paused, false, false)
    }

    /// The day's sinking as the player's clock has the day.
    pub fn today(&self) -> Daily {
        let day = daily::day_of(now_unix().div_euclid(1000), utc_offset_seconds());
        Daily::of(day, self.menu.ship_names().len())
    }

    /// "Today's sinking · Steamer", with the best made of it once played.
    pub fn daily_words(&self) -> String {
        let today = self.today();
        let ship = self.menu.ship_names().get(today.ship);
        let ship = ship.map_or_else(String::new, |name| self.lang.titled(name));
        match self.logbook.daily_best(today.day) {
            Some((place, _)) => shell::f!(
                self.lang,
                "Today's sinking · %s · best %s",
                ship.as_str(),
                self.lang.ordinal(place).as_str()
            ),
            None => shell::f!(self.lang, "Today's sinking · %s", ship.as_str()),
        }
    }

    /// Where the last picture went, for the few seconds its line says so.
    pub fn photo_saved(&self) -> Option<&Path> {
        let (at, path) = self.photo.as_ref()?;
        (self.now - at < PHOTO_SAID).then_some(path.as_path())
    }

    pub fn asking(&self) -> Option<PauseChoice> {
        self.asking.filter(|_| self.state == State::Paused)
    }

    /// Online, the overlay that pauses nothing.
    pub fn pause_model(&self) -> pause_menu::PauseModel {
        let mut model = self.pause_as_asked();
        if self.pad_gone {
            model.title = self.lang.t("Gamepad disconnected");
        }
        model
    }

    fn pause_as_asked(&self) -> pause_menu::PauseModel {
        if let Some(on) = self.on.as_ref().filter(|on| !on.kind().pauses_the_match()) {
            let seats = shell::Seats {
                local: on.seat(),
                names: None,
                online: true,
            };
            return pause_menu::online_model(&shell::Words::new(&self.lang, &self.keys, &seats));
        }
        let seats = shell::Seats::offline();
        pause_menu::model(&shell::Words::new(&self.lang, &self.keys, &seats))
    }

    pub fn online_menu(&self) -> &OnlineMenu {
        &self.online_menu
    }

    pub fn room_model(&self) -> Option<&RoomModel> {
        self.room_model.as_ref()
    }

    /// While the room screen lets the host change them.
    pub fn room_menu(&self) -> Option<&MainMenu> {
        self.room_menu
            .as_ref()
            .filter(|_| self.room_model.as_ref().is_some_and(|m| m.choosing))
    }

    pub fn server_rules(&self) -> &ServerRules {
        &self.server_rules
    }

    /// A server's match (ADR 0120): no pause, no skip, no replay.
    pub fn is_online(&self) -> bool {
        self.kind().is_some_and(Kind::in_a_room)
    }

    pub fn net_rules(&self) -> Option<&NetRules> {
        self.net_rules.as_ref()
    }

    /// `--server URL`.
    pub fn set_server(&mut self, url: &str) {
        self.online_menu.server = url.to_string();
    }

    /// `--start-at N`.
    pub fn auto_start(&mut self, players: i32) {
        self.auto_start = Some(players.max(1));
    }

    /// `--online`, a playtest's `online`; the name kept where `name` is none.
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

    /// Made and drawn.
    pub fn in_match(&self) -> bool {
        matches!(
            self.state,
            State::Playing
                | State::Paused
                | State::Photo
                | State::Results
                | State::Replaying
                | State::Making { rematch: true }
                | State::Settings {
                    under: Under::Pause
                }
        )
    }

    /// Once a frame while a session is up, after [`Flow::update`].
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
                self.on = Some(OnMatch::Online { seat: *seat });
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

    /// Whether the screen up is one of a session's.
    fn on_line(&self) -> bool {
        matches!(self.state, State::Online | State::Room | State::Joining)
            || (self.is_online() && (self.in_match() || self.state == State::Results))
    }

    /// Not while one is played here.
    fn taking_matches(&self) -> bool {
        matches!(self.state, State::Online | State::Room | State::Results)
    }

    fn onto_online_screen(&mut self, note: &str, rejoin: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.on.is_some() || self.config.is_some() || self.in_match() {
            effects = self.back_to_menu();
        }
        self.open_online(note, rejoin);
        effects
    }

    /// Where the server answered with other choices than the host's fields hold: what plays shows.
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
        self.on = None;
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

    fn leave(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::Session(SessionAsk::Leave)];
        effects.extend(self.onto_online_screen("", ""));
        effects
    }

    /// The match dropped, the session on.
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

    /// Once a frame, `now` in seconds; `ending` is none out of a match.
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
                | State::Photo
                | State::Settings {
                    under: Under::Pause
                }
        ) {
            return effects;
        }
        let was_out = self.screen.out_up();
        let ending = &if !self.kind().is_some_and(Kind::records) {
            // Nothing recorded here: the out plate offers no skip, the results no replay.
            Ending {
                replay: None,
                ..ending.clone()
            }
        } else {
            ending.clone()
        };
        if let (Some(entry), false) = (&ending.entry, self.logged) {
            self.log(entry);
        }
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
            // The win's plate has the pointer, the seat standing; the match plays on.
            effects.extend([
                Effect::Control(Control::Hold(true)),
                Effect::GrabCursor(false),
            ]);
        }
        if ending.over && matches!(self.state, State::Playing | State::Paused | State::Photo) {
            self.results = ending
                .results
                .as_ref()
                .map(|results| self.honoured(results));
            self.replay = ending.replay.clone();
            self.skipping = false;
            self.state = State::Results;
            if self.kind().is_some_and(Kind::rematches) {
                // Play again's match, of the next seed drawn: its sinking baked behind the results.
                self.ahead_due = Some(now + AHEAD_SETTLES);
            }
            effects.extend([
                Effect::Control(Control::Pause(false)),
                Effect::Control(Control::Hold(true)),
                Effect::GrabCursor(false),
            ]);
        }
        effects
    }

    /// A match made for nothing (the flow has left for the menu) is stopped.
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
        self.logged = false;
        self.earned.clear();
        self.menu.set_baking(&self.lang, false);
        if let Some(watching) = self.watched_mut() {
            watching.seeking = false;
            let (paused, pace) = (watching.paused, REPLAY_PACES[watching.pace]);
            // Nobody plays a replay: the pointer stays free for its plate.
            self.state = State::Replaying;
            return vec![
                Effect::Control(Control::Pause(paused)),
                Effect::Control(Control::Pace(pace)),
                Effect::Control(Control::Hold(true)),
                Effect::GrabCursor(false),
            ];
        }
        self.state = State::Playing;
        vec![
            Effect::Control(Control::Pause(false)),
            Effect::Control(Control::Hold(false)),
            Effect::GrabCursor(true),
        ]
    }

    /// A server's match (ADR 0120); one that could not be made leaves the room, saying why.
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
        self.logged = false;
        self.earned.clear();
        self.room_model = None;
        self.state = State::Playing;
        vec![
            Effect::Control(Control::Pause(false)),
            Effect::Control(Control::Hold(self.holds_seat())),
            Effect::GrabCursor(true),
        ]
    }

    fn holds_seat(&self) -> bool {
        self.on.as_ref().is_some_and(OnMatch::holds_seat)
    }

    /// The pause menu's pause, asked only of a match it stops.
    fn pause_asked(&self, paused: bool) -> Vec<Effect> {
        if self.kind().is_some_and(Kind::pauses_the_match) {
            vec![Effect::Control(Control::Pause(paused))]
        } else {
            Vec::new()
        }
    }

    /// The match thread died on a panic, its report written: back to the menu, saying so.
    pub fn failed(&mut self, caught: &crate::crash::Caught) -> Vec<Effect> {
        if self.state == State::Intro {
            return self.press(Press::SkipIntro);
        }
        if !self.in_match() && self.state != State::Joining {
            return Vec::new();
        }
        let online = self.is_online();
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

    pub fn press(&mut self, press: Press) -> Vec<Effect> {
        if self.state == State::Playing {
            self.pad_gone = false;
        }
        if self.state != State::Paused || matches!(press, Press::Pause(_) | Press::Stay) {
            self.asking = None;
        }
        match (self.state, press) {
            (State::Intro, Press::SkipIntro) => {
                let mut effects = self.back_to_menu();
                effects.extend(self.menu_ship());
                effects
            }
            (State::Paused, Press::AskLeave(choice)) => {
                let leaves = matches!(choice, PauseChoice::Menu | PauseChoice::Quit);
                self.asking = leaves.then_some(choice);
                Vec::new()
            }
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
                        Some(file) => self.watch(Arc::new(file), WatchedFrom::List, None),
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
            (State::Replaying, Press::Replay(ReplayPress::Pause)) => match self.watched_mut() {
                Some(watching) => {
                    watching.paused = !watching.paused;
                    vec![Effect::Control(Control::Pause(watching.paused))]
                }
                None => Vec::new(),
            },
            (State::Replaying, Press::Replay(ReplayPress::Pace)) => match self.watched_mut() {
                Some(watching) => {
                    watching.pace = (watching.pace + 1) % REPLAY_PACES.len();
                    vec![Effect::Control(Control::Pace(REPLAY_PACES[watching.pace]))]
                }
                None => Vec::new(),
            },
            (State::Replaying, Press::Replay(ReplayPress::Seek { tick, seat })) => {
                self.seek(tick, seat)
            }
            (State::Replaying, Press::Replay(ReplayPress::Leave)) => {
                let from = self.watched_from();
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
                if self.settings_menu.hears_pad() {
                    return Vec::new();
                }
                let clashes = self.bindings.clashes_in_replays(&action, input);
                let bound = self.bindings.bind(&action, input);
                if bound {
                    self.say_keys();
                }
                self.settings_input(under, SettingsInput::Heard { bound, clashes })
            }
            (State::Settings { under }, Press::BindPad(button)) => {
                let Some(action) = self.settings_menu.rebinding.clone() else {
                    return Vec::new();
                };
                if !self.settings_menu.hears_pad() {
                    return Vec::new();
                }
                let bound = self.bindings.pad.bind(&action, button);
                if bound {
                    self.say_keys();
                }
                let clashes = false;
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
                    return vec![
                        Effect::Control(Control::Hold(true)),
                        Effect::GrabCursor(false),
                    ];
                }
                self.state = State::Paused;
                // A server's match goes on under its pause: the seat only stands.
                let mut effects = self.pause_asked(true);
                effects.extend([
                    Effect::Control(Control::Hold(true)),
                    Effect::GrabCursor(false),
                ]);
                effects
            }
            (State::Playing, Press::Click) if !self.screen.out_up() && !self.screen.won_up() => {
                vec![Effect::GrabCursor(true)]
            }
            (State::Photo, Press::PauseKey) => {
                self.state = State::Paused;
                vec![Effect::GrabCursor(false)]
            }
            (State::Photo, Press::Shutter)
            | (State::Replaying, Press::Replay(ReplayPress::Photo)) => {
                let path = self
                    .photos
                    .join(photo_name(now_unix(), utc_offset_seconds()));
                self.photo = Some((self.now, path.clone()));
                vec![Effect::Photo(path)]
            }
            (State::Paused, Press::Pause(choice)) => match pause_menu::choose(choice) {
                PauseAction::Resume => {
                    self.state = State::Playing;
                    let mut effects = self.pause_asked(false);
                    effects.extend([
                        Effect::Control(Control::Hold(self.holds_seat())),
                        Effect::GrabCursor(true),
                    ]);
                    effects
                }
                PauseAction::ToMenu if self.is_online() => self.leave(),
                PauseAction::ToMenu => self.back_to_menu(),
                PauseAction::OpenSettings => {
                    self.open_settings(Under::Pause);
                    Vec::new()
                }
                PauseAction::Photo if self.pause_model().photo => {
                    self.state = State::Photo;
                    self.photo = None;
                    vec![Effect::GrabCursor(true)]
                }
                PauseAction::Photo => Vec::new(),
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
            MenuAction::Play(choices) => {
                self.daily = None;
                self.play(choices, false)
            }
            MenuAction::PlayDaily => {
                let today = self.today();
                let mut choices = MatchChoices::new();
                // No fleet read: the choices' own ship, and its problems said.
                if let Some(ship) = self.menu.ship_names().get(today.ship) {
                    choices.ship = ship.clone();
                }
                choices.seed_text = today.seed.to_string();
                let problems = choices.problems(&self.rules);
                if !problems.is_empty() {
                    self.menu.problem = problems.join("\n");
                    return Vec::new();
                }
                self.daily = Some(today.day);
                self.play(choices, false)
            }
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
                self.page = "Credits";
                self.state = State::Credits;
                Vec::new()
            }
            MenuAction::OpenLogbook => {
                let named = |ship: &str| self.lang.titled(ship);
                let (fleet, today) = (self.menu.ship_names(), self.today().day);
                self.credits = self.logbook.lines(&self.lang, named, fleet, today);
                self.page = "Logbook";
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
            Some(SettingsAction::Apply { window }) => {
                // The sticks swapped: the hints name the other.
                self.say_keys();
                vec![Effect::ApplySettings { window }]
            }
            Some(SettingsAction::UseLanguage(code)) => {
                self.lang = Language::load(&code, &self.data_root);
                self.say_keys();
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
                if self.settings_menu.hears_pad() {
                    self.bindings.pad.reset();
                } else {
                    self.bindings.reset();
                }
                self.say_keys();
                Vec::new()
            }
            // The row waiting is the settings screen's; the overlay hands the key in (Bind).
            Some(SettingsAction::Listen(_) | SettingsAction::StopListening) | None => Vec::new(),
        }
    }

    fn results_press(&mut self, press: ResultsPress) -> Vec<Effect> {
        let baking = self.baking();
        let playable = self.replay_playable() && !baking;
        if self.is_online() {
            // Online, Again is Back to room and Menu leaves the room; nothing is skipped.
            return match self.screen.press(self.now, press, false, false) {
                Some(ResultsAction::Again) if self.state == State::Results => self.back_to_room(),
                Some(ResultsAction::Menu) => self.leave(),
                Some(ResultsAction::Quit) => vec![Effect::Quit],
                Some(ResultsAction::Watch) => vec![Effect::GrabCursor(true)],
                Some(ResultsAction::Continue) => {
                    vec![
                        Effect::Control(Control::Hold(false)),
                        Effect::GrabCursor(true),
                    ]
                }
                Some(ResultsAction::Results) => vec![Effect::Control(Control::Finish)],
                _ => Vec::new(),
            };
        }
        match self.screen.press(self.now, press, playable, baking) {
            Some(ResultsAction::Again) => match self.last.clone() {
                Some(choices) => {
                    self.daily = None;
                    self.play(choices.with_seed(""), true)
                }
                None => self.back_to_menu(),
            },
            Some(ResultsAction::Menu) => self.back_to_menu(),
            Some(ResultsAction::Quit) => vec![Effect::Quit],
            Some(ResultsAction::Watch) if self.skipping => {
                self.skipping = false;
                vec![
                    Effect::Control(Control::Skip(false)),
                    Effect::GrabCursor(true),
                ]
            }
            Some(ResultsAction::Watch) => vec![Effect::GrabCursor(true)],
            Some(ResultsAction::Skip) => {
                self.skipping = true;
                vec![Effect::Control(Control::Skip(true))]
            }
            Some(ResultsAction::Continue) => {
                vec![
                    Effect::Control(Control::Hold(false)),
                    Effect::GrabCursor(true),
                ]
            }
            // The results come with the ending that says nothing more is stepped.
            Some(ResultsAction::Results) => vec![Effect::Control(Control::Finish)],
            Some(ResultsAction::WatchReplay) => match self.replay.clone() {
                Some(replay) => self.watch(replay, WatchedFrom::Results, None),
                None => Vec::new(),
            },
            None => Vec::new(),
        }
    }

    fn relist(&mut self) {
        self.replays = ReplaysMenu::list(
            &self.lang,
            &self.store,
            &self.rules,
            self.keep_newest,
            utc_offset_seconds(),
        );
    }

    /// From the results, they stay up while it is made; none where it no longer makes its match.
    fn watch(&mut self, replay: Arc<ReplayFile>, from: WatchedFrom, at: Option<At>) -> Vec<Effect> {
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
        let Ok(mut opened) = Replay::open(file, &self.rules, &build_id()) else {
            return Vec::new();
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

    /// `--play`: seat 0, no choices kept for Again.
    pub fn play_config(&mut self, config: Arc<MatchConfig>) -> Vec<Effect> {
        if let Some(session) = &self.session {
            let mut tally = session.lock().unwrap_or_else(|e| e.into_inner());
            tally.begin(config.seats, false);
        }
        self.config = Some(Arc::clone(&config));
        self.on = Some(OnMatch::Here { seat: 0 });
        self.state = State::Making { rematch: false };
        self.menu.set_baking(&self.lang, true);
        vec![Effect::StartMatch(Order::Played {
            config,
            seat: 0,
            session: self.session.clone(),
            recording: None,
        })]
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
        self.on = Some(OnMatch::Here { seat: local_seat });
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
            seat: local_seat,
            session: self.session.clone(),
            recording: Some(Box::new(recording)),
        }));
        effects
    }

    fn back_to_menu(&mut self) -> Vec<Effect> {
        self.state = State::Menu;
        self.on = None;
        self.room_model = None;
        self.screen = ResultsScreen::new();
        self.out = None;
        self.win = None;
        self.skipping = false;
        self.results = None;
        self.logged = false;
        self.earned.clear();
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

    /// No file written for the game's own keys where there was none.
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

/// The settings', else the system's, else English.
fn language_of(settings: &GameSettings, system: &str, data_root: &Path) -> Language {
    let code = shell::language::chosen("", &settings.language, system);
    Language::load(&code, data_root)
}

/// As a code (`fr-FR`), or "" where the system says none.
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

/// Its problems a line each, as the menu shows them.
pub fn config_of(
    rules: &Arc<MatchRules>,
    choices: &MatchChoices,
) -> Result<Arc<MatchConfig>, String> {
    MatchSetup::config(rules, choices).map_err(|problems| problems.join("\n"))
}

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
            photos: photos_folder(folder),
            credits: credits_register(),
            seed: 1701,
            system_language: String::new(),
        })
        .expect("the flow")
    }

    fn has(effects: &[Effect], wanted: fn(&Effect) -> bool) -> bool {
        effects.iter().any(wanted)
    }

    fn asks(effects: &[Effect], wanted: Control) -> bool {
        effects
            .iter()
            .any(|e| matches!(e, Effect::Control(control) if *control == wanted))
    }

    fn started(effects: &[Effect]) -> (Arc<MatchConfig>, i32) {
        effects
            .iter()
            .find_map(|effect| match effect {
                Effect::StartMatch(order) => Some((Arc::clone(order.config()), order.local_seat())),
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

    #[test]
    fn the_intro_gives_way_to_the_menu_once() {
        let folder = temp_folder("intro");
        let mut flow = flow(&folder);
        let film = Film::load(&flow).expect("the intro");
        let effects = flow.play_intro(film);
        assert_eq!(flow.state(), State::Intro);
        let shown = effects.iter().find_map(Effect::shown).expect("her ship");
        assert_eq!(shown.ship.resource_name, "titanic");
        assert!(!flow.in_match(), "no HUD over it");
        assert!(flow.press(Press::PauseKey).is_empty(), "nothing to pause");
        assert!(
            ahead(&flow.update(5.0, None)).is_none(),
            "the menu's bake waits"
        );

        let effects = flow.press(Press::SkipIntro);
        assert_eq!(flow.state(), State::Menu);
        assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(has(&effects, |e| matches!(e, Effect::ShowShip(_))));
        assert!(flow.press(Press::SkipIntro).is_empty(), "over already");
        assert!(
            ahead(&flow.update(10.0, None)).is_some(),
            "Play's bake begun"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    fn ahead(effects: &[Effect]) -> Option<Arc<MatchConfig>> {
        effects.iter().find_map(|effect| match effect {
            Effect::BakeAhead(config) => Some(Arc::clone(config)),
            _ => None,
        })
    }

    /// ADR 0090.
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

    /// ADR 0088: what never touches her sinking bakes nothing anew.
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
    fn the_pauses_menu_and_quit_are_asked_again_before_they_go() {
        let folder = temp_folder("leave_asked");
        let mut flow = flow(&folder);
        flow.update(0.0, None);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        assert!(flow.press(Press::AskLeave(PauseChoice::Menu)).is_empty());
        assert_eq!(flow.asking(), None, "nothing to leave while playing");
        flow.press(Press::PauseKey);

        assert!(flow.press(Press::AskLeave(PauseChoice::Resume)).is_empty());
        assert_eq!(flow.asking(), None, "only what leaves is asked");
        assert!(flow.press(Press::AskLeave(PauseChoice::Menu)).is_empty());
        assert_eq!(flow.asking(), Some(PauseChoice::Menu));
        assert_eq!(flow.state(), State::Paused, "still paused, the match kept");
        assert!(flow.press(Press::Stay).is_empty());
        assert_eq!((flow.asking(), flow.state()), (None, State::Paused));

        flow.press(Press::AskLeave(PauseChoice::Quit));
        assert_eq!(flow.asking(), Some(PauseChoice::Quit));
        let effects = flow.press(Press::Pause(PauseChoice::Quit));
        assert!(has(&effects, |e| matches!(e, Effect::Quit)));
        assert_eq!(flow.asking(), None);

        flow.press(Press::AskLeave(PauseChoice::Menu));
        flow.press(Press::Pause(PauseChoice::Menu));
        assert_eq!((flow.asking(), flow.state()), (None, State::Menu));
    }

    #[test]
    fn the_hints_name_the_stick_that_walks_once_the_sticks_are_swapped() {
        let folder = temp_folder("sticks");
        let mut flow = flow(&folder);
        flow.in_hand(Some(shoal_app::PadFamily::Xbox));
        assert_eq!(flow.keys().word("move_up"), "Left stick");
        flow.press(Press::Menu(MenuInput::Settings));
        flow.press(Press::Settings(SettingsInput::Toggle(
            Setting::SwapSticks,
            true,
        )));
        assert_eq!(flow.keys().word("move_up"), "Right stick", "at once");
        flow.in_hand(None);
        assert_eq!(
            flow.keys().word("move_up"),
            "W",
            "the keys are not the sticks"
        );
        flow.press(Press::Settings(SettingsInput::Back));
        assert!(GameSettings::read(&folder.join("settings.json")).swap_sticks);
    }

    #[test]
    fn the_tip_to_swim_goes_once_the_seat_is_out_and_other_eyes_are_looked_through() {
        use sim::player_state::PlayerBody;
        use sim::snapshot_field::{field, SnapValue};

        let folder = temp_folder("tip_out");
        let mut flow = flow(&folder);
        flow.update(0.0, None);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        let config = bots::config("tug", 1701, 4);
        let runner = sim::match_args::RunMatch::bots_only(&config);
        let game = crate::match_loop::MatchLoop::of(runner, 0, Arc::default(), None);
        let mut shown = crate::match_loop::Shown::of(&game);
        let mut see = |tick: i32, out: bool, eyes: i32| {
            let snapshot = Arc::make_mut(&mut shown.now.snapshot);
            let mut seats = field(snapshot, "seats").as_records().to_vec();
            let me = Arc::make_mut(&mut seats[0]);
            me.insert("out".into(), SnapValue::Bool(out));
            me.insert("state".into(), SnapValue::Int(PlayerBody::Swimming as i32));
            snapshot.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
            snapshot.insert("tick".into(), SnapValue::Int(tick));
            shown.now.eyes = eyes;
            flow.teach(&shown);
            flow.lesson().map(|(words, _)| words)
        };
        let start = config.countdown_ticks + 1;
        let tip = see(start, false, 0).expect("the tip");
        assert!(tip.starts_with("The cold is killing you"), "{tip}");
        assert_eq!(see(start + 1, true, 2), None, "through another's eyes");
        assert_eq!(see(start + 2, true, -1), None, "in the free camera");
    }

    #[test]
    fn a_pad_pulled_out_pauses_a_match_being_played_and_says_why() {
        let folder = temp_folder("pad_lost");
        let mut flow = flow(&folder);
        flow.update(0.0, None);
        assert!(flow.pad_lost().is_empty(), "the menu has nothing to pause");
        assert_eq!(flow.state(), State::Menu);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));

        let effects = flow.pad_lost();
        assert_eq!(flow.state(), State::Paused);
        assert!(asks(&effects, Control::Pause(true)));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert_eq!(flow.pause_model().title, "Gamepad disconnected");
        assert!(flow.pad_lost().is_empty(), "paused already");
        assert_eq!(flow.pause_model().title, "Gamepad disconnected");

        // Resumed and paused by its key, the pause is the plain one again.
        flow.press(Press::Pause(PauseChoice::Resume));
        assert_eq!(flow.state(), State::Playing);
        flow.press(Press::PauseKey);
        assert_eq!(flow.pause_model().title, "Paused");
    }

    #[test]
    fn the_photo_mode_opens_from_the_pause_takes_pictures_and_goes_back() {
        let folder = temp_folder("photo");
        let mut flow = flow(&folder);
        flow.update(0.0, None);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        assert!(flow.press(Press::Shutter).is_empty(), "no shutter in play");
        flow.press(Press::PauseKey);
        assert!(flow.pause_model().photo);

        let effects = flow.press(Press::Pause(PauseChoice::Photo));
        assert_eq!(flow.state(), State::Photo);
        assert!(flow.in_match());
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
        assert!(
            !has(&effects, |e| matches!(e, Effect::Control(_))),
            "the match stays held as the pause held it"
        );
        assert_eq!(flow.photo_saved(), None);

        let effects = flow.press(Press::Shutter);
        let [Effect::Photo(path)] = effects.as_slice() else {
            panic!("one picture");
        };
        assert_eq!(path.parent(), Some(folder.join(PHOTOS_FOLDER).as_path()));
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some("png"));
        assert_eq!(flow.photo_saved(), Some(path.as_path()));
        flow.update(PHOTO_SAID + 1.0, Some(&Ending::default()));
        assert_eq!(flow.photo_saved(), None, "its line goes after a while");

        let effects = flow.press(Press::PauseKey);
        assert_eq!(flow.state(), State::Paused);
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    }

    #[test]
    fn the_days_sinking_is_played_on_its_ship_and_seed_and_entered_as_the_days() {
        let folder = temp_folder("daily");
        let mut flow = flow(&folder);
        flow.update(0.0, None);
        let today = flow.today();
        let ship = flow.menu().ship_names()[today.ship].clone();
        assert!(flow.daily_words().starts_with("Today's sinking · "));
        assert!(!flow.daily_words().contains("best"));

        let effects = flow.press(Press::Menu(MenuInput::Daily));
        let (config, seat) = started(&effects);
        assert_eq!(seat, 0);
        assert_eq!(config.ship.resource_name, ship);
        assert_eq!(config.match_seed, i64::from(today.seed));
        assert!(
            flow.press(Press::Menu(MenuInput::Daily)).is_empty(),
            "held while it bakes"
        );
        flow.made(Ok(()));
        let entry = Entry {
            ship,
            seats: config.seats,
            place: 3,
            dry_ticks: 900,
            shoves: 2,
            knockouts: 0,
        };
        let ended = Ending {
            over: true,
            entry: Some(Arc::new(entry)),
            results: Some(Arc::new(ResultsModel {
                title: String::new(),
                headings: Vec::new(),
                rows: Vec::new(),
                fate: "Her fate".to_string(),
                session: None,
                hint: String::new(),
            })),
            ..Ending::default()
        };
        flow.update(1.0, Some(&ended));
        let fate = &flow.results().expect("its results").fate;
        let standing = "Today's sinking · best 3rd · 1st day running";
        assert!(fate.lines().any(|line| line == standing), "{fate}");
        let kept = Logbook::read(&Logbook::path_in(&folder));
        assert_eq!(kept.daily_best(today.day), Some((3, 900)));
        assert_eq!((kept.daily_days, kept.daily_run), (1, 1));
        assert!(
            flow.daily_words().ends_with("best 3rd"),
            "{}",
            flow.daily_words()
        );
    }

    #[test]
    fn pictures_are_named_by_when_in_the_order_taken() {
        let noon = photo_name(1_765_022_400_000, 0);
        assert_eq!(noon, "last-one-dry_2025-12-06_12-00-00-000.png");
        assert!(photo_name(1_765_022_400_007, 0) > noon);
        assert!(photo_name(1_765_022_401_000, 3600) > photo_name(1_765_022_400_999, 3600));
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
        assert!(asks(&effects, Control::Hold(false)));
        let going = Ending::default();
        now += 1.0;
        assert!(flow.update(now, Some(&going)).is_empty());

        // Esc pauses: the match stands still, the seat held, the pointer free.
        let effects = flow.press(Press::PauseKey);
        assert_eq!(flow.state(), State::Paused);
        assert!(flow.paused());
        assert!(asks(&effects, Control::Pause(true)));
        assert!(asks(&effects, Control::Hold(true)));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(
            flow.press(Press::PauseKey).is_empty(),
            "Esc on the pause is its own Back (Resume), not the key again"
        );
        let effects = flow.press(Press::Pause(PauseChoice::Resume));
        assert_eq!(flow.state(), State::Playing);
        assert!(asks(&effects, Control::Pause(false)));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));

        // The match over: the results, the pointer free, the seat held.
        now += 60.0;
        let effects = flow.update(now, Some(&over()));
        assert_eq!(flow.state(), State::Results);
        assert!(flow.results_screen().shown());
        assert!(flow.results().is_some());
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
        assert!(asks(&effects, Control::Hold(true)));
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

    /// ADR 0108.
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
        assert!(asks(&effects, Control::Skip(true)));
        assert!(
            flow.skipping() && flow.results_screen().out_up(),
            "up as it skips"
        );
        let effects = flow.press(Press::Results(ResultsPress::Pause));
        assert!(asks(&effects, Control::Skip(false)));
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

    /// ADR 0107.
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
        assert!(asks(&effects, Control::Hold(true)));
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
        assert!(asks(&effects, Control::Hold(false)));
        assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
        assert!(!flow.results_screen().won_up() && flow.results_screen().won());
        now += 5.0;
        flow.update(now, Some(&won));
        assert!(!flow.results_screen().won_up(), "offered once a match");
        assert_eq!(flow.state(), State::Playing, "played on");

        // Esc brings it back, not the pause; R is its Results.
        let effects = flow.press(Press::PauseKey);
        assert!(flow.results_screen().won_up() && flow.state() == State::Playing);
        assert!(asks(&effects, Control::Hold(true)));
        now += PRESS_GUARD;
        flow.update(now, Some(&won));
        let effects = flow.press(Press::Results(ResultsPress::Again));
        assert!(asks(&effects, Control::Finish));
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

    /// `main`'s match of `--ship --seed --seats`.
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
        assert!(flow.page().1.len() > 2, "the register read");
        flow.press(Press::CreditsBack);
        assert_eq!(flow.state(), State::Menu);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Stepped as the match thread steps it: its results made there, in `Seen`.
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
        // A seed whose seat, standing still, goes out: some leave it the last one dry.
        flow.press(Press::Menu(MenuInput::Seed("1702".into())));
        let order = match_start::asked(flow.press(Press::Menu(MenuInput::Play)));
        let Order::Played {
            config, session, ..
        } = &order
        else {
            panic!("a match played");
        };
        let (config, session) = (Arc::clone(config), session.clone());
        assert_eq!(config.match_seed, 1702, "the seed typed");
        let mut game = match_start::made_here(order).game;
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
        assert!(results.fate.contains("Tug · "), "{}", results.fate);
        assert_eq!(flow.state(), State::Results);
        // An honour earned at its end adds its line under her fate; the rest is as made.
        let shown = flow.results().unwrap();
        assert!(shown.fate.starts_with(&results.fate), "{}", shown.fate);
        assert_eq!(
            ResultsModel {
                fate: results.fate.clone(),
                ..ResultsModel::clone(shown)
            },
            **results
        );
        if ending.out.is_some() {
            assert!(out_offered, "the out plate was up while the match went on");
        }
        let tally = session.expect("the data has session points");
        assert_eq!(tally.lock().unwrap().matches(), 1, "counted once");
        let kept = Logbook::read(&Logbook::path_in(&folder));
        assert_eq!(
            (kept.matches, kept.wins),
            (1, 0),
            "entered once, the seat out"
        );
        assert_eq!(kept.ships["tug"].matches, 1);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_logbook_opens_from_the_menu_on_what_is_entered() {
        let folder = temp_folder("logbook");
        let mut flow = flow(&folder);
        flow.press(Press::Menu(MenuInput::Logbook));
        assert_eq!(flow.state(), State::Credits);
        let (title, lines) = flow.page();
        assert_eq!((title, lines.len()), ("Logbook", 1), "nothing entered yet");
        flow.press(Press::CreditsBack);
        assert_eq!(flow.state(), State::Menu);
        let entry = Entry {
            ship: "tug".into(),
            seats: 4,
            place: 1,
            ..Entry::default()
        };
        flow.logbook.enter(&entry, Played::default(), &[]);
        flow.press(Press::Menu(MenuInput::Logbook));
        let (_, lines) = flow.page();
        let said = |words: &str| lines.iter().any(|(_, line)| line.contains(words));
        assert!(said("Matches played · 1") && said("Won · 1 (100%)"));
        assert!(said("Tug · played 1 · won 1 · best 1st"), "{lines:?}");
        assert!(said("Last one dry — Win a match."));
        flow.press(Press::Menu(MenuInput::Credits));
        assert_eq!(
            flow.page().0,
            "Logbook",
            "a menu press is not heard under it"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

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
        // Stepped over before she settles: never shown; the one stopped on, after SHIP_SETTLES.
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

        // The gamepad's page: a row there takes the next button, never a key, and is kept.
        let mut flow = again;
        flow.press(Press::Menu(MenuInput::Settings));
        flow.press(Press::Settings(SettingsInput::Page(3)));
        assert!(flow.settings_menu().hears_pad());
        let east = shoal_app::PadButton::East;
        assert!(flow.press(Press::BindPad(east)).is_empty(), "no row waits");
        flow.press(Press::Settings(SettingsInput::Listen("move_up".into())));
        assert_eq!(flow.settings_menu().rebinding, None, "the stick's");
        flow.press(Press::Settings(SettingsInput::Listen("jump".into())));
        flow.press(Press::Bind(KeyInput::Key(KeyCode::KeyK)));
        assert_eq!(flow.settings_menu().rebinding.as_deref(), Some("jump"));
        assert_eq!(flow.bindings().shown("jump"), Some(j), "a key is not heard");
        flow.press(Press::BindPad(shoal_app::PadButton::Start));
        assert_eq!(flow.settings_menu().rebinding.as_deref(), Some("jump"));
        flow.press(Press::BindPad(east));
        assert_eq!(flow.settings_menu().rebinding, None);
        assert_eq!(flow.bindings().pad.shown("jump"), Some(east));
        assert_eq!(flow.keys().word("jump"), "J", "the keys in hand");
        flow.in_hand(Some(shoal_app::PadFamily::Xbox));
        assert_eq!(flow.keys().word("jump"), "B", "the pad in hand");
        flow.in_hand(None);
        flow.press(Press::Settings(SettingsInput::Page(2)));
        flow.press(Press::Settings(SettingsInput::Listen("grab".into())));
        flow.press(Press::BindPad(shoal_app::PadButton::North));
        assert_eq!(flow.settings_menu().rebinding.as_deref(), Some("grab"));
        assert_eq!(
            flow.bindings().pad.shown("grab"),
            Some(shoal_app::PadButton::LeftShoulder),
            "a button is not heard"
        );
        flow.press(Press::Settings(SettingsInput::Back));
        flow.press(Press::Settings(SettingsInput::Back));
        let again = self::flow(&folder);
        assert_eq!(again.bindings().pad.shown("jump"), Some(east));

        // Reset on its page: the game's buttons, the keys left; on the keys' page, the game's keys.
        let mut flow = again;
        flow.press(Press::Menu(MenuInput::Settings));
        flow.press(Press::Settings(SettingsInput::Page(3)));
        flow.press(Press::Settings(SettingsInput::ResetKeys));
        assert!(flow.bindings().pad.is_default());
        assert_eq!(flow.bindings().shown("jump"), Some(j));
        flow.press(Press::Settings(SettingsInput::Page(2)));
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

    fn watched(effects: &[Effect]) -> (Arc<MatchConfig>, Arc<ReplayFile>) {
        effects
            .iter()
            .find_map(|effect| match effect {
                Effect::StartMatch(Order::Replay { replay, .. }) => {
                    Some((Arc::clone(replay.config()), Arc::clone(replay.file())))
                }
                _ => None,
            })
            .expect("a replay asked for")
    }

    /// Stepped on this thread as the match thread steps it.
    fn replayed(effects: Vec<Effect>) -> MatchLoop {
        let mut game = match_start::made_here(match_start::asked(effects)).game;
        while !game.done() {
            game.step();
        }
        game
    }

    use crate::match_loop::MatchLoop;
    use crate::match_start::{self, Kind};

    /// Watched again from its log to the same end, tick for tick.
    #[test]
    fn a_match_played_is_kept_and_its_replay_plays_it_again() {
        let folder = temp_folder("replayed");
        let mut flow = flow(&folder);
        let tug = ship_named(&flow, "tug");
        flow.press(Press::Menu(MenuInput::Ship(tug)));
        flow.press(Press::Menu(MenuInput::Fast(true)));
        flow.press(Press::Menu(MenuInput::Seed("1701".into())));
        let order = match_start::asked(flow.press(Press::Menu(MenuInput::Play)));
        let Order::Played {
            config, recording, ..
        } = &order
        else {
            panic!("a match played");
        };
        let recording = recording.as_ref().expect("a match played is recorded");
        assert_eq!(recording.store.folder, folder.join(REPLAYS_FOLDER));
        assert_eq!(recording.keep_newest, 20, "the replay data's newest kept");
        let config = Arc::clone(config);
        let mut game = match_start::made_here(order).game;
        assert_eq!(game.kind(), Kind::Played);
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
        assert!(Arc::ptr_eq(
            replay.log.as_ref().unwrap(),
            kept.log.as_ref().unwrap()
        ));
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
        let mut again = match_start::made_here(match_start::asked(effects)).game;
        assert!(again.kind() == Kind::Replay && again.local_seat < 0);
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
        assert!(asks(&effects, Control::Pause(true)));
        assert!(flow.replay_paused());
        // A picture of it, paused or not: the next frame, kept beside the settings.
        let effects = flow.press(Press::Replay(ReplayPress::Photo));
        let [Effect::Photo(path)] = effects.as_slice() else {
            panic!("one picture");
        };
        assert!(path.starts_with(folder.join(PHOTOS_FOLDER)));
        assert_eq!(flow.photo_saved(), Some(path.as_path()));
        assert_eq!(flow.state(), State::Replaying);
        let effects = flow.press(Press::Replay(ReplayPress::Pause));
        assert!(asks(&effects, Control::Pause(false)));

        // Its pace: twice, four times, and its own again.
        assert_eq!(flow.replay_pace(), 1.0);
        for pace in [2.0, 4.0, 1.0, 2.0] {
            let effects = flow.press(Press::Replay(ReplayPress::Pace));
            let asked = effects.iter().find_map(|e| match e {
                Effect::Control(Control::Pace(asked)) => Some(*asked),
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
        let (_, listed) = watched(&effects);
        assert_eq!(listed.match_seed, 1701);
        assert_eq!(flow.state(), State::Making { rematch: false });
        assert!(flow.menu().baking);
        let game = replayed(effects);
        assert_eq!(
            game.runner().digest.hex(),
            digest,
            "read back, the same match"
        );
        flow.made(Ok(()));
        assert_eq!(flow.state(), State::Replaying);
        assert_eq!(flow.watched_from(), Some(WatchedFrom::List));

        // Sought: made again at the moment asked, its plate still up, its pace and pause kept.
        flow.press(Press::Replay(ReplayPress::Pace));
        flow.press(Press::Replay(ReplayPress::Pause));
        let seek = Press::Replay(ReplayPress::Seek { tick: 450, seat: 2 });
        let effects = flow.press(seek.clone());
        let [Effect::StartMatch(Order::Replay { at, .. })] = effects.as_slice() else {
            panic!("the replay made again, nothing else");
        };
        let wanted = At {
            tick: 450,
            seat: 2,
            paused: true,
        };
        assert_eq!(*at, Some(wanted));
        assert_eq!(flow.state(), State::Replaying);
        assert!(flow.seeking() && flow.baking());
        assert!(!flow.menu().baking, "the menu is not up");
        assert!(flow.press(seek).is_empty(), "one at a time");
        let effects = flow.made(Ok(()));
        assert_eq!(flow.state(), State::Replaying);
        assert!(!flow.seeking());
        assert!(asks(&effects, Control::Pause(true)));
        assert!(asks(&effects, Control::Pace(2.0)));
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

    #[test]
    fn a_match_left_early_is_kept_and_replays_to_where_it_stood() {
        let folder = temp_folder("left");
        let mut flow = flow(&folder);
        let steamer = ship_named(&flow, "steamer");
        flow.press(Press::Menu(MenuInput::Ship(steamer)));
        flow.press(Press::Menu(MenuInput::Seed("42".into())));
        let order = match_start::asked(flow.press(Press::Menu(MenuInput::Watch)));
        assert_eq!(order.local_seat(), -1, "watched");
        let mut game = match_start::made_here(order).game;
        assert_eq!(game.kind(), Kind::Watched);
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
        let (_, replay) = watched(&effects);
        assert!(replay.choices.as_ref().unwrap().watch);
        let game = replayed(effects);
        assert!(game.done() && !game.runner().is_over(), "to its log's end");
        assert_eq!(game.runner().tick(), left_at);
        assert_eq!(
            game.runner().digest.hex(),
            digest,
            "the same match, tick for tick"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_replays_kept_are_the_newest_so_many() {
        let folder = temp_folder("kept");
        let flow = flow(&folder);
        let mut saved = Vec::new();
        for seed in ["1", "2", "3"] {
            let mut choices = MatchChoices::new().with_seed(seed);
            choices.ship = "tug".into();
            choices.watch = true;
            let config = config_of(flow.rules(), &choices).expect("the tug");
            let recording = Recording {
                choices,
                rules: Arc::clone(flow.rules()),
                store: flow.replay_store().clone(),
                keep_newest: 2,
            };
            let order = Order::Played {
                config,
                seat: -1,
                session: None,
                recording: Some(Box::new(recording)),
            };
            let mut game = match_start::made_here(order).game;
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

    /// In a room this player hosts.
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
        assert!(!asks(&made, Control::Pause(true)));

        // Esc: the overlay, the match going on under it.
        let paused = flow.press(Press::PauseKey);
        assert_eq!(flow.state(), State::Paused);
        let pauses = |e: &Effect| matches!(e, Effect::Control(Control::Pause(_)));
        assert!(!has(&paused, pauses));
        assert_eq!(flow.pause_model().title, "Still playing");
        assert_eq!(flow.pause_model().leave, "Leave match");
        assert!(
            flow.pause_model().controls.contains("Esc menu"),
            "nothing pauses"
        );
        let resumed = flow.press(Press::Pause(PauseChoice::Resume));
        assert_eq!(flow.state(), State::Playing);
        assert!(!has(&resumed, pauses));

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
