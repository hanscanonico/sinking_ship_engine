//! The menus drawn from the shell's models, giving back this frame's presses as its inputs.

mod credits;
mod main_menu;
mod online;
mod parts;
mod pause;
mod replays;
mod room;
mod settings;
#[cfg(test)]
mod tests;
mod tiles;
mod wordmark;

pub use credits::draw_credits;
pub use main_menu::{draw_main_menu, MenuView};
pub use online::{draw_online, OnlineView};
pub use parts::Typed;
pub use pause::{draw_leave, draw_pause, leave_focus};
pub use replays::{
    draw_replay_plate, draw_replays, replays_focus, ReplayPlate, ReplayPress, REPLAY_PLATE_H,
    REPLAY_PLATE_W, REPLAY_STEP,
};
pub use room::draw_room;
pub use settings::{draw_settings, key_title, PageScroll};
pub(crate) use wordmark::wordmark;

use shoal_ui::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    MainMenu,
    Settings,
    Pause,
    Credits,
    Online,
    Room,
}

/// Focused as a screen opens, so keys and a pad work at once.
pub fn first_focus(screen: Screen) -> Id {
    Id::new(match screen {
        Screen::MainMenu => "menu.play",
        Screen::Settings => "settings.back",
        Screen::Pause => "pause.resume",
        Screen::Credits => "credits.back",
        Screen::Online => "online.quick",
        Screen::Room => "room.start",
    })
}
