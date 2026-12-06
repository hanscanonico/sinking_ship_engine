//! What the knockout feed says (the Unity game's FeedText; the Godot game's
//! KnockoutFeed.feed_line and its bonus lines): a line for a seat going out, one for a bonus
//! coming aboard and one for a bonus taken; "You" for the own seat.

use sim::bonus_kind::BonusKind;
use sim::player_state::Cause;

use crate::f;
use crate::language::Language;

/// The line for a seat going out by a cause: into the sea, with the seat whose shove sent
/// it as credit, or -1 — or down with her, whoever shoved it last; one whose breath ran out
/// under the water drowned, unless a shove has the credit; one no shove sent, out aboard,
/// went into no sea: the cold got it. The own seat is said as "You"; -1 for a watcher.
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
