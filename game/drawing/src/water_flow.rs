//! How her water flows as it is drawn (ADR 0055): what the sim's currents have it doing at a
//! point of a cell's water — drawn in toward an opening on the side it stands higher, thrown out
//! of one as a jet on the other (`Currents::at`) — and what they leave out, the water a pour
//! lands spreading out from where it lands: Q / (2 π r h) at r out across her from where it
//! lands with the water h deep there (the sim's own sink round a hole in a floor, turned out),
//! never faster than it falls in, nothing past `SPREAD_REACH`. Presentation only (D5): ship
//! space, the sim's axes, read under the pose the frame draws.
//!
//! A cell's flow is drawn from a `FlowGrid`: the flow asked at points `GRID` apart over its box,
//! each then averaged with its neighbours (the sim's jet stops dead at its edge; water does
//! not), and read between them. Asking the currents is dear, so a drawing makes a cell's grid
//! afresh only now and then (`InnerWater`'s `FLOW_EVERY`).
//!
//! **Client glue.** Make one per piece of her with that piece's currents (`Currents::of_piece`'s
//! ingredients), give it to `InnerWater::with_flow`; each frame, before `InnerWater::show`, call
//! `under` with the piece's pose and the pours landing (`Pours::landings`).

use sim::aabb::Aabb;
use sim::currents::Currents;
use sim::rect2::Rect2;
use sim::ship_pose::ShipPose;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How far across her a pour's spread is drawn from where it lands, in metres.
pub const SPREAD_REACH: f64 = 6.0;
/// The shallowest water a spread is reckoned over, in metres (the sim's `Currents::SHALLOWEST`).
pub(crate) const SHALLOWEST: f64 = 0.05;
/// How near where it lands a spread is reckoned as if from this far, in metres: it goes no
/// faster there than here.
pub const SPLASH: f64 = 0.25;
/// How far in from its box's sides a point of a cell's water is asked about, in metres: a
/// side is its neighbour's as much as its own.
pub(crate) const IN_FROM_SIDE: f64 = 0.02;
/// How far apart the points of a cell's flow grid stand, in metres.
pub const GRID: f64 = 0.5;

/// A pour landing on her water: the cell it lands in, where (ship space), the water it brings
/// in m³ a second, and how fast it comes down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub cell: i32,
    pub at: Vec3,
    pub flow: f64,
    pub speed: f64,
}

pub struct WaterFlow {
    currents: Option<Currents>,
    pose: Option<Arc<ShipPose>>,
    landings: Vec<Landing>,
}

impl WaterFlow {
    /// A piece's water flowing as its currents have it; with none, only as its pours spread.
    pub fn new(currents: Option<Currents>) -> WaterFlow {
        WaterFlow {
            currents,
            pose: None,
            landings: Vec::new(),
        }
    }

    /// The flow as it stands under a pose, the pours landing on her water as they are.
    pub fn under(&mut self, pose: Arc<ShipPose>, landings: &[Landing]) {
        self.pose = Some(pose);
        self.landings.clear();
        self.landings
            .extend(landings.iter().filter(|l| l.flow > 0.0 && l.speed > 0.0));
    }

    /// Whether any of a cell's water may be moving: a current reaches into its box, or a pour
    /// lands in it.
    pub(crate) fn moves_in(&mut self, cell: i32, aabb: Aabb) -> bool {
        if self.landings.iter().any(|l| l.cell == cell) {
            return true;
        }

        let (Some(currents), Some(pose)) = (self.currents.as_mut(), self.pose.as_ref()) else {
            return false;
        };
        let area = Rect2::new(
            Vec2::new(aabb.position.x, aabb.position.z),
            Vec2::new(aabb.size.x, aabb.size.z),
        );
        currents.fastest_in(pose, area).x > 0.0
    }

