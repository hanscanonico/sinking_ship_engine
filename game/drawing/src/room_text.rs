//! What a room on a server says while its players wait (the Godot game's RoomScreen's words,
//! Unity's `RoomText`): what it waits for under its code, and a quick game's count down, from
//! its roster and nothing else.
//!
//! Online play waits (ADR 0001), so the sim has no `RoomRoster` yet: `RoomRoster` here holds
//! just what these words read of it, as the Unity sim's did. Unity's `Language` (package C6's)
//! translated each line; here the caller's translation is given (`tr`, the English as it is
//! where there is none) and a pattern's `%d`s are filled in here (`fill`).

use sim::ticks::Ticks;

/// One player of a room's roster.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    pub name: String,
    pub host: bool,
    pub bot: bool,
    pub watching: bool,
}

impl Player {
    pub fn new(name: &str, host: bool, bot: bool, watching: bool) -> Player {
        Player {
            name: name.to_owned(),
            host,
            bot,
            watching,
        }
    }
}

/// A room's roster as its players are told it (the Unity sim's `Net.RoomRoster`).
#[derive(Clone, Debug, PartialEq)]
pub struct RoomRoster {
    pub code: String,
    pub playing: bool,
    pub quick: bool,
    /// How many ticks till a quick game starts.
    pub starts_in: i64,
    pub players: Vec<Player>,
    /// The receiving player's place in players; -1 when not known.
    pub you: i32,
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
    pub(crate) fn seated(&self) -> Vec<&Player> {
        self.players.iter().filter(|p| !p.watching).collect()
    }
}

/// When a roster's waiting quick game starts, in milliseconds on the clock that heard the
/// roster at heard_ms; -1 for a room that starts nothing on its own, or whose match is on.
pub fn quick_ends_ms(roster: Option<&RoomRoster>, heard_ms: i64) -> i64 {
    match roster {
        Some(roster) if roster.quick && !roster.playing => {
            heard_ms + (Ticks::to_seconds(roster.starts_in as i32) * 1000.0) as i64
        }
        _ => -1,
    }
}

/// The whole seconds from now to an end, none once it has passed.
pub fn seconds_until(ends_ms: i64, now_ms: i64) -> i32 {
    let left = ends_ms - now_ms;
    if left <= 0 {
        0
    } else {
        ((left + 999) / 1000) as i32
    }
}

/// A pattern's `%d`s filled with whole numbers in order, `%%` a percent sign (Unity's
/// `Language.Format`, for the patterns these words use).
pub fn fill(pattern: &str, numbers: &[i64]) -> String {
    let mut text = String::with_capacity(pattern.len() + 16);
    let mut next = numbers.iter();
    let mut chars = pattern.chars().peekable();
    while let Some(glyph) = chars.next() {
        match (glyph, chars.peek()) {
            ('%', Some('%')) => {
                text.push('%');
                chars.next();
            }
            ('%', Some('d')) => {
                if let Some(number) = next.next() {
                    text.push_str(&number.to_string());
                }
                chars.next();
            }
            _ => text.push(glyph),
        }
    }
    text
}

/// What the room waits for: ended when the match it shows as on is the one this player just
/// saw end, begun when it is this player's next, being made; a quick game's seconds left, or -1
/// for none. Each line in the language tr turns it into.
pub fn status(
    roster: &RoomRoster,
    ended: bool,
    begun: bool,
    seconds_left: i32,
    tr: &dyn Fn(&str) -> String,
) -> String {
    let nobody_plays = roster.seated().is_empty();
    let mut said = if ended {
        tr("That match is over: the room opens again in a moment.")
    } else if begun {
        tr("The match begins: it shows in a moment.")
    } else if roster.playing {
        tr("A match is on in this room: it waits for that one to end.")
    } else if nobody_plays {
        tr("Everyone here watches: someone has to play.")
    } else if roster.quick && seconds_left > 0 {
        fill(
            &tr("Quick game: it starts in %d s with everyone aboard. Bots take the rest."),
            &[seconds_left as i64],
        )
    } else if roster.quick {
        tr("Quick game: starting…")
    } else if roster.you_host() {
        tr("You host: start when everyone is aboard. Bots take the empty seats.")
    } else {
        tr("Waiting for the host to start.")
    };

    if roster.you_watch() && !roster.playing && !nobody_plays {
        said += &tr(" You watch: you take no seat.");
    }

    said
}

/// The count of the room's seats held by players, as its list heads it.
pub fn aboard(players: i32, seats: i32, tr: &dyn Fn(&str) -> String) -> String {
    fill(&tr("Aboard · %d of %d"), &[players as i64, seats as i64])
}

/// No translation: the English as it is.
pub fn english(line: &str) -> String {
    line.to_owned()
}
