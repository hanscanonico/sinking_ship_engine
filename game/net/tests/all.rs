//! The net layer's tests, one binary (as the sim's): the Unity port's `sim/Core.Tests` that
//! pin the codec, the loopback, the host and the predicting client, each in a module of its own.

mod common;
mod contact_watch;
mod host;
mod loopback;
mod net_rules;
mod prediction;
mod served_match;
mod snapshot_fields;
mod wire_codec;

// The room layer: its rules and wire, its rooms, the server and a player's client.
mod baked_sinking;
mod handshake;
mod quick_games;
mod room_choices;
mod room_codec;
mod room_fixtures;
mod room_log;
mod rooms;
mod secure_draws;
mod server_rules;
mod untrusted_peers;
mod web_socket_rooms;
