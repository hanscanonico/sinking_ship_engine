//! What a pad's buttons do, the player's choices over the game's, and what the hints call them.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use shell::keys::PAD_ACTIONS;
use shell::{KeyWords, Language};
use shoal_app::{PadButton, PadFamily};

use crate::bindings::Asked;

pub const BUTTONS: [PadButton; 16] = [
    PadButton::South,
    PadButton::East,
    PadButton::West,
    PadButton::North,
    PadButton::LeftShoulder,
    PadButton::RightShoulder,
    PadButton::LeftTrigger,
    PadButton::RightTrigger,
    PadButton::Select,
    PadButton::Start,
    PadButton::LeftStick,
    PadButton::RightStick,
    PadButton::DpadUp,
    PadButton::DpadDown,
    PadButton::DpadLeft,
    PadButton::DpadRight,
];

/// Start stays the pause's and the menus' way out.
pub fn bindable(button: PadButton) -> bool {
    button != PadButton::Start
}

/// The game's own; the first is the one the hints name.
pub fn defaults_of(action: &str) -> &'static [PadButton] {
    match action {
        "jump" => &[PadButton::South],
        // The triggers first: pressed with both thumbs on the sticks.
        "shove" => &[PadButton::RightTrigger, PadButton::West],
        "brace" => &[PadButton::LeftTrigger, PadButton::RightShoulder],
        "grab" => &[PadButton::LeftShoulder],
        "pause" | "restart" => &[PadButton::Start],
        "back" => &[PadButton::East],
        "replay_pause" => &[PadButton::South],
        "spectate_previous" => &[PadButton::DpadLeft],
        "spectate_next" => &[PadButton::DpadRight],
        "spectate_free" => &[PadButton::North],
        "spectate_follow" => &[PadButton::RightStick],
        "spectate_ghost" => &[PadButton::LeftStick],
        _ => &[],
    }
}

/// The player's button for an action, in place of the game's first (ADR 0207).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PadBindings {
    chosen: BTreeMap<String, PadButton>,
}

impl PadBindings {
    pub fn is_default(&self) -> bool {
        self.chosen.is_empty()
    }

    /// The player's first, then the game's others that no other action was given.
    pub fn buttons_of(&self, action: &str) -> Vec<PadButton> {
        let mut buttons = Vec::new();
        let mut others = defaults_of(action).to_vec();
        if let Some(&mine) = self.chosen.get(action) {
            buttons.push(mine);
            if !others.is_empty() {
                others.remove(0);
            }
        }
        for button in others {
            if !self.given_elsewhere(action, button) && !buttons.contains(&button) {
                buttons.push(button);
            }
        }
        buttons
    }

    pub fn shown(&self, action: &str) -> Option<PadButton> {
        self.buttons_of(action).first().copied()
    }

    /// The action shown with it takes the old button in exchange, as a key's does.
    pub fn bind(&mut self, action: &str, button: PadButton) -> bool {
        if !bindable(button) || !PAD_ACTIONS.contains(&action) {
            return false;
        }
        let old = self.shown(action);
        if let Some(other) = PAD_ACTIONS
            .iter()
            .find(|other| **other != action && self.shown(other) == Some(button))
        {
            match old {
                Some(old) => self.chosen.insert(other.to_string(), old),
                None => self.chosen.remove(*other),
            };
        }
        self.chosen.insert(action.to_string(), button);
        true
    }

    pub fn reset(&mut self) {
        self.chosen.clear();
    }

    fn given_elsewhere(&self, action: &str, button: PadButton) -> bool {
        self.chosen
            .iter()
            .any(|(other, chosen)| other != action && *chosen == button)
    }

    pub fn held(&self, pad: &shoal_app::Pad, action: &str) -> bool {
        self.buttons_of(action).iter().any(|b| pad.held(*b))
    }

    pub fn pressed(&self, pad: &shoal_app::Pad, action: &str) -> bool {
        self.buttons_of(action).iter().any(|b| pad.pressed(*b))
    }

