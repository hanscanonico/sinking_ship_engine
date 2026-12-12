//! *Last One Dry*'s shell, engine-free: what the HUD says and shows, what the menus list and
//! what a choice does, the session round the matches, and the language, as data the client
//! draws with `shoal_ui` (as with `game/drawing`, this crate decides and the client draws).

#![warn(missing_docs)]

pub mod code_slots;
pub mod credits;
pub mod dial_text;
pub mod feed_text;
pub mod files;
pub mod game_settings;
pub mod hud_text;
pub mod keys;
pub mod knockout_feed;
pub mod language;
pub mod main_menu;
pub mod match_arguments;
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
pub mod session;
pub mod settings_menu;

pub use game_settings::GameSettings;
pub use hud_text::{Seats, Words};
pub use keys::KeyWords;
pub use language::{Arg, Language};
pub use po_catalog::PoCatalog;
