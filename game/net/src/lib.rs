//! Online play (ADR 0118): the Unity port's `Runtime/Net` translated file for file, as the sim
//! was (`docs/porting.md`, "Net"): a server runs the match and its bots and sends snapshots; a
//! client predicts its own seat and draws the others a little behind, over a `Transport`.

pub use shoal_net::{Packet, Transport};
