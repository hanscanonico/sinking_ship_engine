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
//! Ported from the C# `Ai/WalkSearch.cs`. The C# hands a search the graph's own arrays
//! (`Walk`); here they are one immutable `WalkWays` behind an `Arc`, and the portals a way of
//! searching may not take an `Arc<Vec<u8>>` the graph keeps for its pose, so a search shares
//! them without copying and stays `Send` (docs/sim-architecture.md).

use crate::sim_math::SimMath;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The graph a search walks, laid out flat (the arrays C#'s `WalkSearch.Walk` is handed): per
/// zone its portals out and its pace, per portal where it leads, is entered and left, and its
/// length. Built once with the graph, never changed after.
#[derive(Clone, Debug, Default)]
pub struct WalkWays {
    pub out: Vec<Vec<i32>>,
    pub portal_to: Vec<i32>,
    pub portal_entry: Vec<Vec3>,
    pub portal_exit: Vec<Vec3>,
    pub portal_length: Vec<f64>,
    pub pace: Vec<f64>,
}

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
    closed: Arc<Vec<u8>>,
    /// Per zone its portals out and its pace; per portal where it leads, is entered and left, its length.
    ways: Arc<WalkWays>,
}

impl Default for WalkSearch {
    fn default() -> Self {
        WalkSearch::new(0)
    }
}

impl WalkSearch {
    pub const NONE: i32 = -1;

    /// A search over so many zones with nothing reached: one standing on nothing, until Walk() and Reach() give it where it starts.
    /// C# defaults: zones = 0.
    pub fn new(zones: i32) -> Self {
        let zones = zones as usize;
        WalkSearch {
            cost: vec![f64::INFINITY; zones],
            came_by: vec![Self::NONE; zones],
            came_from: vec![Self::NONE; zones],
            arrived: vec![Vec3::ZERO; zones],
            done: vec![0; zones],
            heap_costs: Vec::new(),
            heap_zones: Vec::new(),
            seeds: Vec::new(),
            reach: Vec::new(),
            asked: false,
            queue: Vec::new(),
            closed: Arc::new(Vec::new()),
            ways: Arc::new(WalkWays::default()),
        }
    }

    /// Starts it again over so many zones with nothing reached, as a new search over them stands — what it found before forgotten, its arrays kept where they are the size — until Walk() and Reach() give it where it starts. Only for a search nobody reads any more: whatever still holds it reads the new one.
    pub fn reset(&mut self, zones: i32) {
        let zones = zones as usize;
        if self.cost.len() != zones {
            self.cost = vec![0.0; zones];
            self.came_by = vec![0; zones];
            self.came_from = vec![0; zones];
            self.arrived = vec![Vec3::ZERO; zones];
            self.done = vec![0; zones];
        } else {
            self.arrived.fill(Vec3::ZERO);
            self.done.fill(0);
        }

        self.cost.fill(f64::INFINITY);
        self.came_by.fill(Self::NONE);
        self.came_from.fill(Self::NONE);
        self.heap_costs.clear();
        self.heap_zones.clear();
        self.seeds.clear();
        self.asked = false;
    }

    /// Gives it the graph it walks: per zone its portals out and its pace, per portal where it leads, is entered and left, its length (`ways`), and whether it is closed.
    pub fn walk(&mut self, ways: &Arc<WalkWays>, closed: &Arc<Vec<u8>>) {
        self.ways = Arc::clone(ways);
        self.closed = Arc::clone(closed);
    }

    /// Starts it in a zone, a cost walked to a point — through a portal or None — unless it starts there cheaper already.
    /// C# defaults: portal = None.
    pub fn reach(&mut self, zone: i32, cost: f64, at: Vec3, portal: i32) {
        let index = zone as usize;
        if cost >= self.cost[index] {
            return;
        }

        self.cost[index] = cost;
        self.came_by[index] = portal;
        self.arrived[index] = at.held();
        self.seeds.push(zone);
        self.push(cost, zone);
    }

    /// Whether it stands on nothing: it reaches no zone.
    pub fn is_empty(&self) -> bool {
        self.cost.is_empty()
    }

    /// Whether it reaches a zone.
    pub fn reaches(&mut self, zone: i32) -> bool {
        zone >= 0 && (zone as usize) < self.cost.len() && self.reached()[zone as usize] == 1
    }

    /// Per zone, 1 where it reaches: every zone a portal not closed leads on to from where it starts — those a search run to its end gives a cost. Its own array, until it is Reset.
    pub fn reached(&mut self) -> &[u8] {
        if self.asked {
            return &self.reach;
        }

        self.asked = true;
        if self.reach.len() != self.cost.len() {
            self.reach = vec![0; self.cost.len()];
        } else {
            self.reach.fill(0);
        }

        let queue = &mut self.queue;
        queue.clear();
        queue.extend_from_slice(&self.seeds);
        for &zone in queue.iter() {
            self.reach[zone as usize] = 1;
        }

        let ways = &*self.ways;
        let closed = &*self.closed;
        let mut next = 0;
        while next < queue.len() {
            let zone = queue[next];
            next += 1;
            for &index in &ways.out[zone as usize] {
                let other = ways.portal_to[index as usize];
                if closed[index as usize] == 1 || self.reach[other as usize] == 1 {
                    continue;
                }

                self.reach[other as usize] = 1;
                queue.push(other);
            }
        }

        &self.reach
    }

