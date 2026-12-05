//! A ship's meshes, generated from her ShipLayout and nothing else (Unity's `ShipDrawing`).

/// How many paints her body is drawn in (ShipPaint).
pub const PAINTS: usize = 24;

/// A deck's planks and the plating under them, together.
pub const DECK_THICKNESS: f32 = 0.1;

/// A blocker with a deck standing on it stops this far short of its top, so the deck shows (Decked).
pub const BLOCKER_SHORT: f32 = 0.06;

/// A blocker's box lower than this is deck gear — a hatch, a coaming, a bench — not a wall.
pub const GEAR_HEIGHT: f32 = 1.2;

/// A prop's box is this share of its radius to a side: a square within its circle.
pub const CRATE_SIDE: f64 = 0.85;
pub const LIFEBUOY: &str = "lifebuoy";

/// How far inside her shell a corner that stood past it is drawn.
pub const SHELL_INSET: f32 = 0.08;

pub const STEP_RISE: f32 = 0.2;
pub const TREAD_THICKNESS: f32 = 0.04;
pub const STRINGER_DEPTH: f32 = 0.25;
pub const RAIL_THICKNESS: f32 = 0.045;
pub const POST_SPACING: f32 = 1.5;

/// The share of a funnel's height, from its top, that is black.
pub const FUNNEL_TOP: f32 = 0.2;

/// A face looks this far up or down at the least to be a floor or a deckhead.
pub const LEVEL: f32 = 0.7;
pub const LADDER_THICKNESS: f32 = 0.05;
pub const RUNG_SPACING: f32 = 0.35;

/// How far a ladder hangs under its deck when her freeboard does not say.
pub const LADDER_DRAFT: f32 = 2.0;

/// A funnel is a cylinder at least this wide; a narrower one is a mast or a post.
pub const FUNNEL_RADIUS: f32 = 0.5;
