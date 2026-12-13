//! A room as the players in it see it (SH12; the Unity port's `RoomRoster`).

use crate::room_choices::RoomChoices;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    pub name: String,
    pub host: bool,
    /// The client has gone and a bot plays the seat.
    pub bot: bool,
    pub watching: bool,
}

impl Player {
    pub fn new(display_name: &str, is_host: bool, is_bot: bool, watches: bool) -> Player {
        Player {
            name: display_name.to_string(),
            host: is_host,
            bot: is_bot,
            watching: watches,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomRoster {
    pub code: String,
    pub playing: bool,
    /// A quick game's match starts on its own, with whoever is in it.
    pub quick: bool,
    /// Ticks, as the roster was sent; 0 for none counting.
    pub starts_in: i64,
    /// In the order they joined, the host first.
    pub players: Vec<Player>,
    /// The receiving player's place in `players`; -1 when not known.
    pub you: i32,
    /// Its host's choices, or a quick game's the server's.
    pub choices: RoomChoices,
}

impl Default for RoomRoster {
    fn default() -> Self {
        RoomRoster {
            code: String::new(),
            playing: false,
            quick: false,
            starts_in: 0,
            players: Vec::new(),
            you: -1,
            choices: RoomChoices::default(),
        }
    }
}

impl RoomRoster {
    fn yours(&self) -> Option<&Player> {
        usize::try_from(self.you)
            .ok()
            .and_then(|you| self.players.get(you))
    }

    pub fn you_host(&self) -> bool {
        self.yours().is_some_and(|you| you.host)
    }

    pub fn you_watch(&self) -> bool {
        self.yours().is_some_and(|you| you.watching)
    }

    /// In seat order.
    pub fn seated(&self) -> Vec<&Player> {
        self.players
            .iter()
            .filter(|player| !player.watching)
            .collect()
    }
}
