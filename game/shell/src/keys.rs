//! What the HUD and the menus say to press; the bindings are the client's, handed in as words.

use indexmap::IndexMap;

use crate::language::Language;

/// In the Godot game's project's order.
pub const ACTIONS: [&str; 14] = [
    "move_up",
    "move_down",
    "move_left",
    "move_right",
    "jump",
    "shove",
    "brace",
    "grab",
    "pause",
    "spectate_previous",
    "spectate_next",
    "spectate_free",
    "spectate_follow",
    "spectate_ghost",
];

/// Those a pad's button can be chosen for: its stick moves, its Start pauses (ADR 0207).
pub const PAD_ACTIONS: [&str; 9] = [
    "jump",
    "shove",
    "brace",
    "grab",
    "spectate_previous",
    "spectate_next",
    "spectate_free",
    "spectate_follow",
    "spectate_ghost",
];

/// Each action's first control ("G") and its two ways in ("F / left click"), by the last device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyWords {
    /// The hints name the left stick for moving.
    pub pad: bool,
    words: IndexMap<String, (String, String)>,
}

pub const NOTHING: &str = "—";

impl KeyWords {
    pub fn new(pad: bool) -> KeyWords {
        KeyWords {
            pad,
            words: IndexMap::new(),
        }
    }

    /// KeyBindings.Defaults.
    pub fn keyboard(lang: &Language) -> KeyWords {
        let key = |name: &str| lang.key(name);
        let left = lang.small_noun(&lang.t("Left click"));
        let right = lang.small_noun(&lang.t("Right click"));
        let mut words = KeyWords::new(false);
        for (action, word) in [
            ("move_up", "W".to_string()),
            ("move_down", "S".to_string()),
            ("move_left", "A".to_string()),
            ("move_right", "D".to_string()),
            ("jump", key("Space")),
            ("grab", "G".to_string()),
            ("pause", key("Esc")),
            ("spectate_previous", "Q".to_string()),
            ("spectate_next", "E".to_string()),
            ("spectate_free", "C".to_string()),
            ("spectate_follow", "V".to_string()),
            ("spectate_ghost", "B".to_string()),
            ("restart", "R".to_string()),
        ] {
            words.set(action, &word, &word);
        }
        words.set("shove", &lang.t("Left click"), &format!("F / {left}"));
        let shift = key("Shift");
        words.set("brace", &shift, &format!("{shift} / {right}"));
        words
    }

    pub fn set(&mut self, action: &str, word: &str, both: &str) {
        self.words
            .insert(action.to_string(), (word.to_string(), both.to_string()));
    }

    pub fn word(&self, action: &str) -> &str {
        self.words
            .get(action)
            .map(|(word, _)| word.as_str())
            .unwrap_or(NOTHING)
    }

    /// "F / left click"; the one alone where it has one.
    pub fn both(&self, action: &str) -> &str {
        self.words
            .get(action)
            .map(|(_, both)| both.as_str())
            .unwrap_or(NOTHING)
    }
}
