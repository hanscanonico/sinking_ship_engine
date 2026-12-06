//! What the HUD and the menus say to press (the Unity game's InputPrompts.Word and .Both,
//! as the HUD reads them). The bindings themselves (KeyBindings, the pads) are the client's:
//! it hands the words in as a [`KeyWords`], and [`KeyWords::keyboard`] is the game's
//! default keyboard and mouse.

use indexmap::IndexMap;

use crate::language::{small, Language};

/// The actions the game binds, in the Godot game's project's order.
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

/// Each action's words as the device last used names them: its first control ("G"), and
/// its two ways in ("F / left click", "X / RT").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyWords {
    /// The words are a pad's: the hints name the left stick for moving.
    pub pad: bool,
    words: IndexMap<String, (String, String)>,
}

/// What an action with nothing bound says.
pub const NOTHING: &str = "—";

impl KeyWords {
    /// No action bound: every word a dash.
    pub fn new(pad: bool) -> KeyWords {
        KeyWords {
            pad,
            words: IndexMap::new(),
        }
    }

    /// The game's keys and mouse buttons (KeyBindings.Defaults), named in a language.
    pub fn keyboard(lang: &Language) -> KeyWords {
        let key = |name: &str| lang.key(name);
        let left = small(&lang.t("Left click"));
        let right = small(&lang.t("Right click"));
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

    /// Binds an action's words: its first control, and its two ways in.
    pub fn set(&mut self, action: &str, word: &str, both: &str) {
        self.words
            .insert(action.to_string(), (word.to_string(), both.to_string()));
    }

    /// What to press for an action; a dash for nothing.
    pub fn word(&self, action: &str) -> &str {
        self.words
            .get(action)
            .map(|(word, _)| word.as_str())
            .unwrap_or(NOTHING)
    }

    /// An action's two ways in, as the hints name them: "F / left click"; the one alone where it has one.
    pub fn both(&self, action: &str) -> &str {
        self.words
            .get(action)
            .map(|(_, both)| both.as_str())
            .unwrap_or(NOTHING)
    }
}