    /// The distance walked to a zone — INF where it does not reach it, or where that is more than within: its settling stops there.
    /// C# defaults: within = double.PositiveInfinity.
    pub fn cost_to(&mut self, zone: i32, within: f64) -> f64 {
        if !self.reaches(zone) {
            return f64::INFINITY;
        }

        self.settle(zone, within);
        let index = zone as usize;
        if self.done[index] == 1 && self.cost[index] <= within {
            self.cost[index]
        } else {
            f64::INFINITY
        }
    }

    /// Per zone, the distance walked to it, or INF: every zone settled.
    pub fn costs(&mut self) -> &[f64] {
        self.settle(Self::NONE, f64::INFINITY);
        &self.cost
    }

    /// The portals, by index, of the cheapest way to a zone, in order; empty where it does not reach it or starts there.
    pub fn way_to(&mut self, zone: i32) -> Vec<i32> {
        let mut legs = Vec::new();
        self.way_into(zone, &mut legs);
        legs
    }

    /// WayTo() into a list of the caller's, emptied first.
    pub fn way_into(&mut self, zone: i32, legs: &mut Vec<i32>) {
        legs.clear();
        if self.cost_to(zone, f64::INFINITY) == f64::INFINITY {
            return;
        }

        let mut zone = zone;
        while self.came_by[zone as usize] != Self::NONE {
            legs.push(self.came_by[zone as usize]);
            zone = self.came_from[zone as usize];
            if zone == Self::NONE {
                break;
            }
        }

        legs.reverse();
    }

    /// How far apart two points are as Godot's 32-bit vectors measure it: each difference, square, sum and the root rounded to a 32-bit float as it is worked out. A way's cost is a sum of these, and of two ways as long the one that costs a float's last digit less is the one taken — and where a zone is entered then says what every way on through it costs (WalkGraphGoldenTests: with the distances left in doubles, 21 of 2,700 seeded routes took the other of two such ways).
    pub fn apart(a: Vec3, b: Vec3) -> f64 {
        let single = SimMath::round_to_single;
        let x = single(single(b.x) - single(a.x));
        let y = single(single(b.y) - single(a.y));
        let z = single(single(b.z) - single(a.z));
        let mut squares = single(single(x * x) + single(y * y));
        squares = single(squares + single(z * z));
        single(SimMath::sqrt(squares))
    }

    fn push(&mut self, cost: f64, zone: i32) {
        let mut up = self.heap_zones.len();
        self.heap_costs.push(cost);
        self.heap_zones.push(zone);
        while up > 0 {
            let parent = (up - 1) >> 1;
            let above = self.heap_costs[parent];
            if above < cost || (above == cost && self.heap_zones[parent] < zone) {
                break;
            }

            self.heap_costs[up] = above;
            self.heap_zones[up] = self.heap_zones[parent];
            up = parent;
        }

        self.heap_costs[up] = cost;
        self.heap_zones[up] = zone;
    }

