//! What the Unity version's `Assets/Game` worked out without Unity: her meshes from her
//! layout, and later her fittings, lamps, water and the people on her (`docs/client-plan.md`).
//! Engine-free: it depends on the sim and `glam`, never on `shoal/*`; `game/client` turns
//! what it makes into draw items.

// Ports keep the C# loops over indices that walk several arrays at once.
#![allow(clippy::needless_range_loop)]

pub mod axes;
pub mod boat_fittings;
pub mod body_run;
pub mod bodywork;
pub mod cell_shapes;
pub mod cornices;
pub mod cover;
pub mod deck_fittings;
pub mod deck_furniture;
pub mod deck_lids;
pub mod deck_light_places;
pub mod deck_lights;
pub mod deckhead_beams;
pub mod door_fittings;
pub mod drawn_apart;
pub mod dusk;
pub mod eaves;
pub mod end_deck;
pub mod eye_fill;
pub mod eye_reflection;
pub mod fittings;
pub mod front_mask;
pub mod furnace_fires;
pub mod furniture_fittings;
pub mod furniture_kind;
pub mod gear_fittings;
pub mod graphics_quality;
pub mod head_knee;
pub mod hold_fittings;
pub mod house_trim;
pub mod hull_drawing;
pub mod hull_shape;
pub mod lamp_fittings;
pub mod lamp_places;
pub mod lamp_swing;
pub mod lettering;
pub mod lit_panes;
pub mod lower_fittings;
pub mod machinery;
pub mod machinery_fittings;
pub mod mast_fittings;
pub mod mesh_builder;
pub mod mesh_share;
pub mod neighbourhood;
pub mod paint;
pub mod port_fittings;
pub mod railing_remains;
pub mod room_furniture;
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
pub mod ship_fittings;
pub mod ship_lamps;
pub mod sign_font;
pub mod skirt_hang;
pub mod stair_fittings;
pub mod vent_fittings;
pub mod waist_lids;
pub mod wetness;
pub mod window_daylight;

pub use mesh_builder::{Chunk, DrawVertex, MeshBuilder};
pub use paint::{Finish, Lining, ShipPaint};
