//! A room on a server as its players wait in it (the Unity game's RoomScreen, ADR 0120): its
//! code, large, who is aboard seat by seat (host, "you", bots in the empty seats, watchers), its
//! line, its match as chosen (the host's to change), and Start, Watch, Leave room.

// The host's Start asks once per showing (a new roster or a refusal is the server's answer);
// pressed while the match just ended still lingers, it is asked as the room opens. Every name
// in it is another player's typing, shown as it is, never translated.

use net::RoomRoster;

use crate::language::Language;
use crate::main_menu::MenuInput;
use crate::room_text;

/// A press on the room screen.
#[derive(Clone, Debug, PartialEq)]
pub enum RoomInput {
    /// Start the match (the host's).
    Start,
    /// One of the match's choices changed, as on the offline menu (the host's).
    Choose(MenuInput),
    /// Watch without a seat, or play.
    Watch(bool),
    /// Leave the room.
    Leave,
}

/// How the session's room stands this frame, as the room screen reads it.
#[derive(Clone, Copy, Debug)]
pub struct RoomShown<'a> {
    /// The room as its roster last came.
    pub roster: &'a RoomRoster,
    /// Counts the rosters come: a new one is the server's answer.
    pub serial: u64,
    /// A refusal heard in the room, in the language; "" for none.
    pub note: &'a str,
    /// The player came back from the results of the match the room still shows as on.
    pub just_ended: bool,
    /// This player's next match has begun and is being made.
    pub beginning: bool,
    /// When the roster came, and now, on the session's clock in milliseconds.
    pub heard_ms: i64,
    /// See [`RoomShown::heard_ms`].
    pub now_ms: i64,
}

/// One line of the room's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRow {
    /// The seat's number, or "·" for a watcher.
    pub lead: String,
    /// The player's name as typed, or "A bot takes this seat".
    pub name: String,
    /// The row is this player's.
    pub you: bool,
    /// The row is an empty seat's, a bot's to take.
    pub bot: bool,
    /// Its tags: "gone · a bot plays", "host", "you", "watching", each with whether it is
    /// drawn as the host's (gold).
    pub tags: Vec<(String, bool)>,
}

/// What the room screen shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomModel {
    /// "Your room".
    pub title: String,
    /// The room's code, and what it is for.
    pub code: String,
    /// See [`RoomModel::code`].
    pub code_hint: String,
    /// What the room waits for (`room_text::status`).
    pub status: String,
    /// A refusal heard in the room, "" for none.
    pub note: String,
    /// "Aboard · n of m".
    pub aboard: String,
    /// Every seat, then every watcher.
    pub rows: Vec<RoomRow>,
    /// Start's words ("Start", or "Starting…" once asked) and whether it may be pressed.
    pub start: String,
    /// See [`RoomModel::start`].
    pub start_enabled: bool,
    /// Whether this player watches, and whether that may change now.
    pub watching: bool,
    /// See [`RoomModel::watching`].
    pub watch_enabled: bool,
    /// The room's match as chosen, a line a choice (`room_text::choices`).
    pub choices: Vec<(String, String)>,
    /// Whether this player may change them: a private room's host while it waits.
    pub choosing: bool,
}

/// The room screen's own state: whether the host's Start has been asked, or waits for the
/// room to open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomScreen {
    asked: bool,
    queued: bool,
    /// The roster's serial and the note last shown.
    shown: Option<(u64, String)>,
}

impl RoomScreen {
    /// A screen not shown yet.
    pub fn new() -> RoomScreen {
        RoomScreen::default()
    }

    /// What the room shows this frame, and whether a Start queued while the last match ended
    /// is to be asked now (the room has opened).
    pub fn show(&mut self, shown: &RoomShown, lang: &Language) -> (RoomModel, bool) {
        let roster = shown.roster;
        let ended = shown.just_ended && roster.playing;
        let mark = (shown.serial, shown.note.to_string());
        if self.shown.as_ref() != Some(&mark) {
            // A new roster, or a refusal, is the server's answer: the host may ask again.
            self.asked = false;
            self.shown = Some(mark);
        }
        let start_now = self.queued && !roster.playing && roster.you_host();
        self.queued = self.queued && ended && roster.you_host();
        if start_now {
            self.asked = true;
        }
        let begun = shown.beginning && !ended;
        let ends = room_text::quick_ends_ms(Some(roster), shown.heard_ms);
        let left = if ends >= 0 {
            room_text::seconds_until(ends, shown.now_ms)
        } else {
            -1
        };
        let nobody_plays = roster.seated().is_empty();
        let model = RoomModel {
            title: lang.t("Your room"),
            code: roster.code.clone(),
            code_hint: lang.t("Friends join with this code"),
            status: room_text::status(roster, ended, begun, left, lang),
            note: shown.note.to_string(),
            aboard: String::new(),
            rows: Vec::new(),
            start: lang.t(if self.queued || self.asked {
                "Starting…"
            } else {
                "Start"
            }),
            start_enabled: !(roster.playing && !ended)
                && roster.you_host()
                && !self.queued
                && !self.asked
                && !nobody_plays,
            watching: roster.you_watch(),
            watch_enabled: !roster.playing,
            choices: room_text::choices(&roster.choices, lang),
            choosing: roster.you_host() && !roster.quick && !roster.playing,
        };
        (rows(model, roster, roster.choices.seats, lang), start_now)
    }

    /// Start pressed: whether to ask the server now. Once per showing, the host's alone, never
    /// while a match is on; while the one just ended still lingers it waits for the room to open.
    pub fn start(&mut self, roster: &RoomRoster, just_ended: bool) -> bool {
        if !roster.you_host() || self.asked {
            return false;
        }
        let ended = just_ended && roster.playing;
        if roster.playing && !ended {
            return false;
        }
        self.asked = true;
        if roster.playing {
            self.queued = true;
            return false;
        }
        true
    }
}

/// The model with every seat of the match a line (the players in seat order, then the bots'),
/// and after them a line for each who watches.
fn rows(mut model: RoomModel, roster: &RoomRoster, seats: i32, lang: &Language) -> RoomModel {
    let seated = roster.seated();
    let players = seated.len().min(usize::try_from(seats).unwrap_or(0));
    model.aboard = room_text::aboard(players as i32, seats, lang);
    let you = usize::try_from(roster.you).ok();
    let row = |lead: String, at: usize, watching: bool| {
        let player = &roster.players[at];
        let is_you = you == Some(at);
        let mut tags = Vec::new();
        if player.bot {
            tags.push((lang.t("gone · a bot plays"), false));
        }
        if player.host {
            tags.push((lang.t("host"), true));
        }
        if is_you {
            tags.push((lang.t("you"), true));
        }
        if watching {
            tags.push((lang.t("watching"), false));
        }
        RoomRow {
            lead,
            name: player.name.clone(),
            you: is_you,
            bot: false,
            tags,
        }
    };
    let seated_at: Vec<usize> = (0..roster.players.len())
        .filter(|at| !roster.players[*at].watching)
        .collect();
    for seat in 0..usize::try_from(seats).unwrap_or(0) {
        let lead = (seat + 1).to_string();
        model
            .rows
            .push(match seated_at.get(seat).filter(|_| seat < players) {
                Some(at) => row(lead, *at, false),
                None => RoomRow {
                    lead,
                    name: lang.t("A bot takes this seat"),
                    you: false,
                    bot: true,
                    tags: Vec::new(),
                },
            });
    }
    for at in (0..roster.players.len()).filter(|at| roster.players[*at].watching) {
        model.rows.push(row("·".to_string(), at, true));
    }
    model
}
