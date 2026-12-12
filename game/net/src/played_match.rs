//! A match as one player's client plays it, a beat at a time (the Unity port's `PlayedMatch`):
//! what a scene steps, whether its host is in this process (`LoopbackMatch`) or on a server
//! (`RemoteMatch`). C#'s abstract class with a `Client` field is a trait reaching its client.

use crate::match_client::MatchClient;
use sim::sim_event::SimEvent;

pub trait PlayedMatch {
    /// C#'s `Client`.
    fn client(&self) -> &MatchClient;

    fn client_mut(&mut self) -> &mut MatchClient;

    /// One beat of the match's 30 Hz; returns the events the client's view reached.
    fn step(&mut self) -> Vec<SimEvent>;
}
