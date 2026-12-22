//! Her hull and houses as boxes the sea is held off in, placed by her pieces: they part with her.

use drawing::axes::point;
use drawing::hull_shape::HullShape;
use glam::{Mat4, Vec3};
use shoal_render::DryBox;
use sim::ship_layout::ShipLayout;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_structure::ShipStructure;

pub const BOXES: usize = 12;

/// Heights tried up each stretch of her for how wide she is.
const HEIGHTS: usize = 8;

/// In her ship space.
#[derive(Clone, Debug, Default)]
pub struct DryHull {
    boxes: Vec<(Vec3, Vec3)>,
}

impl DryHull {
    /// None without a structure: her inside then holds the sea off wherever it is nearest.
    pub fn of(layout: &ShipLayout) -> DryHull {
        let Some(structure) = &layout.structure else {
            return DryHull::default();
        };
        let mut hull = DryHull::of_shell(&HullShape::of(layout));
        hull.hold_houses(structure);
        hull
    }

    /// Her closed cells that stand out of her shell's boxes: a house is dragged under with its air.
    fn hold_houses(&mut self, structure: &ShipStructure) {
        let shell = self.boxes.clone();
        for cell in &structure.cells {
            let (low, high) = (point(cell.low), point(cell.high));
            let top = Vec3::new((low.x + high.x) * 0.5, high.y, (low.z + high.z) * 0.5);
            let within = |(middle, half): &(Vec3, Vec3)| (top - middle).abs().cmple(*half).all();
            if cell.kind != CellKind::OpenWell && !shell.iter().any(within) {
                self.boxes.push(((low + high) * 0.5, (high - low) * 0.5));
            }
        }
    }

    pub fn of_shell(shell: &HullShape) -> DryHull {
        let (Some(&aft), Some(&fore)) = (shell.stations.first(), shell.stations.last()) else {
            return DryHull::default();
        };
        let step = (fore - aft) / BOXES as f64;
        let mut boxes = Vec::with_capacity(BOXES);
        for k in 0..BOXES {
            let (from, to) = (aft + step * k as f64, aft + step * (k + 1) as f64);
            let (mut low, mut top, mut wide) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
            for t in 0..=4 {
                let x = (from + (to - from) * t as f64 / 4.0).clamp(aft, fore);
                let (keel, sheer) = (shell.keel(x), shell.sheer(x));
                if keel.is_nan() || sheer.is_nan() {
                    continue;
                }
                low = low.min(keel);
                top = top.max(sheer);
                for h in 0..=HEIGHTS {
                    let y = keel + (sheer - keel) * h as f64 / HEIGHTS as f64;
                    for way in [1, -1] {
                        let reach = shell.breadth(x, y, way).abs();
                        if reach.is_finite() {
                            wide = wide.max(reach);
                        }
                    }
                }
            }
            if !low.is_finite() || !top.is_finite() || wide <= 0.0 {
                continue;
            }
            let middle = Vec3::new(((from + to) * 0.5) as f32, ((low + top) * 0.5) as f32, 0.0);
            let half = Vec3::new(
                ((to - from) * 0.5) as f32,
                ((top - low) * 0.5) as f32,
                wide as f32,
            );
            boxes.push((middle, half));
        }
        DryHull { boxes }
    }

    pub fn count(&self) -> usize {
        self.boxes.len()
    }

    /// `piece`: the matrix of the piece of her an x along her lies on.
    pub fn holds(&self, piece: impl Fn(f32) -> Mat4) -> Vec<DryBox> {
        self.boxes
            .iter()
            .map(|&(middle, half)| DryBox {
                to_local: (piece(middle.x) * Mat4::from_translation(middle)).inverse(),
                half,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_render::MAX_DRY_BOXES;

    fn steamer() -> std::sync::Arc<ShipLayout> {
        std::sync::Arc::clone(&bots::config("steamer", 1, 4).ship)
    }

    #[test]
    fn her_hull_is_cut_into_boxes_along_her() {
        let layout = steamer();
        let hull = DryHull::of(&layout);
        assert_eq!(DryHull::of_shell(&HullShape::of(&layout)).count(), BOXES);
        let holds = hull.holds(|_| Mat4::IDENTITY);
        let inside = |p: Vec3| {
            holds.iter().any(|h| {
                let q = h.to_local.transform_point3(p);
                q.abs().cmple(h.half).all()
            })
        };
        let middle = holds[BOXES / 2]
            .to_local
            .inverse()
            .transform_point3(Vec3::ZERO);
        assert!(inside(Vec3::new(middle.x, 0.0, 0.0)));
        assert!(!inside(Vec3::new(middle.x, 0.0, 40.0)));
        assert!(!inside(Vec3::new(middle.x, 60.0, 0.0)));
    }

    /// Dragged under with their air, they showed the open sea across the room (ADR 0343).
    #[test]
    fn her_houses_over_her_deck_are_held_dry_too() {
        for ship in [
            "trawler",
            "tug",
            "barque",
            "steamer",
            "ferry",
            "freighter",
            "titanic",
        ] {
            let layout = std::sync::Arc::clone(&bots::config(ship, 1, 4).ship);
            let holds = DryHull::of(&layout).holds(|_| Mat4::IDENTITY);
            assert!(holds.len() <= MAX_DRY_BOXES, "{ship}: {}", holds.len());
            let structure = layout.structure.as_ref().expect("her structure");
            for cell in &structure.cells {
                let middle = point((cell.low + cell.high) * 0.5);
                let held = holds.iter().any(|h| {
                    let q = h.to_local.transform_point3(middle);
                    q.abs().cmple(h.half).all()
                });
                assert!(
                    held || cell.kind == CellKind::OpenWell,
                    "{ship}: {}",
                    cell.name
                );
            }
        }
    }

    #[test]
    fn the_boxes_go_with_her_pieces() {
        let hull = DryHull::of(&steamer());
        let moved = Mat4::from_translation(Vec3::new(0.0, -5.0, 0.0));
        let still = hull.holds(|_| Mat4::IDENTITY);
        let sunk = hull.holds(|_| moved);
        let a = still[0].to_local.inverse().transform_point3(Vec3::ZERO);
        let b = sunk[0].to_local.inverse().transform_point3(Vec3::ZERO);
        assert!((a - b - Vec3::new(0.0, 5.0, 0.0)).length() < 1e-4);
    }
}
