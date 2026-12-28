//! The game's shell, engine-free: this crate decides what HUD and menus say, the client draws.

pub mod code_slots;
pub mod credits;
pub mod daily;
pub mod dial_text;
pub mod feed_text;
pub mod files;
pub mod game_settings;
pub mod hud_text;
pub mod keys;
pub mod knockout_feed;
pub mod language;
pub mod lessons;
pub mod logbook;
pub mod main_menu;
pub mod match_hud;
pub mod match_results;
pub mod menu_text;
pub mod online_link;
pub mod online_menu;
pub mod pause_menu;
pub mod po_catalog;
pub mod replays;
pub mod results_text;
pub mod room_screen;
pub mod room_text;
mod seat_room;
pub mod session;
pub mod settings_menu;

pub use game_settings::GameSettings;
pub use hud_text::{Seats, Words};
pub use keys::KeyWords;
pub use language::{Arg, Language};
pub use po_catalog::PoCatalog;
