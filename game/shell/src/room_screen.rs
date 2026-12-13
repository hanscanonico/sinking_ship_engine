//! A room on a server as its players wait in it (the Unity game's RoomScreen, ADR 0120).

use net::RoomRoster;

use crate::language::Language;
use crate::main_menu::MenuInput;
use crate::room_text;

#[derive(Clone, Debug, PartialEq)]
pub enum RoomInput {
    Start,
    Choose(MenuInput),
    /// True: watch without a seat.
    Watch(bool),
    Leave,
}

#[derive(Clone, Copy, Debug)]
pub struct RoomShown<'a> {
    pub roster: &'a RoomRoster,
    /// Counts the rosters: a new one is the server's answer.
    pub serial: u64,
    /// A refusal heard in the room, in the language; "" for none.
    pub note: &'a str,
    /// Back from the results of the match the room still shows as on.
    pub just_ended: bool,
    pub beginning: bool,
    /// When the roster came, on the session's clock.
    pub heard_ms: i64,
    pub now_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRow {
    /// The seat's number, or "·" for a watcher.
    pub lead: String,
    pub name: String,
    pub you: bool,
    pub bot: bool,
    /// Each with whether it is drawn as the host's (gold).
    pub tags: Vec<(String, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomModel {
    pub title: String,
    pub code: String,
    pub code_hint: String,
    pub status: String,
    pub note: String,
    pub aboard: String,
    /// Every seat, then every watcher.
    pub rows: Vec<RoomRow>,
    /// "Start", or "Starting…" once asked.
    pub start: String,
    pub start_enabled: bool,
    pub watching: bool,
    pub watch_enabled: bool,
    pub choices: Vec<(String, String)>,
    /// A private room's host while it waits.
    pub choosing: bool,
}

/// Whether the host's Start has been asked, or waits for the room to open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomScreen {
    asked: bool,
    queued: bool,
    /// The roster's serial and the note last shown.
    shown: Option<(u64, String)>,
}

impl RoomScreen {
    pub fn new() -> RoomScreen {
        RoomScreen::default()
    }

    /// The model, and whether a Start queued while the last match ended is to be asked now.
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

    /// Whether to ask now: once per showing; while the match just ended lingers, as the room opens.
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
