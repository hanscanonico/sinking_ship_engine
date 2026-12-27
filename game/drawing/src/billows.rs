//! The noise her smoke, froth and splashes are pictured with.

use glam::Vec2;

/// Billows a side of their picture, and its pixels a side.
pub const BILLOWS: u32 = 2;

pub(crate) fn lattice(x: i32, y: i32, stream: u32) -> f32 {
    crate::maths::unit(stream, (x as i64) << 16 ^ (y as i64 & 0xffff)) as f32
}

pub(crate) fn noise(p: Vec2, stream: u32) -> f32 {
    let (cell, within) = (p.floor(), p.fract_gl());
    let s = within * within * (Vec2::splat(3.0) - 2.0 * within);
    let at = |x: i32, y: i32| lattice(cell.x as i32 + x, cell.y as i32 + y, stream);
    let row = |y: i32| at(0, y) + (at(1, y) - at(0, y)) * s.x;
    row(0) + (row(1) - row(0)) * s.y
}

pub(crate) fn billowed(p: Vec2, stream: u32) -> f32 {
    (0..4).fold(0.0, |sum, octave| {
        let scale = (1 << octave) as f32;
        sum + (noise(p * scale, stream + octave) - 0.5) / scale
    })
}
