//! What the Titanic alone carries: her windows, bridge, crow's nest, crane (ADR 0385, 0434).

use crate::axes::{self, BOW, STARBOARD};
use crate::fittings::{facing, stand_scaled, Coats, Fittings, Kit};
use crate::gear_fittings::{self, DOCKING_WHEEL};
use crate::paint::Finish;
use crate::{port_fittings, screens, spars};
use glam::{Mat4, Vec3};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;

pub const SCREEN_WINDOW: &str = "screen_window";
pub const BRIDGE_WINDOW: &str = "bridge_window";
pub const WING_CAB: &str = "wing_cab";
pub const TELEGRAPH: &str = "engine_telegraph";
pub const BELL: &str = "ships_bell";
pub const NEST: &str = "crows_nest";
/// Under each window of her bridge's front, and before its wheel (tools/models/boatdeck.py).
pub const BOARD: &str = "bridge_board";
pub const BINNACLE: &str = "binnacle";
/// On her forecastle (tools/models/anchors.py), and over her houses (boatdeck.py).
pub const CRANE: &str = "anchor_crane";
pub const SPARE: &str = "spare_anchor";
pub const COMPASS: &str = "compass_platform";
pub const HOOD: &str = "fan_hood";
pub const FLOAT: &str = "collapsible_boat";
pub(crate) const CASTING: &[&str] = &[
    WING_CAB, TELEGRAPH, NEST, BINNACLE, CRANE, COMPASS, HOOD, FLOAT,
];

const PARTS: [&str; 13] = [
    SCREEN_WINDOW,
    BRIDGE_WINDOW,
    WING_CAB,
    TELEGRAPH,
    BELL,
    NEST,
    BOARD,
    BINNACLE,
    CRANE,
    SPARE,
    COMPASS,
    HOOD,
    FLOAT,
];

/// Her blockers these models stand in, by name.
pub const CAB_WALL: &str = "wing cab";
const CAB_ROOF: &str = "wing cab roof";
const TELEGRAPH_STAND: &str = "engine telegraph";
const WHEEL_STAND: &str = "bridge wheel";
pub const CRANE_POST: &str = "anchor crane";
pub const SPARE_CROWN: &str = "spare anchor";
pub const COMPASS_FLOOR: &str = "compass platform";
pub const FAN_HOOD: &str = "fan hood";
pub const COLLAPSIBLE: &str = "collapsible boat";
/// What else of them a body meets; a davit's toe stands in past the box of a cutter.
pub const LIMBS: [&str; 5] = [
    "davit",
    "anchor crane jib",
    "spare anchor arms",
    "spare anchor well",
    "compass platform legs",
];
/// Two houses on her roofs, drawn as any other but for their lights.
pub const LIFT_HOUSE: &str = "lift house";
pub const ENGINE_SKYLIGHT: &str = "engine skylight";

/// tools/models/titanic.py's sizes: a window's hole and wall, a box's long, deep and high.
pub const SCREEN_MADE: Vec3 = Vec3::new(0.74, 0.2, 0.98);
pub const BRIDGE_MADE: Vec3 = Vec3::new(0.66, 0.2, 0.8);
pub const CAB_MADE: Vec3 = Vec3::new(2.1, 1.9, 2.125);
pub const TELEGRAPH_MADE: Vec3 = Vec3::new(0.34, 0.34, 1.25);

/// The bell on her foremast, over the deck it stands on.
const MAST_BELL: f64 = 2.2;

/// Over her nest and set apart: the film rings one of its own in its place (ADR 0369).
pub const LOOKOUTS_BELL: &str = "lookouts' bell";
const LOOKOUTS_BELL_PARTS: [&str; 3] = ["bell_arm", "nest_bell", "bell_rope"];
/// Its crown over the nest's floor, and out of the mast as far as film.py's arm is long.
const BELL_OVER_NEST: f64 = 2.6;
const BELL_OUT: f32 = 0.72;

/// From the wheel's box to the binnacle's middle: against it, short of the front's boards.
const BINNACLE_AHEAD: f64 = 0.21;

/// From the roof her standard compass's platform stands on to under its floor (boatdeck.py).
pub const COMPASS_UP: f64 = 2.78;

/// The lift house's port to each side, from its after end and up; the skylight's windows, up.
const LIFT_PORT: [f64; 2] = [1.125, 1.64];
const SKYLIGHT_UP: f64 = 1.05;
const SKYLIGHT_WINDOWS: usize = 4;

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part)) && kit.has(DOCKING_WHEEL)
}

