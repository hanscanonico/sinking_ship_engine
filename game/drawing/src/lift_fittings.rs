//! What of her lifts stands still: fronts and dials, shaft rails, winding engines (ADR 0392).

use crate::axes;
use crate::fittings::Fittings;
use crate::lift_look::{self, Shaft};
use crate::part_kit::Kit;
use crate::stands::{facing, stand_scaled};
use glam::{Mat4, Vec3};
use sim::ship_layout::ShipLayout;

const MIDDLE_BAY: &str = "lift_bay_middle";
const GUIDE: &str = "lift_guide";
const GEAR: &str = "lift_gear";
pub(crate) const CASTING: &[&str] = &["lift_bay", MIDDLE_BAY, "second_lift_front", GEAR];

/// Her blockers a winding engine stands in, by name, and tools/models/lifts.py's size of one.
const ENGINE: &str = "winding engine";
const ENGINE_MADE: Vec3 = Vec3::new(1.6, 0.84, 1.05);

pub fn has(kit: &dyn Kit) -> bool {
    let still = CASTING.iter().chain(&[GUIDE]);
    still.chain(&lift_look::MOVING).all(|&part| kit.has(part))
}

/// What her body leaves to these models.
pub fn drawn(layout: &ShipLayout) -> Vec<usize> {
    (0..layout.blockers.len())
        .filter(|&index| layout.blockers[index].name == ENGINE)
        .collect()
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.layout();
    let shafts = lift_look::shafts(layout);
    for shaft in shafts.iter().flatten() {
        let front = if lift_look::between(&shafts, shaft) {
            MIDDLE_BAY
        } else {
            shaft.make.front
        };
        for landing in 0..shaft.landings.len() {
            let place = shaft.front(landing);
            let before = place.w_axis.truncate() + shaft.outward * 0.3 + Vec3::Y;
            fittings.add(front, place, fittings.inside(before));
        }
        for place in guides(shaft) {
            fittings.add(GUIDE, place, true);
        }
    }
    for engine in layout.blockers.iter().filter(|b| b.name == ENGINE) {
        let middle = engine.area.get_center();
        let size = Vec3::new(
            engine.area.size.x as f32,
            engine.area.size.y as f32,
            (engine.top - engine.bottom) as f32,
        );
        let at = axes::point_of(middle.x, engine.bottom, middle.y);
        let place = stand_scaled(at, Vec3::X, Vec3::Z, Vec3::Y, size / ENGINE_MADE);
        fittings.add(GEAR, place, fittings.inside(at + Vec3::Y));
    }
}

/// The two rails its car runs on, up the shaft's sides from its pit to its head.
fn guides(shaft: &Shaft) -> [Mat4; 2] {
    let across = shaft.across();
    let size = Vec3::new(shaft.cell.size.x as f32, 0.0, shaft.cell.size.y as f32);
    let half = (size * 0.5).dot(across.abs());
    let long = (shaft.head - shaft.foot) as f32;
    [1.0, -1.0].map(|side| {
        let at = shaft.centre(shaft.foot) + across * (side * half);
        facing(at, -across * side, Vec3::Y) * Mat4::from_scale(Vec3::new(1.0, long, 1.0))
    })
}
