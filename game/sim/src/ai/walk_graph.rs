//! The ship as a bot finds its way round it (§7). The nodes are zones: the layout's rooms —
//! each with the half nearer it of a door's depth into another where that is in neither, a door
//! through a bulkhead — then its open decks — the platforms of one height that touch, outside
//! every room. The edges are portals: the doorways in the rooms' walls and the ramps, so a path
//! crosses a wall only through a doorway. A bot routes to a zone, then steers locally. What
//! stands where, what a ramp joins and which points are wet it asks Surfaces; it never routes
//! into a flooded zone or one giving way, nor through a portal with an end under water — but
//! for a swimmer's way ashore, which swims them, and the wade out of rooms whose every dry way
//! leads to floors about to go under. The Godot game hands its loops over every zone and
//! portal, and its searches, to its extension where that is loaded; here they run as its
//! GDScript writes them, the only path.
//!
//! Ported from the C# `Ai/WalkGraph.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::walk_door_leaves::WalkDoorLeaves;
use crate::ai::walk_doors::WalkDoors;
use crate::ai::walk_pieces::WalkPieces;
use crate::ai::walk_search::WalkSearch;
use crate::brawl_rules::BrawlRules;
use crate::funnel_fall::FunnelFall;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::ship_ramp::ShipRamp;
use crate::still_points::StillPoints;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// One way from a zone into the next: through a doorway, or along a ramp.
#[derive(Clone, Debug)]
pub struct Portal {
    pub from_zone: i32,
    pub to_zone: i32,
    /// Where it is entered and where it is left: a doorway's middle twice, a ramp's two end points.
    pub entry: Vec3,
    pub exit: Vec3,
    /// Unit vector in the ship plane, the way through.
    pub along: Vec2,
    pub half_width: f64,
    /// The layout's ramp it runs along, or None for a doorway.
    pub ramp: i32,
}

impl Portal {
    pub fn new(
        zones: Vec2i,
        entered_at: Vec3,
        left_at: Vec3,
        way: Vec2,
        width: f64,
        ramp_index: i32,
    ) -> Self {
        todo!()
    }
}

/// The zones a search has still to settle, cheapest first, ties to the lower zone: a binary heap of (cost, zone).
#[derive(Clone, Debug)]
pub struct OpenSet {
    pub costs: Vec<f64>,
    pub zones: Vec<i32>,
}

impl OpenSet {
    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Empties it, for a search to begin again with what room it had.
    pub fn clear(&mut self) {
        todo!()
    }

    pub fn push(&mut self, cost: f64, zone: i32) {
        todo!()
    }

    pub fn pop(&mut self) -> i32 {
        todo!()
    }
}

