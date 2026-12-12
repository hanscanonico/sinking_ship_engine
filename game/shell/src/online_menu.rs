//! The Online screen (the Unity game's OnlineMenu, ADR 0120): the server, a display name and
//! the rule the server holds it to, then Quick game, Create a room, or Join one by its code
//! (the code picker's slots), and Back. What was chosen becomes an [`OnlineLink`], checked.

// Only a link with no problem connects; what went wrong on the way (a refusal, the connection
// never made or lost) comes back here as a sentence, with Rejoin when there is a room to go back
// to. While a session connects the choices wait, and Back gives up on it.

use net::ServerRules;

use crate::code_slots::{self, CodeSlots};
use crate::language::Language;
use crate::online_link::{self, Ask, OnlineLink};

/// An edit of the room code's slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeEdit {
    /// A slot pressed: it takes the letters typed from now.
    Slot(usize),
    /// A character typed into the slot taken.
    Type(char),
    /// Backspace: the slot taken emptied, or the one before.
    Erase,
    /// The slot taken turned round the code letters by a step (the wheel, a pad's up and down).
    Turn(i32),
    /// A text pasted: its code letters fill the slots.
    Paste(String),
}

/// A press or a change on the Online screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineInput {
    /// The server's field, as typed.
    Server(String),
    /// The name's field, as typed.
    Name(String),
    /// The room code's slots.
    Code(CodeEdit),
    /// Quick game.
    Quick,
    /// Create a room.
    Create,
    /// Join the room the code names.
    Join,
    /// Join the room the connection dropped from.
    Rejoin,
    /// Back: gives up on a session connecting, or leaves for the main menu.
    Back,
}

/// What a press on the Online screen asks of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineAction {
    /// Connect where the link says, its name kept for the next run.
    Connect(OnlineLink),
    /// Give up on the session connecting: hang up, the screen as it was.
    GiveUp,
    /// Back to the main menu.
    Close,
}

/// The Online screen's fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineMenu {
    /// The server's field, as typed: the address played on.
    pub server: String,
    /// The name's field, as typed.
    pub name: String,
    /// The room code's slots, and the one taking the letters typed (the count: none, past the
    /// last, Join's).
    pub slots: CodeSlots,
    /// See [`OnlineMenu::slots`].
    pub slot: usize,
    /// The line under the choices: what went wrong, or that it connects; "" for none.
    pub status: String,
    /// Whether the line is a problem (drawn as one; editing the name or the code clears it).
    pub problem: bool,
    /// A session connects: the choices wait, Back gives up on it.
    pub busy: bool,
    /// The room the connection dropped from, to rejoin; "" for none.
    pub rejoin: String,
}

impl OnlineMenu {
    /// The longest server address the field takes.
    pub const SERVER_LENGTH: usize = 200;

    /// The screen with a server and a name kept from the last run.
    pub fn new(server: &str, name: &str) -> OnlineMenu {
        OnlineMenu {
            server: server.to_string(),
            name: name.to_string(),
            ..OnlineMenu::default()
        }
    }

    /// The screen opened, saying a note (what went wrong, if anything) as a problem, and
    /// offering a room to rejoin when one is named, its code in the slots.
    pub fn open(&mut self, note: &str, rejoin: &str) {
        self.busy = false;
        self.rejoin = rejoin.to_string();
        if !rejoin.is_empty() {
            self.slots.set(rejoin);
            self.slot = self.slots.count();
        }
        self.say(note, true);
    }

    /// While a session connects: the choices wait, and the line says so.
    pub fn connecting(&mut self, lang: &Language) {
        self.busy = true;
        self.rejoin.clear();
        self.say(&lang.t("Connecting to the server…"), false);
    }

    /// The name's rule, as the line under its field says it.
    pub fn rule(rules: &ServerRules, lang: &Language) -> String {
        online_link::name_rule(rules, lang)
    }

    /// The code the slots spell, short of its length while a slot is empty.
    pub fn code(&self) -> String {
        self.slots.code()
    }

    /// A press or a change: what it asks of the game, the link to the server typed checked
    /// against the server's rules.
    pub fn input(
        &mut self,
        input: OnlineInput,
        rules: &ServerRules,
        lang: &Language,
    ) -> Option<OnlineAction> {
        if self.busy {
            return (input == OnlineInput::Back).then(|| {
                self.busy = false;
                self.say("", false);
                OnlineAction::GiveUp
            });
        }
        let ask = match input {
            OnlineInput::Server(typed) => {
                let typed: String = typed.chars().take(Self::SERVER_LENGTH).collect();
                if typed != self.server {
                    self.server = typed;
                    self.clear_problem();
                }
                return None;
            }
            OnlineInput::Name(typed) => {
                let longest = usize::try_from(rules.name_length).unwrap_or(0);
                let typed: String = typed.chars().take(longest).collect();
                if typed != self.name {
                    self.name = typed;
                    self.clear_problem();
                }
                return None;
            }
            OnlineInput::Code(edit) => {
                let before = self.slots.code();
                self.edit(edit);
                if self.slots.code() != before {
                    self.clear_problem();
                }
                return None;
            }
            OnlineInput::Back => return Some(OnlineAction::Close),
            OnlineInput::Quick => Ask::Quick,
            OnlineInput::Create => Ask::Create,
            OnlineInput::Join => Ask::Join(self.slots.code()),
            OnlineInput::Rejoin if !self.rejoin.is_empty() => {
                self.slots.set(&self.rejoin);
                Ask::Join(self.rejoin.clone())
            }
            OnlineInput::Rejoin => return None,
        };
        let link = OnlineLink::of(self.server.trim(), &ask, &self.name, rules, lang);
        if let Some(problem) = link.problems.first() {
            let problem = problem.clone();
            self.say(&problem, true);
            return None;
        }
        self.name.clone_from(&link.player_name);
        Some(OnlineAction::Connect(link))
    }

    fn edit(&mut self, edit: CodeEdit) {
        let count = self.slots.count();
        match edit {
            CodeEdit::Slot(at) => self.slot = at.min(count),
            CodeEdit::Type(typed) => {
                let at = self.slot.min(count - 1);
                if let Ok(next) = usize::try_from(self.slots.type_letter(at, typed)) {
                    self.slot = next.min(count);
                }
            }
            CodeEdit::Erase => self.slot = self.slots.erase(self.slot.min(count - 1)),
            CodeEdit::Turn(step) => self.slots.turn(self.slot.min(count - 1), step),
            CodeEdit::Paste(text) => {
                self.slots.set(&code_slots::letters(&text));
                self.slot = self.slots.code().len().min(count);
            }
        }
    }

    fn clear_problem(&mut self) {
        if self.problem {
            self.say("", false);
        }
    }

    /// A line under the choices, as a problem when it is one; "" for none.
    fn say(&mut self, text: &str, problem: bool) {
        self.problem = problem && !text.is_empty();
        self.status = text.to_string();
    }
}
