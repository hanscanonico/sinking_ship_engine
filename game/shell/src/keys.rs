//! What the HUD and the menus say to press; the bindings are the client's, handed in as words.

use std::collections::BTreeMap;
use std::fmt;

use crate::language::Language;

/// What a key or a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Jump,
    Shove,
    Brace,
    Grab,
    Pause,
    SpectatePrevious,
    SpectateNext,
    SpectateFree,
    SpectateFollow,
    SpectateGhost,
    // No row of the settings: no player's key or button for these.
    Restart,
    Back,
    ReplayPause,
}

impl Action {
    /// As the player's file of bindings says it: a new name loses the keys chosen for the old.
    pub fn name(self) -> &'static str {
        match self {
            Action::MoveUp => "move_up",
            Action::MoveDown => "move_down",
            Action::MoveLeft => "move_left",
            Action::MoveRight => "move_right",
            Action::Jump => "jump",
            Action::Shove => "shove",
            Action::Brace => "brace",
            Action::Grab => "grab",
            Action::Pause => "pause",
            Action::SpectatePrevious => "spectate_previous",
            Action::SpectateNext => "spectate_next",
            Action::SpectateFree => "spectate_free",
            Action::SpectateFollow => "spectate_follow",
            Action::SpectateGhost => "spectate_ghost",
            Action::Restart => "restart",
            Action::Back => "back",
            Action::ReplayPause => "replay_pause",
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Those with a row in the settings, in the Godot game's project's order.
pub const ACTIONS: [Action; 14] = [
    Action::MoveUp,
    Action::MoveDown,
    Action::MoveLeft,
    Action::MoveRight,
    Action::Jump,
    Action::Shove,
    Action::Brace,
    Action::Grab,
    Action::Pause,
    Action::SpectatePrevious,
    Action::SpectateNext,
    Action::SpectateFree,
    Action::SpectateFollow,
    Action::SpectateGhost,
];

pub const WALKING: [Action; 4] = [
    Action::MoveUp,
    Action::MoveDown,
    Action::MoveLeft,
    Action::MoveRight,
];

/// Those a pad's button can be chosen for: its stick moves, its Start pauses (ADR 0207).
pub const PAD_ACTIONS: [Action; 9] = [
    Action::Jump,
    Action::Shove,
    Action::Brace,
    Action::Grab,
    Action::SpectatePrevious,
    Action::SpectateNext,
    Action::SpectateFree,
    Action::SpectateFollow,
    Action::SpectateGhost,
];

/// Each action's first control ("E") and its two ways in ("F / left click"), by the last device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyWords {
    /// The hints name the left stick for moving.
    pub pad: bool,
    /// The stick that looks; "" on the keyboard.
    pub looking: String,
    /// The free eye's own keys, never bound: down and up.
    pub rising: [String; 2],
    /// Q or E switches the eyes too: a free eye takes them to fly.
    pub switch_flies: bool,
    words: BTreeMap<Action, (String, String)>,
}

pub const NOTHING: &str = "—";

impl KeyWords {
    pub fn new(pad: bool) -> KeyWords {
        KeyWords {
            pad,
            ..KeyWords::default()
        }
    }

    /// KeyBindings.Defaults, on a US keyboard.
    pub fn keyboard(lang: &Language) -> KeyWords {
        let key = |name: &str| lang.key(name);
        let left = lang.small_noun(&lang.t("Left click"));
        let right = lang.small_noun(&lang.t("Right click"));
        let mut words = KeyWords::new(false);
        words.rising = ["Q", "E"].map(str::to_string);
        words.switch_flies = true;
        for (action, word) in [
            (Action::MoveUp, "W".to_string()),
            (Action::MoveDown, "S".to_string()),
            (Action::MoveLeft, "A".to_string()),
            (Action::MoveRight, "D".to_string()),
            (Action::Jump, key("Space")),
            (Action::Grab, "E".to_string()),
            (Action::Pause, key("Esc")),
            (Action::SpectatePrevious, "Q".to_string()),
            (Action::SpectateNext, "E".to_string()),
            (Action::SpectateFree, "C".to_string()),
            (Action::SpectateFollow, "V".to_string()),
            (Action::SpectateGhost, "B".to_string()),
            (Action::Restart, "R".to_string()),
        ] {
            words.set(action, &word, &word);
        }
        words.set(Action::Shove, &lang.t("Left click"), &format!("F / {left}"));
        let shift = key("Shift");
        words.set(Action::Brace, &shift, &format!("{shift} / {right}"));
        words
    }

    pub fn set(&mut self, action: Action, word: &str, both: &str) {
        self.words
            .insert(action, (word.to_string(), both.to_string()));
    }

    pub fn word(&self, action: Action) -> &str {
        self.words
            .get(&action)
            .map(|(word, _)| word.as_str())
            .unwrap_or(NOTHING)
    }

    /// "F / left click"; the one alone where it has one.
    pub fn both(&self, action: Action) -> &str {
        self.words
            .get(&action)
            .map(|(_, both)| both.as_str())
            .unwrap_or(NOTHING)
    }
}