    /// A cell's flow grid (its box `aabb`, its water `depth` deep): none where none of its water
    /// moves.
    pub fn grid(&mut self, cell: i32, aabb: Aabb, depth: f64) -> Option<FlowGrid> {
        if !self.moves_in(cell, aabb) {
            return None;
        }

        let across = |size: f64| ((size / GRID).ceil() as usize).max(1) + 1;
        let (along, wide) = (across(aabb.size.x), across(aabb.size.z));
        let step_x = aabb.size.x / (along - 1) as f64;
        let step_z = aabb.size.z / (wide - 1) as f64;
        let height = aabb.position.y + depth;
        let mut asked = Vec::with_capacity(along * wide);
        for row in 0..wide {
            for column in 0..along {
                let point = Vec3::new(
                    aabb.position.x + step_x * column as f64,
                    height,
                    aabb.position.z + step_z * row as f64,
                );
                asked.push(self.at(cell, aabb, point, depth));
            }
        }

        if asked.iter().all(|flow| *flow == Vec2::ZERO) {
            return None;
        }

        // Each point averaged with its neighbours, by 1 2 1 each way.
        let mut flows = Vec::with_capacity(asked.len());
        for row in 0..wide {
            for column in 0..along {
                let mut sum = Vec2::ZERO;
                let mut weight = 0.0;
                for (dz, wz) in [(-1i64, 1.0), (0, 2.0), (1, 1.0)] {
                    for (dx, wx) in [(-1i64, 1.0), (0, 2.0), (1, 1.0)] {
                        let (r, c) = (row as i64 + dz, column as i64 + dx);
                        if r < 0 || c < 0 || r >= wide as i64 || c >= along as i64 {
                            continue;
                        }

                        sum = sum + asked[r as usize * along + c as usize] * (wx * wz);
                        weight += wx * wz;
                    }
                }

                flows.push(sum / weight);
            }
        }

        Some(FlowGrid {
            x: aabb.position.x,
            z: aabb.position.z,
            step_x,
            step_z,
            along,
            wide,
            flows,
        })
    }

    /// The flow at a point of a cell's water (its box `aabb`), `depth` deep there: x/z in ship
    /// space, metres a second.
    pub fn at(&mut self, cell: i32, aabb: Aabb, point: Vec3, depth: f64) -> Vec2 {
        let inside = Vec3::new(
            inward(point.x, aabb.position.x, aabb.end().x),
            point.y,
            inward(point.z, aabb.position.z, aabb.end().z),
        );
        let mut sum = Vec2::ZERO;
        let mut fastest: f64 = 0.0;
        if let (Some(currents), Some(pose)) = (self.currents.as_mut(), self.pose.as_ref()) {
            let current = currents.at(pose, inside);
            sum = current;
            fastest = current.length();
        }

        let h = depth.max(SHALLOWEST);
        for landing in self.landings.iter().filter(|l| l.cell == cell) {
            let out = Vec2::new(inside.x - landing.at.x, inside.z - landing.at.z);
            let r = out.length();
            if r >= SPREAD_REACH || r <= 1e-6 {
                continue;
            }

            // Faded out over the last of its reach, so no edge shows where it stops.
            let fade = ((SPREAD_REACH - r) / (SPREAD_REACH * 0.25)).min(1.0);
            let speed = (landing.flow / (std::f64::consts::TAU * r.max(SPLASH) * h))
                .min(landing.speed)
                * fade;
            sum = sum + out * (speed / r);
            fastest = fastest.max(speed);
        }

        sum.limit_length(fastest)
    }
}

/// A coordinate brought `IN_FROM_SIDE` in from either side of a span, or to its middle where the
/// span is narrower.
fn inward(at: f64, low: f64, high: f64) -> f64 {
    if high - low <= 2.0 * IN_FROM_SIDE {
        return (low + high) * 0.5;
    }

    at.clamp(low + IN_FROM_SIDE, high - IN_FROM_SIDE)
}

/// A cell's flow asked at points over its box and smoothed (`WaterFlow::grid`): `along` points
/// toward her bow from `x` `step_x` apart, `wide` across her from `z` `step_z` apart, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowGrid {
    x: f64,
    z: f64,
    step_x: f64,
    step_z: f64,
    along: usize,
    wide: usize,
    flows: Vec<Vec2>,
}

