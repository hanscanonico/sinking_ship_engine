//! What the Unity version's `Assets/Game` worked out without Unity: her meshes from her
//! layout, and later her fittings, lamps, water and the people on her (`docs/client-plan.md`).
//! Engine-free: it depends on the sim and `glam`, never on `shoal/*`; `game/client` turns
//! what it makes into draw items.

// Ports keep the C# loops over indices that walk several arrays at once.
#![allow(clippy::needless_range_loop)]

pub mod axes;
pub mod bake_hold;
pub mod boat_fittings;
pub mod body_run;
pub mod bodywork;
pub mod brawl_marks;
pub mod broken_glass;
pub mod cell_shapes;
pub mod cell_slosh;
pub mod collapse_planner;
pub mod cornices;
pub mod cover;
pub mod deck_fittings;
pub mod deck_furniture;
pub mod deck_lids;
pub mod deckhead_beams;
pub mod door_fittings;
pub mod drawn_apart;
pub mod eaves;
pub mod end_deck;
pub mod eye_water;
pub mod failure_planner;
pub mod fittings;
pub mod flotsam;
pub mod front_mask;
pub mod furniture_fittings;
pub mod furniture_kind;
pub mod fx_cue;
pub mod fx_pieces;
pub mod gash_planner;
pub mod gear_fittings;
pub mod head_knee;
pub mod hold_fittings;
pub mod house_trim;
pub mod hull_drawing;
pub mod hull_shape;
pub mod iceberg;
pub mod iceberg_planner;
pub mod inner_pours;
pub mod inner_water;
pub mod lamp_fittings;
pub mod lens_drops;
pub mod lettering;
pub mod lower_fittings;
pub mod machinery;
pub mod machinery_fittings;
pub mod mast_fittings;
pub mod mesh_builder;
pub mod mesh_share;
pub mod neighbourhood;
pub mod paint;
pub mod pocket_plan;
pub mod port_fittings;
pub mod pour_plan;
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
pub mod sea_planner;
pub mod shell_lining;
pub mod ship_drawing;
pub mod ship_fittings;
pub mod sign_font;
pub mod sinking_fx;
pub mod skirt_hang;
pub mod stair_fittings;
pub mod swim_veil;
pub mod vent_fittings;
pub mod waist_lids;

pub use mesh_builder::{Chunk, DrawVertex, MeshBuilder};
pub use paint::{Finish, Lining, ShipPaint};
