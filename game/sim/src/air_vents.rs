//! One answer for the blast (Falls) and InnerWater's burst. Ship space; no match state.

use crate::aabb::Aabb;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::transform3d::Transform3D;
use crate::vec2::Vec2;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct AirVents {
    /// Those water can pass, then those shut until they fail (SinkSchedule).
    openings: Vec<ShipOpening>,
    sides: Vec<i32>,
    spans: Vec<Aabb>,
    shut: Vec<u8>,
    touching: Vec<Vec<i32>>,
}

impl AirVents {
    /// Its passages, the openings water can pass after the hit, then those failing, in order.
    pub fn new(
        structure: Arc<ShipStructure>,
        passages: Vec<ShipOpening>,
        failing: Vec<ShipOpening>,
    ) -> Self {
        let passing = passages.len();
        let mut openings = passages;
        openings.extend(failing);
        let mut touching: Vec<Vec<i32>> = vec![Vec::new(); structure.cells.len()];
        let mut sides = Vec::new();
        let mut spans = Vec::new();
        let mut shut = Vec::new();
        for (index, opening) in openings.iter().enumerate() {
            shut.push(u8::from(index >= passing));
            spans.push(Aabb::new(
                opening.centre - (opening.size * 0.5),
                opening.size,
            ));
            for place in &opening.joins {
                let cell = structure.cell_named(place);
                sides.push(cell);
                if cell != -1 && !touching[cell as usize].contains(&(index as i32)) {
                    touching[cell as usize].push(index as i32);
                }
            }
        }

        AirVents {
            openings,
            sides,
            spans,
            shut,
            touching,
        }
    }

    /// A piece's ways out once she breaks: every cell they join its, middle on its span (ShipPieces).
    pub fn kept(
        openings: &[ShipOpening],
        structure: &Arc<ShipStructure>,
        span: Vec2,
    ) -> Vec<ShipOpening> {
        let mut found = Vec::new();
        for opening in openings {
            let mut ours = opening.centre.x >= span.x && opening.centre.x <= span.y;
            for place in &opening.joins {
                if place != ShipOpening::SEA && place != ShipOpening::SKY {
                    ours = ours && structure.cell_named(place) != -1;
                }
            }

            if ours {
                found.push(opening.clone());
            }
        }

        found
    }

    /// By index as `way_out` names them.
    pub fn openings(&self) -> &[ShipOpening] {
        &self.openings
    }

    /// Private in C#, whose golden test reads it by reflection: the narrowest door for that test.
    pub fn span(&self, index: i32) -> Aabb {
        self.spans[index as usize]
    }

    /// Its opening not shut whose top is highest in the world (the last its water reaches), or -1.
    pub fn way_out(&self, cell: i32, pose: &Arc<ShipPose>) -> i32 {
        if cell < 0 || cell >= self.touching.len() as i32 {
            return -1;
        }

        let mut best = -1;
        let mut highest = f64::NEG_INFINITY;
        for &index in &self.touching[cell as usize] {
            let passage = &self.openings[index as usize].name;
            let shut = self.shut[index as usize] == 1
                || pose.doors_shut.get(passage).copied().unwrap_or(0.0) >= 1.0;
            if shut && pose.opened.get(passage).copied().unwrap_or(0) < 2 {
                continue;
            }

            let top = Self::top_of(pose.transform, self.spans[index as usize]);
            if top > highest {
                best = index;
                highest = top;
            }
        }

        best
    }

    /// -1 for the sea or the sky.
    pub fn beyond(&self, index: i32, cell: i32) -> i32 {
        let at = (index * 2) as usize;
        if self.sides[at] == cell {
            self.sides[at + 1]
        } else {
            self.sides[at]
        }
    }

    pub fn top_of(ship: Transform3D, box_: Aabb) -> f64 {
        let basis = ship.basis;
        let half = box_.size * 0.5;
        let spread = (SimMath::abs(basis.x().y) * half.x)
            + (SimMath::abs(basis.y().y) * half.y)
            + (SimMath::abs(basis.z().y) * half.z);
        (ship * box_.get_center()).y + spread
    }
}
