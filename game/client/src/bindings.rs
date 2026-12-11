//! The keys the player chose over the game's, at most one per action (`shell::keys::ACTIONS`),
//! heading the action's keys in place of the game's first of its kind, so the arrows still move.
//! Kept as `key_bindings.json` in the settings folder, by winit's key names.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use shell::keys::{KeyWords, ACTIONS};
use shell::language::{small, Language};
use shoal_app::{KeyCode, MouseButton};
use sim::input_frame::InputFrame;

/// The file the bindings are kept in, in the settings folder.
pub const FILE_NAME: &str = "key_bindings.json";

/// The longest bindings file read: one players pass round, so read with care.
pub const MAX_BYTES: u64 = 4096;

/// A key or a mouse button an action answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyInput {
    /// A key, by its place on the keyboard.
    Key(KeyCode),
    /// A mouse button.
    Mouse(MouseButton),
}

impl KeyInput {
    fn is_mouse(self) -> bool {
        matches!(self, KeyInput::Mouse(_))
    }

    /// Whether it may be bound: a key of [`BINDABLE`], or a mouse button.
    pub fn bindable(self) -> bool {
        match self {
            KeyInput::Key(code) => BINDABLE.contains(&code),
            KeyInput::Mouse(MouseButton::Other(_)) => false,
            KeyInput::Mouse(_) => true,
        }
    }
}

/// The keys that may be bound. Not Escape (it stops the listening, and is Back), Tab (the free
/// camera), F12 (quits), nor the system's keys.
pub const BINDABLE: &[KeyCode] = &[
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Space,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::Enter,
    KeyCode::Backspace,
    KeyCode::CapsLock,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::Insert,
    KeyCode::Delete,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Comma,
    KeyCode::Period,
    KeyCode::Slash,
    KeyCode::Backslash,
    KeyCode::Semicolon,
    KeyCode::Quote,
    KeyCode::Backquote,
    KeyCode::BracketLeft,
    KeyCode::BracketRight,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadEnter,
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
];

/// The actions that act in replays too, where a replay's own keys are heard before them.
pub const IN_REPLAYS: [&str; 5] = [
    "spectate_previous",
    "spectate_next",
    "spectate_free",
    "spectate_follow",
    "spectate_ghost",
];

/// The keys a watched replay hears before the switches of view: Space stands it still,
/// Escape leaves it (the Godot game's replay keys and Esc).
pub const REPLAY_KEYS: [KeyCode; 2] = [KeyCode::Space, KeyCode::Escape];

const MICE: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
];

/// The game's keys and mouse buttons for an action, in the Godot game's project's order;
/// none for one that is no action of play.
pub fn defaults_of(action: &str) -> Vec<KeyInput> {
    use KeyInput::{Key, Mouse};
    match action {
        "move_up" => vec![Key(KeyCode::KeyW), Key(KeyCode::ArrowUp)],
        "move_down" => vec![Key(KeyCode::KeyS), Key(KeyCode::ArrowDown)],
        "move_left" => vec![Key(KeyCode::KeyA), Key(KeyCode::ArrowLeft)],
        "move_right" => vec![Key(KeyCode::KeyD), Key(KeyCode::ArrowRight)],
        "jump" => vec![Key(KeyCode::Space)],
        "shove" => vec![Mouse(MouseButton::Left), Key(KeyCode::KeyF)],
        "brace" => vec![Key(KeyCode::ShiftLeft), Mouse(MouseButton::Right)],
        "grab" => vec![Key(KeyCode::KeyG)],
        "pause" => vec![Key(KeyCode::Escape)],
        "spectate_previous" => vec![Key(KeyCode::KeyQ)],
        "spectate_next" => vec![Key(KeyCode::KeyE)],
        "spectate_free" => vec![Key(KeyCode::KeyC)],
        "spectate_follow" => vec![Key(KeyCode::KeyV)],
        "spectate_ghost" => vec![Key(KeyCode::KeyB)],
        _ => Vec::new(),
    }
}

