//! The headless game server (ADR 0118; the Unity port's `sim/Server`): `RoomServer`'s rooms
//! served over WebSocket until so many matches have finished, or Ctrl+C or SIGTERM. Its binary
//! is `last_one_dry_server`; `deploy/` runs it on the mini PC.

pub mod server_args;
pub mod server_loop;

pub use server_args::{ServerArgs, USAGE};
pub use server_loop::{SeedDraws, ServerDraws, ServerLoop};