    /// Settles zones, cheapest first, until a goal is — every zone for None — or the cheapest left costs more than within.
    fn settle(&mut self, goal: i32, within: f64) {
        let ways = Arc::clone(&self.ways);
        let closed = Arc::clone(&self.closed);
        while !self.heap_zones.is_empty() && self.heap_costs[0] <= within {
            if goal != Self::NONE && self.done[goal as usize] == 1 {
                break;
            }

            let zone = self.heap_zones[0];
            let last = self.heap_zones.len() - 1;
            let sift_cost = self.heap_costs[last];
            let sift_zone = self.heap_zones[last];
            self.heap_costs.truncate(last);
            self.heap_zones.truncate(last);
            if last > 0 {
                let heap_costs = &mut self.heap_costs;
                let heap_zones = &mut self.heap_zones;
                let mut down = 0;
                loop {
                    let mut child = (down * 2) + 1;
                    if child >= last {
                        break;
                    }

                    let right = child + 1;
                    if right < last
                        && (heap_costs[right] < heap_costs[child]
                            || (heap_costs[right] == heap_costs[child]
                                && heap_zones[right] < heap_zones[child]))
                    {
                        child = right;
                    }

                    if sift_cost < heap_costs[child]
                        || (sift_cost == heap_costs[child] && sift_zone < heap_zones[child])
                    {
                        break;
                    }

                    heap_costs[down] = heap_costs[child];
                    heap_zones[down] = heap_zones[child];
                    down = child;
                }

                heap_costs[down] = sift_cost;
                heap_zones[down] = sift_zone;
            }

            let at_zone = zone as usize;
            if self.done[at_zone] == 1 {
                continue;
            }

            self.done[at_zone] = 1;
            let so_far = self.cost[at_zone];
            let at = self.arrived[at_zone];
            let pace = ways.pace[at_zone];
            for &index in &ways.out[at_zone] {
                let portal = index as usize;
                let other = ways.portal_to[portal];
                let to = other as usize;
                if self.done[to] == 1 || closed[portal] == 1 {
                    continue;
                }

                let through = so_far
                    + (Self::apart(at, ways.portal_entry[portal]) * pace)
                    + ways.portal_length[portal];
                if through < self.cost[to] {
                    self.cost[to] = through;
                    self.came_by[to] = index;
                    self.came_from[to] = zone;
                    self.arrived[to] = ways.portal_exit[portal];
                    self.push(through, other);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{WalkSearch, WalkWays};
    use crate::vec3::Vec3;
    use std::sync::Arc;

    /// Four zones in a row along x, a metre apart, each joined to the next both ways by a
    /// doorway at the half metre between them; and a long way round from 0 straight to 3.
    fn row() -> Arc<WalkWays> {
        let mut ways = WalkWays {
            out: vec![Vec::new(); 4],
            pace: vec![1.0; 4],
            ..WalkWays::default()
        };
        let mut add = |from: i32, to: i32, entry: Vec3, exit: Vec3| {
            ways.out[from as usize].push(ways.portal_to.len() as i32);
            ways.portal_to.push(to);
            ways.portal_entry.push(entry.held());
            ways.portal_exit.push(exit.held());
            ways.portal_length.push(WalkSearch::apart(entry, exit));
        };
        for zone in 0..3 {
            let door = Vec3::new(zone as f64 + 0.5, 0.0, 0.0);
            add(zone, zone + 1, door, door);
            add(zone + 1, zone, door, door);
        }

        add(0, 3, Vec3::new(0.0, 0.0, 5.0), Vec3::new(3.0, 0.0, 5.0));
        Arc::new(ways)
    }

    fn from_zero(ways: &Arc<WalkWays>, closed: Vec<u8>) -> WalkSearch {
        let mut search = WalkSearch::new(4);
        search.reach(0, 0.0, Vec3::ZERO, WalkSearch::NONE);
        search.walk(ways, &Arc::new(closed));
        search
    }

    #[test]
    fn the_cheapest_way_is_walked_through_the_doorways() {
        let ways = row();
        let mut search = from_zero(&ways, vec![0; 7]);
        assert_eq!(search.cost_to(3, f64::INFINITY), 2.5);
        assert_eq!(search.way_to(3), vec![0, 2, 4]);
        assert_eq!(search.way_to(0), Vec::<i32>::new());
        assert_eq!(search.costs(), &[0.0, 0.5, 1.5, 2.5]);
    }

    #[test]
    fn a_closed_portal_sends_it_the_long_way_round() {
        let ways = row();
        let mut closed = vec![0; 7];
        closed[2] = 1;
        let mut search = from_zero(&ways, closed);
        assert_eq!(search.reached(), &[1, 1, 1, 1]);
        assert_eq!(search.way_to(3), vec![6]);
        assert_eq!(search.cost_to(3, f64::INFINITY), 5.0 + 3.0);
        assert!(search.cost_to(2, f64::INFINITY) > 8.0);
        assert_eq!(search.cost_to(2, 1.0), f64::INFINITY);
    }

    #[test]
    fn within_stops_settling_but_not_what_it_reaches() {
        let ways = row();
        let mut search = from_zero(&ways, vec![0; 7]);
        assert_eq!(search.cost_to(3, 1.0), f64::INFINITY);
        assert!(search.reaches(3));
        assert_eq!(search.cost_to(3, f64::INFINITY), 2.5);
    }

    #[test]
    fn reset_forgets_what_it_found() {
        let ways = row();
        let mut search = from_zero(&ways, vec![0; 7]);
        assert_eq!(search.cost_to(3, f64::INFINITY), 2.5);
        search.reset(4);
        search.reach(3, 0.0, Vec3::new(3.0, 0.0, 0.0), WalkSearch::NONE);
        search.walk(&ways, &Arc::new(vec![0; 7]));
        assert_eq!(search.cost_to(0, f64::INFINITY), 2.5);
        assert_eq!(search.way_to(0), vec![5, 3, 1]);
        assert!(WalkSearch::new(0).is_empty());
        assert!(!search.reaches(4) && !search.reaches(-1));
    }

    #[test]
    fn apart_rounds_as_32_bit_floats() {
        let a = Vec3::new(0.1, 0.2, 0.3);
        let b = Vec3::new(1.7, -2.9, 4.4);
        let single = |v: f64| v as f32 as f64;
        let (x, y, z) = (
            single(single(1.7) - single(0.1)),
            single(single(-2.9) - single(0.2)),
            single(single(4.4) - single(0.3)),
        );
        let squares = single(single(single(x * x) + single(y * y)) + single(z * z));
        assert_eq!(WalkSearch::apart(a, b), single(squares.sqrt()));
    }
}
