//! Her deck gear's models scaled to their blockers' boxes, which they only dress.

use crate::fittings::{stand_scaled, Fittings, Kit};
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sim_math::SimMath;

pub const CAPSTAN_BED: &str = "capstan_bed";
pub const CAPSTAN_BARREL: &str = "capstan_barrel";
pub const BEDPLATE: &str = "gear_bedplate";
pub const STEAM_CYLINDER: &str = "steam_cylinder";
pub const WINDLASS_CASE: &str = "windlass_case";
pub const WINCH_FRAME: &str = "winch_frame";
pub const WILDCAT: &str = "wildcat";
pub const ELECTRIC_WINCH: &str = "electric_winch";
pub const CRANE_PEDESTAL: &str = "crane_pedestal";
pub const CRANE_HOUSE: &str = "crane_house";
pub const CRANE_JIB: &str = "crane_jib";
pub const CRUTCH_POST: &str = "crutch_post";
pub const CRUTCH_HEAD: &str = "crutch_head";
pub const DOCKING_WHEEL: &str = "docking_wheel";
pub(crate) const CASTING: &[&str] = &[
    CAPSTAN_BARREL,
    WINDLASS_CASE,
    WINCH_FRAME,
    STEAM_CYLINDER,
    ELECTRIC_WINCH,
    CRANE_PEDESTAL,
    CRANE_HOUSE,
    CRANE_JIB,
    CRUTCH_POST,
    WILDCAT,
    DOCKING_WHEEL,
];

/// Its house faces it.
pub(crate) const JIB_NAME: &str = "electric crane jib";
pub(crate) const WHEEL_STAND: &str = "wheel stand";

const PARTS: [&str; 14] = [
    CAPSTAN_BED,
    CAPSTAN_BARREL,
    BEDPLATE,
    STEAM_CYLINDER,
    WINDLASS_CASE,
    WINCH_FRAME,
    WILDCAT,
    ELECTRIC_WINCH,
    CRANE_PEDESTAL,
    CRANE_HOUSE,
    CRANE_JIB,
    CRUTCH_POST,
    CRUTCH_HEAD,
    DOCKING_WHEEL,
];

/// tools/models/gear.py's sizes: a box's long (X), deep (Y), high; a round's radius twice, high.
pub const NAMED: [(&str, &str, GVec3); 16] = [
    ("capstan", CAPSTAN_BED, GVec3::new(0.8125, 0.8125, 0.125)),
    (
        "capstan barrel",
        CAPSTAN_BARREL,
        GVec3::new(0.5, 0.5, 0.8125),
    ),
    (
        "electric winch",
        ELECTRIC_WINCH,
        GVec3::new(1.875, 0.875, 1.0),
    ),
    (
        "electric crane",
        CRANE_PEDESTAL,
        GVec3::new(0.4375, 0.4375, 1.0),
    ),
    (
        "electric crane house",
        CRANE_HOUSE,
        GVec3::new(1.5, 1.5, 1.5),
    ),
    (JIB_NAME, CRANE_JIB, GVec3::new(7.0, 0.5, 0.375)),
    (
        "electric crane crutch",
        CRUTCH_POST,
        GVec3::new(0.1875, 0.1875, 1.0),
    ),
    (WHEEL_STAND, DOCKING_WHEEL, GVec3::new(0.75, 0.625, 1.25)),
    ("steam windlass", BEDPLATE, GVec3::new(2.0, 2.0, 0.25)),
    (
        "steam windlass cylinder",
        STEAM_CYLINDER,
        GVec3::new(0.5, 0.5, 0.9375),
    ),
    (
        "steam windlass gear case",
        WINDLASS_CASE,
        GVec3::new(3.125, 2.8125, 0.9375),
    ),
    ("steam winch", BEDPLATE, GVec3::new(2.0, 2.0, 0.25)),
    (
        "steam winch cylinder",
        STEAM_CYLINDER,
        GVec3::new(0.5, 0.5, 0.9375),
    ),
    (
        "steam winch frame",
        WINCH_FRAME,
        GVec3::new(2.4375, 2.25, 1.0),
    ),
    ("cable holder", BEDPLATE, GVec3::new(2.0, 2.0, 0.25)),
    (
        "cable holder wildcat",
        WILDCAT,
        GVec3::new(0.875, 0.875, 0.5),
    ),
];

pub fn named(name: &str) -> Option<(&'static str, GVec3)> {
    NAMED
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|&(_, part, made)| (part, made))
}

/// Never scaled up.
pub const CRUTCH: GVec3 = GVec3::new(0.1875, 0.1875, 0.25);

