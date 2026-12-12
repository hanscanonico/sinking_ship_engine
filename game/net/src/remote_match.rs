//! A match played from a server (SH12; the Unity port's `RemoteMatch`): this player's
//! `MatchClient`, over its share of the connection `RoomClient` holds. Each `step` is one beat:
//! this seat's frames sent, then what the server sent (read off the wire before) taken in.

use crate::match_client::MatchClient;
use crate::played_match::PlayedMatch;
use sim::sim_event::SimEvent;

pub struct RemoteMatch {
    pub client: MatchClient,
}

impl RemoteMatch {
    pub fn new(match_client: MatchClient) -> RemoteMatch {
        RemoteMatch {
            client: match_client,
        }
    }
}

impl PlayedMatch for RemoteMatch {
    fn client(&self) -> &MatchClient {
        &self.client
    }

    fn client_mut(&mut self) -> &mut MatchClient {
        &mut self.client
    }

    fn step(&mut self) -> Vec<SimEvent> {
        self.client.sample();
        self.client.step()
    }
}
