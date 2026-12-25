//! A figure's move from its snapshot entry, nothing fed back (D5; Unity's `FigureMoves`).

use crate::figure_move::FigureMove;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::snapshot_field::{field, Snapshot};

/// m/s across the deck, under which the feet stand, and a swimmer treads water.
pub(crate) const WALK_FROM: f64 = 0.4;
pub(crate) const SWIM_FROM: f64 = 0.5;

pub(crate) const LAND_SECONDS: f32 = 0.3;

/// Idle on its feet whatever its speed: `SeatFigure` makes a walk or a run of that.
pub fn of(entry: &Snapshot, speed: f64, crawling: bool) -> FigureMove {
    // Hanging by a railing or a deck edge, or pulling itself up it (ADR 0106).
    if field(entry, "hang").as_i32() != 0 {
        return FigureMove::Climb;
    }

    let body = PlayerBody::from_i32(field(entry, "state").as_i32());
    if body == Some(PlayerBody::Airborne) {
        // Falls like any fall once it tops out.
        return if field(entry, "jumped").as_bool() && field(entry, "vel").as_vec3().y > 0.0 {
            FigureMove::Jump
        } else {
            FigureMove::Fall
        };
    }

    if body == Some(PlayerBody::Swimming) {
        if field(entry, "climb").as_i32() > 0 {
            return FigureMove::Climb;
        }

        return if speed >= SWIM_FROM {
            FigureMove::Swim
        } else {
            FigureMove::Tread
        };
    }

    if crawling {
        return FigureMove::Crawl;
    }

    if field(entry, "stagger").as_i32() > 0 {
        return FigureMove::Stagger;
    }

    match PlayerAction::from_i32(field(entry, "action").as_i32()) {
        Some(PlayerAction::Windup) | Some(PlayerAction::Charge) => return FigureMove::Windup,
        Some(PlayerAction::Active) => return FigureMove::Shove,
        _ => {}
    }

    if field(entry, "bracing").as_bool() {
        return FigureMove::Brace;
    }

    // Up a face too steep to stand on, on hands and feet (ADR 0106).
    if field(entry, "scrambling").as_bool() {
        return FigureMove::Crawl;
    }

    FigureMove::Idle
}

/// Seconds; a shove snaps into its pose so the telegraph lands on its tick.
pub fn blend(figure_move: FigureMove) -> f32 {
    match figure_move {
        FigureMove::Windup | FigureMove::Shove | FigureMove::Jump => 0.06,
        FigureMove::Brace | FigureMove::Land => 0.1,
        // Its clip throws a head 0.9 m: come in within 0.1 s, it went 0.6 m of that in a 30th.
        FigureMove::Stagger => 0.3,
        FigureMove::Fall | FigureMove::Climb => 0.15,
        _ => 0.2,
    }
}

/// Arms and back only while the body goes on: its legs walk or run under it.
pub fn over_legs(figure_move: FigureMove) -> bool {
    matches!(
        figure_move,
        FigureMove::Windup | FigureMove::Shove | FigureMove::Brace | FigureMove::Stagger
    )
}

/// Played once, holding its end.
pub fn once(figure_move: FigureMove) -> bool {
    matches!(
        figure_move,
        FigureMove::Jump
            | FigureMove::Land
            | FigureMove::Stagger
            | FigureMove::Windup
            | FigureMove::Shove
    )
}
