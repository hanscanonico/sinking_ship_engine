//! The main menu as a model: its choices, what each button does, and where the eye stands.

use std::path::Path;
use std::sync::Arc;

use drawing::dusk::{self, TimeOfDay};
use sim::ai::bot_profile::BotProfile;
use sim::fleet::Fleet;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::vec3::Vec3;

use crate::language::Language;
use crate::menu_text;

/// What the menu says while a match's sinking is worked out, Play and Watch held.
pub const WORKING: &str = "Her sinking is being worked out";

/// The eye's bearing from her middle, degrees.
pub const BEARING_DEG: f32 = 118.0;
/// Metres.
pub const HEIGHT: f32 = 3.5;
/// Metres over her middle the eye aims.
pub const AIM_UP: f32 = 2.0;
/// The eye's slow drift, degrees.
pub const DRIFT_DEG: f32 = 9.0;
/// Metres.
pub const DRIFT_RISE: f32 = 1.2;
pub const DRIFT_SECONDS: f32 = 70.0;

/// The share of the screen's width the menu's plate takes on the left.
pub const PANEL: f32 = 0.40;
/// The share of the room right of the plate her drawn length spans.
pub const FILL: f32 = 0.7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub shown: Vec<String>,
    /// The entry picked, or -1.
    pub index: i32,
}

