//! The air pockets a bot in the water knows of (§5b.3, Q22, D10): the cells it has seen holding
//! trapped air over water — from its eye, nothing between — each with the spot where a swimmer
//! floats in it, its head in the air; kept until it sees one gone. Seen, never foreseen: only
//! the pose its view hands it. Nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotPockets.cs`.

use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The air pockets a bot in the water knows of (§5b.3, Q22, D10): the cells it has seen holding trapped air over water — from its eye, nothing between — each with the spot where a swimmer floats in it, its head in the air; kept until it sees one gone. Seen, never foreseen: only the pose its view hands it. Nothing here rolls the bot's stream.
pub struct BotPockets {
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
    eye: f64,
    /// The pockets it knows, in the order it first saw them: their cells, and where in each a swimmer's feet float.
    cells: Vec<i32>,
    spots: Vec<Vec3>,
}

impl BotPockets {
    pub fn new(surfaces: Shared<Surfaces>, rules: Arc<BrawlRules>, eye_height: f64) -> Self {
        BotPockets {
            surfaces,
            rules,
            eye: eye_height,
            cells: Vec::new(),
            spots: Vec::new(),
        }
    }

    /// Looks round from a swimmer's feet under a pose: each pocket in sight it now knows, where it floats in it as near it as the cell allows; each it knew that it sees gone, it forgets.
    pub fn look(&mut self, feet: Vec3, pose: &Arc<ShipPose>) {
        let eye = feet + (Vec3::UP * self.eye);
        for cell in 0..pose.pockets.len() as i32 {
            let known = self.cells.iter().position(|&kept| kept == cell);
            let spot = self.spot(cell, feet, pose);
            if spot == Vec3::INF {
                if let Some(known) = known {
                    let head = self.head(self.spots[known]);
                    if self.surfaces.borrow().line_of_sight(eye, head, pose) {
                        self.cells.remove(known);
                        self.spots.remove(known);
                    }
                }

                continue;
            }

            let head = self.head(spot);
            if !self.surfaces.borrow().line_of_sight(eye, head, pose) {
                continue;
            }

            match known {
                None => {
                    self.cells.push(cell);
                    self.spots.push(spot);
                }
                Some(known) => self.spots[known] = spot,
            }
        }
    }

    /// The nearest spot of a pocket it knows that a swim of a reach from a point reaches — none it floats in already — or INF.
    pub fn nearest(&self, feet: Vec3, reach: f64, pose: &Arc<ShipPose>) -> Vec3 {
        let here = pose.cell_at(self.head(feet));
        let mut best = Vec3::INF;
        let mut best_distance = reach;
        for (index, &cell) in self.cells.iter().enumerate() {
            let distance = feet.distance_to(self.spots[index]);
            if cell != here && distance <= best_distance {
                best = self.spots[index];
                best_distance = distance;
            }
        }

        best
    }

    /// Where a body might float in a cell's pocket, as near feet as the cell's box holds it: Vec3.Inf for a cell with no pocket, too narrow for a body, or with no water over its floor to float on — or where that body's head would be out of the pocket's air.
    fn spot(&self, cell: i32, feet: Vec3, pose: &ShipPose) -> Vec3 {
        if pose.pockets[cell as usize] <= 0.0 {
            return Vec3::INF;
        }

        let cells = pose
            .cells
            .as_ref()
            .expect("a pose with pockets keeps its cells");
        let bounds = cells.box_of(cell);
        let radius = self.rules.body_radius;
        if bounds.size.x <= radius * 2.0 || bounds.size.z <= radius * 2.0 {
            return Vec3::INF;
        }

        let end = bounds.end();
        let mut at = Vec3::new(
            SimMath::clamp(feet.x, bounds.position.x + radius, end.x - radius),
            bounds.position.y,
            SimMath::clamp(feet.z, bounds.position.z + radius, end.z - radius),
        );
        let floor_height = pose.world_height(at);
        if pose.levels[cell as usize] <= floor_height + CellMap::DRY {
            return Vec3::INF;
        }

        // Afloat as a crawler would be first: under a crawl space's roof, that is where it
        // floats; anywhere else it stands taller and floats deeper.
        let water = pose.water_height(at);
        at = at.with_y(water - self.rules.swim_depth_of_height(self.rules.crawl_height));
        let height = self.rules.height_at(&self.surfaces.borrow(), at);
        at = at.with_y(water - self.rules.swim_depth_of_height(height));
        if pose.in_pocket(self.head(at)) {
            at
        } else {
            Vec3::INF
        }
    }

    /// Where the head of a body with its feet at a point is, as tall as it stands there.
    fn head(&self, feet: Vec3) -> Vec3 {
        let height = self.rules.height_at(&self.surfaces.borrow(), feet);
        feet + (Vec3::UP * self.rules.head_height_height(height))
    }
}
