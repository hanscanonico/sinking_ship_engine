//! The walk graph's doorways (§7): per room the gaps in its walls a body fits through, the half
//! nearer each room of a door's depth into another where that is in neither — a door through a
//! bulkhead — and the portals through them, each where a body could go through from the zone it
//! leads out of (WayThrough.Crossings, Begins). WalkGraph asks it for both as it is built, and
//! of the depths as it puts a point in a zone (WalkGraph.ZoneOn).
//!
//! Ported from the C# `Ai/WalkDoors.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_pieces::WalkPieces;
use crate::brawl_rules::BrawlRules;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_room;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use indexmap::IndexSet;
use std::sync::Arc;

/// The walk graph's doorways (§7): per room the gaps in its walls a body fits through, the half nearer each room of a door's depth into another where that is in neither — a door through a bulkhead — and the portals through them, each where a body could go through from the zone it leads out of (WayThrough.Crossings, Begins). WalkGraph asks it for both as it is built, and of the depths as it puts a point in a zone (WalkGraph.ZoneOn).
pub struct WalkDoors {
    layout: Arc<ShipLayout>,
    surfaces: Shared<Surfaces>,
    /// A body's width: how far out through a doorway the zone it gives onto is read.
    lead: f64,
    radius: f64,
    step: f64,
    /// Per room, the gaps in its walls wide enough for a body — crawling, crawl height tall, if it must.
    doors: Vec<Vec<ship_room::Door>>,
    /// The doors a stair stands in front of, within a body's width out past their line: through these, the zone a doorway gives onto is read where a walk out takes the feet (Feet); through the rest, at the room's floor height, as a walk out on the level does.
    by_stairs: IndexSet<ship_room::Door>,
    /// Per door between two rooms whose depth is in neither — a door through a bulkhead, each room stopping at its own wall — the half of that depth nearer the room it leads out of, held as that room's: its floor's area, and the room.
    depth_areas: Vec<Rect2>,
    depth_rooms: Vec<i32>,
    /// The pieces the graph reads its rooms' floors in: a doorway leads into the one a body's width inside it stands in.
    pub pieces: Option<Shared<WalkPieces>>,
}

impl WalkDoors {
    pub const NONE: i32 = -1;

    /// What Onto says of a point on a ramp.
    pub const ON_A_RAMP: i32 = -2;

    /// How long along her length, in metres, the stretches are that her stairs are sorted into to find the doors one comes near (ByStairs).
    pub const STRETCH: f64 = 4.0;

    pub fn new(
        layout: Arc<ShipLayout>,
        surfaces: Shared<Surfaces>,
        rules: Arc<BrawlRules>,
    ) -> Self {
        todo!()
    }

    /// The half nearer each room of the depth of every one of its doors onto another room — the floor between their walls, in neither: a door through a bulkhead — held as that room's (DepthRoom) before any portal is found, so a body standing in it has a way on; none where the two rooms meet. Each door is read against the graph's zones with the depths found before it.
    pub fn find_depths(&mut self, graph: &WalkGraph) {
        todo!()
    }

    /// The room whose half of a door's depth (FindDepths) holds a point (x/z) on a floor at a height, or None.
    pub fn depth_room(&self, point: Vec2, height: f64) -> i32 {
        todo!()
    }

    /// A portal out through each of a room's doors for each zone of the graph it gives onto (Lanes), and back in from an open deck — a room's own scan adds the way back from a room —, each where a body could go through it that way within that zone's lane, nearest the door's middle (WayThrough.Crossings), beginning in the zone it leads out of and ending in the one it leads into (Begins), as wide as the lane; in the order they are found. Its room's end is the piece a body walking in through the doorway there first stands in (WalkPieces.ZoneIn): where it stands in none a body's width in, no body in the room comes to that way — the Titanic's C deck after second-class entrance's way out onto her well deck, along a strip by a stair's railing narrower than a body (#561) — and the graph leaves it out.
    pub fn portals(&self, graph: &WalkGraph, rules: &Arc<BrawlRules>) -> Vec<walk_graph::Portal> {
        todo!()
    }
}
