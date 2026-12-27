//! The player's keys over the game's, one per action, by winit's key names.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use shell::keys::{KeyWords, ACTIONS};
use shell::language::Language;
use shoal_app::{KeyCode, MouseButton};
use sim::input_frame::InputFrame;

use crate::pad::PadBindings;

pub const FILE_NAME: &str = "key_bindings.json";

const PAD_ENTRY: &str = "pad";

/// A file players pass round, so read with care.
pub const MAX_BYTES: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyInput {
    /// By its place on the keyboard.
    Key(KeyCode),
    Mouse(MouseButton),
}

impl KeyInput {
    fn is_mouse(self) -> bool {
        matches!(self, KeyInput::Mouse(_))
    }

    pub fn bindable(self) -> bool {
        match self {
            KeyInput::Key(code) => BINDABLE.contains(&code),
            KeyInput::Mouse(MouseButton::Other(_)) => false,
            KeyInput::Mouse(_) => true,
        }
    }
}

/// Not Escape (stops the listening, is Back), Tab (free camera), F12 (quits), system keys.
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

/// Act in replays too, where a replay's own keys are heard first.
pub const IN_REPLAYS: [&str; 5] = [
    "spectate_previous",
    "spectate_next",
    "spectate_free",
    "spectate_follow",
    "spectate_ghost",
];

/// Space stands it still, Escape leaves it (the Godot game's), Left and Right seek (ADR 0199).
pub const REPLAY_KEYS: [KeyCode; 4] = [
    KeyCode::Space,
    KeyCode::Escape,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
];

const MICE: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
];

/// In the Godot game's project's order.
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

/// What a seat's hands do, and their `InputFrame` bits.
pub const HANDS: [(&str, i32); 4] = [
    ("shove", InputFrame::SHOVE),
    ("brace", InputFrame::BRACE),
    ("jump", InputFrame::JUMP),
    ("grab", InputFrame::GRAB),
];

/// Brace and grab held by one press and let go by the next (ADR 0210).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Latch {
    was: i32,
    on: i32,
}

impl Latch {
    const KEPT: i32 = InputFrame::BRACE | InputFrame::GRAB;

