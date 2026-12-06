//! What the Unity version's `Assets/Game` worked out without Unity: her meshes from her
//! layout, and later her fittings, lamps, water and the people on her (`docs/client-plan.md`).
//! Engine-free: it depends on the sim and `glam`, never on `shoal/*`; `game/client` turns
//! what it makes into draw items.

// Ports keep the C# loops over indices that walk several arrays at once.
#![allow(clippy::needless_range_loop)]

pub mod arm_move;
pub mod arm_pose;
pub mod arm_poses;
pub mod arms_job;
pub mod axes;
pub mod boat_fittings;
pub mod body_run;
pub mod bodywork;
pub mod cell_overlay;
pub mod cell_shapes;
pub mod charge_look;
pub mod cornices;
pub mod correction_smoother;
pub mod cover;
pub mod deck_fittings;
pub mod deck_furniture;
pub mod deck_lids;
pub mod deckhead_beams;
pub mod door_fittings;
pub mod drawn_apart;
pub mod eaves;
pub mod end_deck;
pub mod eye;
pub mod eye_hold;
pub mod far_cull;
pub mod figure_look;
pub mod figure_move;
pub mod figure_moves;
pub mod first_person_arms;
pub mod fittings;
pub mod free_camera;
pub mod front_mask;
pub mod furniture_fittings;
pub mod furniture_kind;
pub mod gear_fittings;
pub mod ghost_walk;
pub mod head_knee;
pub mod hold_fittings;
pub mod house_trim;
pub mod hull_drawing;
pub mod hull_shape;
pub mod lamp_fittings;
pub mod lettering;
pub mod loose_view;
pub mod lower_fittings;
pub mod machinery;
pub mod machinery_fittings;
pub mod mast_fittings;
pub mod mesh_builder;
pub mod mesh_share;
pub mod neighbourhood;
pub mod observer_camera;
pub mod paint;
pub mod port_fittings;
pub mod pose_parts;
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
pub mod seat_charge;
pub mod seat_figure;
pub mod seat_figures;
pub mod seat_marks;
pub mod seat_place;
pub mod shell_lining;
pub mod ship_drawing;
pub mod ship_fittings;
pub mod sign_font;
pub mod skirt_hang;
pub mod stair_fittings;
pub mod vent_fittings;
pub mod view_cameras;
pub mod view_kick;
pub mod waist_lids;

pub use mesh_builder::{Chunk, DrawVertex, MeshBuilder};
pub use paint::{Finish, Lining, ShipPaint};
