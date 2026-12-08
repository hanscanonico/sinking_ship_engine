//! Deterministic 30 Hz match simulation ported from the Godot game's core/, engine-free.
//!
//! A file-for-file translation of the Unity port's C# sim (docs/porting.md): one module per
//! C# file, the C# type names kept, members in snake_case. The C# `Data/`, `Sinking/` and
//! `Ai/` folders are the `data`, `sinking` and `ai` modules. Who owns what, and how C#'s
//! shared references are held, is docs/sim-architecture.md; what is left to port and who
//! ports it is docs/port-plan.md.

// TODO: remove once the port is complete (docs/port-plan.md): the skeleton's `todo!()`
// bodies leave parameters, fields and private items unused.
#![allow(
    dead_code,
    unused_variables,
    unused_imports,
    clippy::too_many_arguments,
    clippy::ptr_arg,
    clippy::new_without_default,
    clippy::should_implement_trait,
    clippy::approx_constant
)]

pub mod ai;
pub mod data;
pub mod sinking;

pub mod aabb;
pub mod air_vents;
pub mod basis;
pub mod body_headroom;
pub mod body_hold;
pub mod body_water;
pub mod bonus_kind;
pub mod bonus_plan;
pub mod bonus_rules;
pub mod bonus_state;
pub mod brawl_rules;
pub mod byte_cursor;
pub mod crowd;
pub mod currents;
pub mod door_leaves;
pub mod exact_math;
pub mod eye_clearance;
pub mod faces;
pub mod fallen_funnels;
pub mod falls;
pub mod fleet;
pub mod floor_clearances;
pub mod funnel_fall;
pub mod funnel_rest;
pub mod geometry2d;
pub mod godot_hash;
pub mod grab_reach;
pub mod hazards;
pub mod index_rules;
pub mod input_frame;
pub mod input_log;
pub mod input_source;
pub mod match_args;
pub mod match_choices;
pub mod match_config;
pub mod match_jump;
pub mod match_rules;
pub mod match_runner;
pub mod match_sim;
pub mod match_state;
pub mod match_stats;
pub mod match_transcript;
pub mod match_verdict;
pub mod movement;
pub mod obstacle_contacts;
pub mod pieces;
pub mod plane_shapes;
pub mod player_state;
pub mod prop_kind;
pub mod prop_kinds;
pub mod prop_stands;
pub mod prop_state;
pub mod quat;
pub mod rail_contacts;
pub mod rect2;
pub mod replay_clock;
pub mod replay_file;
pub mod replay_input_source;
pub mod replay_listing;
pub mod replay_names;
pub mod replay_rules;
pub mod replay_timeline;
pub mod room_index;
pub mod seat_rules;
pub mod seed_streams;
pub mod shape_stock;
pub mod shape_warmer;
pub mod shared;
pub mod ship_blocker;
pub mod ship_bonus_spot;
pub mod ship_ladder;
pub mod ship_layout;
pub mod ship_platform;
pub mod ship_pose;
pub mod ship_prop;
pub mod ship_railing;
pub mod ship_ramp;
pub mod ship_room;
pub mod shove_resolver;
pub mod sim_event;
pub mod sim_math;
pub mod sim_rng;
pub mod sim_text;
pub mod sink_event;
pub mod sink_keyframe;
pub mod sink_scenario;
pub mod sink_schedule;
pub mod snapshot_digest;
pub mod snapshot_field;
pub mod spatial_index;
pub mod spectate_order;
pub mod spread;
pub mod still_points;
pub mod surfaces;
pub mod swim_meters;
pub mod ticks;
pub mod transform3d;
pub mod unsaved_attribute;
pub mod vec2;
pub mod vec2i;
pub mod vec3;
pub mod vec4;

pub use aabb::Aabb;
pub use air_vents::AirVents;
pub use basis::Basis;
pub use body_headroom::BodyHeadroom;
pub use body_hold::BodyHold;
pub use body_water::BodyWater;
pub use bonus_kind::BonusKind;
pub use bonus_plan::BonusPlan;
pub use bonus_rules::BonusRules;
pub use bonus_state::BonusState;
pub use brawl_rules::BrawlRules;
pub use byte_cursor::{ByteCursor, Variant};
pub use currents::Currents;
pub use door_leaves::DoorLeaves;
pub use exact_math::ExactMath;
pub use faces::Faces;
pub use fallen_funnels::FallenFunnels;
pub use falls::Falls;
pub use fleet::Fleet;
pub use floor_clearances::FloorClearances;
pub use funnel_fall::FunnelFall;
pub use funnel_rest::FunnelRest;
pub use geometry2d::Geometry2D;
pub use godot_hash::GodotHash;
pub use grab_reach::GrabReach;
pub use hazards::Hazards;
pub use index_rules::IndexRules;
pub use input_frame::InputFrame;
pub use input_log::InputLog;
pub use input_source::InputSource;
pub use match_choices::MatchChoices;
pub use match_config::MatchConfig;
pub use match_jump::MatchJump;
pub use match_rules::MatchRules;
pub use match_runner::MatchRunner;
pub use match_sim::MatchSim;
pub use match_state::MatchState;
pub use match_stats::MatchStats;
pub use match_transcript::MatchTranscript;
pub use match_verdict::MatchVerdict;
pub use movement::Movement;
pub use obstacle_contacts::ObstacleContacts;
pub use pieces::Pieces;
pub use plane_shapes::PlaneShapes;
pub use player_state::PlayerState;
pub use prop_kind::PropKind;
pub use prop_kinds::PropKinds;
pub use prop_stands::PropStands;
pub use prop_state::PropState;
pub use quat::Quat;
pub use rail_contacts::RailContacts;
pub use rect2::Rect2;
pub use replay_clock::ReplayClock;
pub use replay_file::ReplayFile;
pub use replay_input_source::ReplayInputSource;
pub use replay_listing::ReplayListing;
pub use replay_names::ReplayNames;
pub use replay_rules::ReplayRules;
pub use replay_timeline::ReplayTimeline;
pub use room_index::RoomIndex;
pub use seat_rules::SeatRules;
pub use seed_streams::SeedStreams;
pub use shape_stock::ShapeStock;
pub use shape_warmer::ShapeWarmer;
pub use shared::Shared;
pub use ship_blocker::ShipBlocker;
pub use ship_bonus_spot::ShipBonusSpot;
pub use ship_ladder::ShipLadder;
pub use ship_layout::ShipLayout;
pub use ship_platform::ShipPlatform;
pub use ship_pose::ShipPose;
pub use ship_prop::ShipProp;
pub use ship_railing::ShipRailing;
pub use ship_ramp::ShipRamp;
pub use ship_room::ShipRoom;
pub use shove_resolver::ShoveResolver;
pub use sim_event::SimEvent;
pub use sim_math::SimMath;
pub use sim_rng::SimRng;
pub use sim_text::SimText;
pub use sink_event::SinkEvent;
pub use sink_keyframe::SinkKeyframe;
pub use sink_scenario::SinkScenario;
pub use sink_schedule::SinkSchedule;
pub use snapshot_digest::SnapshotDigest;
pub use snapshot_field::{SnapValue, Snapshot, SnapshotField};
pub use spatial_index::SpatialIndex;
pub use spectate_order::SpectateOrder;
pub use still_points::StillPoints;
pub use surfaces::Surfaces;
pub use swim_meters::SwimMeters;
pub use ticks::Ticks;
pub use transform3d::Transform3D;
pub use vec2::Vec2;
pub use vec2i::Vec2i;
pub use vec3::Vec3;
pub use vec4::Vec4;
