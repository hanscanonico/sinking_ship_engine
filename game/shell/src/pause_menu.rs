//! The pause (the Unity PauseMenu); online the Godot OnlinePause, the match going on under it.

use crate::hud_text::Words;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseModel {
    /// Online "Still playing" (or "Still watching"), as nothing pauses there.
    pub title: String,
    /// "Menu"; online "Leave match".
    pub leave: String,
    pub controls: String,
    /// Offered where the match stands still under the pause.
    pub photo: bool,
    /// "Skip to result", offered once the seat played is out (ADR 0108).
    pub skip: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseChoice {
    Resume,
    Skip,
    Menu,
    Settings,
    Photo,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    Skip,
    /// MatchLoop.ToMenu.
    ToMenu,
    OpenSettings,
    Photo,
    Quit,
}

pub fn shown(paused: bool, in_menu: bool, station: bool) -> bool {
    paused && !in_menu && !station
}

/// `watching`: nobody's seat, or one that is out.
pub fn model(words: &Words, watching: bool) -> PauseModel {
    PauseModel {
        title: words.lang.t("Paused"),
        leave: words.lang.t("Menu"),
        controls: if watching {
            words.watching_controls()
        } else {
            format!("{}\n{}", words.controls(), words.switch_once_out())
        },
        photo: true,
        skip: false,
    }
}

/// Pauses nothing; leaving hands the seat to a bot.
pub fn online_model(words: &Words, out: bool) -> PauseModel {
    let watching = words.seats.local < 0;
    PauseModel {
        title: words.lang.t(if watching {
            "Still watching"
        } else {
            "Still playing"
        }),
        leave: words.lang.t("Leave match"),
        photo: false,
        ..model(words, watching || out)
    }
}

pub fn choose(choice: PauseChoice) -> PauseAction {
    match choice {
        PauseChoice::Resume => PauseAction::Resume,
        PauseChoice::Skip => PauseAction::Skip,
        PauseChoice::Menu => PauseAction::ToMenu,
        PauseChoice::Settings => PauseAction::OpenSettings,
        PauseChoice::Photo => PauseAction::Photo,
        PauseChoice::Quit => PauseAction::Quit,
    }
}
