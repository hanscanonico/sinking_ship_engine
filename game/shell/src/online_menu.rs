//! The Online screen (the Unity game's OnlineMenu, ADR 0120); only a link with no problem connects.

use net::ServerRules;

use crate::code_slots::{self, CodeSlots};
use crate::language::Language;
use crate::online_link::{self, Ask, OnlineLink};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeEdit {
    /// The focus came to it: it takes the letters typed from now.
    Slot(usize),
    /// Pressed: up and down turn its letter, until it is pressed again.
    TakeUp(usize),
    PutDown,
    Type(char),
    Erase,
    Turn(i32),
    /// The slot taken up put down for the next (1) or the one before (-1).
    Beside(i32),
    Paste(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineInput {
    Server(String),
    Name(String),
    Code(CodeEdit),
    Quick,
    Create,
    Join,
    /// The room the connection dropped from.
    Rejoin,
    /// Gives up on a session connecting, or leaves for the main menu.
    Back,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineAction {
    /// Its name kept for the next run.
    Connect(OnlineLink),
    /// Hang up, the screen as it was.
    GiveUp,
    Close,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineMenu {
    pub server: String,
    pub name: String,
    pub slots: CodeSlots,
    /// The slot taking the letters typed; the count for none (Join's).
    pub slot: usize,
    /// Whether that slot is taken up.
    pub taken_up: bool,
    /// What went wrong, or that it connects; "" for none.
    pub status: String,
    /// Editing the name or the code clears it.
    pub problem: bool,
    /// A session connects: the choices wait, Back gives up on it.
    pub busy: bool,
    /// The room the connection dropped from; "" for none.
    pub rejoin: String,
}

impl OnlineMenu {
    const SERVER_LENGTH: usize = 200;

    pub fn new(server: &str, name: &str) -> OnlineMenu {
        OnlineMenu {
            server: server.to_string(),
            name: name.to_string(),
            ..OnlineMenu::default()
        }
    }

    /// `note` said as a problem; a room to rejoin put in the slots.
    pub fn open(&mut self, note: &str, rejoin: &str) {
        self.busy = false;
        self.rejoin = rejoin.to_string();
        if !rejoin.is_empty() {
            self.slots.set(rejoin);
            self.slot = self.slots.count();
        }
        self.say(note, true);
    }

    pub fn connecting(&mut self, lang: &Language) {
        self.busy = true;
        self.taken_up = false;
        self.rejoin.clear();
        self.say(&lang.t("Connecting to the server…"), false);
    }

    pub fn rule(rules: &ServerRules, lang: &Language) -> String {
        online_link::name_rule(rules, lang)
    }

    /// Short of its length while a slot is empty.
    pub fn code(&self) -> String {
        self.slots.code()
    }

    /// The link checked against the server's rules.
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

    pub fn edit(&mut self, edit: CodeEdit) {
        let count = self.slots.count();
        let was_up = std::mem::take(&mut self.taken_up);
        match edit {
            CodeEdit::Slot(at) => self.slot = at.min(count),
            CodeEdit::TakeUp(at) => {
                self.taken_up = !(was_up && self.slot == at);
                self.slot = at.min(count - 1);
            }
            CodeEdit::PutDown => {}
            CodeEdit::Type(typed) => {
                let at = self.slot.min(count - 1);
                if let Ok(next) = usize::try_from(self.slots.type_letter(at, typed)) {
                    self.slot = next.min(count);
                }
            }
            CodeEdit::Erase => self.slot = self.slots.erase(self.slot.min(count - 1)),
            CodeEdit::Turn(step) => {
                self.taken_up = was_up;
                self.slots.turn(self.slot.min(count - 1), step);
            }
            CodeEdit::Beside(step) => {
                self.taken_up = was_up;
                let beside = self.slot.saturating_add_signed(step as isize);
                self.slot = beside.min(count - 1);
            }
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

    fn say(&mut self, text: &str, problem: bool) {
        self.problem = problem && !text.is_empty();
        self.status = text.to_string();
    }
}