/// What her body leaves to these models.
pub fn drawn(layout: &ShipLayout) -> Vec<usize> {
    let ours = [
        CAB_WALL,
        CAB_ROOF,
        TELEGRAPH_STAND,
        WHEEL_STAND,
        CRANE_POST,
        SPARE_CROWN,
        COMPASS_FLOOR,
        FAN_HOOD,
        COLLAPSIBLE,
    ];
    (0..layout.blockers.len())
        .filter(|&index| {
            let name = layout.blockers[index].name.as_str();
            ours.contains(&name) || LIMBS.contains(&name)
        })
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
    let window = port_fittings::window_parts(fittings)[0];
    for (part, place) in lights(layout, window) {
        if !fittings.kit().has(part) {
            continue;
        }
        let coats = Coats {
            glazed: Some(Finish::Curtained),
            ..port_fittings::rim(fittings, axes::to_sim(place.w_axis.truncate()))
        };
        fittings.add_coated(part, place, false, coats);
    }
    let kit = fittings.kit();
    let place = lookouts_bell(layout).filter(|_| LOOKOUTS_BELL_PARTS.iter().all(|p| kit.has(p)));
    if let Some(place) = place {
        let bell = fittings.apart(LOOKOUTS_BELL);
        for part in LOOKOUTS_BELL_PARTS {
            bell.add(part, place, false);
        }
    }
}

pub fn lookouts_bell(layout: &ShipLayout) -> Option<Mat4> {
    let masts = spars::masts(layout);
    let at = masts.last()?.over_nest(BELL_OVER_NEST) + BOW * BELL_OUT;
    Some(facing(at, BOW, Vec3::Y))
}

/// The lift house's ports, and `window` in the engines' skylight.
pub fn lights(layout: &ShipLayout, window: &'static str) -> Vec<(&'static str, Mat4)> {
    let mut placed = Vec::new();
    for house in &layout.blockers {
        let (from, long) = (house.area.position.x, house.area.size.x);
        let (part, up, along): (_, _, Vec<f64>) = match house.name.as_str() {
            LIFT_HOUSE => (port_fittings::OUTER, LIFT_PORT[1], vec![LIFT_PORT[0]]),
            ENGINE_SKYLIGHT => {
                let each = long / SKYLIGHT_WINDOWS as f64;
                let middles = (0..SKYLIGHT_WINDOWS).map(|index| (index as f64 + 0.5) * each);
                (window, SKYLIGHT_UP, middles.collect())
            }
            _ => continue,
        };
        for along in along {
            for (z, out) in [
                (house.area.position.y, -STARBOARD),
                (house.area.end().y, STARBOARD),
            ] {
                let on = axes::point_of(from + along, house.bottom + up, z);
                placed.push((part, facing(on + out * port_fittings::PROUD, out, Vec3::Y)));
            }
        }
    }
    placed
}

pub fn placements(layout: &ShipLayout) -> Vec<(&'static str, Mat4)> {
    let mut placed = Vec::new();
    let windows = screens::windows(layout);
    for window in &windows {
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
                let area = blocker.area;
                let ahead = area.end().x + BINNACLE_AHEAD;
                let foot = axes::point_of(ahead, blocker.bottom, area.get_center().y);
                placed.push((BINNACLE, facing(foot, -BOW, Vec3::Y)));
            }
            screens::BRIDGE_FRONT => {
                for window in windows.iter().filter(|w| w.wall == screens::BRIDGE_FRONT) {
                    let mut foot = window.middle - window.out * (window.deep * 0.5);
                    foot.y = blocker.bottom as f32;
                    placed.push((BOARD, facing(foot, -window.out, Vec3::Y)));
                }
            }
            screens::BRIDGE_ROOF => {
                let area = blocker.area;
                let edge = axes::point_of(area.end().x, blocker.top, area.get_center().y);
                placed.push((BELL, facing(edge, BOW, Vec3::Y)));
            }
            CRANE_POST => placed.push((CRANE, facing(foot(blocker), -BOW, Vec3::Y))),
            SPARE_CROWN => placed.push((SPARE, facing(foot(blocker), BOW, Vec3::Y))),
            COMPASS_FLOOR => {
                let roof = foot(blocker) - Vec3::Y * COMPASS_UP as f32;
                placed.push((COMPASS, facing(roof, -BOW, Vec3::Y)));
            }
            FAN_HOOD => {
                let mouth = BOW * from_funnel(layout, blocker);
                placed.push((HOOD, facing(foot(blocker), mouth, Vec3::Y)));
            }
            COLLAPSIBLE => placed.push((FLOAT, facing(foot(blocker), STARBOARD, Vec3::Y))),
            _ => {}
        }
    }
    if let Some(fore) = spars::masts(layout).last() {
        placed.push((NEST, facing(fore.nest(), BOW, Vec3::Y)));
        placed.push((BELL, facing(fore.over_deck(MAST_BELL), BOW, Vec3::Y)));
    }
    placed
}

fn foot(blocker: &ShipBlocker) -> Vec3 {
    let middle = if blocker.shape == BlockerShape::Box {
        blocker.area.get_center()
    } else {
        blocker.centre
    };
    axes::point_of(middle.x, blocker.bottom, middle.y)
}

/// 1 before the funnel nearest it, -1 abaft it.
fn from_funnel(layout: &ShipLayout, hood: &ShipBlocker) -> f32 {
    let at = hood.area.get_center().x;
    let fittings = layout.structure.iter().flat_map(|s| &s.fittings);
    fittings
        .filter(|fitting| fitting.kind == FittingKind::Funnel)
        .map(|funnel| at - funnel.x)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .map_or(1.0, |off| off.signum() as f32)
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