/// What the local seat's keys ask for this frame: the move as a screen-relative stick (x
/// right, y down) and the `InputFrame` buttons held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    /// The stick, each axis -1, 0 or 1.
    pub stick: (f64, f64),
    /// `InputFrame` button bits.
    pub buttons: i32,
}

/// The player's keys over the game's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyBindings {
    /// The action the player rebound, each to its key or mouse button.
    chosen: BTreeMap<String, KeyInput>,
}

impl KeyBindings {
    /// The game's keys: nothing chosen.
    pub fn new() -> KeyBindings {
        KeyBindings::default()
    }

    /// Where the bindings are kept in a settings folder.
    pub fn path_in(folder: &Path) -> PathBuf {
        folder.join(FILE_NAME)
    }

    /// Nothing chosen: the game's keys throughout.
    pub fn is_default(&self) -> bool {
        self.chosen.is_empty()
    }

    /// The keys and mouse buttons an action answers to: the player's one first, in place of
    /// the game's first of its kind (else its first), then the game's others that no other
    /// action was given.
    pub fn keys_of(&self, action: &str) -> Vec<KeyInput> {
        let mut keys = Vec::new();
        let mut others = defaults_of(action);
        if let Some(&mine) = self.chosen.get(action) {
            keys.push(mine);
            if !others.is_empty() {
                let first = others
                    .iter()
                    .position(|k| k.is_mouse() == mine.is_mouse())
                    .unwrap_or(0);
                others.remove(first);
            }
        }
        for key in others {
            if !self.given_elsewhere(action, key) && !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }

    /// The key or mouse button shown for an action, the hints': the first it answers to.
    pub fn shown(&self, action: &str) -> Option<KeyInput> {
        self.keys_of(action).first().copied()
    }

    /// Binds a key or mouse button to an action. An action shown with it takes the action's
    /// old key in exchange; one that only had it as an alternate lets it go. False when it
    /// cannot be bound, the action is not the settings screen's, or it clashes in replays.
    pub fn bind(&mut self, action: &str, input: KeyInput) -> bool {
        if !input.bindable() || !ACTIONS.contains(&action) || self.clashes_in_replays(action, input)
        {
            return false;
        }
        self.put(action, input);
        true
    }

    /// Whether binding `input` to `action`, its exchange included, would leave a switch of
    /// view ([`IN_REPLAYS`]) on a key a replay hears first ([`REPLAY_KEYS`]), never to act.
    pub fn clashes_in_replays(&self, action: &str, input: KeyInput) -> bool {
        if !ACTIONS.contains(&action) {
            return false;
        }
        let mut trial = self.clone();
        trial.put(action, input);
        trial.a_switch_on_a_replays_key()
    }

    fn a_switch_on_a_replays_key(&self) -> bool {
        IN_REPLAYS.iter().any(|switch| {
            self.keys_of(switch)
                .iter()
                .any(|k| matches!(k, KeyInput::Key(code) if REPLAY_KEYS.contains(code)))
        })
    }

    /// `input` on `action`, the action shown with it given `action`'s old key.
    fn put(&mut self, action: &str, input: KeyInput) {
        let old = self.shown(action);
        if let Some(other) = ACTIONS
            .iter()
            .find(|other| **other != action && self.shown(other) == Some(input))
        {
            match old {
                Some(old) => {
                    self.chosen.insert(other.to_string(), old);
                }
                None => {
                    self.chosen.remove(*other);
                }
            }
        }
        self.chosen.insert(action.to_string(), input);
    }

    /// Back to the game's keys for every action.
    pub fn reset(&mut self) {
        self.chosen.clear();
    }

    fn given_elsewhere(&self, action: &str, key: KeyInput) -> bool {
        self.chosen
            .iter()
            .any(|(other, chosen)| other != action && *chosen == key)
    }

    /// Whether an action is held, `down` saying which keys and buttons are.
    pub fn held(&self, action: &str, down: &dyn Fn(KeyInput) -> bool) -> bool {
        self.keys_of(action).into_iter().any(down)
    }

    /// What the local seat's keys ask for, `down` saying which keys and buttons are held.
    pub fn wish(&self, down: &dyn Fn(KeyInput) -> bool) -> Asked {
        let held = |action| self.held(action, down);
        let axis = |plus: bool, minus: bool| f64::from(u8::from(plus)) - f64::from(u8::from(minus));
        let mut buttons = 0;
        for (action, bit) in [
            ("shove", InputFrame::SHOVE),
            ("brace", InputFrame::BRACE),
            ("jump", InputFrame::JUMP),
            ("grab", InputFrame::GRAB),
        ] {
            if held(action) {
                buttons |= bit;
            }
        }
        Asked {
            stick: (
                axis(held("move_right"), held("move_left")),
                axis(held("move_down"), held("move_up")),
            ),
            buttons,
        }
    }

    /// The hints' words for the keys as bound, in a language: the game's own words
    /// (`KeyWords::keyboard`) for every action left as it was.
    pub fn words(&self, lang: &Language) -> KeyWords {
        let mut words = KeyWords::keyboard(lang);
        for action in ACTIONS {
            if !self.keys_of(action).iter().eq(defaults_of(action).iter()) {
                let keys = self.keys_of(action);
                let word = keys
                    .first()
                    .map_or(shell::keys::NOTHING.to_string(), |k| word_of(*k, lang));
                // The two ways in, the key's first: "F / left click".
                let key = keys.iter().find(|k| !k.is_mouse());
                let mouse = keys.iter().find(|k| k.is_mouse());
                let both = match (key, mouse) {
                    (Some(key), Some(mouse)) => format!(
                        "{} / {}",
                        word_of(*key, lang),
                        small(&word_of(*mouse, lang))
                    ),
                    _ => word.clone(),
                };
                words.set(action, &word, &both);
            }
        }
        words
    }

    /// The bindings as the file holds them, in the settings screen's order.
    pub fn to_json(&self) -> String {
        let mut map = Map::new();
        for action in ACTIONS {
            if let Some(input) = self.chosen.get(action) {
                let (kind, name) = match input {
                    KeyInput::Key(code) => ("key", format!("{code:?}")),
                    KeyInput::Mouse(button) => ("mouse", format!("{button:?}")),
                };
                let mut entry = Map::new();
                entry.insert(kind.to_string(), Value::String(name));
                map.insert(action.to_string(), Value::Object(entry));
            }
        }
        serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_else(|_| "{}".into())
    }

    /// The bindings a file's text holds: anything that is not a bindable key or mouse button
    /// for an action of the settings screen, or that another entry already holds, left out.
    pub fn parse(text: &str) -> KeyBindings {
        let mut bindings = KeyBindings::new();
        let Ok(Value::Object(saved)) = serde_json::from_str::<Value>(text) else {
            return bindings;
        };
        for action in ACTIONS {
            let Some(input) = saved.get(action).and_then(input_of) else {
                continue;
            };
            if input.bindable() && !bindings.chosen.values().any(|held| *held == input) {
                let mut trial = bindings.clone();
                trial.chosen.insert(action.to_string(), input);
                if !trial.a_switch_on_a_replays_key() {
                    bindings = trial;
                }
            }
        }
        bindings
    }

    /// The bindings saved at a path; the game's for none, or a file over [`MAX_BYTES`].
    pub fn read(path: &Path) -> KeyBindings {
        let small_enough = std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_BYTES);
        match std::fs::read_to_string(path) {
            Ok(text) if small_enough => KeyBindings::parse(&text),
            _ => KeyBindings::new(),
        }
    }

