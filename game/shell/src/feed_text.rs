//! What the knockout feed says (the Unity game's FeedText; the Godot KnockoutFeed; ADR 0105, 0112).

use sim::bonus_kind::BonusKind;
use sim::player_state::Cause;

use crate::f;
use crate::language::Language;

/// `credit` -1 for no shove (out aboard: the cold got it); `own_seat` -1 for a watcher.
pub fn out(
    lang: &Language,
    names: &[String],
    out_seat: i32,
    credit: i32,
    own_seat: i32,
    cause: Cause,
    aboard: bool,
) -> String {
    let own_out = out_seat == own_seat;
    let name = |seat: i32| names[seat as usize].as_str();
    if cause == Cause::WithHer {
        return if own_out {
            lang.t("You went down with her")
        } else {
            f!(lang, "%s went down with her", name(out_seat))
        };
    }
    if cause == Cause::Drowned && credit < 0 {
        return if own_out {
            lang.t("You drowned")
        } else {
            f!(lang, "%s drowned", name(out_seat))
        };
    }
    if credit < 0 && aboard {
        return if own_out {
            lang.t("The cold got you")
        } else {
            f!(lang, "The cold got %s", name(out_seat))
        };
    }
    if credit < 0 {
        return if own_out {
            lang.t("You went into the sea")
        } else {
            f!(lang, "%s went into the sea", name(out_seat))
        };
    }
    if own_out {
        return f!(lang, "%s shoved you into the sea", name(credit));
    }
    if credit == own_seat {
        f!(lang, "You shoved %s into the sea", name(out_seat))
    } else {
        f!(
            lang,
            "%s shoved %s into the sea",
            name(credit),
            name(out_seat)
        )
    }
}

/// `room` as her layout names it.
pub fn came(lang: &Language, kind: &BonusKind, room: &str) -> String {
    f!(lang, "%s: %s", lang.t(&kind.title), lang.titled(room))
}

pub fn taken(
    lang: &Language,
    names: &[String],
    seat: i32,
    own_seat: i32,
    kind: &BonusKind,
) -> String {
    let title = lang.t(&kind.title);
    if seat == own_seat {
        f!(lang, "You took %s", title)
    } else {
        f!(lang, "%s took %s", &names[seat as usize], title)
    }
}

/// On her open decks, spilled, afloat: no room to name.
pub fn came_loose(lang: &Language, kind: &BonusKind) -> String {
    f!(lang, "%s is up for grabs", lang.t(&kind.title))
}

/// As play begins, of those lying in her low rooms (ADR 0610).
pub fn below(lang: &Language) -> String {
    lang.t("Bonuses lie below, until the water takes them")
}

/// Each case's words are its own, for the translations.
enum Told<'a> {
    ToYou { by: &'a str },
    ByYou { to: &'a str },
    Between { by: &'a str, to: &'a str },
}

fn told<'a>(names: &'a [String], to: i32, by: i32, own_seat: i32) -> Told<'a> {
    let name = |seat: i32| names[seat as usize].as_str();
    if to == own_seat {
        Told::ToYou { by: name(by) }
    } else if by == own_seat {
        Told::ByYou { to: name(to) }
    } else {
        Told::Between {
            by: name(by),
            to: name(to),
        }
    }
}

pub fn knocked_loose(
    lang: &Language,
    names: &[String],
    seat: i32,
    by: i32,
    own_seat: i32,
    kind: &BonusKind,
) -> String {
    let title = lang.t(&kind.title);
    match told(names, seat, by, own_seat) {
        Told::ToYou { by } => f!(lang, "%s knocked %s loose from you", by, title),
        Told::ByYou { to } => f!(lang, "You knocked %s loose from %s", title, to),
        Told::Between { by, to } => f!(lang, "%s knocked %s loose from %s", by, title, to),
    }
}

pub fn dropped(
    lang: &Language,
    names: &[String],
    seat: i32,
    own_seat: i32,
    kind: &BonusKind,
) -> String {
    let title = lang.t(&kind.title);
    if seat == own_seat {
        f!(lang, "You dropped %s", title)
    } else {
        f!(lang, "%s dropped %s", &names[seat as usize], title)
    }
}

/// ADR 0109.
pub fn tackled(lang: &Language, names: &[String], seat: i32, by: i32, own_seat: i32) -> String {
    match told(names, seat, by, own_seat) {
        Told::ToYou { by } => f!(lang, "%s slide-tackled you", by),
        Told::ByYou { to } => f!(lang, "You slide-tackled %s", to),
        Told::Between { by, to } => f!(lang, "%s slide-tackled %s", by, to),
    }
}

/// A shove from a braced stance lands as a kick.
pub fn kicked(lang: &Language, names: &[String], kicker: i32, hit: i32, own_seat: i32) -> String {
    match told(names, hit, kicker, own_seat) {
        Told::ToYou { by } => f!(lang, "%s kicked you", by),
        Told::ByYou { to } => f!(lang, "You kicked %s", to),
        Told::Between { by, to } => f!(lang, "%s kicked %s", by, to),
    }
}

/// A swimmer's shove (Undertow).
pub fn pulled_in(lang: &Language, names: &[String], seat: i32, by: i32, own_seat: i32) -> String {
    match told(names, seat, by, own_seat) {
        Told::ToYou { by } => f!(lang, "%s dragged you toward the sea", by),
        Told::ByYou { to } => f!(lang, "You dragged %s toward the sea", to),
        Told::Between { by, to } => f!(lang, "%s dragged %s toward the sea", by, to),
    }
}
