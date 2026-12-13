//! Lids on `LAYER_NO_SEA` (ADR 0004) keep the sea out of a bulwarked waist, its bulwark only drawn.

use crate::axes;
use crate::hull_shape::HullShape;
use glam::Vec3;
use sim::vec3::Vec3 as SimVec3;

/// Under her bulwark's top, so its rail and capping stand over the lid.
pub const UNDER: f64 = 0.05;

/// Metres over the sea's mean face a lid's lowest corner stands to show: its waves' reach.
pub const CLEAR: f32 = 0.3;

/// Four corners each, ship space: centreline out to her side at a station, then the next.
pub fn lids(shell: &HullShape) -> Vec<[Vec3; 4]> {
    let mut lids = Vec::new();
    for station in 0..shell.stations.len().saturating_sub(1) {
        let aft = shell.stations[station];
        let fore = shell.stations[station + 1];
        if shell.bulwark(aft) <= 0.0 || shell.bulwark(fore) <= 0.0 {
            continue;
        }

        for way in [-1, 1] {
            let aft_top = top(shell, station);
            let fore_top = top(shell, station + 1);
            let aft_reach = shell.breadth(aft, aft_top - UNDER, way);
            let fore_reach = shell.breadth(fore, fore_top - UNDER, way);
            if aft_reach.is_nan() || fore_reach.is_nan() {
                continue;
            }

            let way = way as f64;
            lids.push([
                axes::point(SimVec3::new(aft, aft_top - UNDER, 0.0)),
                axes::point(SimVec3::new(aft, aft_top - UNDER, way * aft_reach)),
                axes::point(SimVec3::new(fore, fore_top - UNDER, way * fore_reach)),
                axes::point(SimVec3::new(fore, fore_top - UNDER, 0.0)),
            ]);
        }
    }

    lids
}

pub fn shown(lid: &[Vec3; 4], to_world: impl Fn(Vec3) -> Vec3) -> bool {
    let lowest = lid
        .iter()
        .map(|&corner| to_world(corner).y)
        .fold(f32::INFINITY, f32::min);
    kept(lowest)
}

pub fn kept(lowest: f32) -> bool {
    lowest > CLEAR
}

fn top(shell: &HullShape, station: usize) -> f64 {
    let line = &shell.lines[0][station];
    line[line.len() - 1].y
}
