//! The sea kept off her open decks while they stand clear of it (#234, Unity's `DeckLids`): the
//! drawn sea's waves reach higher than a low ship's freeboard — the tug's is 0.7 m —, and
//! nothing over an open deck kept the sea off it, so on a deck the sim has dry the sea's
//! foaming face was drawn across her planks round people's feet. Each open deck of hers — a
//! platform no room covers — is laid in tiles at most TILE across, each a lid a hair over the
//! deck's planks facing up, shown only while all its corners stand CLEAR of the sea's mean
//! face where her node now stands: once the sea comes over that part of her deck, it is the
//! sea's and drawn there. Facing up and lying on the planks, a lid hides the sea only where
//! the deck itself is seen, never beside her. Drawn only, from her data and her pose; nothing
//! of the match reads it.
//!
//! The pure part: the tiles (`tiles`), the one square every lid is drawn with (`square`) and
//! whether a lid shows (`shown`). The client glue draws one `square` per tile, set over the
//! tile and stretched to it (`placed`), with only `LAYER_NO_SEA` (it holds the sea off and
//! casts no shadow; ADR 0004), and each frame shows those whose tile's corners, through her
//! node's transform, `shown` says are clear.

use crate::axes;
use crate::waist_lids;
use glam::Vec3;
use sim::ship_layout::ShipLayout;

/// How far over its deck a lid lies, in metres, and how far across a tile is at most.
pub const OVER: f64 = 0.004;
pub const TILE: f64 = 3.0;

/// How clear of the sea's mean face a tile's lowest corner must stand for its lid to show: its
/// waves' reach (WaistLids::CLEAR).
pub const CLEAR: f32 = waist_lids::CLEAR;

/// How far over a deck the point asked whether a room covers it is.
const PROBE: f64 = 0.5;

/// The open decks' tiles of a layout, each the corners of its lid in her ship space; none
/// where a room covers the deck.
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

/// The square every lid is drawn with: a metre across each way, lying level about its middle,
/// its corners in a tile's order (along her first, then across), and its two triangles wound
/// to face up (counter-clockwise seen from over it).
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

/// Where the square (square) is set over a tile and how far it is stretched each way: its
/// middle, and its scale (along her, 1, across her).
pub fn placed(tile: &[Vec3; 4]) -> (Vec3, Vec3) {
    let low = tile[0].min(tile[2]);
    let high = tile[0].max(tile[2]);
    (
        (low + high) * 0.5,
        Vec3::new(high.x - low.x, 1.0, high.z - low.z),
    )
}

/// Whether a lid shows: its corners, where her node now stands (to_world), all clear of the sea.
pub fn shown(tile: &[Vec3; 4], to_world: impl Fn(Vec3) -> Vec3) -> bool {
    let lowest = tile
        .iter()
        .map(|&corner| to_world(corner).y)
        .fold(f32::INFINITY, f32::min);
    waist_lids::kept(lowest)
}
