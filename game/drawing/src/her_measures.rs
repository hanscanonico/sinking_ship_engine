/// A deck's planks and the plating under them, together.
pub const DECK_THICKNESS: f32 = 0.1;

/// A blocker with a deck standing on it stops this far short of its top, so the deck shows.
pub const BLOCKER_SHORT: f32 = 0.06;

/// A box lower than this is deck gear (a hatch, a coaming, a bench), not a wall.
pub const GEAR_HEIGHT: f32 = 1.2;

/// How far inside her shell a corner that stood past it is drawn.
pub(crate) const SHELL_INSET: f32 = 0.08;

/// The least a face looks up or down to be a floor or a deckhead.
pub const LEVEL: f32 = 0.7;

/// How far under a deck a point must lie to be under it: a hand, so a well's bulwark is not.
pub(crate) const DECK_OVER: f64 = 0.1;

pub(crate) const RAIL_THICKNESS: f32 = 0.045;

pub const BOOT_ABOVE: f64 = 0.35;

/// Far along `u`, so a livery's lettering on her sides never falls on her flat stern (ADR 0038).
pub const TRANSOM_U: f32 = 1000.0;
