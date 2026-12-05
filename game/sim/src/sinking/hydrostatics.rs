//! How a hull floats when nothing moves (§5b.1): a section or a box cut by the sea's plane at
//! any attitude — the volume under it, its centre and its waterplane — the height of the sea at
//! which she displaces a given volume, and the attitude at which her lift stands straight over
//! her weight. The sea is a plane in ship space, so a hull on her side or upside down is cut as
//! one upright. A section stands for its whole length at its middle (the strip method). Only +,
//! −, ×, ÷ and square roots on 64-bit floats run here — no Vec3, no sine or cosine (D4, R21).
//!
//! Ported from the C# `Sinking/Hydrostatics.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::hull_section::HullSection;

/// The sea in ship space: a ship point p is under it where up · p &lt; Height, up being the world's up in the ship's axes, a unit vector.
#[derive(Clone, Debug)]
pub struct Sea {
    pub up_x: f64,
    pub up_y: f64,
    pub up_z: f64,
    pub height: f64,
}

impl Sea {
    /// The world's up along (x, y, z) in the ship's axes — any length — and the sea so far up it from her origin.
    pub fn new(x: f64, y: f64, z: f64, at: f64) -> Self {
        todo!()
    }

    /// How far under the sea ship point (x, y, z) stands; negative above it.
    pub fn depth(&self, x: f64, y: f64, z: f64) -> f64 {
        todo!()
    }

    /// Her trim: the slope her length makes with the sea, positive bow down.
    pub fn trim(&self) -> f64 {
        todo!()
    }

    /// Her list: the slope her beam makes with the sea, positive starboard down.
    pub fn list(&self) -> f64 {
        todo!()
    }

    /// The same attitude with the sea so far up from her origin.
    pub fn at_height(&self, at: f64) -> Sea {
        todo!()
    }
}

/// What lies under the sea: its volume and centre, and the waterplane — its area, which the volume grows by per metre the sea rises, and its centre. Ship space.
#[derive(Clone, Debug)]
pub struct Cut {
    pub volume: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub waterplane: f64,
    pub plane_x: f64,
    pub plane_y: f64,
    pub plane_z: f64,
}

impl Cut {
    /// Takes another in with this: volumes and areas added, centres weighed.
    pub fn add(&mut self, other: &Cut) {
        todo!()
    }
}

/// How a hull floats when nothing moves (§5b.1): a section or a box cut by the sea's plane at any attitude — the volume under it, its centre and its waterplane — the height of the sea at which she displaces a given volume, and the attitude at which her lift stands straight over her weight. The sea is a plane in ship space, so a hull on her side or upside down is cut as one upright. A section stands for its whole length at its middle (the strip method). Only +, −, ×, ÷ and square roots on 64-bit floats run here — no Vec3, no sine or cosine (D4, R21).
pub struct Hydrostatics;

impl Hydrostatics {
    /// How near a solved height comes to the volume asked of it, in m³; how near a rest brings her lift over her weight, in metres; and the most steps either takes.
    pub const VOLUME_TOLERANCE: f64 = 1e-9;

    pub const LEVER_TOLERANCE: f64 = 1e-9;

    pub const SOLVE_STEPS: i32 = 60;

    /// The slope a rest's slopes are nudged by to learn how her lever turns with them, and the extra list her stability is measured at.
    pub const NUDGE: f64 = 1e-6;

    pub const HEEL: f64 = 0.01;

    /// Below this a length or an area is nothing.
    pub const EPSILON: f64 = 1e-12;

    /// The level sea standing at a height in ship space.
    pub fn level(at: f64) -> Sea {
        todo!()
    }

    /// The sea over a ship trimmed and listed — each a slope, positive bow down and starboard down — standing so far up from her origin.
    pub fn inclined(trim: f64, list: f64, at: f64) -> Sea {
        todo!()
    }

    /// A section under the sea: its outline cut by the sea's line at its x, times its length.
    pub fn cut_section(section: &HullSection, sea: &Sea) -> Cut {
        todo!()
    }

    /// Every section of some under the sea, together.
    pub fn cut_hull(sections: &[HullSection], sea: &Sea) -> Cut {
        todo!()
    }

    /// The box from (x0, y0, z0) to (x1, y1, z1) under the sea: each face clipped to the sea, the volume summed in tetrahedra from a point on the sea's plane, so the cut face adds nothing to it.
    pub fn cut_box(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, sea: &Sea) -> Cut {
        todo!()
    }

    /// The sea at a sea's attitude, at the height where some sections displace a volume: the draught at which her lift is her weight. A volume more than the hull holds leaves the sea over all of her.
    pub fn float_at(sections: &[HullSection], sea: &Sea, volume: f64) -> Sea {
        todo!()
    }

    /// How far her lift under the sea — a cut's centre — stands from the vertical through her weight's centre (x, y, z), resolved along her length and across her beam, level: 0, 0 at rest. Across, positive is to starboard, so on a list to starboard a positive lever rights her.
    pub fn lever(cut: &Cut, centre: &[f64], sea: &Sea) -> Vec<f64> {
        todo!()
    }

    /// Where some sections rest displacing a volume with their weight's centre (x, y, z): the trim and list at which her lift stands straight over her weight, near upright, and the sea's height there.
    pub fn rest(sections: &[HullSection], volume: f64, centre: &[f64]) -> Sea {
        todo!()
    }

    /// Her metacentric height (GM) at a rest, in metres: how far her lift's lever grows per unit of list, listed a little further to starboard — positive when a list rights itself.
    pub fn metacentric_height(
        sections: &[HullSection],
        volume: f64,
        centre: &[f64],
        rest_at: &Sea,
    ) -> f64 {
        todo!()
    }
}
