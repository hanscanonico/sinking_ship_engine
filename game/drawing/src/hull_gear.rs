//! Her bower anchors, keel bar and bilge keels, fitted to her drawn shell (ADR 0038).

use crate::axes;
use crate::cut_letters;
use crate::fittings::{cross, stand_scaled, Fittings};
use crate::hull_shape::HullShape;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::ship_looks;
use crate::stern_frame;
use crate::stern_gear::{self, SCALE_DRAFT};
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const ANCHOR: &str = "stowed_anchor";
/// Made to her size: only its crown and flukes stand out of her hawse.
pub const HOVE_UP: &str = "bower_anchor";

/// Sizes here are at the steamer's scale, scaled up with her draft.
pub(crate) const HAWSE_DOWN: f64 = 1.6;
pub const HAWSE_RADIUS: f64 = 0.16;
/// Of the kit's stowed anchor, from its hawse's middle: either way along her, down and up.
const ANCHOR_REACH: [f64; 3] = [0.35, 1.11, 0.24];

/// Her foremost sections a hawse is looked for in.
pub(crate) const HAWSE_SECTIONS: usize = 8;
pub(crate) const BAR_BREADTH: f64 = 0.16;
pub(crate) const BAR_DEPTH: f64 = 0.12;

/// Out from her plating (a Titanic's, at her scale, 0.64 m).
pub(crate) const BILGE_DEPTH: f64 = 0.13;
/// Shares of her length run along her middle, and of that tapered at either end.
pub(crate) const BILGE_SHARE: f64 = 0.4;
pub(crate) const BILGE_TAPER: f64 = 0.15;

/// Her side's lean from flat where her bilge turns (radians).
const BILGE_TURN: f64 = std::f64::consts::FRAC_PI_4;

const STEP: f64 = 0.1;

/// Two heights this close are one.
const LEVEL: f64 = 1e-3;

pub struct HullGear<'s> {
    shape: &'s HullShape,
    structure: &'s ShipStructure,
    scale: f64,
    bottoms: Vec<Vec2>,
    /// As her builders drew it (x, y).
    hawse: Option<[f64; 2]>,
}