/// The ship as a bot finds its way round it (§7). The nodes are zones: the layout's rooms — each with the half nearer it of a door's depth into another where that is in neither, a door through a bulkhead — then its open decks — the platforms of one height that touch, outside every room. The edges are portals: the doorways in the rooms' walls and the ramps, so a path crosses a wall only through a doorway. A bot routes to a zone, then steers locally. What stands where, what a ramp joins and which points are wet it asks Surfaces; it never routes into a flooded zone or one giving way, nor through a portal with an end under water — but for a swimmer's way ashore, which swims them, and the wade out of rooms whose every dry way leads to floors about to go under. The Godot game hands its loops over every zone and portal, and its searches, to its extension where that is loaded; here they run as its GDScript writes them, the only path.
pub struct WalkGraph {
    surfaces: Shared<Surfaces>,
    layout: Arc<ShipLayout>,
    ramps: Vec<ShipRamp>,
    /// Per platform, the zone of the open deck it belongs to.
    decks: Vec<i32>,
    zone_count: i32,
    portals: Vec<Portal>,
    /// Per zone, the portals leading out of it, in the order they were found.
    out: Vec<Vec<i32>>,
    /// Per zone, what a metre walked in it costs: walk speed over crawl speed in a crawl space, 1 anywhere else — a route's cost is in metres walked.
    pace: Vec<f64>,
    /// Per ramp, the zones at its start and end ends, None where it joins nothing.
    ramp_zones: Vec<Vec<i32>>,
    /// Per ramp, its portals toward its start end and toward its end end, or None.
    ramp_portals: Vec<Vec<i32>>,
    /// A body's width: how far before a portal a bot lines up, and past it it aims.
    lead: f64,
    body_radius: f64,
    step: f64,
    /// Per open deck, its platforms; empty for a room.
    zone_platforms: Vec<Vec<i32>>,
    /// Per platform, the rooms standing on it, in layout order: the only ones a body on it can be in.
    platform_rooms: Vec<Vec<i32>>,
    /// Its doorways, and the halves of doors' depths held as rooms' (ZoneOn).
    doors: WalkDoors,
    /// The pieces its rooms' floors fall into for a body, and how many zones the rooms and their pieces take, the open decks numbered after them.
    pieces: Shared<WalkPieces>,
    room_zones: i32,
    /// What the last pose asked about says of each zone and portal, worked out the first time it is asked — 0 not yet, 1 no, 2 yes — so a tick pays for each answer once, however many bots share the graph. A pose is a value: one handed in is never changed afterwards.
    pose_known: Option<Arc<ShipPose>>,
    flooded: Vec<u8>,
    doomed: Vec<u8>,
    portal_wet: Vec<u8>,
    /// Per platform under that pose, 1 where the water stands over its middle (Surfaces.Flooded): every platform's read at once, the first time one is asked; empty until then.
    platform_flooded: Vec<u8>,
    /// Per portal, whether a watertight door is shut across it (Shut): worked out under the doors shut, the openings failed and the funnels felled of the pose it was first asked of, and good for every pose since that has them all the same — the line between a doorway's sides crosses nothing else that moves (Surfaces.Blocked).
    portal_shut: Vec<u8>,
    /// Per way a search may go — by swim * 2 + wade — and per portal, 1 where it may not go through it under the pose known: its far zone doomed, flooded, or the portal shut or wet, as the search's flags say. Null until a search of that way asks, once a pose.
    portals_closed: Vec<Option<Vec<u8>>>,
    shut_doors: IndexMap<String, f64>,
    shut_opened: IndexMap<String, i32>,
    shut_felled: Vec<FunnelFall>,
    /// Which portals each door's leaf may stand across, so a door sliding forgets only theirs.
    door_leaves: WalkDoorLeaves,
    /// Per zone under that pose: how high it stands, and its floor's lowest corner; NaN until asked.
    heights: Vec<f64>,
    lowest: Vec<f64>,
    /// The share of her deck area under water under that pose (FloodedShare); NaN until asked.
    flooded_share: f64,
    /// Per portal, what a search reads of it, laid out flat.
    portal_to: Vec<i32>,
    portal_entry: Vec<Vec3>,
    portal_exit: Vec<Vec3>,
    portal_length: Vec<f64>,
    /// The points of her the answers on the water read, none of which ever moves in her (StillPoints), read against each pose asked: per portal its entry, then its exit; per room the middle of its floor; per platform its middle (Surfaces.Centre); and per zone the corners of its floor — a room's area's, then each of an open deck's platforms' — from _zoneCorners[zone] to _zoneCorners[zone + 1].
    ends: StillPoints,
    middles: StillPoints,
    centres: StillPoints,
    corners: StillPoints,
    zone_corners: Vec<i32>,
    /// Whether every zone's _heights and _lowest are known under the pose known.
    heights_known: bool,
    lowest_known: bool,
    /// The search its own ways search with (Route, WadeOut, WayAshore, HighestReachable), started again for each: none of them hands it out or keeps it past its answer. And the portals of a way, by index, as RouteIn reads them off a search.
    own_search: WalkSearch,
    way: Vec<i32>,
}

impl WalkGraph {
    pub const NONE: i32 = -1;

    /// How far apart two platforms' edges may be and still meet: the data's rectangles are single precision.
    pub const EDGE: f64 = 0.001;

    /// Past what rounding a sum of Edge and an edge can lose: how much further along x a platform's neighbours are looked for (LinkDecks).
    pub const SWEEP_SLACK: f64 = 0.000001;

