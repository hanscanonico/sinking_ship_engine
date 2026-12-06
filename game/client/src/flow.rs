//! The game round the matches (the Unity game's GameFlow, MatchLoop's Play/Rematch/ToMenu and
//! its pause): which screen is up — the main menu, the credits, the settings, a match being
//! made, played, paused, its results — and what a press on any of them asks of the window.
//!
//! [`Flow`] is pure and CPU-only: it keeps the shell's models (the main menu, the settings
//! and their screen, the results screen, the session's tally) and takes the frame's
//! [`Press`]es, the match being made ([`Flow::made`]) and how the match shown stands towards
//! its end ([`Flow::update`]); it answers with [`Effect`]s for `main.rs` to perform (start
//! or stop a match on its thread, pause it, hold the seat, take or free the pointer, apply
//! the settings, show the ship the menu offers, quit). It writes the settings file and the
//! key bindings itself, in the settings folder it was given ([`settings_folder`]), and keeps
//! the keys the local seat plays with ([`Flow::bindings`]).
//!
//! ```text
//!   Menu ──Play──▶ Making ──made──▶ Playing ──Esc──▶ Paused ──Resume──▶ Playing
//!    ▲  ╲                            │  ▲                │
//!    │   Settings/Credits            │  └──Watch── out plate (the seat out, the match on)
//!    │                               ▼ over
//!    └──────────Menu─────────── Results ──Again──▶ Making (rematch: the results stay up)
//! ```

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use shell::credits::{self, Kind};
use shell::main_menu::{MainMenu, MenuAction, MenuInput};
use shell::match_results::{OutModel, ResultsAction, ResultsModel, ResultsPress, ResultsScreen};
use shell::pause_menu::{self, PauseAction, PauseChoice};
use shell::session::{SessionPoints, SessionTally, POINTS_FILE};
use shell::settings_menu::{SettingsAction, SettingsInput, SettingsMenu};
use shell::{GameSettings, KeyWords, Language};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;

use crate::bindings::{KeyBindings, KeyInput};
use crate::match_loop::Ending;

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

