//! Online play (ADR 0118): the Unity port's `Runtime/Net` translated file for file, as the sim
//! was (`docs/porting.md`, "Net"): a server runs the match and its bots and sends snapshots; a
//! client predicts its own seat and draws the others a little behind, over a `Transport`.

pub mod client_seat;
pub mod contact_watch;
pub mod draws;
pub mod loopback_match;
pub mod loopback_transport;
pub mod match_client;
pub mod match_host;
pub mod net_clock;
pub mod net_conditions;
pub mod net_loaders;
pub mod net_rules;
pub mod played_match;
pub mod remote_match;
pub mod seat_buffer;
pub mod seeded_draws;
pub mod shared_source;
pub mod shared_transport;
pub mod snapshot_entries;
pub mod snapshot_history;
pub mod snapshot_packet;
pub mod wire_codec;

pub use client_seat::ClientSeat;
pub use contact_watch::ContactWatch;
pub use draws::Draws;
pub use loopback_match::LoopbackMatch;
pub use loopback_transport::LoopbackTransport;
pub use match_client::{MatchClient, Reconciled};
pub use match_host::MatchHost;
pub use net_clock::NetClock;
pub use net_conditions::NetConditions;
pub use net_loaders::NetLoaders;
pub use net_rules::{NetRules, RuleValue};
pub use played_match::PlayedMatch;
pub use remote_match::RemoteMatch;
pub use seat_buffer::SeatBuffer;
pub use seeded_draws::SeededDraws;
pub use shared_source::SharedSource;
pub use shared_transport::SharedTransport;
pub use shoal_net::{Packet, Transport};
pub use snapshot_entries::SnapshotEntries;
pub use snapshot_history::SnapshotHistory;
pub use snapshot_packet::SnapshotPacket;
pub use wire_codec::WireCodec;

// The room layer: its rules and wire, the rooms, the server and a player's client.
pub mod room;
pub mod room_choices;
pub mod room_client;
pub mod room_codec;
pub mod room_roster;
pub mod room_server;
pub mod secure_draws;
pub mod server_rules;

pub use room::{default_bake, Bake, Baking, Member, Microseconds, Room, RoomPhase};
pub use room_choices::{RoomChoices, RoomOffer};
pub use room_client::{ClientEvent, ClientState, RoomClient};
pub use room_codec::{Refusal, RoomCodec};
pub use room_roster::RoomRoster;
pub use room_server::{Connection, PerSecond, RoomServer, ServerEvent, Stage};
pub use secure_draws::SecureDraws;
pub use server_rules::ServerRules;
