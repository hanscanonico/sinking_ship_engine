//! Lids on `LAYER_NO_SEA` keep the drawn waves off her open decks clear of the sea (ADR 0004).

use crate::axes;
use crate::waist_lids;
use glam::Vec3;
use sim::ship_layout::ShipLayout;

/// Metres.
pub const OVER: f64 = 0.004;
pub const TILE: f64 = 3.0;

/// The waves' reach over the sea's mean face (WaistLids::CLEAR).
pub const CLEAR: f32 = waist_lids::CLEAR;

const PROBE: f64 = 0.5;

pub fn tiles(layout: &ShipLayout, indoors: Option<&dyn Fn(Vec3) -> bool>) -> Vec<[Vec3; 4]> {
    let mut tiles = Vec::new();
    for platform in &layout.platforms {
        let area = platform.area;
        let alongs = ((area.size.x / TILE).ceil() as i64).max(1);
        let acrosses = ((area.size.y / TILE).ceil() as i64).max(1);
        let height = platform.height + OVER;
        for along in 0..alongs {
            for across in 0..acrosses {
                let x0 = area.position.x + (area.size.x * along as f64 / alongs as f64);
                let x1 = area.position.x + (area.size.x * (along + 1) as f64 / alongs as f64);
                let z0 = area.position.y + (area.size.y * across as f64 / acrosses as f64);
                let z1 = area.position.y + (area.size.y * (across + 1) as f64 / acrosses as f64);
                let middle =
                    axes::point_of((x0 + x1) * 0.5, platform.height + PROBE, (z0 + z1) * 0.5);
                if indoors.is_some_and(|indoors| indoors(middle)) {
                    continue;
                }

                tiles.push([
                    axes::point_of(x0, height, z0),
                    axes::point_of(x1, height, z0),
                    axes::point_of(x1, height, z1),
                    axes::point_of(x0, height, z1),
                ]);
            }
        }
    }

    tiles
}

/// A unit square in a tile's corner order, wound to face up.
pub fn square() -> ([Vec3; 4], [u32; 6]) {
    let corners = [
        Vec3::new(-0.5, 0.0, -0.5),
        Vec3::new(0.5, 0.0, -0.5),
        Vec3::new(0.5, 0.0, 0.5),
        Vec3::new(-0.5, 0.0, 0.5),
    ];
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    let triangles = if normal.y > 0.0 {
        [0, 1, 2, 0, 2, 3]
    } else {
        [0, 2, 1, 0, 3, 2]
    };
    (corners, triangles)
}

/// The square's middle and scale over a tile.
pub fn placed(tile: &[Vec3; 4]) -> (Vec3, Vec3) {
    let low = tile[0].min(tile[2]);
    let high = tile[0].max(tile[2]);
    (
        (low + high) * 0.5,
        Vec3::new(high.x - low.x, 1.0, high.z - low.z),
    )
}

pub fn shown(tile: &[Vec3; 4], to_world: impl Fn(Vec3) -> Vec3) -> bool {
    let lowest = tile
        .iter()
        .map(|&corner| to_world(corner).y)
        .fold(f32::INFINITY, f32::min);
    waist_lids::kept(lowest)
}