    /// The pad's hands and its walking `stick` over the keys'; together no farther than one.
    pub fn join(&self, asked: Asked, pad: &shoal_app::Pad, stick: (f64, f64)) -> Asked {
        let (x, y) = stick;
        let (x, y) = (asked.stick.0 + x, asked.stick.1 + y);
        let long = x.hypot(y).max(1.0);
        let mut buttons = asked.buttons;
        for (action, bit) in crate::bindings::HANDS {
            if self.held(pad, action) {
                buttons |= bit;
            }
        }
        Asked {
            stick: (x / long, y / long),
            buttons,
        }
    }

    pub fn words(&self, lang: &Language, family: PadFamily) -> KeyWords {
        let mut words = KeyWords::new(true);
        let stick = lang.t("Left stick");
        for way in ["move_up", "move_down", "move_left", "move_right"] {
            words.set(way, &stick, &stick);
        }
        for action in shell::keys::ACTIONS
            .into_iter()
            .chain(["restart", "back", "replay_pause"])
        {
            let named: Vec<String> = self
                .buttons_of(action)
                .iter()
                .map(|b| word_of(*b, lang, family))
                .collect();
            if let Some(first) = named.first() {
                words.set(action, first, &named.join(" / "));
            }
        }
        words
    }

    /// `{ACTION: BUTTON}`, the chosen alone.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        for action in PAD_ACTIONS {
            if let Some(button) = self.chosen.get(action) {
                map.insert(action.to_string(), Value::String(format!("{button:?}")));
            }
        }
        Value::Object(map)
    }

    /// Leaves out what cannot be bound, actions with no row, and buttons already held.
    pub fn of_value(saved: Option<&Value>) -> PadBindings {
        let mut bindings = PadBindings::default();
        let Some(Value::Object(saved)) = saved else {
            return bindings;
        };
        for action in PAD_ACTIONS {
            let named = saved.get(action).and_then(Value::as_str);
            let button = BUTTONS
                .into_iter()
                .find(|button| Some(format!("{button:?}").as_str()) == named);
            if let Some(button) = button.filter(|button| bindable(*button)) {
                if !bindings.chosen.values().any(|held| *held == button) {
                    bindings.chosen.insert(action.to_string(), button);
                }
            }
        }
        bindings
    }
}