impl FlowGrid {
    /// The flow at a point of her (x, z), read between the grid's four points round it; the
    /// nearest edge's beyond them.
    pub fn at(&self, x: f64, z: f64) -> Vec2 {
        let place = |at: f64, from: f64, step: f64, count: usize| {
            let t = ((at - from) / step).clamp(0.0, (count - 1) as f64);
            let low = (t.floor() as usize).min(count.saturating_sub(2));
            (low, (t - low as f64).clamp(0.0, 1.0))
        };
        if self.along < 2 || self.wide < 2 {
            return self.flows.first().copied().unwrap_or(Vec2::ZERO);
        }

        let (column, u) = place(x, self.x, self.step_x, self.along);
        let (row, v) = place(z, self.z, self.step_z, self.wide);
        let point = |r: usize, c: usize| self.flows[r * self.along + c];
        let near = point(row, column).lerp(point(row, column + 1), u);
        let far = point(row + 1, column).lerp(point(row + 1, column + 1), u);
        near.lerp(far, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell() -> Aabb {
        Aabb::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 2.0, 3.0))
    }

    /// A pour's water spreads out from where it lands, slower further out, and nowhere in
    /// another cell.
    #[test]
    fn a_pours_water_spreads_out_from_where_it_lands() {
        let mut flow = WaterFlow::new(None);
        flow.landings.push(Landing {
            cell: 3,
            at: Vec3::new(2.0, 0.5, 1.5),
            flow: 1.0,
            speed: 3.0,
        });
        let near = flow.at(3, cell(), Vec3::new(2.6, 0.5, 1.5), 0.5);
        let far = flow.at(3, cell(), Vec3::new(3.8, 0.5, 1.5), 0.5);
        assert!(near.x > 0.0 && near.y.abs() < 1e-9, "out along +x: {near}");
        assert!(far.x < near.x, "slower further out");
        let expected = 1.0 / (std::f64::consts::TAU * 0.6 * 0.5);
        assert!((near.x - expected).abs() < 1e-9, "Q / (2 pi r h)");
        let toward = flow.at(3, cell(), Vec3::new(2.0, 0.5, 0.5), 0.5);
        assert!(
            toward.y < 0.0 && toward.x.abs() < 1e-9,
            "out along -z: {toward}"
        );
        assert_eq!(
            flow.at(4, cell(), Vec3::new(2.6, 0.5, 1.5), 0.5),
            Vec2::ZERO
        );
        // Where it comes down, no faster than it falls.
        let under = flow.at(3, cell(), Vec3::new(2.01, 0.5, 1.5), 0.01);
        assert!(under.length() <= 3.0 + 1e-9);
    }

    /// A cell's grid reads its flow between its points, smoothed, and is none where nothing
    /// moves.
    #[test]
    fn a_cells_grid_reads_its_flow_between_its_points() {
        let mut flow = WaterFlow::new(None);
        assert!(flow.grid(3, cell(), 0.5).is_none(), "nothing lands: still");
        flow.landings.push(Landing {
            cell: 3,
            at: Vec3::new(2.0, 0.5, 1.5),
            flow: 1.0,
            speed: 3.0,
        });
        let grid = flow.grid(3, cell(), 0.5).expect("a pour lands in it");
        assert!(
            flow.grid(5, cell(), 0.5).is_none(),
            "in another cell: still"
        );
        let east = grid.at(3.5, 1.5);
        let west = grid.at(0.5, 1.5);
        assert!(
            east.x > 0.0 && west.x < 0.0,
            "out either way: {east} {west}"
        );
        assert!((east.x + west.x).abs() < 1e-9, "alike either way");
        // Between two points it lies between them.
        let (a, b) = (grid.at(3.0, 1.5), grid.at(3.5, 1.5));
        let mid = grid.at(3.25, 1.5);
        assert!(mid.x <= a.x.max(b.x) + 1e-12 && mid.x >= a.x.min(b.x) - 1e-12);
        // Off the grid, its edge's.
        assert_eq!(grid.at(9.0, 1.5), grid.at(4.0, 1.5));
    }
}
