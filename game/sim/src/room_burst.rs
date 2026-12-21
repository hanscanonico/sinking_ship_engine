//! A room giving way under pressure (ADR 0311), and what stands before it as it does.

use crate::brawl_rules::BrawlRules;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::ticks::Ticks;
use crate::vec3::Vec3;

#[derive(Clone, Debug)]
pub struct RoomBurst {
    pub opening: ShipOpening,
    /// It strains from here.
    pub warned_at: i32,
    pub at: i32,
    /// Metres of sea on it as it gave way.
    pub head: f64,
    pub piece: i32,
}

impl RoomBurst {
    /// Seconds: a room straining longer is not told of till then.
    pub const LONGEST_STRAIN: f64 = 12.0;

    /// Metres over the feet a body is looked for: a floor's top is the space over it.
    pub const LIFT: f64 = 0.05;

    pub fn warned_at(strains: i32, bursts: i32, least: f64) -> i32 {
        let latest = bursts - Ticks::from_seconds(least);
        let earliest = bursts - Ticks::from_seconds(Self::LONGEST_STRAIN);
        SimMath::max_i32(
            SimMath::max_i32(SimMath::min_i32(strains, latest), earliest),
            0,
        )
    }

    pub fn strains(&self, tick: i32) -> bool {
        tick >= self.warned_at && tick < self.at
    }

    /// The room that gives way.
    pub fn cell(&self) -> &str {
        &self.opening.joins[0]
    }

    /// Unit, out of the side that burst, in her axes.
    pub fn toward(&self, structure: &ShipStructure) -> Vec3 {
        let axis = self.opening.facing().max(0) as usize;
        let into = structure.cell_named(&self.opening.opens_toward);
        let (side, sign) = if into != CellMap::NONE {
            (into, 1.0)
        } else {
            (structure.cell_named(self.cell()), -1.0)
        };
        let middle = structure
            .cells
            .get(side as usize)
            .map_or(self.opening.centre, |cell| (cell.low + cell.high) * 0.5);
        let way = sign * SimMath::sign(middle[axis] - self.opening.centre[axis]);
        match axis {
            0 => Vec3::new(way, 0.0, 0.0),
            1 => Vec3::new(0.0, way, 0.0),
            _ => Vec3::new(0.0, 0.0, way),
        }
    }

    /// m/s flat along her decks, on a body `height` tall in the space it bursts into; None past it.
    pub fn throws(
        &self,
        rules: &BrawlRules,
        structure: &ShipStructure,
        pose: &ShipPose,
        feet: Vec3,
        height: f64,
    ) -> Option<Vec3> {
        let into = structure.cell_named(&self.opening.opens_toward);
        if rules.burst_reach <= 0.0 || pose.cell_at(feet + (Vec3::UP * Self::LIFT)) != into {
            return None;
        }

        let toward = self.toward(structure);
        let half = self.opening.size * 0.5;
        let middle = feet + (Vec3::UP * height * 0.5);
        let body = feet.with_y(SimMath::clamp(
            self.opening.centre.y,
            feet.y,
            feet.y + height,
        ));
        let near = self.opening.centre + (body - self.opening.centre).clamp(-half, half);
        let r = body.distance_to(near);
        if (middle - self.opening.centre).dot(toward) <= 0.0 || r >= rules.burst_reach {
            return None;
        }

        let away = (middle - near).with_y(0.0);
        let flat = if away.length() > Self::LIFT {
            away.normalized()
        } else {
            Vec3::ZERO
        };
        let heading = (toward.with_y(0.0) + flat).normalized();
        let hard = SimMath::clamp(self.head / rules.burst_full_head, 0.0, 1.0);
        let speed = rules.burst_speed * (1.0 - (r / rules.burst_reach)) * SimMath::sqrt(hard);
        Some(heading * speed)
    }
}
