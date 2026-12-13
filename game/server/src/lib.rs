//! The headless game server (ADR 0118; the Unity port's `sim/Server`); `deploy/` runs it.

pub mod server_args;
pub mod server_loop;

pub use server_args::{ServerArgs, USAGE};
pub use server_loop::{SeedDraws, ServerDraws, ServerLoop};
