//! Online play (ADR 0118): the Unity port's `Runtime/Net` translated file for file, as the sim
//! was (`docs/porting.md`, "Net"): a server runs the match and its bots and sends snapshots; a
//! client predicts its own seat and draws the others a little behind, over a `Transport`.

pub mod draws;
pub mod loopback_transport;
pub mod net_clock;
pub mod net_conditions;
pub mod seeded_draws;
pub mod shared_transport;

pub use draws::Draws;
pub use loopback_transport::LoopbackTransport;
pub use net_clock::NetClock;
pub use net_conditions::NetConditions;
pub use seeded_draws::SeededDraws;
pub use shared_transport::SharedTransport;
pub use shoal_net::{Packet, Transport};