pub fn word_of(button: PadButton, lang: &Language, family: PadFamily) -> String {
    let sony = family == PadFamily::PlayStation;
    let named = |xbox: &'static str, shape: &'static str| if sony { shape } else { xbox };
    let word = match button {
        PadButton::South => named("A", "Cross"),
        PadButton::East => named("B", "Circle"),
        PadButton::West => named("X", "Square"),
        PadButton::North => named("Y", "Triangle"),
        PadButton::LeftShoulder => named("LB", "L1"),
        PadButton::RightShoulder => named("RB", "R1"),
        PadButton::LeftTrigger => named("LT", "L2"),
        PadButton::RightTrigger => named("RT", "R2"),
        PadButton::Select => named("Back", "Share"),
        PadButton::Start => named("Start", "Options"),
        PadButton::LeftStick => "L3",
        PadButton::RightStick => "R3",
        PadButton::DpadUp => "d-pad up",
        PadButton::DpadDown => "d-pad down",
        PadButton::DpadLeft => "d-pad left",
        PadButton::DpadRight => "d-pad right",
    };
    lang.t_in(word, "pad")
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_app::Pad;
    use sim::input_frame::InputFrame;

    #[test]
    fn the_hints_name_the_pad_in_hand() {
        let lang = Language::english();
        let seats = shell::Seats::offline();
        let pad = PadBindings::default();
        let keys = pad.words(&lang, PadFamily::Xbox);
        let said = shell::Words::new(&lang, &keys, &seats);
        assert_eq!(
            said.controls(),
            "Left stick move  ·  A jump  ·  RT / X shove  ·  LT / RB brace  ·  LB grab  ·  Start pause"
        );
        assert_eq!(said.results_hint(), "Start — play again");
        assert_eq!(
            pad.words(&lang, PadFamily::PlayStation).both("shove"),
            "R2 / Square"
        );
    }

    #[test]
    fn every_action_has_a_button_and_no_two_of_the_hands_share_one() {
        for action in shell::keys::ACTIONS {
            assert!(
                action.starts_with("move_") || !defaults_of(action).is_empty(),
                "{action}"
            );
        }
        let mut seen = Vec::new();
        for (action, _) in crate::bindings::HANDS {
            for button in defaults_of(action) {
                assert!(!seen.contains(button), "{button:?} twice");
                seen.push(*button);
            }
        }
    }

    #[test]
    fn the_stick_walks_as_far_as_it_is_pushed_and_never_past_one() {
        let mut pad = Pad::default();
        pad.push((0.0, -0.6), (0.0, 0.0));
        let mine = PadBindings::default();
        let half = mine.join(Asked::default(), &pad, pad.left());
        assert!((half.stick.1 + 0.5).abs() < 1e-6, "{half:?}");
        let keys = Asked {
            stick: (1.0, -1.0),
            buttons: InputFrame::BRACE,
        };
        pad.hold(PadButton::RightTrigger, true);
        let both = mine.join(keys, &pad, pad.left());
        assert!(both.stick.0.hypot(both.stick.1) <= 1.0 + 1e-9);
        assert_eq!(both.buttons, InputFrame::BRACE | InputFrame::SHOVE);
    }

    #[test]
    fn a_button_chosen_heads_its_action_and_the_one_it_was_on_takes_the_old() {
        let mut mine = PadBindings::default();
        assert!(mine.is_default());
        assert!(!mine.bind("jump", PadButton::Start), "the pause's");
        assert!(!mine.bind("pause", PadButton::Select), "no row");
        assert!(!mine.bind("move_up", PadButton::Select), "the stick's");
        assert!(mine.is_default());

        // On a free button: the game's first for it is let go, its others stay.
        assert!(mine.bind("shove", PadButton::Select));
        assert_eq!(
            mine.buttons_of("shove"),
            [PadButton::Select, PadButton::West]
        );
        // On another's shown: an exchange.
        assert!(mine.bind("jump", PadButton::LeftShoulder));
        assert_eq!(mine.buttons_of("jump"), [PadButton::LeftShoulder]);
        assert_eq!(mine.buttons_of("grab"), [PadButton::South]);
        // On another's alternate: that one drops it.
        assert!(mine.bind("brace", PadButton::West));
        assert_eq!(
            mine.buttons_of("brace"),
            [PadButton::West, PadButton::RightShoulder]
        );
        assert_eq!(mine.buttons_of("shove"), [PadButton::Select]);

        // No button answers to two of the actions, whatever was chosen.
        let mut seen = Vec::new();
        for action in PAD_ACTIONS {
            for button in mine.buttons_of(action) {
                assert!(!seen.contains(&button), "{button:?} twice");
                seen.push(button);
            }
        }

        let mut pad = Pad::default();
        pad.hold(PadButton::LeftShoulder, true);
        pad.hold(PadButton::South, true);
        let asked = mine.join(Asked::default(), &pad, pad.left());
        assert_eq!(asked.buttons, InputFrame::JUMP | InputFrame::GRAB);
        let lang = Language::english();
        let words = mine.words(&lang, PadFamily::Xbox);
        assert_eq!(words.word("jump"), "LB");
        assert_eq!(words.both("brace"), "X / RB");
        assert_eq!(words.word("pause"), "Start");

        mine.reset();
        assert!(mine.is_default());
    }

    #[test]
    fn the_chosen_are_written_and_read_back_and_a_bad_entry_is_left_out() {
        let mut mine = PadBindings::default();
        mine.bind("jump", PadButton::East);
        mine.bind("spectate_free", PadButton::DpadUp);
        let saved = mine.to_value();
        assert_eq!(saved["jump"], "East");
        assert_eq!(PadBindings::of_value(Some(&saved)), mine);
        assert!(PadBindings::of_value(None).is_default());
        for bad in [
            r#"{"jump": "Start"}"#,
            r#"{"jump": "Hat"}"#,
            r#"{"jump": 3}"#,
            r#"{"pause": "East"}"#,
            r#"["East"]"#,
        ] {
            let value: Value = serde_json::from_str(bad).expect("json");
            assert!(PadBindings::of_value(Some(&value)).is_default(), "{bad}");
        }
        let twice: Value = serde_json::from_str(r#"{"jump": "East", "grab": "East"}"#).unwrap();
        let twice = PadBindings::of_value(Some(&twice));
        assert_eq!(twice.shown("jump"), Some(PadButton::East));
        assert_eq!(
            twice.shown("grab"),
            Some(PadButton::LeftShoulder),
            "held already"
        );
    }
}
