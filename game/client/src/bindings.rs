//! The player's keys over the game's, one per action, by winit's key names.

use crate::rebinding::{answering, exchange, Asked, HANDS};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use shell::keys::{Action, KeyWords, ACTIONS, NOTHING};
use shell::language::Language;
use shoal_app::{KeyCode, MouseButton};
use sim::input_frame::InputFrame;

use crate::pad::PadBindings;

pub const FILE_NAME: &str = "key_bindings.json";

const PAD_ENTRY: &str = "pad";

const ON_THE_KEYPAD: &str = "Kp %s";

/// A file players pass round, so read with care.
const MAX_BYTES: u64 = 4096;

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

/// What the keyboard in use prints on its keys; none held, a US one's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks(BTreeMap<KeyCode, char>);

impl Marks {
    /// Latin alone, which the font draws; a digit's key keeps its digit (AZERTY types & on it).
    pub fn of_keyboard() -> Marks {
        let latin = |mark: &char| ('!'..='\u{24f}').contains(mark);
        let types =
            |code: &&KeyCode| format!("{code:?}").starts_with("Key") || sign(**code).is_some();
        let marked = |code: &KeyCode| Some((*code, shoal_app::key_mark(*code).filter(latin)?));
        Marks(BINDABLE.iter().filter(types).filter_map(marked).collect())
    }
}

/// Not Escape (stops the listening, is Back), Tab (free camera), F12 (quits), system keys.
const BINDABLE: &[KeyCode] = &[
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
const IN_REPLAYS: [Action; 5] = [
    Action::SpectatePrevious,
    Action::SpectateNext,
    Action::SpectateFree,
    Action::SpectateFollow,
    Action::SpectateGhost,
];

/// The free eye flies by them too.
pub const WALKS: [Action; 4] = [
    Action::MoveUp,
    Action::MoveLeft,
    Action::MoveDown,
    Action::MoveRight,
];

/// The free eye's own: down and up.
pub const RISING: [(KeyCode, f32); 2] = [(KeyCode::KeyQ, -1.0), (KeyCode::KeyE, 1.0)];

/// Space stands it still, Escape leaves it (the Godot game's), the arrows seek (ADR 0199, 0584).
pub const REPLAY_KEYS: [KeyCode; 6] = [
    KeyCode::Space,
    KeyCode::Escape,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
];

const MICE: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
];

/// In the Godot game's project's order.
pub fn defaults_of(action: Action) -> Vec<KeyInput> {
    use KeyInput::{Key, Mouse};
    match action {
        Action::MoveUp => vec![Key(KeyCode::KeyW), Key(KeyCode::ArrowUp)],
        Action::MoveDown => vec![Key(KeyCode::KeyS), Key(KeyCode::ArrowDown)],
        Action::MoveLeft => vec![Key(KeyCode::KeyA), Key(KeyCode::ArrowLeft)],
        Action::MoveRight => vec![Key(KeyCode::KeyD), Key(KeyCode::ArrowRight)],
        Action::Jump => vec![Key(KeyCode::Space)],
        Action::Shove => vec![Mouse(MouseButton::Left), Key(KeyCode::KeyF)],
        Action::Brace => vec![Key(KeyCode::ShiftLeft), Mouse(MouseButton::Right)],
        Action::Grab => vec![Key(KeyCode::KeyE)],
        Action::Pause => vec![Key(KeyCode::Escape)],
        Action::SpectatePrevious => vec![Key(KeyCode::KeyQ)],
        // G for when E is given to another key of play.
        Action::SpectateNext => vec![Key(KeyCode::KeyE), Key(KeyCode::KeyG)],
        Action::SpectateFree => vec![Key(KeyCode::KeyC)],
        Action::SpectateFollow => vec![Key(KeyCode::KeyV)],
        Action::SpectateGhost => vec![Key(KeyCode::KeyB)],
        Action::Restart | Action::Back | Action::ReplayPause => Vec::new(),
    }
}

