//! The net layer's tests in one binary, as the sim's (the Unity port's `sim/Core.Tests`).

mod common;
mod contact_watch;
mod host;
mod loopback;
mod net_rules;
mod prediction;
mod served_match;
mod snapshot_fields;
mod wire_codec;

mod baked_sinking;
mod handshake;
mod quick_games;
mod room_choices;
mod room_codec;
mod room_fixtures;
mod room_log;
mod rooms;
mod rooms_walked;
mod secure_draws;
mod server_rules;
mod untrusted_peers;
mod web_socket_rooms;
