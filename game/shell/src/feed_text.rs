//! What the knockout feed says (the Unity game's FeedText; the Godot game's KnockoutFeed.feed_line
//! and its bonus lines): a line for a seat going out, for a bonus coming, taken, knocked loose or
//! dropped (ADR 0105), for a tackle, a kick or a pull (ADR 0112); "You" for the own seat.

use sim::bonus_kind::BonusKind;
use sim::player_state::Cause;

use crate::f;
use crate::language::Language;

/// The line for a seat going out by a cause, `credit` the seat whose shove sent it (or -1);
/// out aboard with no shove, the cold got it. The own seat is said as "You"; -1 for a watcher.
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

/// A bonus come aboard: its kind's title, and the room its spot lies in, as her layout names it.
pub fn came(lang: &Language, kind: &BonusKind, room: &str) -> String {
    f!(lang, "%s: %s", lang.t(&kind.title), lang.titled(room))
}

/// A bonus taken by a seat; "You" for the own seat.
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

/// A bonus come loose — on her open decks, spilled, afloat — with no room to name.
pub fn came_loose(lang: &Language, kind: &BonusKind) -> String {
    f!(lang, "%s is up for grabs", lang.t(&kind.title))
}

/// A bonus a seat's shove knocked out of another's hands; "You" for the own seat.
pub fn knocked_loose(
    lang: &Language,
    names: &[String],
    seat: i32,
    by: i32,
    own_seat: i32,
    kind: &BonusKind,
) -> String {
    let title = lang.t(&kind.title);
    let name = |seat: i32| names[seat as usize].as_str();
    if seat == own_seat {
        f!(lang, "%s knocked %s loose from you", name(by), title)
    } else if by == own_seat {
        f!(lang, "You knocked %s loose from %s", title, name(seat))
    } else {
        f!(
            lang,
            "%s knocked %s loose from %s",
            name(by),
            title,
            name(seat)
        )
    }
}

/// A bonus a seat going out dropped; "You" for the own seat.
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

/// A slide tackle that knocked `seat` over, `by` the tackler (ADR 0109); "You" for the own seat.
pub fn tackled(lang: &Language, names: &[String], seat: i32, by: i32, own_seat: i32) -> String {
    let name = |seat: i32| names[seat as usize].as_str();
    if seat == own_seat {
        f!(lang, "%s slide-tackled you", name(by))
    } else if by == own_seat {
        f!(lang, "You slide-tackled %s", name(seat))
    } else {
        f!(lang, "%s slide-tackled %s", name(by), name(seat))
    }
}

/// A shove from a braced stance that landed as a kick, `kicker`'s on `hit`; "You" for the own
/// seat.
pub fn kicked(lang: &Language, names: &[String], kicker: i32, hit: i32, own_seat: i32) -> String {
    let name = |seat: i32| names[seat as usize].as_str();
    if hit == own_seat {
        f!(lang, "%s kicked you", name(kicker))
    } else if kicker == own_seat {
        f!(lang, "You kicked %s", name(hit))
    } else {
        f!(lang, "%s kicked %s", name(kicker), name(hit))
    }
}

/// A swimmer's shove that pulled `seat` toward the sea, `by` the swimmer (Undertow); "You" for
/// the own seat.
pub fn pulled_in(lang: &Language, names: &[String], seat: i32, by: i32, own_seat: i32) -> String {
    let name = |seat: i32| names[seat as usize].as_str();
    if seat == own_seat {
        f!(lang, "%s dragged you toward the sea", name(by))
    } else if by == own_seat {
        f!(lang, "You dragged %s toward the sea", name(seat))
    } else {
        f!(lang, "%s dragged %s toward the sea", name(by), name(seat))
    }
}
