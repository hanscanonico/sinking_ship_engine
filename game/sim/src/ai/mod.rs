//! The bots (the C# `Ai/` folder).

pub mod bot_bonuses;
pub mod bot_brain;
mod bot_chase;
pub mod bot_floor_way;
pub mod bot_floors;
pub mod bot_footing;
pub mod bot_headway;
pub mod bot_input_source;
mod bot_lifts;
pub mod bot_pacing;
pub mod bot_pockets;
pub mod bot_profile;
pub mod bot_props;
pub mod bot_reckoning;
pub mod bot_refuge;
pub mod bot_roam;
pub mod bot_stair;
pub mod bot_swim;
pub mod bot_targeting;
pub mod bot_temper;
pub mod bot_throws;
pub mod bot_view;
pub mod cargo_dodge;
pub mod floor_plan;
pub mod open_set;
pub mod seen_once;
mod snap;
pub mod walk_door_leaves;
pub mod walk_doors;
pub mod walk_graph;
pub mod walk_pieces;
pub mod walk_search;
pub mod way_through;

pub use bot_bonuses::BotBonuses;
pub use bot_brain::BotBrain;
pub use bot_floor_way::BotFloorWay;
pub use bot_floors::BotFloors;
pub use bot_footing::BotFooting;
pub use bot_headway::BotHeadway;
pub use bot_input_source::BotInputSource;
pub use bot_pacing::BotPacing;
pub use bot_pockets::BotPockets;
pub use bot_profile::BotProfile;
pub use bot_props::BotProps;
pub use bot_reckoning::BotReckoning;
pub use bot_refuge::BotRefuge;
pub use bot_stair::BotStair;
pub use bot_swim::BotSwim;
pub use bot_targeting::BotTargeting;
pub use bot_temper::BotTemper;
pub use bot_throws::BotThrows;
pub use bot_view::BotView;
pub use cargo_dodge::CargoDodge;
pub use floor_plan::{FloorPlan, FloorPlans};
pub use walk_door_leaves::WalkDoorLeaves;
pub use walk_doors::WalkDoors;
pub use walk_graph::WalkGraph;
pub use walk_pieces::WalkPieces;
pub use walk_search::WalkSearch;
pub use way_through::WayThrough;

/// Bots think on worker threads (docs/sim-architecture.md): held `Send` at compile time.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<BotBrain>();
    send::<BotInputSource>();
    send::<BotView>();
    send::<BotFloors>();
    send::<BotFloorWay>();
    send::<BotFooting>();
    send::<BotReckoning>();
    send::<BotSwim>();
    send::<BotTargeting>();
    send::<WalkGraph>();
    send::<WalkSearch>();
};
