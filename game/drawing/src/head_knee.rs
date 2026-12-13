//! A clipper's head: the knee forward of her stem, curled in a fiddle scroll at its top.

use crate::axes;
use crate::hull_shape::HullShape;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use glam::Vec3;
use sim::vec2::Vec2;
use std::f64::consts::PI;

/// Forward of her stem, at her stemhead and at its foot.
pub const REACH: f64 = 0.9;
pub(crate) const FOOT_REACH: f64 = 0.12;

/// Its foot's depth under her waterline.
pub const UNDER: f64 = 0.4;
pub(crate) const THICKNESS: f64 = 0.4;
pub(crate) const CURL: f64 = 0.3;

const STEPS: usize = 14;

/// Ship space (x, y): up its after edge on her stem, round its scroll, down its fore edge.
pub fn outline(shape: &HullShape, waterline: f64) -> Vec<Vec2> {
    let mut outline = Vec::new();
    if !shape.clipper() {
        return outline;
    }

    let foot = waterline - UNDER;
    let head = shape.stem_head();
    if head <= foot {
        return outline;
    }

    let mut fore = Vec::new();
    for step in 0..=STEPS {
        let share = step as f64 / STEPS as f64;
        let y = foot + ((head - foot) * share);
        let stem = shape.stem_x(y);
        outline.push(Vec2::new(stem, y));
        fore.push(Vec2::new(
            stem + FOOT_REACH + ((REACH - FOOT_REACH) * share * share),
            y,
        ));
    }

    // Curled under her stemhead, never standing over her sheer.
    let tip = fore[fore.len() - 1];
    let radius = CURL * 0.5;
    let centre = head - radius;
    for step in 0..=6 {
        let angle = PI * (1.0 - (step as f64 / 6.0));
        outline.push(Vec2::new(
            tip.x - radius + (radius * angle.cos()),
            centre + (radius * angle.sin()),
        ));
    }

    let last = fore.len() - 1;
    fore[last] = Vec2::new(tip.x, centre);
    outline.extend(fore.iter().rev());
    outline
}

/// NaN past its foot or head.
pub(crate) fn fore_at(shape: &HullShape, waterline: f64, y: f64) -> f64 {
    let foot = waterline - UNDER;
    if !shape.clipper() || y < foot || y > shape.stem_head() {
        return f64::NAN;
    }

    let share = (y - foot) / (shape.stem_head() - foot);
    shape.stem_x(y) + FOOT_REACH + ((REACH - FOOT_REACH) * share * share)
}

pub fn draw(mesh: &mut MeshBuilder, shape: &HullShape, waterline: f64) {
    let outline = outline(shape, waterline);
    if outline.len() < 3 {
        return;
    }

    let paint = ShipPaint::Hull.index();
    let half = (THICKNESS * 0.5) as f32;
    let side = axes::point_of(0.0, 0.0, half as f64);
    let facing = side.normalize();

    let up = STEPS + 1;
    let count = outline.len();
    for step in 0..up - 1 {
        let aft_low = point(outline[step]);
        let aft_high = point(outline[step + 1]);
        let fore_low = point(outline[count - 1 - step]);
        let fore_high = point(outline[count - 2 - step]);
        mesh.quad(
            paint,
            aft_low + side,
            fore_low + side,
            fore_high + side,
            aft_high + side,
            facing,
        );
        mesh.quad(
            paint,
            aft_high - side,
            fore_high - side,
            fore_low - side,
            aft_low - side,
            -facing,
        );
    }

    let mut middle = Vec3::ZERO;
    let mut at = up - 1;
    while at <= up + 7 && at < count {
        middle += point(outline[at]);
        at += 1;
    }

    middle /= (count.min(up + 8) - (up - 1)) as f32;
    let mut at = up - 1;
    while at < up + 6 && at + 1 < count {
        let a = point(outline[at]);
        let b = point(outline[at + 1]);
        mesh.quad(
            paint,
            a + side,
            b + side,
            middle + side,
            middle + side,
            facing,
        );
        mesh.quad(
            paint,
            b - side,
            a - side,
            middle - side,
            middle - side,
            -facing,
        );
        at += 1;
    }

    // Not along her stem, where it lies flush.
    for at in up - 1..count - 1 {
        let a = point(outline[at]);
        let b = point(outline[at + 1]);
        let run = outline[at + 1] - outline[at];
        if run.length() <= 1e-6 {
            continue;
        }

        let outward = axes::point_of(run.y, -run.x, 0.0).normalize();
        mesh.quad(paint, a - side, b - side, b + side, a + side, outward);
    }
}

fn point(at: Vec2) -> Vec3 {
    axes::point_of(at.x, at.y, 0.0)
}