    /// `held` as the keys and the pad give them this frame; what the seat is given.
    pub fn through(&mut self, held: i32) -> i32 {
        self.on ^= held & !self.was & Self::KEPT;
        self.was = held;
        (held & !Self::KEPT) | self.on
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    /// Screen-relative, x right, y down.
    pub stick: (f64, f64),
    /// `InputFrame` bits.
    pub buttons: i32,
}

/// The player's in place of the first `like` it, then the game's that no other action was given.
pub(crate) fn answering<T: Copy + PartialEq>(
    chosen: &BTreeMap<String, T>,
    action: &str,
    mut others: Vec<T>,
    like: impl Fn(T, T) -> bool,
) -> Vec<T> {
    let mut all = Vec::new();
    if let Some(&mine) = chosen.get(action) {
        all.push(mine);
        if !others.is_empty() {
            others.remove(others.iter().position(|&k| like(mine, k)).unwrap_or(0));
        }
    }
    for one in others {
        let elsewhere = chosen
            .iter()
            .any(|(other, given)| other != action && *given == one);
        if !elsewhere && !all.contains(&one) {
            all.push(one);
        }
    }
    all
}

/// The action that was shown with `input` gets the `old` one of the action now given it.
pub(crate) fn exchange<T>(
    chosen: &mut BTreeMap<String, T>,
    (action, input): (&str, T),
    other: Option<&str>,
    old: Option<T>,
) {
    if let Some(other) = other {
        match old {
            Some(old) => chosen.insert(other.to_string(), old),
            None => chosen.remove(other),
        };
    }
    chosen.insert(action.to_string(), input);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyBindings {
    chosen: BTreeMap<String, KeyInput>,
    /// A pad's buttons, kept in the same file under "pad" (ADR 0207).
    pub pad: PadBindings,
}

impl KeyBindings {
    pub fn new() -> KeyBindings {
        KeyBindings::default()
    }

    pub fn path_in(folder: &Path) -> PathBuf {
        folder.join(FILE_NAME)
    }

    pub fn is_default(&self) -> bool {
        self.chosen.is_empty() && self.pad.is_default()
    }

    /// The player's in place of the game's first of its kind, so the arrows still move.
    pub fn keys_of(&self, action: &str) -> Vec<KeyInput> {
        answering(&self.chosen, action, defaults_of(action), |mine, key| {
            key.is_mouse() == mine.is_mouse()
        })
    }

    /// The hints': the first it answers to.
    pub fn shown(&self, action: &str) -> Option<KeyInput> {
        self.keys_of(action).first().copied()
    }

    /// The action shown with it takes the old key in exchange; one with it as an alternate drops it.
    pub fn bind(&mut self, action: &str, input: KeyInput) -> bool {
        if !input.bindable() || !ACTIONS.contains(&action) || self.clashes_in_replays(action, input)
        {
            return false;
        }
        self.put(action, input);
        true
    }

    /// Whether it, its exchange included, leaves a switch of view on a key a replay hears first.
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

    /// The action shown with `input` gets `action`'s old key.
    fn put(&mut self, action: &str, input: KeyInput) {
        let old = self.shown(action);
        let other = ACTIONS
            .iter()
            .find(|other| **other != action && self.shown(other) == Some(input));
        exchange(&mut self.chosen, (action, input), other.copied(), old);
    }

    pub fn reset(&mut self) {
        self.chosen.clear();
    }

    pub fn held(&self, action: &str, down: &dyn Fn(KeyInput) -> bool) -> bool {
        self.keys_of(action).into_iter().any(down)
    }

    pub fn wish(&self, down: &dyn Fn(KeyInput) -> bool) -> Asked {
        let held = |action| self.held(action, down);
        let axis = |plus: bool, minus: bool| f64::from(u8::from(plus)) - f64::from(u8::from(minus));
        let mut buttons = 0;
        for (action, bit) in HANDS {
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

    /// The game's own words (`KeyWords::keyboard`) for every action left as it was.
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
                        lang.small_noun(&word_of(*mouse, lang))
                    ),
                    _ => word.clone(),
                };
                words.set(action, &word, &both);
            }
        }
        words
    }

    /// In the settings screen's order.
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
        if !self.pad.is_default() {
            map.insert(PAD_ENTRY.to_string(), self.pad.to_value());
        }
        serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_else(|_| "{}".into())
    }

    /// Leaves out the unbindable, actions not on the settings screen, and inputs already held.
    pub fn parse(text: &str) -> KeyBindings {
        let mut bindings = KeyBindings::new();
        let Ok(Value::Object(saved)) = serde_json::from_str::<Value>(text) else {
            return bindings;
        };
        bindings.pad = PadBindings::of_value(saved.get(PAD_ENTRY));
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

    /// The game's for none, or for a file over [`MAX_BYTES`].
    pub fn read(path: &Path) -> KeyBindings {
        let small_enough = std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_BYTES);
        match std::fs::read_to_string(path) {
            Ok(text) if small_enough => KeyBindings::parse(&text),
            _ => KeyBindings::new(),
        }
    }

    /// Whole or not at all.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        shell::files::write_whole(path, self.to_json().as_bytes())
    }
}

/// `{"key": NAME}` or `{"mouse": NAME}`.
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

/// The key's name as the Godot game gives it ("Space", "Shift", "Up"), else what it is marked.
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
    fn a_press_holds_brace_and_grab_until_the_next_and_leaves_the_rest_as_held() {
        let (brace, grab) = (InputFrame::BRACE, InputFrame::GRAB);
        let (jump, shove) = (InputFrame::JUMP, InputFrame::SHOVE);
        let mut latch = Latch::default();
        assert_eq!(latch.through(0), 0);
        assert_eq!(latch.through(brace), brace, "pressed: held");
        assert_eq!(
            latch.through(brace),
            brace,
            "kept down: one press, not many"
        );
        assert_eq!(latch.through(0), brace, "let go: still held");
        assert_eq!(latch.through(jump), brace | jump);
        assert_eq!(latch.through(0), brace, "a jump lasts as long as its key");
        assert_eq!(latch.through(grab | shove), brace | grab | shove);
        assert_eq!(latch.through(shove), brace | grab | shove);
        assert_eq!(
            latch.through(brace | shove),
            grab | shove,
            "pressed again: let go"
        );
        assert_eq!(latch.through(0), grab);
        assert_eq!(latch.through(grab), 0);
        assert_eq!(Latch::default().through(brace | grab), brace | grab);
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
        assert!(!text.contains("pad"), "none chosen: {text}");
        assert_eq!(KeyBindings::parse(&text), keys);
        assert!(keys.pad.bind("jump", shoal_app::PadButton::East));
        let text = keys.to_json();
        assert!(text.contains("\"jump\": \"East\""), "{text}");
        assert_eq!(KeyBindings::parse(&text), keys);
        keys.reset();
        assert!(!keys.is_default(), "the keys' reset leaves the pad's");
        assert!(keys.pad.bind("jump", shoal_app::PadButton::South));
        keys.bind("jump", Key(KeyCode::KeyJ));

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