    pub fn new(
        layout: Arc<ShipLayout>,
        surfaces: Shared<Surfaces>,
        rules: Arc<BrawlRules>,
    ) -> Self {
        todo!()
    }

    /// The Surfaces it asks.
    pub fn surfaces(&self) -> Shared<Surfaces> {
        todo!()
    }

    pub fn zone_count(&self) -> i32 {
        todo!()
    }

    /// The layout's room a zone is, or is a piece of; None for an open deck.
    pub fn room_of(&self, zone: i32) -> i32 {
        todo!()
    }

    /// The zone of the open deck a platform belongs to.
    pub fn deck_of(&self, platform: i32) -> i32 {
        todo!()
    }

    /// The deck area of a platform, in m²: none for a floor fitted inside her lines (#148) — her deck area is her decks', so how much of her is under reads as it did before her old voids were places.
    pub fn platform_area(&self, platform: i32) -> f64 {
        todo!()
    }

    /// The share of her deck area under water under a pose: each platform by its area, under once the water stands over its middle — a small platform going under floods little of her. Worked out once per pose, however many bots ask.
    pub fn flooded_share(&mut self, pose: &Arc<ShipPose>) -> f64 {
        todo!()
    }

    /// Every portal, in the order they were found.
    pub fn portals(&self) -> &[Portal] {
        todo!()
    }

    /// The zone a body with its feet at a point on a surface is in: the room holding it, else the open deck it stands on — a blocker top's footing for the top — and on a ramp, the zone at the end its feet are nearer in height. None when it stands on nothing, and on a ramp whose ends' zones are not yet found: a door's depth is found before them (WalkDoors.FindDepths), as they are read off it (#579).
    pub fn zone_at(&self, ship_point: Vec3, surface: i32) -> i32 {
        todo!()
    }

