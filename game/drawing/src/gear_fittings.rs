//! Her deck gear, on every blocker her data names for a piece of it or a part of one — the
//! Godot game's DeckFurniture.GEAR and DeckGear.PARTS (Unity's `GearFittings`): a capstan's bed
//! and its barrel, an electric winch, an electric crane's pedestal, machinery house, jib and
//! crutch post, the docking bridge's wheel, the steam windlass's and the steam winch's
//! bedplates, cylinders and gearing, a cable holder's bedplate and wildcat. Each part is the
//! model made for its blocker (tools/models/gear.py) set down on the blocker's foot and scaled
//! along each of its axes to the blocker's box — a round part across to its radius and up to
//! its height, a box's along its longer side, across and up —, so its sides stand where the
//! blocker's do and its top is the blocker's (D6). A crane's house faces its jib and its jib
//! lies with its heel at the house, as her data lays them; a crutch post is drawn out to its
//! height under its crutch, which is not. A stanchion is her body's post (ShipDrawing). The
//! blockers are what a body is held off; the models only dress them.

use crate::fittings::{stand_scaled, Fittings, Kit};
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;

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

/// The name her data gives a crane's jib, which its house faces.
pub(crate) const JIB_NAME: &str = "electric crane jib";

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

/// By the name her data gives a blocker, the part it is drawn as and the size the part is made
/// to: a box's long (its X), deep (its Y) and high; a round part's radius, radius and height
/// (tools/models/gear.py).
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
    ("wheel stand", DOCKING_WHEEL, GVec3::new(0.75, 0.625, 1.25)),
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

/// The part a blocker's name is drawn as, and the size it is made to.
pub fn named(name: &str) -> Option<(&'static str, GVec3)> {
    NAMED
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|&(_, part, made)| (part, made))
}

/// The crutch on a crutch post's top: its radius and its height, never scaled up.
pub const CRUTCH: GVec3 = GVec3::new(0.1875, 0.1875, 0.25);

/// One part set down: which, where, for which blocker (its index among her blockers).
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

/// Whether a blocker is drawn as a part of her gear: one NAMED names.
pub(crate) fn is_gear(blocker: &ShipBlocker) -> bool {
    named(&blocker.name).is_some()
}

/// The blockers drawn as her gear, by their index: what ShipDrawing leaves to these models.
pub fn drawn(layout: &ShipLayout) -> Vec<usize> {
    (0..layout.blockers.len())
        .filter(|&i| is_gear(&layout.blockers[i]))
        .collect()
}

/// Every part her gear is drawn in, each with its place.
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
                // The post up to under its crutch, the crutch on it at its own size.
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
            // A crane's jib lies from its house to its head: the house faces it, its heel at the house.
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

/// The way along her (+1 to her bow, -1 aft) a crane's jib lies from its house: for a house,
/// toward the nearest jib; for a jib, away from the nearest house. Forward where her data lays
/// none.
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
            way = crate::boat_fittings::sign(there.x - middle.x) * if house { 1.0 } else { -1.0 };
        }
    }
    way
}
