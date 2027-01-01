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

mod making;
mod online;
mod outcome;
mod settings;
#[cfg(test)]
mod settings_walked;
mod system;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod walked;
mod watching;

use crate::local_time::utc_offset_seconds;
use crate::match_order::{Control, Kind, Order};
pub use crate::menus::ReplayPress;
use crate::seen::Ending;
pub use making::config_of;
pub use system::{
    credits_register, photos_folder, settings_folder, system_language, REPLAYS_FOLDER,
};
pub use watching::WatchedFrom;

use crate::bindings::{KeyBindings, KeyInput, Marks};
use crate::intro::Film;
use crate::online::SessionAsk;
use drawing::maths::Draws;
use online::Online;
use outcome::Outcome;
use settings::language_of;
use shell::daily::Daily;
use shell::lessons::Lessons;
use shell::logbook::Logbook;
use shell::main_menu::{MainMenu, MenuAction, MenuInput};
use shell::match_results::ResultsPress;
use shell::online_menu::OnlineInput;
use shell::pause_menu::{PauseAction, PauseChoice};
use shell::replays::{ReplayStore, ReplaysChoice, ReplaysMenu};
use shell::room_screen::RoomInput;
use shell::session::{SessionPoints, SessionTally, POINTS_FILE};
use shell::settings_menu::{SettingsInput, SettingsMenu};
use shell::{credits, daily, pause_menu, GameSettings, KeyWords, Language};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::replay_file::ReplayFile;
use sim::replay_rules::ReplayRules;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use system::{now_unix, photo_name};
use watching::Watching;

/// Seconds a pick stands before she is dressed: stepping the fleet dresses only the one stopped on.
pub const SHIP_SETTLES: f64 = 0.25;

/// Seconds the choices stand before their sinking is baked ahead of Play (ADR 0088).
pub const AHEAD_SETTLES: f64 = 0.6;
/// Seconds a picture's line says where it went.
const PHOTO_SAID: f64 = 4.0;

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
    marks: Marks,
    bindings_path: PathBuf,
    session: Option<Arc<Mutex<SessionTally>>>,
    credits_path: PathBuf,
    /// The credits or the logbook, whichever was opened last, under `page`.
    credits: Vec<(credits::Kind, String)>,
    page: &'static str,
    logbook: Logbook,
    logbook_path: PathBuf,
    photos: PathBuf,
    /// When the last picture was taken, and where to, or why it was not saved.
    photo: Option<(f64, Result<PathBuf, String>)>,
    night: bool,
    /// The day whose sinking the match played is, if it is one (ADR 0190).
    daily: Option<u32>,
    /// For a rematch.
    last: Option<MatchChoices>,
    lessons: Lessons,
    config: Option<Arc<MatchConfig>>,
    /// Xorshift.
    seeds: Draws,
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
    outcome: Outcome,
    online: Online,
}

