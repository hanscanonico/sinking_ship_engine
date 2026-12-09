//! What a broken railing span leaves (the Godot game's RailingRemains, Unity's
//! `RailingRemains`): at each of its ends the top rail's stub drooping from the post it hung
//! on, torn ragged at its tip, and the middle rails' ends hanging out over the side — or, where
//! no span still standing shares that post, the post snapped off low, torn at its top — and
//! near one end a stanchion bent out over the side from its foot. Her railings are painted
//! iron (ShipPaint::Rail), so its broken ends are torn shreds of iron where the Godot game's
//! teak cap rail splintered. Nothing reaches more than STUB into the span or stands inboard of
//! its line, so nothing drawn seems to bar the gap the rules leave open. Drawn only, in her
//! ship space, in the sim's axes.
//!
//! Unity filed each layout's railing ends once in a table keyed by the layout; here `held`
//! files them afresh each time it is asked (`filed`), which a caller asking of many spans
//! can do once and hand to `held_in`.

use crate::axes;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::plan_grid::PlanGrid;
use crate::ship_drawing;
use sim::basis::Basis;
use sim::ship_layout::ShipLayout;
use sim::ship_railing::ShipRailing;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashSet;

/// How far into the span a stub reaches, at most, and at most this share of it.
pub(crate) const STUB: f64 = 0.35;
pub(crate) const STUB_SHARE: f64 = 0.2;

/// How far the top rail's stub droops, and a middle rail's end hangs, from level, in radians;
/// how long the upper and the lower middle rail's ends hang.
pub(crate) const DROOP: f64 = 0.35;
pub(crate) const HANG: f64 = 1.1;
pub(crate) const HANG_LENGTH: f64 = 0.45;
pub(crate) const LOW_HANG_LENGTH: f64 = 0.3;

/// A post's stump, and the bent stanchion: how far it leans out past upright, and the share of
/// the railing's height left of it.
pub(crate) const STUMP: f64 = 0.28;
pub(crate) const BENT_LEAN: f64 = 0.95;
pub(crate) const BENT_SHARE: f64 = 0.8;

/// The shreds torn at a broken end: how many, how long, how thick, how far they fan, in radians.
pub(crate) const SHREDS: usize = 3;
pub const SHRED: f64 = 0.1;
pub(crate) const SHRED_THICKNESS: f32 = 0.012;
pub(crate) const SHRED_FAN: f64 = 0.45;

/// How near two railings' ends lie to share a post, in metres.
pub const SLIVER: f64 = 1e-4;

/// Her railings by the metre square each end lies in.
pub type Filed = PlanGrid<usize>;

/// Which ends of a railing span — bit 0 its from, bit 1 its to — hang on a post still
/// standing: another span at the same height, none of those gone, ends there too.
pub fn held(layout: &ShipLayout, index: usize, gone: &HashSet<usize>) -> i32 {
    held_in(layout, &filed(layout), index, gone)
}

/// The same (held), her railings' ends filed once (filed).
pub fn held_in(layout: &ShipLayout, filed: &Filed, index: usize, gone: &HashSet<usize>) -> i32 {
    let railing = &layout.railings[index];
    let height = layout.platforms[railing.platform as usize].height;
    let mut ends = 0;
    for end in 0..2 {
        let at = if end == 0 { railing.from } else { railing.to };
        let (x, y) = square(at);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &other in filed.square(x + dx, y + dy) {
                    let beside = &layout.railings[other];
                    if other != index
                        && !gone.contains(&other)
                        && (layout.platforms[beside.platform as usize].height - height).abs()
                            <= SLIVER
                        && (is_near(beside.from, at) || is_near(beside.to, at))
                    {
                        ends |= 1 << end;
                    }
                }
            }
        }
    }

    ends
}

/// Her railings by the metre square each end lies in.
pub fn filed(layout: &ShipLayout) -> Filed {
    let mut filed: Filed = PlanGrid::new(1.0);
    for (index, railing) in layout.railings.iter().enumerate() {
        for end in [railing.from, railing.to] {
            let (x, z) = square(end);
            let list = filed.square_mut(x, z);
            if list.last() != Some(&index) {
                list.push(index);
            }
        }
    }
    filed
}

fn square(point: Vec2) -> (i32, i32) {
    (point.x.floor() as i32, point.y.floor() as i32)
}

/// The way out over the side from a railing span, in her ship plane: away from the middle of
/// the deck it stands on.
pub fn outward(layout: &ShipLayout, railing: &ShipRailing) -> Vec2 {
    let along = (railing.to - railing.from).normalized();
    let mut outward = along.orthogonal();
    if (layout.platforms[railing.platform as usize]
        .area
        .get_center()
        - railing.from)
        .dot(outward)
        > 0.0
    {
        outward = outward * -1.0;
    }

    outward
}

/// How far into its span a railing's remains reach from either end.
pub fn reach(railing: &ShipRailing) -> f64 {
    STUB.min((railing.to - railing.from).length() * STUB_SHARE)
}

