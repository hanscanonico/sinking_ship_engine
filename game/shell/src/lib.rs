//! *Last One Dry*'s shell, engine-free: what the HUD says and shows, what the menus list and
//! what a choice does, the session round the matches, and the language — as data the client
//! draws with `shoal_ui` (like `game/drawing`, this crate decides and the client draws).
//!
//! | Here | The Unity game's |
//! | --- | --- |
//! | [`language`], [`po_catalog`] | `Language`, `PoCatalog` (`UiWords` is the client's: it words what the menus' models list) |
//! | [`keys`] | what `InputPrompts.Word`/`.Both` say, handed in by the client's bindings |
//! | [`hud_text`], [`dial_text`], [`feed_text`], [`results_text`], [`menu_text`] | `HudText`, `DialText`, `FeedText`, `ResultsText`, `MenuText` |

#![warn(missing_docs)]

pub mod dial_text;
pub mod feed_text;
pub mod hud_text;
pub mod keys;
pub mod language;
pub mod menu_text;
pub mod po_catalog;
pub mod results_text;

pub use hud_text::{Seats, Words};
pub use keys::KeyWords;
pub use language::{Arg, Language};
pub use po_catalog::PoCatalog;
