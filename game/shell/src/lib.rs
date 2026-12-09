//! *Last One Dry*'s shell, engine-free: what the HUD says and shows, what the menus list and
//! what a choice does, the session round the matches, and the language — as data the client
//! draws with `shoal_ui` (like `game/drawing`, this crate decides and the client draws).
//!
//! | Here | The Unity game's |
//! | --- | --- |
//! | [`language`], [`po_catalog`] | `Language`, `PoCatalog` (`UiWords` is the client's: it words what the menus' models list) |
//! | [`keys`] | what `InputPrompts.Word`/`.Both` say, handed in by the client's bindings |
//! | [`hud_text`], [`dial_text`], [`feed_text`], [`results_text`], [`menu_text`] | `HudText`, `DialText`, `FeedText`, `ResultsText`, `MenuText` |
//! | [`knockout_feed`] | `KnockoutFeed` |
//! | [`match_hud`] | `MatchHud` (and `SwimVeil`'s shares) |
//! | [`match_results`] | `MatchResults` |
//! | [`game_settings`] | `GameSettings` |
//! | [`session`] | `SessionPoints`, `SessionTally` |
//! | [`replays`] | `ReplayStore`, `ReplaysMenu` |
//! | [`match_arguments`] | `MatchArguments` (less the online flags) |
//! | [`settings_menu`] | `SettingsMenu` |
//! | [`main_menu`], [`pause_menu`], [`credits`], [`code_slots`] | `MainMenu`, `PauseMenu`, `CreditsMenu` and `CreditsText`, `CodeSlots` |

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
pub mod pause_menu;
pub mod po_catalog;
pub mod replays;
pub mod results_text;
pub mod session;
pub mod settings_menu;

pub use game_settings::GameSettings;
pub use hud_text::{Seats, Words};
pub use keys::KeyWords;
pub use language::{Arg, Language};
pub use po_catalog::PoCatalog;
