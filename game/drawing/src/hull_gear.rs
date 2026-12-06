//! Her bower anchors and her keel bar, fitted to her drawn shell (HullShape) as the Godot game's
//! SectionHull fits them, and never read for the match (Unity's `HullGear`): an anchor housed in
//! a hawse either side of her bow, HAWSE_DOWN under her sheer there at her scale, lying against
//! her plating (tools/models/anchors.py's, set down by `dress`) where her bow is broad enough
//! for the hawse and it stands over her waterline; a keel bar under her keel from where her run
//! comes down to it to where her forefoot rises from it, in her bottom's paint (`draw`). A piece
//! torn at her fore end has no anchors, and one torn at either end no keel bar.

use crate::axes;
use crate::fittings::{cross, stand_scaled, Fittings};
use crate::hull_shape::HullShape;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::stern_gear::{self, SCALE_DRAFT};
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const ANCHOR: &str = "stowed_anchor";

/// At the steamer's scale: how far under her sheer the hawse stands, its radius, and the keel
/// bar's breadth and depth.
pub const HAWSE_DOWN: f64 = 1.6;
pub const HAWSE_RADIUS: f64 = 0.16;
pub const BAR_BREADTH: f64 = 0.16;
pub const BAR_DEPTH: f64 = 0.12;

/// How far either way along her and up her her plating's lie is read.
const STEP: f64 = 0.1;

/// Two heights this close are one.
const LEVEL: f64 = 1e-3;

pub struct HullGear<'s> {
    shape: &'s HullShape,
    structure: &'s ShipStructure,
    scale: f64,
    bottoms: Vec<Vec2>,
}

impl<'s> HullGear<'s> {
    pub fn new(structure: &'s ShipStructure, shape: &'s HullShape) -> HullGear<'s> {
        HullGear {
            shape,
            structure,
            scale: 1.0f64.max((structure.waterline_y - structure.keel_y) / SCALE_DRAFT),
            bottoms: stern_gear::bottoms(shape),
        }
    }

    /// Her gear, for a layout with sections to loft; None for one without.
    pub fn of(layout: &'s ShipLayout, shape: Option<&'s HullShape>) -> Option<HullGear<'s>> {
        Some(HullGear::new(layout.structure.as_deref()?, shape?))
    }

    /// The keel bar, a box of her bottom's paint under her keel, where she is whole at both
    /// ends.
    pub fn draw(&self, mesh: &mut MeshBuilder) {
        if self.shape.torn_aft || self.shape.torn_fore {
            return;
        }
        let keel = self.structure.keel_y;
        let from = stern_gear::clear_to(&self.bottoms, keel + LEVEL, false);
        let to = stern_gear::clear_to(&self.bottoms, keel + LEVEL, true);
        if to - from <= LEVEL {
            return;
        }
        let half = BAR_BREADTH * self.scale * 0.5;
        let a = axes::point_of(from, keel - BAR_DEPTH * self.scale, -half);
        let b = axes::point_of(to, keel + LEVEL, half);
        mesh.cuboid(ShipPaint::HullBottom.index(), a.min(b), a.max(b));
    }

    /// An anchor housed in a hawse either side of her bow, where her bow has room for one over
    /// her waterline.
    pub fn dress(&self, fittings: &mut Fittings) {
        let Some(last) = self.structure.sections.last() else {
            return;
        };
        if self.shape.torn_fore || !fittings.kit().has(ANCHOR) {
            return;
        }
        let x = last.x - last.length * 0.5;
        let station = self.shape.stations.len().saturating_sub(2);
        for way in [-1, 1] {
            let line = &self.shape.lines[if way > 0 { 0 } else { 1 }][station];
            let y = line[line.len() - 1].y - HAWSE_DOWN * self.scale;
            let breadth = self.shape.breadth(x, y, way);
            if breadth.is_nan()
                || breadth < HAWSE_RADIUS * self.scale * 2.0
                || y < self.structure.waterline_y
            {
                continue;
            }

            // The way her plating faces there, from how her breadth changes along her and up
            // her.
            let along = slope(
                self.shape.breadth(x + STEP, y, way),
                self.shape.breadth(x - STEP, y, way),
            );
            let upward = slope(
                self.shape.breadth(x, y + STEP, way),
                self.shape.breadth(x, y - STEP, way),
            );
            let outward = axes::point(Vec3::new(-along, -upward, way as f64)).normalize();
            let up = (GVec3::Y - outward * outward.dot(GVec3::Y)).normalize();
            let across = cross(outward, up);
            let at = axes::point_of(x, y, way as f64 * breadth);
            fittings.add(
                ANCHOR,
                stand_scaled(at, across, outward, up, GVec3::ONE * self.scale as f32),
                false,
            );
        }
    }
}

/// How fast her breadth grows over twice STEP, from the breadth ahead of a point (or over it)
/// and behind it (or under it); 0 where either is past her.
fn slope(ahead: f64, behind: f64) -> f64 {
    if ahead.is_nan() || behind.is_nan() {
        0.0
    } else {
        (ahead - behind) / (2.0 * STEP)
    }
}

/// Her stern's gear and her hull's (SternGear, HullGear), on a ship of more than one section
/// (Unity's `ShipFittings.HullGears`).
pub fn dress(fittings: &mut Fittings) {
    let layout = fittings.layout();
    let Some(structure) = layout.structure.as_ref() else {
        return;
    };
    if structure.sections.len() <= 1 {
        return;
    }
    let shell = HullShape::of(layout);
    if let Some(gear) = stern_gear::SternGear::of(layout, Some(&shell)) {
        gear.dress(fittings);
    }
    if let Some(gear) = HullGear::of(layout, Some(&shell)) {
        gear.dress(fittings);
    }
}
