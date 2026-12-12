//! Which move a figure shows, read off one seat's snapshot entry (D5; Unity's `FigureMoves`):
//! a pose for a state the sim already decided, and nothing fed back. The Godot game's
//! BrawlerAnimation.

use crate::figure_move::FigureMove;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::snapshot_field::{field, Snapshot};

/// Speeds across the deck, m/s, under which the feet stand, and a swimmer treads water.
pub(crate) const WALK_FROM: f64 = 0.4;
pub(crate) const SWIM_FROM: f64 = 0.5;

/// Seconds a landing is shown for, by a body that came down standing.
pub(crate) const LAND_SECONDS: f32 = 0.3;

/// The move for a seat's snapshot entry, moving at a speed across the deck — in a crawl space
/// a crawl whatever it does there. On its feet it is Idle whatever its speed: `SeatFigure`
/// makes a walk or a run of that by how fast it goes.
pub fn of(entry: &Snapshot, speed: f64, crawling: bool) -> FigureMove {
    // Hanging by a railing or a deck edge, or pulling itself up it, it climbs (ADR 0106).
    if field(entry, "hang").as_i32() != 0 {
        return FigureMove::Climb;
    }

    let body = PlayerBody::from_i32(field(entry, "state").as_i32());
    if body == Some(PlayerBody::Airborne) {
        // A jump springs up off the ground and falls like any fall once it tops out.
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

    // Scrambling up a face too steep to stand on, on hands and feet (ADR 0106).
    if field(entry, "scrambling").as_bool() {
        return FigureMove::Crawl;
    }

    FigureMove::Idle
}

/// Seconds the move before fades out as this one comes in: a shove snaps into its pose so the
/// telegraph lands on its tick, a stagger is at once.
pub fn blend(figure_move: FigureMove) -> f32 {
    match figure_move {
        FigureMove::Windup | FigureMove::Shove | FigureMove::Jump => 0.06,
        FigureMove::Stagger => 0.05,
        FigureMove::Brace | FigureMove::Land => 0.1,
        FigureMove::Fall | FigureMove::Climb => 0.15,
        _ => 0.2,
    }
}

/// Whether a move's clip plays once and holds its end, and is not gone round.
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
