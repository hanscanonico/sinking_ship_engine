//! The pause (the Unity game's PauseMenu): up while the match is paused, out of the menu and
//! with no station holding the eye; its title, the keys, and what its buttons do. Online it is
//! the Godot game's OnlinePause: the match goes on under it, and Leave match leaves the room.

use crate::hud_text::Words;

/// What the pause shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseModel {
    /// "Paused"; online "Still playing" (or "Still watching"), as nothing pauses there.
    pub title: String,
    /// The button that leaves the match: "Menu"; online "Leave match".
    pub leave: String,
    /// The keys for play, and what moves the view once out.
    pub controls: String,
}

/// A button of the pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseChoice {
    /// Resume (or the pause key again).
    Resume,
    /// Back to the menu.
    Menu,
    /// The settings.
    Settings,
    /// Quit the game.
    Quit,
}

/// What a button of the pause asks of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    /// Unpause, the cursor locked again.
    Resume,
    /// Leave the match for the menu (MatchLoop.ToMenu).
    ToMenu,
    /// Open the settings over the pause.
    OpenSettings,
    /// Quit the game.
    Quit,
}

/// Whether the pause is up.
pub fn shown(paused: bool, in_menu: bool, station: bool) -> bool {
    paused && !in_menu && !station
}

/// What the pause shows, in the words' language and keys.
pub fn model(words: &Words) -> PauseModel {
    PauseModel {
        title: words.lang.t("Paused"),
        leave: words.lang.t("Menu"),
        controls: format!("{}\n{}", words.controls(), words.switch_once_out()),
    }
}

/// What the overlay over an online match shows: it pauses nothing, and its Menu leaves the
/// room for the Online screen, the server handing the seat to a bot.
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

/// What a button does.
pub fn choose(choice: PauseChoice) -> PauseAction {
    match choice {
        PauseChoice::Resume => PauseAction::Resume,
        PauseChoice::Menu => PauseAction::ToMenu,
        PauseChoice::Settings => PauseAction::OpenSettings,
        PauseChoice::Quit => PauseAction::Quit,
    }
}
