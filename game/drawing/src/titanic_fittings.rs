//! What the Titanic alone carries: her screens' windows, wing cabs, bridge, crow's nest (ADR 0385).

use crate::axes::{self, BOW};
use crate::fittings::{facing, stand_scaled, Fittings, Kit};
use crate::gear_fittings::{self, DOCKING_WHEEL};
use crate::{screens, spars};
use glam::{Mat4, Vec3};
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;

pub const SCREEN_WINDOW: &str = "screen_window";
pub const BRIDGE_WINDOW: &str = "bridge_window";
pub const WING_CAB: &str = "wing_cab";
pub const TELEGRAPH: &str = "engine_telegraph";
pub const BELL: &str = "ships_bell";
pub const NEST: &str = "crows_nest";
pub(crate) const CASTING: &[&str] = &[WING_CAB, TELEGRAPH, NEST];

const PARTS: [&str; 6] = [
    SCREEN_WINDOW,
    BRIDGE_WINDOW,
    WING_CAB,
    TELEGRAPH,
    BELL,
    NEST,
];

/// Her blockers these models stand in, by name.
pub const CAB_WALL: &str = "wing cab";
const CAB_ROOF: &str = "wing cab roof";
const TELEGRAPH_STAND: &str = "engine telegraph";
const WHEEL_STAND: &str = "bridge wheel";

/// tools/models/titanic.py's sizes: a window's hole and wall, a box's long, deep and high.
pub const SCREEN_MADE: Vec3 = Vec3::new(0.74, 0.2, 0.98);
pub const BRIDGE_MADE: Vec3 = Vec3::new(0.66, 0.2, 0.8);
pub const CAB_MADE: Vec3 = Vec3::new(2.1, 1.9, 2.125);
pub const TELEGRAPH_MADE: Vec3 = Vec3::new(0.34, 0.34, 1.25);

/// The bell on her foremast, over the deck it stands on.
const MAST_BELL: f64 = 2.2;

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part)) && kit.has(DOCKING_WHEEL)
}

/// What her body leaves to these models.
pub fn drawn(layout: &ShipLayout) -> Vec<usize> {
    let ours = [CAB_WALL, CAB_ROOF, TELEGRAPH_STAND, WHEEL_STAND];
    (0..layout.blockers.len())
        .filter(|&index| ours.contains(&layout.blockers[index].name.as_str()))
        .collect()
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.layout();
    for (part, place) in placements(layout) {
        let at = place.w_axis.truncate();
        let inside = fittings.inside(at + Vec3::Y * 0.5);
        fittings.add(part, place, inside);
    }
}

pub fn placements(layout: &ShipLayout) -> Vec<(&'static str, Mat4)> {
    let mut placed = Vec::new();
    for window in screens::windows(layout) {
        let (part, made) = if window.wall == screens::PROMENADE {
            (SCREEN_WINDOW, SCREEN_MADE)
        } else {
            (BRIDGE_WINDOW, BRIDGE_MADE)
        };
        let scale = Vec3::new(window.wide, window.deep, window.high) / made;
        let across = Vec3::Y.cross(window.out).normalize();
        placed.push((
            part,
            stand_scaled(window.middle, across, window.out, Vec3::Y, scale),
        ));
    }
    for blocker in &layout.blockers {
        match blocker.name.as_str() {
            CAB_ROOF => placed.push((WING_CAB, cab(blocker))),
            TELEGRAPH_STAND => placed.push((TELEGRAPH, stood(blocker, TELEGRAPH_MADE))),
            WHEEL_STAND => {
                let made = gear_fittings::named(gear_fittings::WHEEL_STAND)
                    .expect("the wheel stand's size")
                    .1;
                placed.push((DOCKING_WHEEL, stood(blocker, made)));
            }
            screens::BRIDGE_ROOF => {
                let area = blocker.area;
                let edge = axes::point_of(area.end().x, blocker.top, area.get_center().y);
                placed.push((BELL, facing(edge, BOW, Vec3::Y)));
            }
            _ => {}
        }
    }
    if let Some(fore) = spars::masts(layout).last() {
        placed.push((NEST, facing(fore.nest(), BOW, Vec3::Y)));
        placed.push((BELL, facing(fore.over_deck(MAST_BELL), BOW, Vec3::Y)));
    }
    placed
}

/// In the box under its roof, its open side to her middle.
fn cab(roof: &ShipBlocker) -> Mat4 {
    let middle = roof.area.get_center();
    let floor = roof.bottom - CAB_MADE.z as f64;
    let out = Vec3::Z * if middle.y < 0.0 { -1.0 } else { 1.0 };
    facing(axes::point_of(middle.x, floor, middle.y), out, Vec3::Y)
}

/// Scaled to its box, the one who works it standing abaft it.
fn stood(blocker: &ShipBlocker, made: Vec3) -> Mat4 {
    let area = blocker.area;
    let middle = area.get_center();
    let size = Vec3::new(
        area.size.y as f32,
        area.size.x as f32,
        (blocker.top - blocker.bottom) as f32,
    );
    stand_scaled(
        axes::point_of(middle.x, blocker.bottom, middle.y),
        Vec3::Y.cross(-BOW).normalize(),
        -BOW,
        Vec3::Y,
        size / made,
    )
}
