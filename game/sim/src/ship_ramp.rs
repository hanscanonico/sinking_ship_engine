//! Stairs: a rectangle whose height runs linearly along one axis, open beneath or a solid wedge.

use crate::eye_clearance::STAIR_DEPTH;
use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum RampAxis {
    #[default]
    X = 0,
    Z = 1,
}

#[derive(Clone, Debug)]
pub struct ShipRamp {
    /// Position is its (x, z) minimum corner.
    pub area: Rect2,
    pub axis: RampAxis,
    /// At the area's minimum along the axis.
    pub start_height: f64,
    pub end_height: f64,
    /// Inside her lines: her hull is not lofted round it. No rule reads it.
    pub fitted: bool,
    /// Treads on stringers, the room beneath free; else a solid wedge (ADR 0485).
    pub open: bool,
}

impl Default for ShipRamp {
    fn default() -> Self {
        ShipRamp {
            area: Default::default(),
            axis: Default::default(),
            start_height: 0.0,
            end_height: 0.0,
            fitted: false,
            open: false,
        }
    }
}

impl ShipRamp {
    pub fn contains(&self, x: f64, z: f64) -> bool {
        let end = self.area.end();
        x >= self.area.position.x && x <= end.x && z >= self.area.position.y && z <= end.y
    }

    /// Held at the end heights beyond the ends.
    pub fn height_at(&self, x: f64, z: f64) -> f64 {
        let along_x = self.axis == RampAxis::X;
        let along = if along_x { x } else { z };
        let start = if along_x {
            self.area.position.x
        } else {
            self.area.position.y
        };
        let length = if along_x {
            self.area.size.x
        } else {
            self.area.size.y
        };
        SimMath::lerp(
            self.start_height,
            self.end_height,
            SimMath::clamp((along - start) / length, 0.0, 1.0),
        )
    }

    /// Where the wedge stands.
    pub fn base(&self) -> f64 {
        SimMath::min(self.start_height, self.end_height)
    }

    /// Its underside over a place, the lowest within `reach` of it along its run.
    pub fn underside(&self, x: f64, z: f64, reach: f64) -> f64 {
        if !self.open {
            return self.base();
        }

        let (a, b) = match self.axis {
            RampAxis::X => (self.height_at(x - reach, z), self.height_at(x + reach, z)),
            RampAxis::Z => (self.height_at(x, z - reach), self.height_at(x, z + reach)),
        };
        SimMath::max(SimMath::min(a, b) - STAIR_DEPTH, self.base())
    }

    /// The part of its area under which a head this high does not go: from its foot up.
    pub fn too_low_for(&self, head: f64) -> Rect2 {
        let rise = SimMath::abs(self.end_height - self.start_height);
        if !self.open || rise <= 0.0 {
            return self.area;
        }

        let share = SimMath::clamp((head + STAIR_DEPTH - self.base()) / rise, 0.0, 1.0);
        let size = match self.axis {
            RampAxis::X => Vec2::new(self.area.size.x * share, self.area.size.y),
            RampAxis::Z => Vec2::new(self.area.size.x, self.area.size.y * share),
        };
        let foot_first = self.start_height < self.end_height;
        let past = if foot_first {
            Vec2::ZERO
        } else {
            self.area.size - size
        };
        Rect2::new(self.area.position + past, size)
    }

    /// End 0 is the start, 1 the end.
    pub fn end_edge(&self, end: i32) -> Vec<Vec2> {
        let low = self.area.position;
        let high = self.area.end();
        if self.axis == RampAxis::X {
            let x = if end == 0 { low.x } else { high.x };
            return vec![Vec2::new(x, low.y), Vec2::new(x, high.y)];
        }

        let z = if end == 0 { low.y } else { high.y };
        vec![Vec2::new(low.x, z), Vec2::new(high.x, z)]
    }

    pub fn end_point(&self, end: i32) -> Vec3 {
        let edge = self.end_edge(end);
        let middle = (edge[0] + edge[1]) * 0.5;
        let height = if end == 0 {
            self.start_height
        } else {
            self.end_height
        };
        Vec3::new(middle.x, height, middle.y)
    }

    /// What a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipRamp {
        self.clone()
    }
}