/// `assets/SOURCES.md` of this checkout: the credits' register.
pub fn credits_register() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/SOURCES.md")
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
}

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
    /// The pause key (Esc, a pad's Start), heard while the match is played.
    PauseKey,
    /// A click on the world while the pointer is free: take it for the look.
    Click,
    /// A key or mouse button pressed while a key's row of the settings waits for one.
    Bind(KeyInput),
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
    },
    /// Drop the match: the one being made, and the one ticking.
    StopMatch,
    /// Stand the match still (`Ticking::pause`) or let it go on.
    PauseMatch(bool),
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
    /// Quit the game.
    Quit,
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
    results: Option<Arc<ResultsModel>>,
    /// The seed drawer's state (xorshift).
    seeds: u64,
    /// The time of the frame, in seconds: the results' press guard is read against it.
    now: f64,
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
        let lang = language_of(&settings, &setup.data_root);
        let bindings_path = KeyBindings::path_in(&setup.settings_folder);
        let bindings = KeyBindings::read(&bindings_path);
        let keys = bindings.words(&lang);
        let menu = MainMenu::new(
            &setup.data_root,
            &rules,
            &MatchChoices::new(),
            settings.time_of_day(),
        );
        let session = setup.data_root.join(POINTS_FILE).exists().then(|| {
            Arc::new(Mutex::new(SessionTally::new(SessionPoints::load(
                &setup.data_root,
            ))))
        });
        Ok(Flow {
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
            results: None,
            seeds: setup.seed | 1,
            now: 0.0,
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

    #[allow(dead_code)]
    /// Where the settings are kept.
    pub fn settings_path(&self) -> &Path {
        &self.settings_path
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
        config_of(&self.rules, &choices)
            .map(|config| vec![Effect::ShowShip(config)])
            .unwrap_or_default()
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

    /// The match being made or played.
    pub fn config(&self) -> Option<&Arc<MatchConfig>> {
        self.config.as_ref()
    }

    /// The credits' lines, read as they were opened.
    pub fn credits(&self) -> &[(Kind, String)] {
        &self.credits
    }

    #[allow(dead_code)]
    /// The match rules the menu's choices answer to.
    pub fn rules(&self) -> &Arc<MatchRules> {
        &self.rules
    }

    /// The frame's time, in seconds, as [`Flow::update`] last had it.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// The next match is being made.
    pub fn baking(&self) -> bool {
        matches!(self.state, State::Making { .. })
    }

    #[allow(dead_code)]
    /// Whether the pause is up (the pause's own `shown`: paused, out of the menu).
    pub fn paused(&self) -> bool {
        pause_menu::shown(self.state == State::Paused, false, false)
    }

    /// The pause's words.
    pub fn pause_model(&self) -> pause_menu::PauseModel {
        let seats = shell::Seats::offline();
        pause_menu::model(&shell::Words::new(&self.lang, &self.keys, &seats))
    }

    /// Whether a match is on screen (made and drawn): playing, paused, over, or its settings.
    pub fn in_match(&self) -> bool {
        matches!(
            self.state,
            State::Playing
                | State::Paused
                | State::Results
                | State::Making { rematch: true }
                | State::Settings {
                    under: Under::Pause
                }
        )
    }

    /// Once a frame, at the frame's time in seconds, with how the match shown stands towards
    /// its end (none out of a match): the out plate up as the seat goes out, the results as
    /// the match is over.
    pub fn update(&mut self, now: f64, ending: Option<&Ending>) -> Vec<Effect> {
        self.now = now;
        let mut effects = Vec::new();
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
        self.screen.update(now, ending.out_due, ending.over);
        if ending.out.is_some() {
            self.out = ending.out.clone();
        }
        if self.screen.out_up() && !was_out && self.state == State::Playing {
            // The out plate has the pointer while it stands; the match plays on.
            effects.push(Effect::GrabCursor(false));
        }
        if ending.over && matches!(self.state, State::Playing | State::Paused) {
            self.results = ending.results.clone();
            self.state = State::Results;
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
        if !self.baking() {
            return vec![Effect::StopMatch];
        }
        if let Err(why) = made {
            let mut effects = self.back_to_menu();
            self.menu.problem = why;
            effects.push(Effect::GrabCursor(false));
            return effects;
        }
        self.state = State::Playing;
        self.screen = ResultsScreen::new();
        self.out = None;
        self.results = None;
        self.menu.set_baking(&self.lang, false);
        vec![
            Effect::PauseMatch(false),
            Effect::HoldInput(false),
            Effect::GrabCursor(true),
        ]
    }

    /// A press heard this frame: what it asks of the window.
    pub fn press(&mut self, press: Press) -> Vec<Effect> {
        match (self.state, press) {
            (State::Menu, Press::Menu(input)) => {
                let ship = self.menu.ship;
                let mut effects = match self.menu.input(&self.rules, input) {
                    Some(action) => self.menu_action(action),
                    None => Vec::new(),
                };
                if self.menu.ship != ship && self.state == State::Menu {
                    effects.extend(self.menu_ship());
                }
                effects
            }
            (State::Credits, Press::CreditsBack) => {
                self.state = State::Menu;
                Vec::new()
            }
            (State::Settings { under }, Press::Settings(input)) => {
                self.settings_input(under, input)
            }
            (State::Settings { under }, Press::Bind(input)) => {
                let Some(action) = self.settings_menu.rebinding.clone() else {
                    return Vec::new();
                };
                let bound = self.bindings.bind(&action, input);
                if bound {
                    self.keys = self.bindings.words(&self.lang);
                }
                self.settings_input(
                    under,
                    SettingsInput::Heard {
                        bound,
                        clashes: false,
                    },
                )
            }
            (State::Playing, Press::PauseKey) => {
                if self.screen.out_up() {
                    return self.results_press(ResultsPress::Pause);
                }
                self.state = State::Paused;
                vec![
                    Effect::PauseMatch(true),
                    Effect::HoldInput(true),
                    Effect::GrabCursor(false),
                ]
            }
            (State::Playing, Press::Click) if !self.screen.out_up() => {
                vec![Effect::GrabCursor(true)]
            }
            (State::Paused, Press::Pause(choice)) => match pause_menu::choose(choice) {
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
            // The replays' list is not drawn yet: the menu stays.
            MenuAction::OpenReplays => Vec::new(),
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
        match self.screen.press(self.now, press, false, baking) {
            Some(ResultsAction::Again) => match self.last.clone() {
                Some(choices) => self.play(choices.with_seed(""), true),
                None => self.back_to_menu(),
            },
            Some(ResultsAction::Menu) => self.back_to_menu(),
            Some(ResultsAction::Quit) => vec![Effect::Quit],
            Some(ResultsAction::Watch) => vec![Effect::GrabCursor(true)],
            Some(ResultsAction::WatchReplay) | None => Vec::new(),
        }
    }

    /// Plays choices: a blank seed drawn fresh, the session begun (carried on by a rematch of
    /// as many seats), the match asked for.
    /// Straight into a match of a config made already, the local player at seat 0 (the
    /// game's `--play`, for a benchmark or a quick look): no choices kept for Again.
    pub fn play_config(&mut self, config: Arc<MatchConfig>) -> Vec<Effect> {
        if let Some(session) = &self.session {
            let mut tally = session.lock().unwrap_or_else(|e| e.into_inner());
            tally.begin(config.seats, false);
        }
        self.config = Some(Arc::clone(&config));
        self.state = State::Making { rematch: false };
        self.menu.set_baking(&self.lang, true);
        vec![Effect::StartMatch {
            config,
            local_seat: 0,
            session: self.session.clone(),
        }]
    }

    fn play(&mut self, choices: MatchChoices, rematch: bool) -> Vec<Effect> {
        let choices = if choices.seed_text.trim().is_empty() {
            let seed = self.draw_seed();
            choices.with_seed(&seed.to_string())
        } else {
            choices
        };
        let config = match config_of(&self.rules, &choices) {
            Ok(config) => config,
            Err(why) => {
                let mut effects = self.back_to_menu();
                self.menu.problem = why;
                effects.push(Effect::GrabCursor(false));
                return effects;
            }
        };
        if let Some(session) = &self.session {
            let mut tally = session.lock().unwrap_or_else(|e| e.into_inner());
            tally.begin(config.seats, rematch);
        }
        let local_seat = if choices.watch { -1 } else { 0 };
        self.last = Some(choices);
        self.config = Some(Arc::clone(&config));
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
        });
        effects
    }

    fn back_to_menu(&mut self) -> Vec<Effect> {
        self.state = State::Menu;
        self.screen = ResultsScreen::new();
        self.out = None;
        self.results = None;
        let shown = self.config.take();
        self.menu.set_baking(&self.lang, false);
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
            eprintln!(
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
            eprintln!(
                "the keys could not be saved to {}: {why}",
                self.bindings_path.display()
            );
        }
    }

    /// A seed for a blank-seed match (xorshift64*): drawn here, where a clock may be read.
    fn draw_seed(&mut self) -> u32 {
        let mut x = self.seeds;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seeds = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as u32 % (i32::MAX as u32) + 1
    }
}

/// The language the settings name, else English.
fn language_of(settings: &GameSettings, data_root: &Path) -> Language {
    if settings.language.is_empty() {
        Language::english()
    } else {
        Language::load(&settings.language, data_root)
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
        }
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
            results: None,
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
        while !game.runner.is_over() && game.now.tick < max_ticks {
            game.step();
            now += sim::ticks::Ticks::SECONDS_PER_TICK;
            flow.update(now, Some(&game.now.ending));
            out_offered |= flow.results_screen().out_up();
        }
        assert!(
            game.runner.is_over(),
            "the match ends within {max_ticks} ticks"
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
        let effects = flow.press(Press::Menu(MenuInput::Ship(other)));
        let picked = shown(&effects).expect("a ship change shows her");
        assert_eq!(picked.ship.resource_name, offered(&flow));
        assert_ne!(picked.ship.resource_name, start.ship.resource_name);
        assert_eq!(picked.seats, flow.menu().picked(false).seats);

        // The same ship again, or her seats, or the menu's other fields: nothing to redraw.
        assert!(shown(&flow.press(Press::Menu(MenuInput::Ship(other)))).is_none());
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
}
