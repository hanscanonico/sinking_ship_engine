//! A room as the players in it see it (SH12; the Unity port's `RoomRoster`): its code, whether
//! its match is on, whether it is a quick game, and its players in the order they joined, the
//! first its host. What a menu shows; the server sends one to each player whenever it changes.

use crate::room_choices::RoomChoices;

/// One player of the room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    pub name: String,
    /// Whether this player starts the match.
    pub host: bool,
    /// Whether this player's client has gone and a bot plays the seat.
    pub bot: bool,
    /// Whether this player only watches, taking no seat.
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
    /// Whether the room is a quick game's: its match starts on its own, with whoever is in it.
    pub quick: bool,
    /// Ticks until a waiting quick game starts, as the roster was sent; 0 for none counting.
    pub starts_in: i64,
    /// In the order they joined: the host first, a gone client's seat a bot's, watchers seatless.
    pub players: Vec<Player>,
    /// The receiving player's place in `players`; -1 when not known.
    pub you: i32,
    /// What the room's match is played as: its host's choices, or a quick game's the server's.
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

    /// Whether the receiving player is the room's host.
    pub fn you_host(&self) -> bool {
        self.yours().is_some_and(|you| you.host)
    }

    /// Whether the receiving player only watches.
    pub fn you_watch(&self) -> bool {
        self.yours().is_some_and(|you| you.watching)
    }

    /// The players who take a seat, in seat order: every one but those who watch.
    pub fn seated(&self) -> Vec<&Player> {
        self.players
            .iter()
            .filter(|player| !player.watching)
            .collect()
    }
}
