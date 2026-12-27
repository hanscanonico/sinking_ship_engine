//! What lies on her decks lower than a step, for a drawn foot to stand on (ADR 0531).

use crate::mooring_fittings::Placed;
use crate::{axes, mooring_fittings as mooring};
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::vec3::Vec3;

/// Metres out from its sides a foot comes up over, half a foot's own length or so.
const EASES: f64 = 0.12;

/// Metres its deck may lie off the floor a foot is over.
const SAME_DECK: f64 = 0.1;

#[derive(Clone, Debug)]
struct Lying {
    /// From her decks' frame to its own: along it, up, across it.
    to_own: Mat4,
    area: Rect2,
    deck: f64,
    tall: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Underfoot {
    lying: Vec<Lying>,
}

impl Underfoot {
    /// Her chain cables, rope coils and bitts; `indoors` is `sorting::indoors`.
    pub fn of(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Underfoot {
        let placed = mooring::placements(layout, indoors);
        Underfoot {
            lying: placed.iter().filter_map(lying).collect(),
        }
    }

    /// Metres over `floor` a foot there stands, 0 on bare deck.
    pub fn over(&self, foot: Vec3, floor: f64) -> f64 {
        let near = self
            .lying
            .iter()
            .filter(|lying| (lying.deck - floor).abs() < SAME_DECK);
        near.map(|lying| {
            let own = lying.to_own.transform_point3(axes::point(foot));
            let (low, high) = (lying.area.position, lying.area.end());
            let out = |at: f64, low: f64, high: f64| (low - at).max(at - high).max(0.0);
            let along = out(f64::from(own.x), low.x, high.x);
            let across = out(f64::from(own.z), low.y, high.y);
            lying.tall * (1.0 - along.hypot(across) / EASES).max(0.0)
        })
        .fold(0.0, f64::max)
    }
}

fn lying(placed: &Placed) -> Option<Lying> {
    let area = match placed.part {
        mooring::CHAIN => {
            let half = mooring::CHAIN_HALF;
            Rect2::from_xywh(0.0, -half, mooring::FATHOM, half * 2.0)
        }
        // Its coil alone, not the end led off it.
        mooring::COIL => {
            let whole = mooring::coil_box();
            let round = whole.size.y;
            Rect2::from_xywh(whole.position.x, -round * 0.5, round, round)
        }
        mooring::BITTS => mooring::bitts_box(),
        _ => return None,
    };
    Some(Lying {
        to_own: placed.place.inverse(),
        area,
        deck: placed.height,
        tall: placed.tall,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stands::{stand, way};
    use sim::vec2::Vec2;

    #[test]
    fn a_foot_comes_up_onto_a_cable_laid_aslant_and_down_past_it() {
        let along = Vec2::new(0.6, 0.8);
        let at = Vec3::new(4.0, 2.0, 1.0);
        let place = stand(
            axes::point(at),
            way(along),
            way(Vec2::new(along.y, -along.x)),
            GVec3::Y,
        );
        let cable = Placed {
            part: mooring::CHAIN,
            place,
            footprint: Rect2::default(),
            height: 2.0,
            tall: mooring::CHAIN_TALL,
        };
        let laid = Underfoot {
            lying: lying(&cable).into_iter().collect(),
        };
        let beside = |on: f64, off: f64| {
            let foot = at + Vec3::new(0.6 * on + 0.8 * off, 0.3, 0.8 * on - 0.6 * off);
            laid.over(foot, 2.0)
        };
        assert!((beside(0.5, 0.0) - mooring::CHAIN_TALL).abs() < 1e-5);
        assert!((beside(0.5, 0.1) - mooring::CHAIN_TALL).abs() < 1e-5);
        let half = beside(0.5, mooring::CHAIN_HALF + EASES * 0.5);
        assert!((half - mooring::CHAIN_TALL * 0.5).abs() < 1e-5, "{half}");
        assert_eq!(beside(0.5, 0.3), 0.0);
        assert_eq!(beside(1.3, 0.0), 0.0);
        assert_eq!(laid.over(at, 4.5), 0.0, "on the deck above");
    }
}