    /// Writes the bindings to a file, making its folder; whole or not at all.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        shell::files::write_whole(path, self.to_json().as_bytes())
    }
}

/// The binding an entry of the file holds — `{"key": NAME}` or `{"mouse": NAME}` — or none.
fn input_of(entry: &Value) -> Option<KeyInput> {
    let entry = entry.as_object()?;
    if entry.len() != 1 {
        return None;
    }
    let (kind, name) = entry.iter().next()?;
    let name = name.as_str()?;
    match kind.as_str() {
        "key" => BINDABLE
            .iter()
            .find(|code| format!("{code:?}") == name)
            .map(|code| KeyInput::Key(*code)),
        "mouse" => MICE
            .iter()
            .find(|button| format!("{button:?}") == name)
            .map(|button| KeyInput::Mouse(*button)),
        _ => None,
    }
}

/// A key or mouse button as the hints and the settings screen say it, in a language: the
/// key's name as the Godot game gives it ("Space", "Shift", "Up"), else what it is marked.
pub fn word_of(input: KeyInput, lang: &Language) -> String {
    let code = match input {
        KeyInput::Mouse(button) => {
            return match button {
                MouseButton::Left => lang.t("Left click"),
                MouseButton::Right => lang.t("Right click"),
                MouseButton::Middle => lang.t("Middle click"),
                MouseButton::Back => lang.t("Mouse 4"),
                MouseButton::Forward => lang.t("Mouse 5"),
                MouseButton::Other(n) => format!("Mouse {n}"),
            }
        }
        KeyInput::Key(code) => code,
    };
    let named = match code {
        KeyCode::Escape => Some("Esc"),
        KeyCode::Space => Some("Space"),
        KeyCode::ShiftLeft | KeyCode::ShiftRight => Some("Shift"),
        KeyCode::ControlLeft | KeyCode::ControlRight => Some("Ctrl"),
        KeyCode::AltLeft | KeyCode::AltRight => Some("Alt"),
        KeyCode::Enter => Some("Enter"),
        KeyCode::NumpadEnter => Some("Kp Enter"),
        KeyCode::Backspace => Some("Backspace"),
        KeyCode::Delete => Some("Delete"),
        KeyCode::Home => Some("Home"),
        KeyCode::End => Some("End"),
        KeyCode::PageUp => Some("PageUp"),
        KeyCode::PageDown => Some("PageDown"),
        KeyCode::Insert => Some("Insert"),
        KeyCode::CapsLock => Some("CapsLock"),
        KeyCode::Tab => Some("Tab"),
        KeyCode::ArrowUp => Some("Up"),
        KeyCode::ArrowDown => Some("Down"),
        KeyCode::ArrowLeft => Some("Left"),
        KeyCode::ArrowRight => Some("Right"),
        _ => None,
    };
    if let Some(name) = named {
        return lang.key(name);
    }
    let marked = match code {
        KeyCode::Comma => ",",
        KeyCode::Period => ".",
        KeyCode::Slash => "/",
        KeyCode::Backslash => "\\",
        KeyCode::Semicolon => ";",
        KeyCode::Quote => "'",
        KeyCode::Backquote => "`",
        KeyCode::BracketLeft => "[",
        KeyCode::BracketRight => "]",
        KeyCode::Minus => "-",
        KeyCode::Equal => "=",
        _ => "",
    };
    if !marked.is_empty() {
        return marked.to_string();
    }
    let name = format!("{code:?}");
    if let Some(letter) = name.strip_prefix("Key") {
        letter.to_string()
    } else if let Some(digit) = name.strip_prefix("Digit") {
        digit.to_string()
    } else if let Some(pad) = name.strip_prefix("Numpad") {
        format!("Kp {pad}")
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyInput::{Key, Mouse};

    fn english() -> Language {
        Language::english()
    }

    #[test]
    fn the_games_keys_until_one_is_chosen() {
        let keys = KeyBindings::new();
        assert!(keys.is_default());
        assert_eq!(keys.shown("jump"), Some(Key(KeyCode::Space)));
        assert_eq!(
            keys.keys_of("shove"),
            vec![Mouse(MouseButton::Left), Key(KeyCode::KeyF)]
        );
        assert!(keys.keys_of("nothing").is_empty());
        assert_eq!(keys.words(&english()), KeyWords::keyboard(&english()));
    }

    #[test]
    fn a_key_chosen_heads_the_action_in_place_of_the_first_of_its_kind() {
        let mut keys = KeyBindings::new();
        assert!(keys.bind("move_up", Key(KeyCode::KeyI)));
        assert_eq!(
            keys.keys_of("move_up"),
            vec![Key(KeyCode::KeyI), Key(KeyCode::ArrowUp)],
            "the arrow still moves"
        );
        assert!(keys.bind("shove", Key(KeyCode::KeyH)));
        assert_eq!(
            keys.keys_of("shove"),
            vec![Key(KeyCode::KeyH), Mouse(MouseButton::Left)],
            "a click still shoves"
        );
        assert!(keys.bind("shove", Mouse(MouseButton::Middle)));
        assert_eq!(
            keys.keys_of("shove"),
            vec![Mouse(MouseButton::Middle), Key(KeyCode::KeyF)]
        );
    }

    #[test]
    fn an_action_shown_with_the_key_takes_the_old_one_in_exchange() {
        let mut keys = KeyBindings::new();
        assert!(keys.bind("jump", Key(KeyCode::KeyG)));
        assert_eq!(keys.shown("jump"), Some(Key(KeyCode::KeyG)));
        assert_eq!(keys.shown("grab"), Some(Key(KeyCode::Space)), "swapped");
        // An action that only had it as an alternate lets it go.
        assert!(keys.bind("grab", Key(KeyCode::ArrowUp)));
        assert_eq!(keys.keys_of("move_up"), vec![Key(KeyCode::KeyW)]);
        assert_eq!(keys.shown("grab"), Some(Key(KeyCode::ArrowUp)));
    }

    #[test]
    fn a_switch_of_view_never_takes_a_replays_key() {
        // A replay hears Space and Esc first: a switch of view on either could never be used.
        let mut keys = KeyBindings::new();
        assert!(
            !keys.bind("spectate_next", Key(KeyCode::Space)),
            "the replay's pause"
        );
        assert!(!keys.bind("spectate_free", Key(KeyCode::Space)));
        assert!(!keys.bind("spectate_ghost", Key(KeyCode::Space)));
        assert!(!keys.bind("spectate_previous", Key(KeyCode::Escape)));
        assert!(keys.is_default(), "nothing moved");
        assert!(keys.clashes_in_replays("spectate_previous", Key(KeyCode::Space)));
        assert!(!keys.clashes_in_replays("spectate_previous", Key(KeyCode::KeyZ)));
    }

    #[test]
    fn no_swap_leaves_a_switch_of_view_on_a_replays_key() {
        // The pause on E would hand the next view Esc, and the jump on Q the previous Space.
        let mut keys = KeyBindings::new();
        assert!(!keys.bind("pause", Key(KeyCode::KeyE)));
        assert!(keys.clashes_in_replays("pause", Key(KeyCode::KeyE)));
        assert!(!keys.bind("pause", Key(KeyCode::KeyQ)));
        assert!(!keys.bind("jump", Key(KeyCode::KeyQ)));
        assert!(keys.is_default(), "nothing moved");
        assert_eq!(keys.shown("spectate_next"), Some(Key(KeyCode::KeyE)));
        assert!(
            keys.bind("brace", Key(KeyCode::Space)),
            "a key of play may be a replay's"
        );
        assert!(
            !keys.bind("brace", Key(KeyCode::KeyC)),
            "but not hand it to the free camera"
        );
        assert_eq!(keys.shown("spectate_free"), Some(Key(KeyCode::KeyC)));
        assert!(
            keys.bind("pause", Key(KeyCode::KeyP)),
            "a key no switch shows is free"
        );
    }

    #[test]
    fn what_cannot_be_bound_is_refused() {
        let mut keys = KeyBindings::new();
        assert!(!keys.bind("jump", Key(KeyCode::Escape)));
        assert!(!keys.bind("jump", Key(KeyCode::Tab)));
        assert!(!keys.bind("jump", Key(KeyCode::F12)));
        assert!(!keys.bind("jump", Mouse(MouseButton::Other(9))));
        assert!(!keys.bind("restart", Key(KeyCode::KeyJ)));
        assert!(keys.is_default());
    }

    #[test]
    fn the_wish_reads_the_keys_as_bound() {
        let mut keys = KeyBindings::new();
        let held = |down: &[KeyInput]| {
            let down = down.to_vec();
            move |k: KeyInput| down.contains(&k)
        };
        let asked = keys.wish(&held(&[Key(KeyCode::KeyW), Key(KeyCode::KeyD)]));
        assert_eq!(asked.stick, (1.0, -1.0));
        assert_eq!(asked.buttons, 0);
        let asked = keys.wish(&held(&[
            Mouse(MouseButton::Left),
            Key(KeyCode::ShiftLeft),
            Key(KeyCode::Space),
            Key(KeyCode::KeyG),
        ]));
        assert_eq!(
            asked.buttons,
            InputFrame::SHOVE | InputFrame::BRACE | InputFrame::JUMP | InputFrame::GRAB
        );
        keys.bind("move_up", Key(KeyCode::KeyI));
        keys.bind("jump", Key(KeyCode::KeyJ));
        let asked = keys.wish(&held(&[Key(KeyCode::KeyW), Key(KeyCode::Space)]));
        assert_eq!(asked, Asked::default(), "the old keys no longer answer");
        let asked = keys.wish(&held(&[Key(KeyCode::KeyI), Key(KeyCode::KeyJ)]));
        assert_eq!(asked.stick, (0.0, -1.0));
        assert_eq!(asked.buttons, InputFrame::JUMP);
        keys.reset();
        assert!(keys.is_default());
    }

    #[test]
    fn the_hints_name_the_keys_as_bound() {
        let mut keys = KeyBindings::new();
        keys.bind("jump", Key(KeyCode::KeyJ));
        keys.bind("brace", Key(KeyCode::ControlLeft));
        keys.bind("shove", Mouse(MouseButton::Middle));
        let words = keys.words(&english());
        assert_eq!(words.word("jump"), "J");
        assert_eq!(words.word("brace"), "Ctrl");
        assert_eq!(words.both("brace"), "Ctrl / right click");
        assert_eq!(words.word("shove"), "Middle click");
        assert_eq!(words.both("shove"), "F / middle click");
        assert_eq!(words.word("grab"), "G", "left as it was");
        assert_eq!(word_of(Key(KeyCode::Digit4), &english()), "4");
        assert_eq!(word_of(Key(KeyCode::Numpad7), &english()), "Kp 7");
        assert_eq!(word_of(Key(KeyCode::ArrowLeft), &english()), "Left");
        assert_eq!(word_of(Key(KeyCode::Semicolon), &english()), ";");
    }

    #[test]
    fn they_are_saved_and_read_back_and_a_bad_file_is_the_games_keys() {
        let mut keys = KeyBindings::new();
        keys.bind("jump", Key(KeyCode::KeyJ));
        keys.bind("shove", Mouse(MouseButton::Middle));
        let text = keys.to_json();
        assert!(text.contains("\"key\": \"KeyJ\""), "{text}");
        assert_eq!(KeyBindings::parse(&text), keys);

        let folder = std::env::temp_dir().join(format!("lod-keys-{}", std::process::id()));
        let path = KeyBindings::path_in(&folder);
        keys.save(&path).expect("saved");
        assert_eq!(KeyBindings::read(&path), keys);
        std::fs::write(&path, "x".repeat(MAX_BYTES as usize + 1)).unwrap();
        assert!(KeyBindings::read(&path).is_default(), "too long");
        let _ = std::fs::remove_dir_all(&folder);
        assert!(KeyBindings::read(&path).is_default(), "none");

        for bad in [
            "[1, 2]",
            "not json",
            r#"{"jump": {"key": "Escape"}}"#,
            r#"{"jump": {"key": "KeyJ", "mouse": "Left"}}"#,
            r#"{"jump": {"pad": "A"}}"#,
            r#"{"fly": {"key": "KeyJ"}}"#,
            r#"{"jump": "KeyJ"}"#,
            r#"{"spectate_next": {"key": "Space"}}"#,
        ] {
            assert!(KeyBindings::parse(bad).is_default(), "{bad}");
        }
        let twice = KeyBindings::parse(r#"{"jump": {"key": "KeyJ"}, "grab": {"key": "KeyJ"}}"#);
        assert_eq!(twice.shown("jump"), Some(Key(KeyCode::KeyJ)));
        assert_eq!(
            twice.shown("grab"),
            Some(Key(KeyCode::KeyG)),
            "held already"
        );
    }
}
