//! The pause (the Unity PauseMenu); online the Godot OnlinePause, the match going on under it.

use crate::hud_text::Words;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseModel {
    /// Online "Still playing" (or "Still watching"), as nothing pauses there.
    pub title: String,
    /// "Menu"; online "Leave match".
    pub leave: String,
    pub controls: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseChoice {
    Resume,
    Menu,
    Settings,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    /// MatchLoop.ToMenu.
    ToMenu,
    OpenSettings,
    Quit,
}

pub fn shown(paused: bool, in_menu: bool, station: bool) -> bool {
    paused && !in_menu && !station
}

pub fn model(words: &Words) -> PauseModel {
    PauseModel {
        title: words.lang.t("Paused"),
        leave: words.lang.t("Menu"),
        controls: format!("{}\n{}", words.controls(), words.switch_once_out()),
    }
}

/// Pauses nothing; leaving hands the seat to a bot.
pub fn online_model(words: &Words) -> PauseModel {
    let watching = words.seats.local < 0;
    PauseModel {
        title: words.lang.t(if watching {
            "Still watching"
        } else {
            "Still playing"
        }),
        leave: words.lang.t("Leave match"),
        ..model(words)
    }
}

pub fn choose(choice: PauseChoice) -> PauseAction {
    match choice {
        PauseChoice::Resume => PauseAction::Resume,
        PauseChoice::Menu => PauseAction::ToMenu,
        PauseChoice::Settings => PauseAction::OpenSettings,
        PauseChoice::Quit => PauseAction::Quit,
    }
}