    /// Whether a zone is under the water: a room when the middle of its floor is, an open deck when the middle of every platform of it is.
    pub fn flooded(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// Whether a zone is giving way or gone under a pose: an open deck every platform of which the pose has collapsing or collapsed. A room never is — its floor stays when the deck over it goes.
    pub fn doomed(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// Whether legs is a way still to take under a pose: not empty, and no portal on it with an end under water or into a zone flooded or giving way.
    pub fn open(&mut self, legs: &[Portal], pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// How high a zone stands in the world under a pose: a room by the middle of its floor, an open deck by the highest middle of its platforms.
    pub fn world_height(&mut self, zone: i32, pose: &Arc<ShipPose>) -> f64 {
        todo!()
    }

    /// How high the lowest corner of a zone's floor stands above the water it is in under a pose — its cell's, or the sea's — of a room's area, or of every platform of an open deck: a room behind a shut door stays dry as the sea outside rises past its floor, and is seen to flood as its own water rises.
    pub fn lowest_above_water(&mut self, zone: i32, pose: &Arc<ShipPose>) -> f64 {
        todo!()
    }

    /// How high above its water the floor under a body at a point in a zone stands under a pose, as the water comes for it: a room floods from its lowest corner up, an open deck where the body stands.
    pub fn floor_height(&mut self, zone: i32, at: Vec3, pose: &Arc<ShipPose>) -> f64 {
        todo!()
    }

    /// The portals from a body on a surface at a point to the zone goal, in order. Shortest by the distance walked; empty when already there, when either end is nowhere, or when every way ends in or crosses a flooded zone or a portal with an end under water — unless it may wade through those (Search).
    /// C# defaults: wade = false.
    pub fn route(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        goal: i32,
        pose: &Arc<ShipPose>,
        wade: bool,
    ) -> Vec<Portal> {
        todo!()
    }

    /// The portals of the shortest wade from a body on a surface at a point — through portals with an end under water, never a flooded zone, one giving way or a shut door — to the nearest zone not flooded whose floor's lowest corner stands clearBy out of its water: the way out of rooms whose every dry way leads only to floors about to go under. Empty when it reaches none.
    pub fn wade_out(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
        clear_by: f64,
    ) -> Vec<Portal> {
        todo!()
    }

    /// The portals to a goal in what a search found, in order: as Route().
    pub fn route_in(&self, found: &mut WalkSearch, goal: i32) -> Vec<Portal> {
        todo!()
    }

    /// The portals of the shortest way from a body on a surface at a point on an open deck out of it into the rooms beside it, through their doorways only, and back out onto that deck by another doorway — scored to a point on it: round what stands between the two on the deck, a wall or a stair's side. Empty when the body is in a room or on nothing, or no room joins its deck twice.
    pub fn detour(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        to_point: Vec3,
        pose: &Arc<ShipPose>,
    ) -> Vec<Portal> {
        todo!()
    }

    /// The zone standing highest in the world (WorldHeight) of those a body on a surface at a point can reach without crossing a flooded one — its own included, unless it is giving way; None when it stands on nothing.
    pub fn highest_reachable(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
    ) -> i32 {
        todo!()
    }

    /// The highest zone of those a search reaches, as HighestReachable().
    pub fn highest_in(&mut self, found: &mut WalkSearch, pose: &Arc<ShipPose>) -> i32 {
        todo!()
    }

    /// The portal along the stair of a surface out by its end in a zone, or null when neither of its ends is in that zone: the way off it there.
    pub fn way_off(&self, ramp_surface: i32, zone: i32) -> Option<Portal> {
        todo!()
    }

    /// The portals of the shortest swim from a swimmer at a point over a bottom — through flooded zones and portals under water, never a zone giving way — to the nearest zone not flooded: out of a flooded room by its doorways and stairs. Empty when it swims over nothing, or over a zone not flooded itself, or no such zone is reached.
    pub fn way_ashore(&mut self, from_pos: Vec3, bottom: i32, pose: &Arc<ShipPose>) -> Vec<Portal> {
        todo!()
    }

    /// Where a body on a surface at a point walks next toward the zone goal: one point, or none when there is no portal to go through.
    pub fn steer(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        goal: i32,
        pose: &Arc<ShipPose>,
    ) -> Vec<Vec3> {
        todo!()
    }

    /// Where a body on a surface at a point walks next to go through a leg. Lined up in front of it, a point just past it; further out in front, a point a body's width further along its axis than the body is, so the walk closes on the axis rather than circling a point — no further than the portal, but for a body within a stair's width at its head that walking on lines up by the head (LinesUpAtHead): that one walks on onto the stair as it closes, not square to the head's middle first (#543); just past it within its width, the point past it too, never back to it; beside it, the middle of its near edge, so the body turns in rather than doubling back. On the leg's ramp, the point past its far end; under it or behind its high end, out to its nearer side first, so the walk to its foot runs along the stair rather than into it. A portal wider than a body's width either side of the axis — a step the breadth of her deck, a wide opening — is closed on along the body's own line rather than its axis, as far off the axis as leaves a body's width to its side (Line): the middle of a deck is where her gear stands (#497).
    pub fn toward(&self, leg: &Portal, from_pos: Vec3, from_surface: i32) -> Vec3 {
        todo!()
    }

    /// Dijkstra over the zones from where a body on a surface at a point stands — a zone, or both ends of the ramp it is on, its foot's from where it stands within a step of that floor, which its sides are a step up off (#562) — never entering a doomed zone, nor, unless it may swim, a flooded one or going through a portal with an end under water — nor, if it may wade, a flooded one or a shut door, but through a portal with an end under water; ties go to the lower zone number. Its costs are metres walked, a crawl space's at crawl speed (_pace). Empty when it stands on nothing. Lazy: it settles only as far as it is asked (WalkSearch). Searched into again, a search a caller no longer reads (WalkSearch.Reset) — the same answers, in place of a new one's arrays.
    /// C# defaults: swim = false, wade = false, again = null.
    pub fn search(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
        swim: bool,
        wade: bool,
        again: Option<&mut WalkSearch>,
    ) -> WalkSearch {
        todo!()
    }

    /// Per zone, WorldHeight under a pose: every zone's at once.
    pub fn heights_all(&mut self, pose: &Arc<ShipPose>) -> Vec<f64> {
        todo!()
    }

    /// Per zone, LowestAboveWater under a pose: every zone's at once.
    pub fn lowest_all(&mut self, pose: &Arc<ShipPose>) -> Vec<f64> {
        todo!()
    }
}
