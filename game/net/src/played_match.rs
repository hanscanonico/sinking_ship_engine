//! What a scene steps, its host in process or on a server (the Unity port's `PlayedMatch`).

use crate::match_client::MatchClient;
use sim::sim_event::SimEvent;

pub trait PlayedMatch {
    /// C#'s `Client`.
    fn client(&self) -> &MatchClient;

    fn client_mut(&mut self) -> &mut MatchClient;

    /// One beat of the match's 30 Hz; the events the client's view reached.
    fn step(&mut self) -> Vec<SimEvent>;
}
