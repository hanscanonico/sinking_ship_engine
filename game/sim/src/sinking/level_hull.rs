//! Her hull held level (§5b.1, SH26: heave only): the volume under a level sea at any height,
//! and the height at which she displaces a given volume. Built once from her sections: each
//! section's breadth runs straight between the heights of its outline's corners, so the hull's
//! volume is exact and quadratic between those heights, and inverting it takes one square root
//! — no search, no Vec3, no sine (D4, R21). The Godot game's NativeLevelHull and native_off are
//! not here: this is the path they stood in for.
//!
//! Ported from the C# `Sinking/LevelHull.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::hull_section::HullSection;
use crate::sinking::sea_physics::SeaPhysics;
use std::sync::Arc;

/// Her hull held level (§5b.1, SH26: heave only): the volume under a level sea at any height, and the height at which she displaces a given volume. Built once from her sections: each section's breadth runs straight between the heights of its outline's corners, so the hull's volume is exact and quadratic between those heights, and inverting it takes one square root — no search, no Vec3, no sine (D4, R21). The Godot game's NativeLevelHull and native_off are not here: this is the path they stood in for.
#[derive(Clone, Debug)]
pub struct LevelHull {
    /// Every corner height of every section, ascending; per stretch between two of them, the hull's breadth times length at its foot and how fast that grows per metre up; and the volume under each height.
    heights: Vec<f64>,
    areas: Vec<f64>,
    growth: Vec<f64>,
    volumes: Vec<f64>,
}

impl LevelHull {
    pub fn new(sections: Vec<HullSection>) -> Self {
        todo!()
    }

    /// The volume under a level sea height up her hull, in m³.
    pub fn volume(&self, height: f64) -> f64 {
        todo!()
    }

    /// The height of a level sea under which she displaces displaced m³; infinite when that is more than her whole hull holds.
    pub fn height_of(&self, displaced: f64) -> f64 {
        todo!()
    }

    /// The area of her waterplane under a level sea at height, in m².
    pub fn waterplane(&self, height: f64) -> f64 {
        todo!()
    }

    /// Where the sea stands up her once she carries displaced m³ of weight as sea, seconds after it stood at sea: level where her lift is her weight; where no height of the sea holds her, lower by the speed a hull of waterplane plan sinks at whose weight past her lift is dragged through the water broadside (SeaPhysics.SinkDrag of physics), est. (SinkStepper without the attitude stage).
    pub fn settled(
        &self,
        sea: f64,
        displaced: f64,
        seconds: f64,
        plan: f64,
        physics: &Arc<SeaPhysics>,
    ) -> f64 {
        todo!()
    }

    /// Everything her hull holds, in m³.
    pub fn whole(&self) -> f64 {
        todo!()
    }

    /// The height of her keel and of the top of everything enclosed.
    pub fn bottom(&self) -> f64 {
        todo!()
    }

    pub fn top(&self) -> f64 {
        todo!()
    }
}
