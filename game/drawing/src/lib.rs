//! What the Unity version's `Assets/Game` worked out without Unity: her meshes from her
//! layout, and later her fittings, lamps, water and the people on her (`docs/client-plan.md`).
//! Engine-free: it depends on the sim and `glam`, never on `shoal/*`; `game/client` turns
//! what it makes into draw items.

// Ports keep the C# loops over indices that walk several arrays at once.
#![allow(clippy::needless_range_loop)]

pub mod axes;
pub mod body_run;
pub mod bodywork;
pub mod cell_shapes;
pub mod cornices;
pub mod cover;
pub mod deck_lids;
pub mod deckhead_beams;
pub mod drawn_apart;
pub mod eaves;
pub mod end_deck;
pub mod front_mask;
pub mod head_knee;
pub mod house_trim;
pub mod hull_drawing;
pub mod hull_shape;
pub mod lettering;
pub mod mesh_builder;
pub mod mesh_share;
pub mod neighbourhood;
pub mod paint;
pub mod railing_remains;
pub mod room_kind;
pub mod room_kinds;
pub mod room_lining;
pub mod room_sides;
pub mod room_space;
pub mod room_text;
pub mod room_walls;
pub mod sail_rig;
pub mod shell_lining;
pub mod ship_drawing;
pub mod sign_font;
pub mod skirt_hang;
pub mod stair_fittings;
pub mod waist_lids;

pub use mesh_builder::{Chunk, DrawVertex, MeshBuilder};
pub use paint::{Finish, Lining, ShipPaint};
