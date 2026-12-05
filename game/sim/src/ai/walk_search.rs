//! Every dry zone reachable from one place, and the cheapest way to each: what one
//! WalkGraph.Search finds, for RouteIn and HighestIn to read as often as they like. Lazy: which
//! zones it reaches is a walk over the open portals, done once asked; the cheapest ways a
//! Dijkstra that settles zones only until the one asked for is — in the same order, ties to the
//! lower zone, as one run to its end — so a zone's cost and way are the same whenever they are
//! asked. One that searches again and again — a bot's think, a walk graph's own ways — starts
//! the same search again (Reset) rather than making one anew: on a liner its arrays are
//! thousands of zones long. The Godot game hands every question to its extension where that is
//! loaded (#410); this is its GDScript, the reference, and the only path here.
//!
//! Ported from the C# `Ai/WalkSearch.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::vec3::Vec3;

/// Every dry zone reachable from one place, and the cheapest way to each: what one WalkGraph.Search finds, for RouteIn and HighestIn to read as often as they like. Lazy: which zones it reaches is a walk over the open portals, done once asked; the cheapest ways a Dijkstra that settles zones only until the one asked for is — in the same order, ties to the lower zone, as one run to its end — so a zone's cost and way are the same whenever they are asked. One that searches again and again — a bot's think, a walk graph's own ways — starts the same search again (Reset) rather than making one anew: on a liner its arrays are thousands of zones long. The Godot game hands every question to its extension where that is loaded (#410); this is its GDScript, the reference, and the only path here.
#[derive(Clone, Debug)]
pub struct WalkSearch {
    /// Per zone, the distance walked to reach it, or INF; final once the zone is settled.
    cost: Vec<f64>,
    /// Per zone, the portal it was reached through, or None where the search started.
    came_by: Vec<i32>,
    /// Per zone, the zone that portal was entered from, or None.
    came_from: Vec<i32>,
    arrived: Vec<Vec3>,
    /// Per zone, 1 once settled.
    done: Vec<u8>,
    /// The zones still to settle, a binary heap of (cost, zone): cheapest first, ties to the lower zone.
    heap_costs: Vec<f64>,
    heap_zones: Vec<i32>,
    /// The zones the search starts from; per zone, 1 where it reaches, once asked (Reached), and the zones its walk over the open portals has still to go on from.
    seeds: Vec<i32>,
    reach: Vec<u8>,
    asked: bool,
    queue: Vec<i32>,
    /// Per portal, 1 where this search may not go through it.
    closed: Vec<u8>,
    out: Vec<Vec<i32>>,
    portal_to: Vec<i32>,
    portal_entry: Vec<Vec3>,
    portal_exit: Vec<Vec3>,
    portal_length: Vec<f64>,
    pace: Vec<f64>,
}

impl WalkSearch {
    pub const NONE: i32 = -1;

    /// A search over so many zones with nothing reached: one standing on nothing, until Walk() and Reach() give it where it starts.
    /// C# defaults: zones = 0.
    pub fn new(zones: i32) -> Self {
        todo!()
    }

    /// Starts it again over so many zones with nothing reached, as a new search over them stands — what it found before forgotten, its arrays kept where they are the size — until Walk() and Reach() give it where it starts. Only for a search nobody reads any more: whatever still holds it reads the new one.
    pub fn reset(&mut self, zones: i32) {
        todo!()
    }

    /// Gives it the graph it walks: per zone its portals out and its pace, per portal where it leads, is entered and left, its length, and whether it is closed.
    pub fn walk(
        &mut self,
        out_of: &[Vec<i32>],
        portal_to: &[i32],
        portal_entry: &[Vec3],
        portal_exit: &[Vec3],
        portal_length: &[f64],
        pace: &[f64],
        closed: &[u8],
    ) {
        todo!()
    }

    /// Starts it in a zone, a cost walked to a point — through a portal or None — unless it starts there cheaper already.
    /// C# defaults: portal = None.
    pub fn reach(&mut self, zone: i32, cost: f64, at: Vec3, portal: i32) {
        todo!()
    }

    /// Whether it stands on nothing: it reaches no zone.
    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Whether it reaches a zone.
    pub fn reaches(&mut self, zone: i32) -> bool {
        todo!()
    }

    /// Per zone, 1 where it reaches: every zone a portal not closed leads on to from where it starts — those a search run to its end gives a cost. Its own array, until it is Reset.
    pub fn reached(&mut self) -> Vec<u8> {
        todo!()
    }

    /// The distance walked to a zone — INF where it does not reach it, or where that is more than within: its settling stops there.
    /// C# defaults: within = double.PositiveInfinity.
    pub fn cost_to(&mut self, zone: i32, within: f64) -> f64 {
        todo!()
    }

    /// Per zone, the distance walked to it, or INF: every zone settled.
    pub fn costs(&mut self) -> Vec<f64> {
        todo!()
    }

    /// The portals, by index, of the cheapest way to a zone, in order; empty where it does not reach it or starts there.
    pub fn way_to(&mut self, zone: i32) -> Vec<i32> {
        todo!()
    }

    /// WayTo() into a list of the caller's, emptied first.
    pub fn way_into(&mut self, zone: i32, legs: &mut Vec<i32>) {
        todo!()
    }

    /// How far apart two points are as Godot's 32-bit vectors measure it: each difference, square, sum and the root rounded to a 32-bit float as it is worked out. A way's cost is a sum of these, and of two ways as long the one that costs a float's last digit less is the one taken — and where a zone is entered then says what every way on through it costs (WalkGraphGoldenTests: with the distances left in doubles, 21 of 2,700 seeded routes took the other of two such ways).
    pub fn apart(a: Vec3, b: Vec3) -> f64 {
        todo!()
    }
}