#[derive(Clone, Debug)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub blocker: usize,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.layout();
    for placed in placements(layout) {
        let blocker = &layout.blockers[placed.blocker];
        let middle = if blocker.shape == BlockerShape::Box {
            blocker.area.get_center()
        } else {
            blocker.centre
        };
        let probe = crate::axes::point_of(middle.x, (blocker.bottom + blocker.top) * 0.5, middle.y);
        let inside = fittings.inside(probe);
        fittings.add(placed.part, placed.place, inside);
    }
}

pub(crate) fn is_gear(blocker: &ShipBlocker) -> bool {
    named(&blocker.name).is_some()
}

/// What ShipDrawing leaves to these models.
pub fn drawn(layout: &ShipLayout) -> Vec<usize> {
    (0..layout.blockers.len())
        .filter(|&i| is_gear(&layout.blockers[i]))
        .collect()
}

pub fn placements(layout: &ShipLayout) -> Vec<Placed> {
    let mut placed = Vec::new();
    let bow = crate::axes::BOW;
    let starboard = crate::axes::STARBOARD;
    for (index, blocker) in layout.blockers.iter().enumerate() {
        let Some((part, made)) = named(&blocker.name) else {
            continue;
        };
        let height = (blocker.top - blocker.bottom) as f32;
        if blocker.shape == BlockerShape::Cylinder {
            let across = blocker.radius as f32 / made.x;
            let foot = crate::axes::point_of(blocker.centre.x, blocker.bottom, blocker.centre.y);
            if part == CRUTCH_POST {
                // The crutch at its own size on the post.
                let head = CRUTCH.z.min(height * 0.5);
                let cross = across.min(1.0);
                placed.push(Placed {
                    part: CRUTCH_POST,
                    blocker: index,
                    place: stand_scaled(
                        foot,
                        starboard,
                        bow,
                        GVec3::Y,
                        GVec3::new(across, across, (height - head) / made.z),
                    ),
                });
                let saddle = foot + GVec3::Y * (height - head);
                placed.push(Placed {
                    part: CRUTCH_HEAD,
                    blocker: index,
                    place: stand_scaled(
                        saddle,
                        bow,
                        -starboard,
                        GVec3::Y,
                        GVec3::new(cross, cross, head / CRUTCH.z),
                    ),
                });
                continue;
            }
            placed.push(Placed {
                part,
                blocker: index,
                place: stand_scaled(
                    foot,
                    starboard,
                    bow,
                    GVec3::Y,
                    GVec3::new(across, across, height / made.z),
                ),
            });
            continue;
        }
        let area = blocker.area;
        let middle = area.get_center();
        let along_her = area.size.x >= area.size.y;
        let mut length = if along_her { area.size.x } else { area.size.y } as f32;
        let mut depth = if along_her { area.size.y } else { area.size.x } as f32;
        let (mut along, mut outward) = if along_her {
            (bow, -starboard)
        } else {
            (starboard, bow)
        };
        if part == CRANE_HOUSE || part == CRANE_JIB {
            // The house faces its jib, the jib's heel at the house.
            let toward = toward(layout, blocker, part == CRANE_HOUSE) as f32;
            (along, outward) = if part == CRANE_HOUSE {
                (starboard * toward, bow * toward)
            } else {
                (bow * toward, -starboard * toward)
            };
            if part == CRANE_HOUSE {
                (length, depth) = (area.size.y as f32, area.size.x as f32);
            }
        }
        let scale = GVec3::new(length / made.x, depth / made.y, height / made.z);
        let at = crate::axes::point_of(middle.x, blocker.bottom, middle.y);
        placed.push(Placed {
            part,
            blocker: index,
            place: stand_scaled(at, along, outward, GVec3::Y, scale),
        });
    }
    placed
}

/// +1 to her bow, -1 aft, from the nearest house to the nearest jib; forward if there is none.
pub fn toward(layout: &ShipLayout, blocker: &ShipBlocker, house: bool) -> f64 {
    let other = if house {
        JIB_NAME
    } else {
        "electric crane house"
    };
    let middle = blocker.area.get_center();
    let mut best = f64::MAX;
    let mut way = 1.0;
    for candidate in &layout.blockers {
        if candidate.name != other || candidate.shape != BlockerShape::Box {
            continue;
        }
        let there = candidate.area.get_center();
        let far = (there - middle).length();
        if far < best && (there.x - middle.x).abs() > 1e-6 {
            best = far;
            way = SimMath::sign(there.x - middle.x) * if house { 1.0 } else { -1.0 };
        }
    }
    way
}