/// The remains of a railing span into a mesh, its ends held as held has them, as high as the
/// rules have a railing stand.
pub fn draw(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    index: usize,
    held: i32,
    railing_height: f64,
) {
    let railing = &layout.railings[index];
    let deck = layout.platforms[railing.platform as usize].height;
    let span = railing.to - railing.from;
    if span.length_squared() < 1e-8 {
        return;
    }

    let along = span.normalized();
    let outward = self::outward(layout, railing);
    let reach = self::reach(railing);
    let outwards = Vec3::new(outward.x, 0.0, outward.y);
    for end in 0..2 {
        let at = if end == 0 { railing.from } else { railing.to };
        let inward = if end == 0 { along } else { along * -1.0 };
        let into = Vec3::new(inward.x, 0.0, inward.y);
        let foot = Vec3::new(at.x, deck, at.y);

        // A little twist per end, so no two breaks look stamped from one die.
        let twist = ((index as f64 * 2.3) + (end as f64 * 1.7)).sin();
        if held & (1 << end) != 0 {
            stubs(mesh, foot, into, outwards, reach, twist, railing_height);
        } else {
            snapped(mesh, foot, into, twist);
        }
    }

    let bent = railing.from + (along * reach);
    self::bent(
        mesh,
        Vec3::new(bent.x, deck, bent.y),
        outwards,
        railing_height,
    );
}

fn rod(mesh: &mut MeshBuilder, from: Vec3, to: Vec3, thickness: f32, sides: usize) {
    mesh.rod(
        ShipPaint::Rail.index(),
        axes::point(from),
        axes::point(to),
        thickness,
        sides,
    );
}

/// The top rail's stub drooping from the post at a foot into the span, torn at its tip, and
/// the middle rails' ends hanging out over the side.
fn stubs(
    mesh: &mut MeshBuilder,
    foot: Vec3,
    into: Vec3,
    outward: Vec3,
    reach: f64,
    twist: f64,
    height: f64,
) {
    let thickness = ship_drawing::RAIL_THICKNESS;
    let droop = Basis::from_axis_angle(
        into.cross(Vec3::UP).normalized(),
        -DROOP * (1.0 + (twist * 0.3)),
    );
    let direction = (droop * into).normalized();
    let root = foot + (Vec3::UP * (height - (thickness as f64 * 0.5)));
    let tip = root + (direction * reach);
    rod(mesh, root, tip, thickness, 8);
    torn(mesh, tip, direction, twist);

    // The upper middle rail's end hangs out and down; the lower one's, shorter, more in.
    let top = height - (thickness as f64 * 0.5);
    let hang =
        ((into * (HANG.cos() * 0.4)) + (outward * 0.5) + (Vec3::DOWN * HANG.sin())).normalized();
    let upper = foot + (Vec3::UP * (top * 0.66));
    rod(
        mesh,
        upper,
        upper + (hang * HANG_LENGTH),
        thickness * 0.5,
        8,
    );
    let sags = ((into * 0.3) + (outward * 0.3) + (Vec3::DOWN * (0.9 + (twist * 0.1)))).normalized();
    let lower = foot + (Vec3::UP * (top * 0.33));
    rod(
        mesh,
        lower,
        lower + (sags * LOW_HANG_LENGTH),
        thickness * 0.5,
        8,
    );
}

/// A post snapped off at a foot, torn at its top.
fn snapped(mesh: &mut MeshBuilder, foot: Vec3, into: Vec3, twist: f64) {
    let top = foot + (Vec3::UP * (STUMP * (1.0 + (twist * 0.2))));
    rod(mesh, foot, top, ship_drawing::RAIL_THICKNESS * 0.8, 8);
    torn(mesh, top, (Vec3::UP + (into * 0.3)).normalized(), twist);
}

/// A stanchion standing at a base bent out over the side.
fn bent(mesh: &mut MeshBuilder, foot: Vec3, outward: Vec3, height: f64) {
    let knee = foot + (Vec3::UP * 0.12);
    let lean = ((Vec3::UP * BENT_LEAN.cos()) + (outward * BENT_LEAN.sin())).normalized();
    let thickness = ship_drawing::RAIL_THICKNESS * 0.8;
    rod(mesh, foot, knee, thickness, 8);
    rod(
        mesh,
        knee,
        knee + (lean * height * BENT_SHARE),
        thickness,
        8,
    );
}

/// Shreds of iron fanning out of a broken end at a tip along a way.
fn torn(mesh: &mut MeshBuilder, tip: Vec3, direction: Vec3, twist: f64) {
    let mut side = direction.cross(Vec3::UP);
    if side.length_squared() < 0.01 {
        side = direction.cross(Vec3::RIGHT);
    }

    let side = side.normalized();
    for index in 0..SHREDS {
        let fan = ((index as f64 - ((SHREDS - 1) as f64 * 0.5)) * SHRED_FAN) + (twist * 0.2);
        // Fanned up and down the rail's own plane, never in over her deck.
        let bend = Basis::from_axis_angle(side, fan);
        let way = (bend * direction).normalized();
        let length = SHRED * (0.7 + (0.3 * ((index as f64 * 1.9) + (twist * 3.0)).sin().abs()));
        let from = tip - (direction * 0.02)
            + (direction.cross(side).normalized()
                * ((index as f64 - 1.0) * SHRED_THICKNESS as f64));
        rod(mesh, from, from + (way * length), SHRED_THICKNESS, 4);
    }
}

fn is_near(a: Vec2, b: Vec2) -> bool {
    (a.x - b.x).abs() <= SLIVER && (a.y - b.y).abs() <= SLIVER
}
