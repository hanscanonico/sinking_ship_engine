//! A room, and an opening into it, as the shader reads them for the daylight they let in.

use crate::paint::{Lining, ShipPaint};
use crate::room_lining;
use glam::Vec3;

/// Luminance, as the paint's picture and tint come to on average.
pub fn albedo(paint: ShipPaint) -> f32 {
    use ShipPaint as P;
    match paint {
        P::Ceiling | P::House | P::Rail => 0.7,
        P::WhitePanels | P::Plaster | P::PanelledPlaster | P::Strapwork => 0.7,
        P::CabinWall => 0.65,
        P::WallTile => 0.75,
        P::HallLino | P::GymLino => 0.55,
        P::Timbered => 0.5,
        P::FloorTile | P::Chequers => 0.45,
        P::Pine => 0.45,
        P::EngineWall => 0.4,
        P::Deck | P::Tread => 0.35,
        P::HoldWall | P::EngineFloor => 0.3,
        P::HoldFloor | P::OakPanels | P::Oak | P::SaloonLino => 0.25,
        P::CabinFloor | P::QuarryTile | P::HoldLining => 0.2,
        P::SmokingLino | P::SecondLino | P::LoungeCarpet => 0.2,
        P::PlainCarpet => 0.15,
        P::WalnutPanels | P::InlaidPanels | P::Mahogany => 0.12,
        P::Steel | P::Hull | P::FunnelTop | P::Carpet => 0.08,
        P::ReceptionCarpet => 0.08,
        _ => 0.3,
    }
}

/// By area.
pub(crate) fn lining_albedo(lining: &Lining, min: Vec3, max: Vec3) -> f32 {
    let s = max - min;
    let floor = s.x * s.z;
    let walls = 2.0 * (s.x + s.z) * s.y;
    let dado = match lining.dado {
        Some(paint) => {
            let low = (room_lining::DADO_HEIGHT as f32 / s.y.max(1e-3)).min(1.0);
            low * albedo(paint) + (1.0 - low) * albedo(lining.wall)
        }
        None => albedo(lining.wall),
    };
    (floor * (albedo(lining.floor) + albedo(lining.overhead)) + walls * dado)
        / (2.0 * floor + walls).max(1e-3)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownRoom {
    pub min: Vec3,
    pub max: Vec3,
    pub albedo: f32,
    /// A lift's car or shaft: what it holds is in none of the rooms it passes.
    pub apart: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownOpening {
    pub room: usize,
    pub corner: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    /// `None` the open air, else a shown room.
    pub beyond: Option<usize>,
    pub through: f32,
    pub blend: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lining_is_as_light_as_its_paints_by_their_areas() {
        let plain = Lining::new(
            ShipPaint::CabinWall,
            ShipPaint::CabinWall,
            ShipPaint::CabinWall,
            None,
        );
        let a = lining_albedo(&plain, Vec3::ZERO, Vec3::new(4.0, 2.5, 3.0));
        assert!((a - albedo(ShipPaint::CabinWall)).abs() < 1e-5);
        let dark = lining_albedo(&room_lining::HOLD, Vec3::ZERO, Vec3::new(4.0, 2.5, 3.0));
        assert!(dark < a);
    }
}
