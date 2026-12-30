//! What of her keeps the open sea and all afloat on it out: her plating and her closed houses.

use sim::ship_layout::ShipLayout;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use std::sync::Arc;

pub struct Bulk {
    structure: Arc<ShipStructure>,
    /// Corners of the cells no plating cuts: a hull's own reach out past it at her ends.
    houses: Vec<(Vec3, Vec3)>,
}

impl Bulk {
    /// None for a ship of no cells.
    pub fn of(layout: &ShipLayout) -> Option<Bulk> {
        let structure = Arc::clone(layout.structure.as_ref()?);
        let houses = structure
            .cells
            .iter()
            .filter(|cell| cell.shape >= 1.0 && cell.kind != CellKind::OpenWell)
            .map(|cell| (cell.low, cell.high))
            .collect();
        Some(Bulk { structure, houses })
    }

    /// Whether a point of her space is within them, or within `margin` metres of them.
    pub fn holds(&self, at: Vec3, margin: f64) -> bool {
        let way = if at.z >= 0.0 { 1 } else { -1 };
        let plated = [at.y, at.y - margin, at.y + margin].iter().any(|&y| {
            let breadth = self.structure.half_breadth(at.x, y, way);
            breadth > 0.0 && at.z.abs() < breadth + margin
        });
        plated
            || self.houses.iter().any(|(low, high)| {
                (low.x - margin..high.x + margin).contains(&at.x)
                    && (low.y - margin..high.y + margin).contains(&at.y)
                    && (low.z - margin..high.z + margin).contains(&at.z)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flotsam::{hull, Flotsam};
    use crate::fx_cue::Piece;
    use glam::{Vec2, Vec3 as Point};

    fn barque() -> Bulk {
        Bulk::of(&bots::config("barque", 1, 4).ship).expect("her structure")
    }

    #[test]
    fn she_is_held_as_wide_as_her_plating_and_her_poop_stands_over_it() {
        let bulk = barque();
        let beam = bulk.structure.half_breadth(0.0, -1.0, 1);
        assert!(beam > 2.0);
        assert!(bulk.holds(Vec3::new(0.0, -1.0, beam - 0.1), 0.0));
        assert!(!bulk.holds(Vec3::new(0.0, -1.0, beam + 0.1), 0.0));
        assert!(bulk.holds(Vec3::new(0.0, -1.0, beam + 0.1), 0.3));
        assert!(!bulk.holds(Vec3::new(0.0, 30.0, 0.0), 0.3));
        assert!(!bulk.houses.is_empty());
        for (low, high) in &bulk.houses {
            assert!(bulk.holds((*low + *high) * 0.5, 0.0));
        }
    }

    #[test]
    fn beside_her_narrow_bow_a_point_is_out_of_her() {
        let bulk = Bulk::of(&bots::config("ferry", 1, 4).ship).expect("her structure");
        assert!(!bulk.holds(Vec3::new(22.5, 1.7, 5.25), 0.0));
        assert!(!bulk.holds(Vec3::new(22.5, 1.7, -5.25), 0.0));
        assert!(
            bulk.holds(Vec3::new(22.5, 1.7, 3.5), 0.0),
            "in her car deck"
        );
        assert!(bulk.holds(Vec3::new(0.0, 6.0, 0.0), 0.0), "in her house");
    }

    #[test]
    fn every_closed_room_of_the_fleet_is_hers() {
        for ship in [
            "barque",
            "ferry",
            "freighter",
            "steamer",
            "titanic",
            "trawler",
            "tug",
        ] {
            let bulk = Bulk::of(&bots::config(ship, 1, 4).ship).expect("her structure");
            for cell in &bulk.structure.cells {
                // A tank's box reaches out past her bilge: its side toward her keel's line.
                let y = (cell.low.y + cell.high.y) * 0.5;
                let inward = 0.0f64.clamp(cell.low.z, cell.high.z);
                let within = Vec3::new((cell.low.x + cell.high.x) * 0.5, y, inward);
                assert!(
                    cell.kind == CellKind::OpenWell || bulk.holds(within, 0.0),
                    "{ship}: {} is not",
                    cell.name
                );
            }
        }
    }

    /// The most it went in a frame, whether she came over it, and whether it lies in her at the end.
    fn come_over(crate_at: Point, she: impl Fn(f32) -> Point) -> (f32, bool, bool) {
        let bulk = barque();
        let half = hull(Piece::Crate).half.length();
        let mut flotsam = Flotsam::new();
        flotsam.ride(0.0);
        flotsam.rise(Piece::Crate, crate_at, Vec2::NEG_Y);
        let mut last = flotsam.pieces()[0].at;
        let (mut most, mut pushed, mut held) = (0.0f32, false, false);
        for frame in 1..=60 * 25 {
            let seconds = frame as f32 / 60.0;
            let her = she(seconds);
            flotsam.ride(seconds);
            let holds = |at: Point, margin: f32| {
                let at = at - her;
                let at = Vec3::new(f64::from(at.x), f64::from(at.y), f64::from(at.z));
                bulk.holds(at, f64::from(margin))
            };
            pushed |= holds(flotsam.pieces()[0].at, half);
            flotsam.keep_out(holds);
            let at = flotsam.pieces()[0].at;
            held = holds(at, half * 0.9);
            most = most.max(Vec2::new(at.x - last.x, at.z - last.z).length());
            last = at;
        }
        (most, pushed, held)
    }

    #[test]
    fn a_crate_she_drives_against_goes_before_her_side() {
        // 1.2 m/s to starboard, her deck 1.5 m over the sea.
        let she = |seconds: f32| Point::new(0.0, 1.5, 1.2 * seconds);
        let (most, pushed, held) = come_over(Point::new(0.0, 0.0, 30.0), she);
        assert!(pushed, "she never came over it");
        assert!(!held, "it lies in her");
        assert!(most < 0.05, "a jump of {most} m");
    }

    #[test]
    fn a_crate_over_her_sunk_deck_slides_off_it_as_it_comes_up() {
        let she = |seconds: f32| Point::new(8.0, -3.0 + 0.4 * seconds.min(12.0), 0.0);
        let (most, pushed, held) = come_over(Point::new(0.0, 0.0, 0.5), she);
        assert!(pushed, "she never came up under it");
        assert!(!held, "it lies in her");
        assert!(most < 0.09, "a jump of {most} m");
    }
}