/// The match the flow asked for among `effects`.
#[cfg(test)]
pub(crate) fn asked(effects: Vec<Effect>) -> Order {
    effects
        .into_iter()
        .find_map(|effect| match effect {
            Effect::StartMatch(order) => Some(order),
            _ => None,
        })
        .expect("a match asked for")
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
        let marks = Marks::default();
        let keys = bindings.words(&lang, &marks);
        // The ships the menu reads to list them are the fleet's kept ones.
        let fleet = MatchChoices::new();
        let menu = MainMenu::new(&setup.data_root, &rules, &fleet, settings.time_of_day());
        let session = shoal_os::exists(setup.data_root.join(POINTS_FILE)).then(|| {
            Arc::new(Mutex::new(SessionTally::new(SessionPoints::load(
                &setup.data_root,
            ))))
        });
        let keep_newest = ReplayRules::load_default(&root)
            .unwrap_or_default()
            .keep_newest;
        Ok(Flow {
            online: Online::new(&root, &settings),
            outcome: Outcome::default(),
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
            marks,
            bindings_path,
            session,
            credits_path: setup.credits,
            credits: Vec::new(),
            page: "Credits",
            logbook: Logbook::read(&logbook_path),
            logbook_path,
            photos,
            photo: None,
            night: false,
            daily: None,
            last: None,
            lessons: Lessons::default(),
            config: None,
            seeds: Draws::from_state(setup.seed | 1),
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

    /// No plate up, and nothing won yet.
    fn just_playing(&self) -> bool {
        self.state == State::Playing && !self.outcome.plate_up() && !self.outcome.screen.won()
    }

    /// The pad in hand pulled out: a match being played is paused as its key would (ADR 0212).
    pub fn pad_lost(&mut self) -> Vec<Effect> {
        if !self.just_playing() {
            return Vec::new();
        }
        let effects = self.press(Press::PauseKey);
        self.pad_gone = self.state == State::Paused;
        effects
    }

    /// The player's own seat watched for what a new player is yet to do.
    pub fn teach(&mut self, shown: &crate::seen::Shown) {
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
        let (lesson, done) = self.lessons.up().filter(|_| self.just_playing())?;
        let seats = shell::Seats::offline();
        let words = shell::Words::new(&self.lang, &self.keys, &seats);
        Some((words.lesson(lesson), done))
    }

    pub fn menu(&self) -> &MainMenu {
        &self.menu
    }

    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    pub fn bindings(&self) -> &KeyBindings {
        &self.bindings
    }

    /// The film before the menu, which the end of it or any key comes to (ADR 0344).
    pub fn play_intro(&mut self, film: Film) -> Vec<Effect> {
        self.state = State::Intro;
        vec![Effect::PlayIntro(Box::new(film)), Effect::GrabCursor(true)]
    }

    pub fn settings_menu(&self) -> &SettingsMenu {
        &self.settings_menu
    }

    pub fn config(&self) -> Option<&Arc<MatchConfig>> {
        self.config.as_ref()
    }

    /// The credits' screen as it was opened: its title in English and its lines.
    pub fn page(&self) -> (&str, &[(credits::Kind, String)]) {
        (self.page, &self.credits)
    }

    /// Whether the match shown is drawn at night, as the window has it.
    pub fn at_night(&mut self, night: bool) {
        self.night = night;
    }

    /// Asked for or shown; none out of a match.
    fn kind(&self) -> Option<Kind> {
        self.on.as_ref().map(OnMatch::kind)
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

    /// Something is played, watched or waited for, so the screen stays on (ADR 0594).
    pub fn goes_on(&self) -> bool {
        match self.state {
            State::Making { .. } | State::Playing | State::Room | State::Joining | State::Intro => {
                true
            }
            State::Replaying => !self.replay_paused(),
            State::Menu
            | State::Credits
            | State::Settings { .. }
            | State::Paused
            | State::Photo
            | State::Results
            | State::Replays
            | State::Online => false,
        }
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

    /// Where the last picture went, or why it did not, for the few seconds its line says so.
    pub fn photo_told(&self) -> Option<Result<&Path, &str>> {
        let (at, told) = self.photo.as_ref()?;
        let told = told.as_deref().map_err(String::as_str);
        (self.now - at < PHOTO_SAID).then_some(told)
    }

    /// Known only once it is packed, its line up already.
    pub fn photo_lost(&mut self, why: String) {
        self.photo = Some((self.now, Err(why)));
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
            let words = shell::Words::new(&self.lang, &self.keys, &seats);
            return pause_menu::online_model(&words, self.out().is_some());
        }
        let seats = shell::Seats::offline();
        let watching = self.kind() == Some(Kind::Watched) || self.out().is_some();
        let words = shell::Words::new(&self.lang, &self.keys, &seats);
        pause_menu::PauseModel {
            skip: self.out().is_some(),
            ..pause_menu::model(&words, watching)
        }
    }

    /// A server's match (ADR 0120): no pause, no skip, no replay.
    pub fn is_online(&self) -> bool {
        self.kind().is_some_and(Kind::in_a_room)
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
        if let Some(ending) = ending {
            effects.extend(self.hear(ending));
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
        self.outcome = Outcome::default();
        self.menu.set_baking(&self.lang, false);
        if let Some(effects) = self.replay_made() {
            return effects;
        }
        self.state = State::Playing;
        vec![
            Effect::Control(Control::Pause(false)),
            Effect::Control(Control::Hold(false)),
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
            (State::Menu, Press::Menu(input)) => self.menu_press(input),
            (State::Credits, Press::CreditsBack) => {
                self.state = State::Menu;
                Vec::new()
            }
            (State::Replays, Press::Replays(choice)) => self.list_press(choice),
            (State::Replaying, Press::Replay(press)) => self.replay_press(press),
            (State::Settings { under }, Press::Settings(input)) => {
                self.settings_input(under, input)
            }
            (State::Settings { under }, Press::Bind(key)) => self.bind_key(under, key),
            (State::Settings { under }, Press::BindPad(button)) => self.bind_pad(under, button),
            (State::Online, Press::Online(input)) => self.online_input(input),
            (State::Room | State::Joining, Press::Room(input)) => self.room_input(input),
            (State::Playing, Press::PauseKey) => self.pause_key(),
            (State::Playing, Press::Click) if !self.outcome.plate_up() => {
                vec![Effect::GrabCursor(true)]
            }
            (State::Photo, Press::PauseKey) => {
                self.state = State::Paused;
                vec![Effect::GrabCursor(false)]
            }
            (State::Photo, Press::Shutter) => self.take_photo(),
            (State::Paused, Press::Pause(choice)) => self.pause_press(choice),
            (
                State::Playing | State::Results | State::Making { rematch: true },
                Press::Results(p),
            ) => self.results_press(p),
            _ => Vec::new(),
        }
    }

    fn pause_key(&mut self) -> Vec<Effect> {
        if self.outcome.plate_up() {
            return self.results_press(ResultsPress::Pause);
        }
        let mut effects = Vec::new();
        if self.outcome.screen.won() {
            // Played on past the win, Esc brings its plate back for the results.
            self.outcome.screen.reopen_win(self.now);
        } else {
            self.state = State::Paused;
            // A server's match goes on under its pause: the seat only stands.
            effects = self.pause_asked(true);
        }
        effects.extend([
            Effect::Control(Control::Hold(true)),
            Effect::GrabCursor(false),
        ]);
        effects
    }

    fn pause_press(&mut self, choice: PauseChoice) -> Vec<Effect> {
        match pause_menu::choose(choice) {
            PauseAction::Resume => {
                self.state = State::Playing;
                let mut effects = self.pause_asked(false);
                // Online a plate may have come up under the pause.
                let won = self.outcome.screen.won_up();
                effects.extend([
                    Effect::Control(Control::Hold(won || self.holds_seat())),
                    Effect::GrabCursor(!self.outcome.plate_up()),
                ]);
                effects
            }
            PauseAction::Skip if self.pause_model().skip => self.skip_from_pause(),
            PauseAction::Skip => Vec::new(),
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
        }
    }

    fn take_photo(&mut self) -> Vec<Effect> {
        let name = photo_name(now_unix(), utc_offset_seconds());
        let path = self.photos.join(name);
        self.photo = Some((self.now, Ok(path.clone())));
        vec![Effect::Photo(path)]
    }

    fn menu_press(&mut self, input: MenuInput) -> Vec<Effect> {
        let ship = self.menu.ship;
        let effects = match self.menu.input(&self.rules, input) {
            Some(action) => self.menu_action(action),
            None => Vec::new(),
        };
        if self.state == State::Menu {
            if self.menu.ship != ship {
                self.ship_due = Some(self.now + SHIP_SETTLES);
            }
            // Whatever was pressed may have changed the match Play makes.
            self.ahead_due = Some(self.now + AHEAD_SETTLES);
        }
        effects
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
                let register = shoal_os::fs::read_to_string(&self.credits_path).unwrap_or_default();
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

    fn back_to_menu(&mut self) -> Vec<Effect> {
        // A room that ends or a match that fails closes settings still open over it.
        self.closing();
        self.settings_menu.rebinding = None;
        self.state = State::Menu;
        self.on = None;
        self.online.room = None;
        self.outcome = Outcome::default();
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
}
