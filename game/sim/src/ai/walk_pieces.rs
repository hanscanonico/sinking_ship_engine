//! The pieces a room's floor falls into for a body (§7, #501, #505): a room is one zone of the
//! walk graph only while a body could walk its floor from any of its ways — doorways and the
//! ends of flights in it — to any other. Three flights side by side across a passage, a boiler
//! block across a stokehold, an oil tank across a passage: each cuts its room in two, and a
//! route through the room from one side to the other walks a bot into it for good. So a room's
//! floor is read over BotFloorWay's squares, each one a body BotFloorWay.Snug of its radius
//! round could stand on — the squares a bot's way round by the floor is found over — and the
//! squares that touch, eight ways and never across a corner, are its pieces. Each piece one of
//! its ways lands in is a zone of its own: the room's own index for the piece its first way
//! lands in, one after the rooms (first zone on) for each other. A piece no way lands in is
//! left the room's, as a body standing in it was before. A room read split over squares of Cell
//! is read again over squares of Fine: a doorway's clear width has room for a body's middle
//! that the coarse squares' middles can miss. Asked of Surfaces once, as the graph is built,
//! before any crate or railing moves.
//!
//! Ported from the C# `Ai/WalkPieces.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_floor_way::BotFloorWay;
use crate::ai::walk_graph;
use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A room's grid: the side of its squares, its origin and width and depth in squares, and per square its piece — its zone, once the room is split — or -1.
#[derive(Clone, Debug)]
struct Grid {
    pub side: f64,
    pub origin: Vec2,
    pub width: i32,
    pub depth: i32,
    pub pieces: Vec<i32>,
}

/// A way into a room: a point and the way in from it, none (zero) off a flight's end.
#[derive(Clone, Debug)]
struct Way {
    pub from: Vec2,
    pub inward: Vec2,
}

impl Way {
    pub fn new(from: Vec2, inward: Vec2) -> Self {
        todo!()
    }
}

/// The pieces a room's floor falls into for a body (§7, #501, #505): a room is one zone of the walk graph only while a body could walk its floor from any of its ways — doorways and the ends of flights in it — to any other. Three flights side by side across a passage, a boiler block across a stokehold, an oil tank across a passage: each cuts its room in two, and a route through the room from one side to the other walks a bot into it for good. So a room's floor is read over BotFloorWay's squares, each one a body BotFloorWay.Snug of its radius round could stand on — the squares a bot's way round by the floor is found over — and the squares that touch, eight ways and never across a corner, are its pieces. Each piece one of its ways lands in is a zone of its own: the room's own index for the piece its first way lands in, one after the rooms (first zone on) for each other. A piece no way lands in is left the room's, as a body standing in it was before. A room read split over squares of Cell is read again over squares of Fine: a doorway's clear width has room for a body's middle that the coarse squares' middles can miss. Asked of Surfaces once, as the graph is built, before any crate or railing moves.
pub struct WalkPieces {
    layout: Arc<ShipLayout>,
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
    radius: f64,
    lead: f64,
    /// The first zone after the rooms: the pieces' zones are numbered from it.
    first: i32,
    /// Per piece zone, from _first on, the room it is a piece of.
    rooms: Vec<i32>,
    /// Per room split, its grid, in the rooms' order.
    grid_of: BTreeMap<i32, Grid>,
}

impl WalkPieces {
    /// The side of a square a room's floor is first read over: BotFloorWay's.
    pub const CELL: f64 = BotFloorWay::CELL;

    /// The side of a square a room the first read splits is read over again.
    pub const FINE: f64 = BotFloorWay::CELL * 0.5;

    /// How far from a point its piece is looked for, when no body could stand at it: a body against a wall stands nearer it than a square's middle a body could stand on.
    pub const REACH: f64 = 0.75;

    /// What a square a body stands on stands on (Stands): a floor, or a stair's end.
    pub const ON_FLOOR: i32 = 1;

    pub const ON_STAIR: i32 = 2;

    /// The pieces of every room of a layout whose ways land in more than one.
    pub fn new(
        layout: Arc<ShipLayout>,
        surfaces: Shared<Surfaces>,
        rules: Arc<BrawlRules>,
    ) -> Self {
        todo!()
    }

    /// How many zones the pieces add after the rooms.
    pub fn extra(&self) -> i32 {
        todo!()
    }

    /// The room a zone is a piece of: itself for a room's own index.
    pub fn room_of(&self, zone: i32) -> i32 {
        todo!()
    }

    /// The zone of the piece of a room a body at a point (x/z) stands in: the room's own where it is not split, or no square near the point is one a body stands on.
    pub fn zone(&self, room: i32, point: Vec2) -> i32 {
        todo!()
    }

    /// The zone of the piece of a room a body walking in from a point (x/z), on its edge, the way inward first stands in (WalkedIn), else is pushed aside onto (WalkedBeside) — by the solid under a stair's head beside the walk through the Titanic's T.R.S.'s doorway aft on D deck: the room's own where it is not split; -1 where it is and the body comes to stand in none.
    pub fn zone_in(&self, room: i32, from: Vec2, inward: Vec2) -> i32 {
        todo!()
    }

    /// Puts back into its room's own zone each piece of a split room that no route from start (her main deck's zone) reaches along the portals (of zoneCount zones): a sealed pocket, held as part of its room as it was before the room was read in pieces — with a piece a route does reach, where the room's own is one no route reaches. A pocket a body cannot walk out of is the layout's to open (NoSealedRoom), and until it is, a route through the room to it is the one it had. Each portal and ramp end at a piece put back is moved to the room's own zone, and the piece's zone is left with none. True when any piece was.
    pub fn glue(
        &mut self,
        portals: &[walk_graph::Portal],
        ramp_zones: &[Vec<i32>],
        start: i32,
        zone_count: i32,
    ) -> bool {
        todo!()
    }
}
