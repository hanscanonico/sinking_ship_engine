//! The sea kept out of a ship under sail's bulwarked waist (HullShape's sail lines, Unity's
//! `WaistLids`): her data has her waist's deck open at her sheer, and the bulwark over it is
//! only drawn, so nothing of hers kept the sea from standing inside it as a glassy sheet as
//! soon as the sea rose over that deck (#222). Over each stretch of her waist, either half of
//! her across, a lid at her bulwark's top, shown only while that half's bulwark top stands
//! clear of the sea: once the sea comes over it, her waist is the sea's and it is drawn there.
//! Drawn only, from her drawn shell and her pose; nothing of the match reads it.
//!
//! The pure part: each lid's corners (`lids`), its triangles (`TRIANGLES`, both faces) and
//! whether a lid shows (`shown`, `kept`). The client glue draws each lid with only
//! `LAYER_NO_SEA` (ADR 0004) and no shadow, and each frame shows those `shown` says are clear.

use crate::axes;
use crate::hull_shape::HullShape;
use glam::Vec3;
use sim::vec3::Vec3 as SimVec3;

/// How far under her bulwark's top a lid lies, so its rail and capping stand over it.
pub const UNDER: f64 = 0.05;

/// How clear of the sea's mean face, in metres, a half's lowest corner must stand for its lid
/// to show: its waves' reach.
pub const CLEAR: f32 = 0.3;

/// A lid's two triangles each way over its four corners: it is seen from over her and from
/// under the sea's face.
pub const TRIANGLES: [u32; 12] = [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2];

/// Her waist's lids, each its four corners in her ship space: from her centreline out to her
/// side at a station, then at the next, over each stretch where her bulwark stands.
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

/// Whether a lid shows: its corners, where her node now stands (to_world), all clear of the sea.
pub fn shown(lid: &[Vec3; 4], to_world: impl Fn(Vec3) -> Vec3) -> bool {
    let lowest = lid
        .iter()
        .map(|&corner| to_world(corner).y)
        .fold(f32::INFINITY, f32::min);
    kept(lowest)
}

/// Whether a half of her waist whose bulwark top's lowest corner stands so high over the sea's
/// mean face keeps the sea out.
pub fn kept(lowest: f32) -> bool {
    lowest > CLEAR
}

fn top(shell: &HullShape, station: usize) -> f64 {
    let line = &shell.lines[0][station];
    line[line.len() - 1].y
}
