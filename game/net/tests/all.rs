//! The net layer's tests, one binary (as the sim's): the Unity port's `sim/Core.Tests` that
//! pin the codec and the loopback, each in a module of its own.

mod common;
mod loopback;
mod net_rules;
mod snapshot_fields;
mod wire_codec;

// The room layer's rules and wire.
mod room_codec;
mod server_rules;
mod timeline_stream;
