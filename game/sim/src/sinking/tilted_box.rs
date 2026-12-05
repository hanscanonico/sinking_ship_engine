//! One cell's water at any attitude (§5b.1): its box cut by a surface level with the world, so
//! in a listing ship the water piles into the box's low corner. Seen along the world's up, the
//! box's points are three even spreads added up, one per axis, as wide as the box reaches up on
//! that axis; the share of the box under a surface is the share of that sum under it — exact,
//! from the box's eight corners (a corner's simplex, added or taken away) — and so are the
//! water's centre and the height that holds a given volume. A spread too narrow to divide by is
//! taken as one at its middle: the share shifts by half its width, and the water's centre
//! across it by the first term of how it leans that way. Heights are measured along the world's
//! up from her origin, as the sea's is (Hydrostatics.Sea). Only +, −, ×, ÷ and square roots on
//! 64-bit floats run here (D4, R21). Ship-local metres. The Godot game's Turning — an up many
//! boxes follow, for the extension's loops — and frame() are not here: only the extension's
//! path used them.
//!
//! Ported from the C# `Sinking/TiltedBox.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::flood_cell::FloodCell;
use crate::sinking::sea_physics::SeaPhysics;
use crate::vec3::Vec3;
use std::sync::Arc;

/// One cell's water at any attitude (§5b.1): its box cut by a surface level with the world, so in a listing ship the water piles into the box's low corner. Seen along the world's up, the box's points are three even spreads added up, one per axis, as wide as the box reaches up on that axis; the share of the box under a surface is the share of that sum under it — exact, from the box's eight corners (a corner's simplex, added or taken away) — and so are the water's centre and the height that holds a given volume. A spread too narrow to divide by is taken as one at its middle: the share shifts by half its width, and the water's centre across it by the first term of how it leans that way. Heights are measured along the world's up from her origin, as the sea's is (Hydrostatics.Sea). Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres. The Godot game's Turning — an up many boxes follow, for the extension's loops — and frame() are not here: only the extension's path used them.
#[derive(Clone, Debug)]
pub struct TiltedBox {
    /// The box's least corner and its extent, x, y, z.
    low: Vec<f64>,
    size: Vec<f64>,
    /// The water it holds full, in m³, and the thin surface over its ceiling once it is full (§5b.1), in m² per metre of head.
    capacity: f64,
    full_area: f64,
    /// The share of its water's shift across her, athwartships, that counts (FloodCell.Sideways).
    sideways: f64,
    /// At the attitude it was last turned to: whether each axis runs up (1) or down (0) along the world's up; the height of its lowest and highest corner; the axes widest first and their widths a ≥ b ≥ c; how many of them count (3, 2 or 1); and how far the dropped ones shift the share.
    rising: Vec<u8>,
    widths: Vec<f64>,
    bottom: f64,
    top: f64,
    order: Vec<i32>,
    a: f64,
    b: f64,
    c: f64,
    counted: i32,
    shift: f64,
    /// The rate the share rises at, as ShareRising last found it.
    slope: f64,
    /// Where along each axis CentreInto finds the water's centre, worked in place.
    along: Vec<f64>,
    /// The up it was last turned to; and the water last asked its height of at it, and that height: asked again, the same (Height). And the volume under the last two heights asked at it, each with its height (Volume): a solve asks it again of every head that stands, the heads it tries between.
    up: Vec<f64>,
    asked: f64,
    answer: f64,
    under: f64,
    volume: f64,
    under_before: f64,
    volume_before: f64,
}

impl TiltedBox {
    /// All three spreads are counted while the middle one times the narrowest's square is at least NarrowThree of the widest's cube; else two while the middle one's square is at least NarrowTwo of the widest's; else one — so each sum below keeps its digits.
    pub const NARROW_THREE: f64 = 1e-9;

    pub const NARROW_TWO: f64 = 1e-8;

    /// How near the solved height comes, as a share of the box's height along the up, and the most steps it takes.
    pub const TOLERANCE: f64 = 1e-12;

    pub const SOLVE_STEPS: i32 = 60;

    /// The box from low to high holding capacity m³ of water, with fullArea of surface over its ceiling once full, its water's shift across her counted at sideways of itself; turned level.
    /// C# defaults: sideways = 1.0.
    pub fn new(low: Vec3, high: Vec3, capacity: f64, full_area: f64, sideways: f64) -> Self {
        todo!()
    }

    /// A cell's box under the sea's constants: the water its permeability and shape leave room for, the thin surface over its ceiling once full, and its sideways share.
    pub fn of(cell: &FloodCell, sea: &Arc<SeaPhysics>) -> TiltedBox {
        todo!()
    }

    /// Turns the box to the attitude where the world's up is (upX, upY, upZ) in the ship's axes, a unit vector.
    pub fn turn(&mut self, up_x: f64, up_y: f64, up_z: f64) {
        todo!()
    }

    /// The height of its lowest and of its highest corner.
    pub fn bottom(&self) -> f64 {
        todo!()
    }

    pub fn top(&self) -> f64 {
        todo!()
    }

    /// The water it holds full, in m³, and the surface over its ceiling once full, in m² per metre of head.
    pub fn capacity(&self) -> f64 {
        todo!()
    }

    pub fn full_area(&self) -> f64 {
        todo!()
    }

    /// The share of its water's shift across her that counts (FloodCell.Sideways).
    pub fn sideways(&self) -> f64 {
        todo!()
    }

    /// The water under a surface at a height, in m³: over its ceiling, its capacity and the thin surface's.
    pub fn volume(&mut self, height: f64) -> f64 {
        todo!()
    }

    /// The height its surface stands at holding water m³: worked out again only for other water, or once it has turned.
    pub fn height(&mut self, water: f64) -> f64 {
        todo!()
    }

    /// Where the water under a height has its centre, x, y, z: along a spread that counts, where its share of the sum's mean lies; across one that does not, its middle less its width times the rate the share rises at over twelve times the share — how the water leans across it, to first order. A full box's is its middle. Athwartships, its way from the box's middle counts at the box's sideways share.
    pub fn centre(&self, height: f64) -> Vec<f64> {
        todo!()
    }

    /// Centre() written into found, x, y, z: what her motion asks of every cell's water three times a step (ShipMotion.Loaded), worked in a place of the box's own.
    pub fn centre_into(&self, height: f64, found: &mut [f64]) {
        todo!()
    }

    /// The one level at which boxes a and b together hold total m³, breaks their floors and ceilings: bracketed between the two breaks either side of it, then found between them by false position, its stale end halved; level, the volumes rise straight between the breaks and the first guess is the level. The breaks are sorted where they stand, as the Godot game sorts them.
    pub fn common_level(a: &mut TiltedBox, b: &mut TiltedBox, breaks: &[f64], total: f64) -> f64 {
        todo!()
    }
}
