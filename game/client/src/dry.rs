//! Her hull as the boxes the sea is held off in (`shoal_render::DryHold`): where the nearest
//! surface is her inside, the sea is not drawn only if its surface there lies within her
//! hull, so a dry room under her waterline shows no sea and a deckhouse gone under does.
//!
//! Her drawn shell (`HullShape`) cut along her into [`BOXES`] stretches, each from her keel
//! to her sheer and as wide as she is anywhere in it; each placed every frame by the piece of
//! her standing under its middle, so the boxes part with her.

use drawing::hull_shape::HullShape;
use glam::{Mat4, Vec3};
use shoal_render::DryHold;
use sim::ship_layout::ShipLayout;

/// How many boxes her hull is cut into.
pub const BOXES: usize = 12;

/// Heights tried up each stretch of her for how wide she is.
const HEIGHTS: usize = 8;

/// Each box's middle and half-extents in her ship space.
#[derive(Clone, Debug, Default)]
pub struct DryHull {
    boxes: Vec<(Vec3, Vec3)>,
}

impl DryHull {
    /// Her shell's boxes; none for a layout without a structure (her inside then holds the
    /// sea off wherever it is nearest, as before).
    pub fn of(layout: &ShipLayout) -> DryHull {
        if layout.structure.is_none() {
            return DryHull::default();
        }
        DryHull::of_shell(&HullShape::of(layout))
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

    /// The boxes in the world this frame: `piece` the matrix of the piece of her an x along
    /// her lies on.
    pub fn holds(&self, piece: impl Fn(f32) -> Mat4) -> Vec<DryHold> {
        self.boxes
            .iter()
            .map(|&(middle, half)| DryHold {
                to_local: (piece(middle.x) * Mat4::from_translation(middle)).inverse(),
                half,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steamer() -> std::sync::Arc<ShipLayout> {
        std::sync::Arc::clone(&bots::config("steamer", 1, 4).ship)
    }

    #[test]
    fn her_hull_is_cut_into_boxes_along_her() {
        let layout = steamer();
        let hull = DryHull::of(&layout);
        assert_eq!(hull.count(), BOXES);
        let holds = hull.holds(|_| Mat4::IDENTITY);
        // Her waterline amidships is in her; a point well off her side, or high over her
        // decks, is not.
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
