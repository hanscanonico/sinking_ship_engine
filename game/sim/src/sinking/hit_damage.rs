use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_wall::{ShipWall, WallAxis};
use crate::vec3::Vec3;

/// What the iceberg hit does to her before any water moves (HitMapper). Never in a snapshot.
#[derive(Clone, Debug)]
pub struct HitDamage {
    /// The gash's span within her hit zone; ToX at or under FromX when it misses the zone.
    pub from_x: f64,
    pub to_x: f64,
    /// One GASH opening per cell the gash crosses within its bite, in her cells' order.
    pub openings: Vec<ShipOpening>,
    /// Along her shell, aft to fore: where it is seen from outside.
    pub trace: Vec<Vec3>,
    /// The watertight walls next to its ends, and the share of their strength they keep.
    pub weakened: Vec<String>,
    pub weakened_to: f64,
    /// Watertight doors that jam open as she shuts them.
    pub jammed: Vec<String>,
    /// Openings that start shut but were left open (a porthole).
    pub left_open: Vec<String>,
    /// Metres, drawn once a match from SinkScenario.wave_height; 0 a still sea (ShippedWater).
    pub wave_height: f64,
    /// Metres: where the bottom she can rest on lies (Seabed).
    pub sea_depth: f64,
}

impl HitDamage {
    /// Watertight compartments holed: the spans between her walls across holding a hole's centre.
    pub fn compartments(&self, walls: &[ShipWall]) -> usize {
        let mut holed: Vec<usize> = self
            .openings
            .iter()
            .map(|opening| {
                walls
                    .iter()
                    .filter(|wall| wall.axis == WallAxis::Across && wall.at < opening.centre.x)
                    .count()
            })
            .collect();
        holed.sort_unstable();
        holed.dedup();
        holed.len()
    }

    /// m².
    pub fn area(&self) -> f64 {
        let mut total = 0.0;
        for opening in &self.openings {
            total += opening.area;
        }

        total
    }
}

impl Default for HitDamage {
    fn default() -> Self {
        HitDamage {
            from_x: 0.0,
            to_x: 0.0,
            openings: Vec::new(),
            trace: Vec::new(),
            weakened: Vec::new(),
            weakened_to: 1.0,
            jammed: Vec::new(),
            left_open: Vec::new(),
            wave_height: 0.0,
            sea_depth: f64::INFINITY,
        }
    }
}