impl<'s> HullGear<'s> {
    pub fn new(structure: &'s ShipStructure, shape: &'s HullShape) -> HullGear<'s> {
        HullGear {
            shape,
            structure,
            scale: 1.0f64.max((structure.waterline_y - structure.keel_y) / SCALE_DRAFT),
            bottoms: stern_gear::bottoms(shape),
            hawse: None,
        }
    }

    pub fn of(layout: &'s ShipLayout, shape: Option<&'s HullShape>) -> Option<HullGear<'s>> {
        let mut gear = HullGear::new(layout.structure.as_deref()?, shape?);
        gear.hawse = ship_looks::of(&layout.resource_name).hawse;
        Some(gear)
    }

    /// The keel bar and bilge keels, only where she is whole at both ends.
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
        self.bilge_keels(mesh);
    }

    pub fn bilge_keels(&self, mesh: &mut MeshBuilder) {
        let stations = &self.shape.stations;
        let (Some(&aft), Some(&fore)) = (stations.first(), stations.last()) else {
            return;
        };
        let middle = (aft + fore) * 0.5;
        let half_run = (fore - aft) * BILGE_SHARE * 0.5;
        let (from, to) = (middle - half_run, middle + half_run);
        let depth = BILGE_DEPTH * self.scale;
        let paint = ShipPaint::HullBottom.index();
        for side in 0..2 {
            let mut last: Option<(GVec3, GVec3)> = None;
            for (station, &x) in stations.iter().enumerate() {
                if x < from || x > to {
                    last = None;
                    continue;
                }
                let Some((root, outward)) = bilge(&self.shape.lines[side][station], side) else {
                    last = None;
                    continue;
                };
                let taper = ((x - from).min(to - x) / (half_run * 2.0 * BILGE_TAPER)).min(1.0);
                let root3 = axes::point_of(x, root.y, root.x);
                let tip = axes::point_of(
                    x,
                    root.y + outward.y * depth * taper,
                    root.x + outward.x * depth * taper,
                );
                if let Some((a, b)) = last {
                    let facing = (root3 - a).cross(b - a);
                    if facing.length_squared() > 1e-12 {
                        mesh.quad(paint, a, root3, tip, b, facing);
                        mesh.quad(paint, a, root3, tip, b, -facing);
                    }
                }
                last = Some((root3, tip));
            }
        }
    }

    /// (x, y, radius) in her space.
    pub fn hawse(&self) -> Option<(f64, f64, f64)> {
        if self.shape.torn_fore {
            return None;
        }
        [1, -1].into_iter().find_map(|way| {
            self.hawse_at(way)
                .map(|(x, y, _)| (x, y, HAWSE_RADIUS * self.scale))
        })
    }

    /// Her stowed anchor and its hawse, along her and in height; none for one hove up into it.
    pub(crate) fn anchor(&self) -> Option<[[f64; 2]; 2]> {
        let (x, y, _) = self.hawse().filter(|_| self.hawse.is_none())?;
        let [along, down, up] = ANCHOR_REACH.map(|reach| reach * self.scale);
        Some([[x - along, x + along], [y - down, y + up]])
    }

    /// (x, y, breadth) for `way` 1 starboard, -1 port: the foremost section with room for it.
    fn hawse_at(&self, way: i32) -> Option<(f64, f64, f64)> {
        if let Some([x, y]) = self.hawse {
            let breadth = self.shape.breadth(x, y, way);
            return (!breadth.is_nan()).then_some((x, y, breadth));
        }
        let radius = HAWSE_RADIUS * self.scale;
        let low = self.structure.waterline_y + 2.0 * radius;
        let sections = self.structure.sections.iter().rev().take(HAWSE_SECTIONS);
        for (back, section) in sections.enumerate() {
            let x = section.x - section.length * 0.5;
            let top = if back == 0 {
                let station = self.shape.stations.len().saturating_sub(2);
                let line = &self.shape.lines[if way > 0 { 0 } else { 1 }][station];
                line[line.len() - 1].y
            } else {
                section
                    .outline
                    .iter()
                    .map(|p| p.y)
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            let y = (top - HAWSE_DOWN * self.scale).max(low);
            if y > top - radius {
                continue;
            }
            let breadth = self.shape.breadth(x, y, way);
            if breadth.is_nan() || breadth < radius * 2.0 {
                continue;
            }
            return Some((x, y, breadth));
        }
        None
    }

    pub fn dress(&self, fittings: &mut Fittings) {
        let (part, scale) = match self.hawse {
            Some(_) => (HOVE_UP, 1.0),
            None => (ANCHOR, self.scale as f32),
        };
        if self.shape.torn_fore || !fittings.kit().has(part) {
            return;
        }
        for way in [-1, 1] {
            let Some((x, y, breadth)) = self.hawse_at(way) else {
                continue;
            };

            // Her plating's facing, from how her breadth changes along her and up her.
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
                part,
                stand_scaled(at, across, outward, up, GVec3::splat(scale)),
                false,
            );
        }
    }
}

/// The first corner of a (z, y) line leaning past BILGE_TURN, and the way out of her there.
fn bilge(line: &[Vec2], side: usize) -> Option<(Vec2, Vec2)> {
    let way = if side == 0 { 1.0 } else { -1.0 };
    let leans = |a: Vec2, b: Vec2| (b.y - a.y).atan2((b.x - a.x) * way);
    let flat_first = line.len() > 2 && leans(line[0], line[1]) < BILGE_TURN;
    if !flat_first {
        return None;
    }
    let at = (1..line.len() - 1).find(|&i| leans(line[i], line[i + 1]) >= BILGE_TURN)?;
    let run = line[at + 1] - line[at - 1];
    let length = run.length();
    if length < 1e-9 {
        return None;
    }
    let mut out = Vec2::new(run.y, -run.x) * (1.0 / length);
    if out.x * way < 0.0 {
        out = out * -1.0;
    }
    Some((line[at], out))
}

/// 0 where either breadth is past her (NaN).
fn slope(ahead: f64, behind: f64) -> f64 {
    if ahead.is_nan() || behind.is_nan() {
        0.0
    } else {
        (ahead - behind) / (2.0 * STEP)
    }
}

/// On a ship of more than one section (Unity's `ShipFittings.HullGears`).
pub fn dress(fittings: &mut Fittings) {
    let layout = fittings.layout();
    let Some(structure) = layout.structure.as_ref() else {
        return;
    };
    if structure.sections.len() <= 1 {
        return;
    }
    let survey = std::sync::Arc::clone(fittings.survey());
    let shell = survey.shell();
    if let Some(gear) = stern_gear::SternGear::of(layout, shell) {
        gear.dress(fittings);
    }
    if let Some(frame) = stern_frame::SternFrame::of(layout, shell) {
        frame.dress(fittings);
    }
    if let Some(gear) = HullGear::of(layout, shell) {
        gear.dress(fittings);
    }
    cut_letters::dress(layout, shell, fittings);
}
