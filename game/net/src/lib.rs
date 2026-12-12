//! Online play (ADR 0118): the Unity port's `Runtime/Net` translated file for file, as the sim
//! was (`docs/porting.md`, "Net"): a server runs the match and its bots and sends snapshots; a
//! client predicts its own seat and draws the others a little behind, over a `Transport`.

pub mod draws;
pub mod loopback_transport;
pub mod net_clock;
pub mod net_conditions;
pub mod net_loaders;
pub mod net_rules;
pub mod seeded_draws;
pub mod shared_transport;
pub mod snapshot_entries;
pub mod snapshot_packet;
pub mod wire_codec;

pub use draws::Draws;
pub use loopback_transport::LoopbackTransport;
pub use net_clock::NetClock;
pub use net_conditions::NetConditions;
pub use net_loaders::NetLoaders;
pub use net_rules::{NetRules, RuleValue};
pub use seeded_draws::SeededDraws;
pub use shared_transport::SharedTransport;
pub use shoal_net::{Packet, Transport};
pub use snapshot_entries::SnapshotEntries;
pub use snapshot_packet::SnapshotPacket;
pub use wire_codec::WireCodec;

// The room layer's rules and wire (ServerRules, RoomCodec, RoomRoster, TimelineStream).
pub mod room_codec;
pub mod room_roster;
pub mod server_rules;
pub mod timeline_stream;

pub use room_codec::{Refusal, RoomCodec};
pub use room_roster::RoomRoster;
pub use server_rules::ServerRules;
pub use timeline_stream::TimelineStream;