/// One key may be both: a dry seat grabs, one that is out switches its view (ADR 0609).
pub fn share_a_key(one: Action, other: Action) -> bool {
    let apart = |grab, switch| grab == Action::Grab && IN_REPLAYS.contains(&switch);
    apart(one, other) || apart(other, one)
}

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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyBindings {
    chosen: BTreeMap<Action, KeyInput>,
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
    pub fn keys_of(&self, action: Action) -> Vec<KeyInput> {
        answering(
            &self.chosen,
            action,
            defaults_of(action),
            |mine, key| key.is_mouse() == mine.is_mouse(),
            |other| !share_a_key(action, other),
        )
    }

    pub fn uses(&self, key: KeyInput) -> bool {
        ACTIONS
            .into_iter()
            .any(|action| self.keys_of(action).contains(&key))
    }

    /// The hints': the first it answers to.
    pub fn shown(&self, action: Action) -> Option<KeyInput> {
        self.keys_of(action).first().copied()
    }

    /// The action shown with it takes the old key in exchange; one with it as an alternate drops it.
    pub fn bind(&mut self, action: Action, input: KeyInput) -> bool {
        if !input.bindable() || !ACTIONS.contains(&action) || self.clashes(action, input) {
            return false;
        }
        self.put(action, input);
        true
    }

    /// Whether it, or what it hands on in exchange, falls on a key heard as something else first.
    pub fn clashes(&self, action: Action, input: KeyInput) -> bool {
        if !ACTIONS.contains(&action) {
            return false;
        }
        let mut trial = self.clone();
        trial.put(action, input);
        trial.a_switch_on_a_replays_key()
            || trial.the_pauses_escape_given_away()
            || trial.a_shared_key_given_away()
    }

    /// The grab's old key handed to one that cannot share it, from under a switch of view, or back.
    fn a_shared_key_given_away(&self) -> bool {
        let taken = |(action, key): (&Action, &KeyInput)| self.taken_by_a_rival(*action, *key);
        self.bare().is_some() || self.chosen.iter().any(taken)
    }

    fn taken_by_a_rival(&self, action: Action, key: KeyInput) -> bool {
        self.chosen
            .iter()
            .any(|(other, given)| *other != action && *given == key && !share_a_key(action, *other))
    }

    /// An action with no key left.
    fn bare(&self) -> Option<Action> {
        let mut all = ACTIONS.into_iter();
        all.find(|action| self.keys_of(*action).is_empty())
    }

    /// Escape pauses whatever is bound, so on another action it would do both (ADR 0588).
    fn the_pauses_escape_given_away(&self) -> bool {
        let escape = KeyInput::Key(KeyCode::Escape);
        ACTIONS
            .into_iter()
            .any(|action| action != Action::Pause && self.keys_of(action).contains(&escape))
    }

    fn a_switch_on_a_replays_key(&self) -> bool {
        IN_REPLAYS.into_iter().any(|switch| {
            self.keys_of(switch)
                .iter()
                .any(|k| matches!(k, KeyInput::Key(code) if REPLAY_KEYS.contains(code)))
        })
    }

    /// The actions shown with `input` that cannot share it get `action`'s old key.
    fn put(&mut self, action: Action, input: KeyInput) {
        let old = self.shown(action);
        let mut others = ACTIONS.to_vec();
        others.retain(|other| {
            *other != action && !share_a_key(action, *other) && self.shown(*other) == Some(input)
        });
        exchange(&mut self.chosen, (action, input), others, old);
    }

    pub fn reset(&mut self) {
        self.chosen.clear();
    }

    pub fn held(&self, action: Action, down: &dyn Fn(KeyInput) -> bool) -> bool {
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
                axis(held(Action::MoveRight), held(Action::MoveLeft)),
                axis(held(Action::MoveDown), held(Action::MoveUp)),
            ),
            buttons,
        }
    }

    /// `KeyWords::keyboard` for the game's own keys on a US keyboard.
    pub fn words(&self, lang: &Language, marks: &Marks) -> KeyWords {
        let said = |input: &KeyInput| word_of(*input, lang, marks);
        let mut words = KeyWords::keyboard(lang);
        for action in ACTIONS {
            let keys = self.keys_of(action);
            let word = keys.first().map_or(NOTHING.to_string(), said);
            // The two ways in, the key's first: "F / left click".
            let key = keys.iter().find(|k| !k.is_mouse());
            let mouse = keys.iter().find(|k| k.is_mouse());
            let both = match (key, mouse) {
                (Some(key), Some(mouse)) => {
                    format!("{} / {}", said(key), lang.small_noun(&said(mouse)))
                }
                _ => word.clone(),
            };
            words.set(action, &word, &both);
        }
        let [q, e] = [KeyCode::KeyQ, KeyCode::KeyE].map(KeyInput::Key);
        words.switch_flies = self.shown(Action::SpectatePrevious) == Some(q)
            || self.shown(Action::SpectateNext) == Some(e);
        words.rising = RISING.map(|(code, _)| {
            if self.rises(code) {
                said(&KeyInput::Key(code))
            } else {
                NOTHING.to_string()
            }
        });
        words
    }

    /// Whether it takes the free eye down or up: Q and E, unless the player walks with them.
    pub fn rises(&self, code: KeyCode) -> bool {
        let walks = |way| self.keys_of(way).contains(&KeyInput::Key(code));
        RISING.iter().any(|(key, _)| *key == code) && !WALKS.into_iter().any(walks)
    }

    /// In the settings screen's order.
    pub fn to_json(&self) -> String {
        let mut map = Map::new();
        for action in ACTIONS {
            if let Some(input) = self.chosen.get(&action) {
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
    fn of_saved(saved: &Map<String, Value>) -> KeyBindings {
        let mut bindings = KeyBindings::new();
        bindings.pad = PadBindings::of_value(saved.get(PAD_ENTRY));
        for action in ACTIONS {
            let Some(input) = saved.get(action.name()).and_then(input_of) else {
                continue;
            };
            if input.bindable() && !bindings.taken_by_a_rival(action, input) {
                let mut trial = bindings.clone();
                trial.chosen.insert(action, input);
                if !trial.a_switch_on_a_replays_key() {
                    bindings = trial;
                }
            }
        }
        bindings.give_back_the_last_keys();
        bindings
    }

    /// An action left with no key, its own given to another and none in exchange, has it again.
    fn give_back_the_last_keys(&mut self) {
        while let Some(action) = self.bare() {
            let its_own = defaults_of(action);
            self.chosen.retain(|_, given| !its_own.contains(given));
        }
    }

    /// The game's for none, or for a file over [`MAX_BYTES`].
    pub fn read(path: &Path) -> KeyBindings {
        let small_enough = shoal_os::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_BYTES);
        let saved = small_enough.then(|| shell::files::read_saved(path));
        (saved.flatten()).map_or_else(KeyBindings::new, |saved| KeyBindings::of_saved(&saved))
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

/// As the Godot game names it, and as the catalogues know it.
fn named(code: KeyCode) -> Option<&'static str> {
    Some(match code {
        KeyCode::Escape => "Esc",
        KeyCode::Space => "Space",
        KeyCode::ShiftLeft | KeyCode::ShiftRight => "Shift",
        KeyCode::ControlLeft | KeyCode::ControlRight => "Ctrl",
        KeyCode::AltLeft | KeyCode::AltRight => "Alt",
        KeyCode::Enter => "Enter",
        KeyCode::NumpadEnter => "Kp Enter",
        KeyCode::Backspace => "Backspace",
        KeyCode::Delete => "Delete",
        KeyCode::Home => "Home",
        KeyCode::End => "End",
        KeyCode::PageUp => "PageUp",
        KeyCode::PageDown => "PageDown",
        KeyCode::Insert => "Insert",
        KeyCode::CapsLock => "CapsLock",
        KeyCode::Tab => "Tab",
        KeyCode::ArrowUp => "Up",
        KeyCode::ArrowDown => "Down",
        KeyCode::ArrowLeft => "Left",
        KeyCode::ArrowRight => "Right",
        _ => return None,
    })
}

/// A US keyboard's.
fn sign(code: KeyCode) -> Option<&'static str> {
    Some(match code {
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
        _ => return None,
    })
}

/// The key's name ("Space", "Shift", "Up"), else what it is marked.
pub fn word_of(input: KeyInput, lang: &Language, marks: &Marks) -> String {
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
    if let Some(name) = named(code) {
        return lang.key(name);
    }
    if let Some(mark) = marks.0.get(&code) {
        return mark.to_string();
    }
    if let Some(sign) = sign(code) {
        return sign.to_string();
    }
    let name = format!("{code:?}");
    if let Some(letter) = name.strip_prefix("Key") {
        letter.to_string()
    } else if let Some(digit) = name.strip_prefix("Digit") {
        digit.to_string()
    } else if let Some(pad) = name.strip_prefix("Numpad") {
        lang.format(&lang.key(ON_THE_KEYPAD), &[pad.into()])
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

    const US: Marks = Marks(BTreeMap::new());

    fn parse(text: &str) -> KeyBindings {
        match serde_json::from_str(text) {
            Ok(Value::Object(saved)) => KeyBindings::of_saved(&saved),
            _ => KeyBindings::new(),
        }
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
    fn the_names_players_files_hold_stay() {
        let held = "move_up move_down move_left move_right jump shove brace grab pause \
            spectate_previous spectate_next spectate_free spectate_follow spectate_ghost";
        assert_eq!(ACTIONS.map(Action::name).join(" "), held);
    }

    #[test]
    fn the_games_keys_until_one_is_chosen() {
        let keys = KeyBindings::new();
        assert!(keys.is_default());
        assert_eq!(keys.shown(Action::Jump), Some(Key(KeyCode::Space)));
        assert_eq!(
            keys.keys_of(Action::Shove),
            vec![Mouse(MouseButton::Left), Key(KeyCode::KeyF)]
        );
        assert!(keys.keys_of(Action::Restart).is_empty());
        assert!(keys.uses(Key(KeyCode::KeyF)) && !keys.uses(Key(KeyCode::KeyR)));
        assert_eq!(keys.words(&english(), &US), KeyWords::keyboard(&english()));
    }

    #[test]
    fn a_key_chosen_heads_the_action_in_place_of_the_first_of_its_kind() {
        let mut keys = KeyBindings::new();
        assert!(keys.bind(Action::MoveUp, Key(KeyCode::KeyI)));
        assert_eq!(
            keys.keys_of(Action::MoveUp),
            vec![Key(KeyCode::KeyI), Key(KeyCode::ArrowUp)],
            "the arrow still moves"
        );
        assert!(keys.bind(Action::Shove, Key(KeyCode::KeyH)));
        assert_eq!(
            keys.keys_of(Action::Shove),
            vec![Key(KeyCode::KeyH), Mouse(MouseButton::Left)],
            "a click still shoves"
        );
        assert!(keys.bind(Action::Shove, Mouse(MouseButton::Middle)));
        assert_eq!(
            keys.keys_of(Action::Shove),
            vec![Mouse(MouseButton::Middle), Key(KeyCode::KeyF)]
        );
    }

    #[test]
    fn an_action_shown_with_the_key_takes_the_old_one_in_exchange() {
        let mut keys = KeyBindings::new();
        assert!(keys.bind(Action::Jump, Key(KeyCode::ShiftLeft)));
        assert_eq!(keys.shown(Action::Jump), Some(Key(KeyCode::ShiftLeft)));
        assert_eq!(
            keys.shown(Action::Brace),
            Some(Key(KeyCode::Space)),
            "swapped"
        );
        // An action that only had it as an alternate lets it go.
        assert!(keys.bind(Action::Grab, Key(KeyCode::ArrowUp)));
        assert_eq!(keys.keys_of(Action::MoveUp), vec![Key(KeyCode::KeyW)]);
        assert_eq!(keys.shown(Action::Grab), Some(Key(KeyCode::ArrowUp)));
    }

    #[test]
    fn the_grab_and_a_switch_of_view_share_a_key() {
        let [e, g, h] = [KeyCode::KeyE, KeyCode::KeyG, KeyCode::KeyH].map(Key);
        let mut keys = KeyBindings::new();
        assert_eq!(keys.shown(Action::Grab), Some(e));
        assert_eq!(keys.shown(Action::SpectateNext), Some(e));
        assert!(!keys.keys_of(Action::Grab).contains(&g), "no longer G");

        // Either moves and leaves the other.
        assert!(keys.bind(Action::Grab, h));
        assert_eq!(keys.shown(Action::SpectateNext), Some(e));
        assert!(keys.bind(Action::SpectateNext, h));
        assert_eq!(keys.shown(Action::Grab), Some(h), "shared again");
        assert_eq!(parse(&keys.to_json()), keys);

        // One that cannot share it takes it from both.
        assert!(keys.bind(Action::Shove, h));
        let left = Some(Mouse(MouseButton::Left));
        assert_eq!(keys.shown(Action::Grab), left);
        assert_eq!(keys.shown(Action::SpectateNext), left);
        assert_eq!(parse(&keys.to_json()), keys);

        // The grab's E handed to the jump: the next view goes to G.
        keys.reset();
        assert!(keys.bind(Action::Grab, Key(KeyCode::Space)));
        assert_eq!(keys.shown(Action::Jump), Some(e));
        assert_eq!(keys.keys_of(Action::SpectateNext), vec![g]);
        // Nothing would be left to grab with.
        keys.reset();
        assert!(!keys.bind(Action::SpectateNext, Key(KeyCode::ShiftLeft)));
        assert!(keys.is_default(), "nothing moved");

        // As files were saved while the grab was on G.
        let swapped = parse(r#"{"grab": {"key": "KeyE"}, "spectate_next": {"key": "KeyG"}}"#);
        assert_eq!(swapped.shown(Action::Grab), Some(e));
        assert_eq!(swapped.shown(Action::SpectateNext), Some(g));
        let jumps = parse(r#"{"jump": {"key": "KeyG"}, "grab": {"key": "Space"}}"#);
        assert_eq!(jumps.shown(Action::Jump), Some(g));
        assert_eq!(jumps.shown(Action::Grab), Some(Key(KeyCode::Space)));
        assert_eq!(jumps.shown(Action::SpectateNext), Some(e));
    }

    #[test]
    fn a_switch_of_view_never_takes_a_replays_key() {
        // A replay hears Space and Esc first: a switch of view on either could never be used.
        let mut keys = KeyBindings::new();
        assert!(
            !keys.bind(Action::SpectateNext, Key(KeyCode::Space)),
            "the replay's pause"
        );
        assert!(!keys.bind(Action::SpectateFree, Key(KeyCode::Space)));
        assert!(!keys.bind(Action::SpectateGhost, Key(KeyCode::Space)));
        assert!(!keys.bind(Action::SpectatePrevious, Key(KeyCode::Escape)));
        assert!(!keys.bind(Action::SpectateFollow, Key(KeyCode::ArrowUp)));
        assert!(keys.is_default(), "nothing moved");
        assert!(keys.clashes(Action::SpectatePrevious, Key(KeyCode::Space)));
        assert!(!keys.clashes(Action::SpectatePrevious, Key(KeyCode::KeyZ)));
    }

    #[test]
    fn the_pause_hands_its_escape_to_no_action() {
        let mut keys = KeyBindings::new();
        assert!(!keys.bind(Action::Pause, Key(KeyCode::Space)));
        assert!(keys.clashes(Action::Pause, Key(KeyCode::Space)));
        assert!(keys.is_default(), "nothing moved");
        assert!(keys.bind(Action::Jump, Key(KeyCode::KeyJ)));
        assert!(
            keys.bind(Action::Pause, Key(KeyCode::Space)),
            "free once the jump has another"
        );
        assert_eq!(keys.shown(Action::Jump), Some(Key(KeyCode::KeyJ)));

        // As files were saved before: the jump had no key left.
        let mended = parse(
            r#"{"jump": {"key": "Escape"}, "pause": {"key": "Space"}, "grab": {"key": "KeyH"}}"#,
        );
        assert_eq!(mended.shown(Action::Jump), Some(Key(KeyCode::Space)));
        assert_eq!(mended.shown(Action::Pause), Some(Key(KeyCode::Escape)));
        assert_eq!(mended.shown(Action::Grab), Some(Key(KeyCode::KeyH)));
    }

    #[test]
    fn no_swap_leaves_a_switch_of_view_on_a_replays_key() {
        // The pause on E would hand the next view Esc, and the jump on Q the previous Space.
        let mut keys = KeyBindings::new();
        assert!(!keys.bind(Action::Pause, Key(KeyCode::KeyE)));
        assert!(keys.clashes(Action::Pause, Key(KeyCode::KeyE)));
        assert!(!keys.bind(Action::Pause, Key(KeyCode::KeyQ)));
        assert!(!keys.bind(Action::Jump, Key(KeyCode::KeyQ)));
        assert!(keys.is_default(), "nothing moved");
        assert_eq!(keys.shown(Action::SpectateNext), Some(Key(KeyCode::KeyE)));
        assert!(
            keys.bind(Action::Brace, Key(KeyCode::Space)),
            "a key of play may be a replay's"
        );
        assert!(
            !keys.bind(Action::Brace, Key(KeyCode::KeyC)),
            "but not hand it to the free camera"
        );
        assert_eq!(keys.shown(Action::SpectateFree), Some(Key(KeyCode::KeyC)));
        assert!(
            keys.bind(Action::Pause, Key(KeyCode::KeyP)),
            "a key no switch shows is free"
        );
    }

    #[test]
    fn what_cannot_be_bound_is_refused() {
        let mut keys = KeyBindings::new();
        assert!(!keys.bind(Action::Jump, Key(KeyCode::Escape)));
        assert!(!keys.bind(Action::Jump, Key(KeyCode::Tab)));
        assert!(!keys.bind(Action::Jump, Key(KeyCode::F12)));
        assert!(!keys.bind(Action::Jump, Mouse(MouseButton::Other(9))));
        assert!(!keys.bind(Action::Restart, Key(KeyCode::KeyJ)));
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
            Key(KeyCode::KeyE),
        ]));
        assert_eq!(
            asked.buttons,
            InputFrame::SHOVE | InputFrame::BRACE | InputFrame::JUMP | InputFrame::GRAB
        );
        keys.bind(Action::MoveUp, Key(KeyCode::KeyI));
        keys.bind(Action::Jump, Key(KeyCode::KeyJ));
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
        keys.bind(Action::Jump, Key(KeyCode::KeyJ));
        keys.bind(Action::Brace, Key(KeyCode::ControlLeft));
        keys.bind(Action::Shove, Mouse(MouseButton::Middle));
        let words = keys.words(&english(), &US);
        assert_eq!(words.word(Action::Jump), "J");
        assert_eq!(words.word(Action::Brace), "Ctrl");
        assert_eq!(words.both(Action::Brace), "Ctrl / right click");
        assert_eq!(words.word(Action::Shove), "Middle click");
        assert_eq!(words.both(Action::Shove), "F / middle click");
        assert_eq!(words.word(Action::Grab), "E", "left as it was");
        assert_eq!(word_of(Key(KeyCode::Digit4), &english(), &US), "4");
        assert_eq!(word_of(Key(KeyCode::Numpad7), &english(), &US), "Kp 7");
        assert_eq!(word_of(Key(KeyCode::ArrowLeft), &english(), &US), "Left");
        assert_eq!(word_of(Key(KeyCode::Semicolon), &english(), &US), ";");
    }

    #[test]
    fn the_hints_say_what_the_keyboard_prints_where_the_keys_lie() {
        let azerty = [
            (KeyCode::KeyW, 'Z'),
            (KeyCode::KeyA, 'Q'),
            (KeyCode::KeyQ, 'A'),
            (KeyCode::KeyM, ','),
            (KeyCode::Semicolon, 'M'),
        ];
        let azerty = Marks(BTreeMap::from(azerty));
        let mut keys = KeyBindings::new();
        let words = keys.words(&english(), &azerty);
        let walk = [Action::MoveUp, Action::MoveLeft, Action::MoveDown];
        assert_eq!(walk.map(|way| words.word(way)), ["Z", "Q", "S"]);
        assert_eq!(words.word(Action::SpectatePrevious), "A");
        assert_eq!(words.rising, ["A", "E"]);
        assert!(words.switch_flies, "the same keys, whatever they print");
        keys.bind(Action::Grab, Key(KeyCode::Semicolon));
        let words = keys.words(&english(), &azerty);
        assert_eq!(words.word(Action::Grab), "M");
        keys.bind(Action::SpectatePrevious, Key(KeyCode::Digit1));
        keys.bind(Action::SpectateNext, Key(KeyCode::Digit2));
        let words = keys.words(&english(), &azerty);
        assert_eq!(words.word(Action::SpectateNext), "2");
        assert!(!words.switch_flies);
    }

    #[test]
    fn every_key_and_button_that_can_be_bound_is_named_in_each_language() {
        let root = PathBuf::from(bots::data_root());
        for code in ["fr", "es", "de", "it"] {
            let catalog = shell::language::load_catalog(&root, code);
            let names = BINDABLE.iter().filter_map(|key| named(*key));
            for name in names.chain([ON_THE_KEYPAD]) {
                let said = catalog.find(name, shell::language::KEY_CONTEXT);
                assert!(said.is_some(), "{code} lacks the key {name}");
            }
            let lang = Language::load(code, &root);
            for button in MICE.map(Mouse) {
                let (said, english) = (
                    word_of(button, &lang, &US),
                    word_of(button, &english(), &US),
                );
                assert_ne!(said, english, "{code}: a mouse button");
            }
        }
        let german = Language::load("de", &root);
        assert_eq!(word_of(Key(KeyCode::ControlLeft), &german, &US), "Strg");
        assert_eq!(word_of(Key(KeyCode::Numpad7), &german, &US), "Num 7");
    }

    #[test]
    fn they_are_saved_and_read_back_and_a_bad_file_is_the_games_keys() {
        let mut keys = KeyBindings::new();
        keys.bind(Action::Jump, Key(KeyCode::KeyJ));
        keys.bind(Action::Shove, Mouse(MouseButton::Middle));
        let text = keys.to_json();
        assert!(text.contains("\"key\": \"KeyJ\""), "{text}");
        assert!(!text.contains("pad"), "none chosen: {text}");
        assert_eq!(parse(&text), keys);
        assert!(keys.pad.bind(Action::Jump, shoal_app::PadButton::East));
        let text = keys.to_json();
        assert!(text.contains("\"jump\": \"East\""), "{text}");
        assert_eq!(parse(&text), keys);
        keys.reset();
        assert!(!keys.is_default(), "the keys' reset leaves the pad's");
        assert!(keys.pad.bind(Action::Jump, shoal_app::PadButton::South));
        keys.bind(Action::Jump, Key(KeyCode::KeyJ));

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
            assert!(parse(bad).is_default(), "{bad}");
        }
        let twice = parse(r#"{"jump": {"key": "KeyJ"}, "grab": {"key": "KeyJ"}}"#);
        assert_eq!(twice.shown(Action::Jump), Some(Key(KeyCode::KeyJ)));
        assert_eq!(
            twice.shown(Action::Grab),
            Some(Key(KeyCode::KeyE)),
            "held already"
        );
    }
}
