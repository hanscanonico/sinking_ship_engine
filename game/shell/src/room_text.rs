//! What a room on a server says while its players wait, from its roster (the Unity RoomText).

use drawing::dusk;
use net::room_choices::{RoomChoices, TIMES};
use net::RoomRoster;
use sim::ticks::Ticks;

use crate::language::Language;
use crate::menu_text;

pub const MATCH: &str = "The match";
pub const STEADY: &str = "Steady sinking";
pub const NO_BONUSES: &str = "No bonuses";

/// On the clock that heard the roster at `heard_ms`; -1 where nothing starts on its own.
pub fn quick_ends_ms(roster: Option<&RoomRoster>, heard_ms: i64) -> i64 {
    match roster {
        Some(roster) if roster.quick && !roster.playing => {
            let ticks = i32::try_from(roster.starts_in).unwrap_or(i32::MAX);
            heard_ms + (Ticks::to_seconds(ticks) * 1000.0) as i64
        }
        _ => -1,
    }
}

pub fn seconds_until(ends_ms: i64, now_ms: i64) -> i32 {
    let left = ends_ms - now_ms;
    if left <= 0 {
        0
    } else {
        i32::try_from((left + 999) / 1000).unwrap_or(i32::MAX)
    }
}

/// `ended`: the match shown as on is the one this player just saw end; `seconds_left` -1 for none.
pub fn status(
    roster: &RoomRoster,
    ended: bool,
    begun: bool,
    seconds_left: i32,
    lang: &Language,
) -> String {
    let nobody_plays = roster.seated().is_empty();
    let mut said = if ended {
        lang.t("That match is over: the room opens again in a moment.")
    } else if begun {
        lang.t("The match begins: it shows in a moment.")
    } else if roster.playing {
        lang.t("A match is on in this room: it waits for that one to end.")
    } else if nobody_plays {
        lang.t("Everyone here watches: someone has to play.")
    } else if roster.quick && seconds_left > 0 {
        crate::f!(
            lang,
            "Quick game: it starts in %d s with everyone aboard. Bots take the rest.",
            seconds_left
        )
    } else if roster.quick {
        lang.t("Quick game: starting…")
    } else if roster.you_host() {
        lang.t("You host: start when everyone is aboard. Bots take the empty seats.")
    } else {
        lang.t("Waiting for the host to start.")
    };

    if roster.you_watch() && !roster.playing && !nobody_plays {
        said += &lang.t(" You watch: you take no seat.");
    }

    said
}

pub fn aboard(players: i32, seats: i32, lang: &Language) -> String {
    crate::f!(lang, "Aboard · %d of %d", players, seats)
}

/// Other players' names are their typing, never translated (OnlineSession.SeatNames).
pub fn seat_names(lang: &Language, seats: i32, seat: i32, players: &[String]) -> Vec<String> {
    (0..seats.max(0))
        .map(|each| {
            if each == seat {
                lang.t("You")
            } else {
                match players.get(each as usize) {
                    Some(name) => name.clone(),
                    None => crate::f!(lang, "Bot %d", each),
                }
            }
        })
        .collect()
}

/// A line a choice: its name, what it is.
pub fn choices(choices: &RoomChoices, lang: &Language) -> Vec<(String, String)> {
    let mut lines = vec![(lang.t("Ship"), menu_text::shown(lang, &choices.ship))];
    if !choices.scenario.is_empty() {
        lines.push((
            lang.t("Scenario"),
            menu_text::shown(lang, &choices.scenario),
        ));
    }
    let time = TIMES
        .iter()
        .position(|code| *code == choices.time)
        .map_or_else(|| choices.time.clone(), |at| lang.t(dusk::NAMES[at]));
    let pace = lang.t(if choices.fast { "Fast sinking" } else { STEADY });
    let bonuses = lang.t(if choices.bonuses {
        "Bonuses"
    } else {
        NO_BONUSES
    });
    lines.extend([
        (lang.t("Seats"), choices.seats.to_string()),
        (lang.t("Bots"), menu_text::shown(lang, &choices.bot_tier)),
        (lang.t("Time of day"), time),
        (lang.t("Rules"), format!("{pace} · {bonuses}")),
    ]);
    lines
}