impl Pick {
    fn of(names: &[String], lang: &Language, picked: &str) -> Pick {
        Pick {
            shown: names
                .iter()
                .map(|name| menu_text::shown(lang, name))
                .collect(),
            index: names.iter().position(|name| name == picked).unwrap_or(0) as i32,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuInput {
    Ship(usize),
    Seats(usize),
    Tier(usize),
    /// As typed or pasted.
    Seed(String),
    Fast(bool),
    Bonuses(bool),
    Time(usize),
    /// The "Custom match" fold pressed.
    Fold,
    Play,
    /// The day's sinking (ADR 0190).
    Daily,
    /// The bots play, nobody here.
    Watch,
    Settings,
    Credits,
    Logbook,
    Replays,
    Online,
    Quit,
}

#[derive(Clone, Debug)]
pub enum MenuAction {
    /// MatchLoop.Play; watched when nobody plays.
    Play(MatchChoices),
    /// The day's ship and seed, the rest as a new match has it.
    PlayDaily,
    /// Put it on the sky and save it with the settings.
    PickTime(TimeOfDay),
    OpenSettings,
    OpenCredits,
    OpenLogbook,
    OpenReplays,
    /// ADR 0120.
    OpenOnline,
    Quit,
}

#[derive(Clone, Debug)]
pub struct MainMenu {
    ships: Vec<String>,
    tiers: Vec<String>,
    layouts: Vec<Option<Arc<ShipLayout>>>,
    /// By its index among the fleet's names.
    pub ship: usize,
    /// Fewest first.
    pub seat_counts: Vec<i32>,
    pub seats: usize,
    pub tier: usize,
    /// Digits, blank for one drawn.
    pub seed: String,
    pub fast: bool,
    pub bonuses: bool,
    pub time: TimeOfDay,
    pub custom_open: bool,
    /// What is wrong with the choices, or that her sinking is worked out; "" for nothing.
    pub problem: String,
    /// A match's sinking is being worked out: Play and Watch are held.
    pub baking: bool,
}

impl MainMenu {
    pub fn new(
        data_root: &Path,
        rules: &Arc<MatchRules>,
        choices: &MatchChoices,
        time: TimeOfDay,
    ) -> MainMenu {
        let root = data_root.to_string_lossy();
        let fleet = Fleet::new(&root, None);
        let ships = fleet.names();
        // Through the choices' copies, so a match made of them reads no file again.
        let layouts = ships
            .iter()
            .map(|ship| match choices.fixtures.is_empty() {
                true => choices.layout(rules, ship).ok().flatten(),
                false => fleet.layout(ship).ok().flatten().map(Arc::new),
            })
            .collect();
        let tiers = BotProfile::tiers(&root).unwrap_or_default();
        let full = choices.clone().filled(rules);
        let mut menu = MainMenu {
            ship: ships
                .iter()
                .position(|ship| *ship == full.ship)
                .unwrap_or(0),
            tier: tiers
                .iter()
                .position(|tier| *tier == full.bot_tier)
                .unwrap_or(0),
            ships,
            tiers,
            layouts,
            seat_counts: Vec::new(),
            seats: 0,
            seed: menu_text::seed_typed(&full.seed_text),
            fast: full.fast,
            bonuses: full.bonuses,
            time,
            custom_open: false,
            problem: String::new(),
            baking: false,
        };
        menu.offer_seats(full.seats);
        menu.custom_open = !full.seed_text.trim().is_empty()
            || full.fast != MatchChoices::PLAYERS_FAST
            || !full.bonuses
            || time != TimeOfDay::Afternoon;
        menu
    }

    /// The data's own names, in `ships`' order.
    pub fn ship_names(&self) -> &[String] {
        &self.ships
    }

    pub fn ships(&self, lang: &Language) -> Pick {
        Pick::of(
            &self.ships,
            lang,
            self.ships.get(self.ship).map_or("", String::as_str),
        )
    }

    pub fn tiers(&self, lang: &Language) -> Pick {
        Pick::of(
            &self.tiers,
            lang,
            self.tiers.get(self.tier).map_or("", String::as_str),
        )
    }

    pub fn seat_list(&self) -> Pick {
        Pick {
            shown: self.seat_counts.iter().map(i32::to_string).collect(),
            index: self.seats as i32,
        }
    }

    pub fn times(&self, lang: &Language) -> Pick {
        Pick {
            shown: dusk::NAMES.iter().map(|name| lang.t(name)).collect(),
            index: self.time as i32,
        }
    }

    pub fn fold(&self, lang: &Language) -> String {
        menu_text::fold(lang, self.custom_open)
    }

    pub fn picked_ship(&self) -> &str {
        self.ships.get(self.ship).map_or("", String::as_str)
    }

    pub fn picked_layout(&self) -> Option<&Arc<ShipLayout>> {
        self.layouts.get(self.ship).and_then(Option::as_ref)
    }

    fn picked_seats(&self) -> i32 {
        self.seat_counts.get(self.seats).copied().unwrap_or(0)
    }

    fn offer_seats(&mut self, seats: i32) {
        let Some(layout) = self.picked_layout().cloned() else {
            return;
        };
        self.seat_counts = menu_text::seat_counts(layout.min_seats, layout.max_seats);
        let near = layout.seats_near(seats);
        self.seats = self
            .seat_counts
            .iter()
            .position(|count| *count == near)
            .unwrap_or(0);
    }

    pub fn picked(&self, watched: bool) -> MatchChoices {
        let mut choices = MatchChoices::new();
        choices.ship = self.picked_ship().to_string();
        choices.seats = self.picked_seats();
        choices.bot_tier = self.tiers.get(self.tier).cloned().unwrap_or_default();
        choices.seed_text = self.seed.clone();
        choices.fast = self.fast;
        choices.bonuses = self.bonuses;
        choices.watch = watched;
        choices
    }

    /// To a server room's choices (ADR 0120), reading no file: a ship or tier not listed stays.
    pub fn agree(&mut self, choices: &MatchChoices, time: TimeOfDay) {
        if let Some(at) = self.ships.iter().position(|ship| *ship == choices.ship) {
            self.ship = at;
        }
        self.offer_seats(choices.seats);
        if let Some(at) = self.tiers.iter().position(|tier| *tier == choices.bot_tier) {
            self.tier = at;
        }
        self.fast = choices.fast;
        self.bonuses = choices.bonuses;
        self.time = time;
    }

    pub fn set_baking(&mut self, lang: &Language, baking: bool) {
        if baking != self.baking {
            self.baking = baking;
            self.problem = if baking {
                lang.t(WORKING)
            } else {
                String::new()
            };
        }
    }

    /// Play and Watch with choices that make no match put their problems on the problem line.
    pub fn input(&mut self, rules: &Arc<MatchRules>, input: MenuInput) -> Option<MenuAction> {
        match input {
            MenuInput::Ship(at) => {
                if at < self.ships.len() {
                    let seats = self.picked_seats();
                    self.ship = at;
                    self.offer_seats(seats);
                }
            }
            MenuInput::Seats(at) => {
                if at < self.seat_counts.len() {
                    self.seats = at;
                }
            }
            MenuInput::Tier(at) => {
                if at < self.tiers.len() {
                    self.tier = at;
                }
            }
            MenuInput::Seed(typed) => self.seed = menu_text::seed_typed(&typed),
            MenuInput::Fast(on) => self.fast = on,
            MenuInput::Bonuses(on) => self.bonuses = on,
            MenuInput::Time(at) => {
                let time = dusk::parse(dusk::CODES.get(at).copied())?;
                self.time = time;
                return Some(MenuAction::PickTime(time));
            }
            MenuInput::Fold => self.custom_open = !self.custom_open,
            MenuInput::Play | MenuInput::Watch => {
                if self.baking {
                    return None;
                }
                let mut picked = self.picked(input == MenuInput::Watch);
                let problems = picked.problems(rules);
                if !problems.is_empty() {
                    self.problem = problems.join("\n");
                    return None;
                }
                self.problem.clear();
                return Some(MenuAction::Play(picked));
            }
            MenuInput::Daily => return (!self.baking).then_some(MenuAction::PlayDaily),
            MenuInput::Settings => return Some(MenuAction::OpenSettings),
            MenuInput::Credits => return Some(MenuAction::OpenCredits),
            MenuInput::Logbook => return Some(MenuAction::OpenLogbook),
            MenuInput::Replays => return Some(MenuAction::OpenReplays),
            MenuInput::Online if self.baking => return None,
            MenuInput::Online => return Some(MenuAction::OpenOnline),
            MenuInput::Quit => return Some(MenuAction::Quit),
        }
        None
    }
}

/// Her decks' span fore and aft (at least 10 m), at half her highest deck, in her own frame.
pub fn frame(ship: &ShipLayout) -> (Vec3, f64) {
    let mut aft = f64::MAX;
    let mut fore = f64::MIN;
    let mut top: f64 = 0.0;
    for platform in &ship.platforms {
        aft = aft.min(platform.area.position.x);
        fore = fore.max(platform.area.end().x);
        top = top.max(platform.height);
    }
    let length = (fore - aft).max(10.0);
    (Vec3::new((aft + fore) * 0.5, top * 0.5, 0.0), length)
}

/// In the sim's world frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuEye {
    pub eye: Vec3,
    /// Radians, `atan2(z, x)`, turned left so she stands in the room right of the plate.
    pub yaw: f64,
    /// Radians, up positive.
    pub pitch: f64,
}

/// Seconds unscaled, fov in degrees; far enough off for her length to span [`FILL`].
pub fn eye(
    middle: Vec3,
    length: f64,
    pose: &ShipPose,
    seconds: f32,
    fov_deg: f32,
    aspect: f32,
) -> MenuEye {
    eye_over(pose.transform * middle, length, seconds, fov_deg, aspect)
}

/// [`eye`] over her middle already in the world: for a client that places her before any pose.
pub fn eye_over(middle: Vec3, length: f64, seconds: f32, fov_deg: f32, aspect: f32) -> MenuEye {
    let sway = (seconds * 2.0 * std::f32::consts::PI / DRIFT_SECONDS).sin();
    let bearing = ((BEARING_DEG + DRIFT_DEG * sway).to_radians()) as f64;
    let height = (HEIGHT + DRIFT_RISE * sway) as f64;
    let half_wide = ((fov_deg * 0.5).to_radians().tan() * aspect) as f64;
    let room = ((1.0 - PANEL) * FILL) as f64;
    let distance = length * 0.5 * bearing.sin().abs() / (room * half_wide) + length * 0.25;
    let eye = Vec3::new(
        middle.x + distance * bearing.cos(),
        height,
        middle.z + distance * bearing.sin(),
    );
    let toward = Vec3::new(
        middle.x - eye.x,
        middle.y + AIM_UP as f64 - eye.y,
        middle.z - eye.z,
    );
    let flat = (toward.x * toward.x + toward.z * toward.z).sqrt();
    let right = (PANEL + (1.0 - PANEL) * 0.5) as f64;
    let aside = ((right * 2.0 - 1.0) * half_wide).atan();
    MenuEye {
        eye,
        yaw: toward.z.atan2(toward.x) - aside,
        pitch: toward.y.atan2(flat),
    }
}
