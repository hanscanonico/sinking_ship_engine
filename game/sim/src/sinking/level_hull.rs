//! Her hull held level (§5b.1, SH26: heave only): the volume under a level sea at any height,
//! and the height at which she displaces a given volume. Built once from her sections: each
//! section's breadth runs straight between the heights of its outline's corners, so the hull's
//! volume is exact and quadratic between those heights, and inverting it takes one square root
//! — no search, no Vec3, no sine (D4, R21). The Godot game's NativeLevelHull and native_off are
//! not here: this is the path they stood in for.
//!
//! Ported from the C# `Sinking/LevelHull.cs`.

use crate::sim_math::SimMath;
use crate::sinking::hull_section::HullSection;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::tilted_box::sort_doubles;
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
    pub fn new(sections: &[HullSection]) -> Self {
        let lines: Vec<Vec<f64>> = sections.iter().map(breadth_lines).collect();
        let mut heights = Vec::new();
        for line in &lines {
            for index in (0..line.len()).step_by(3) {
                heights.push(line[index]);
            }
        }

        let heights = ascending(&heights);
        let mut at = vec![0usize; sections.len()];
        let stretches = SimMath::max_i32(heights.len() as i32 - 1, 0) as usize;
        let mut areas = vec![0.0; stretches];
        let mut growths = vec![0.0; stretches];
        let mut volumes = vec![0.0; stretches + 1];
        for index in 0..heights.len().saturating_sub(1) {
            let foot = heights[index];
            let mut area = 0.0;
            let mut growth = 0.0;
            for (section, line) in lines.iter().enumerate() {
                // Each section's stretches run up the global heights in step with them.
                while at[section] + 3 < line.len() && line[at[section] + 3] <= foot {
                    at[section] += 3;
                }

                let from = at[section];
                if from + 3 >= line.len() || line[from] > foot {
                    continue;
                }

                let length = sections[section].length;
                area += (line[from + 1] + (line[from + 2] * (foot - line[from]))) * length;
                growth += line[from + 2] * length;
            }

            areas[index] = area;
            growths[index] = growth;
            let rise = heights[index + 1] - foot;
            volumes[index + 1] = volumes[index] + (area * rise) + (growth * rise * rise * 0.5);
        }

        LevelHull {
            heights,
            areas,
            growth: growths,
            volumes,
        }
    }

    /// The volume under a level sea height up her hull, in m³.
    pub fn volume(&self, height: f64) -> f64 {
        if height <= self.heights[0] {
            return 0.0;
        }

        if height >= self.heights[self.heights.len() - 1] {
            return self.volumes[self.volumes.len() - 1];
        }

        let index = self.stretch(height);
        let rise = height - self.heights[index];
        self.volumes[index] + (self.areas[index] * rise) + (self.growth[index] * rise * rise * 0.5)
    }

    /// The height of a level sea under which she displaces displaced m³; infinite when that is more than her whole hull holds.
    pub fn height_of(&self, displaced: f64) -> f64 {
        if displaced <= 0.0 {
            return self.heights[0];
        }

        if displaced > self.volumes[self.volumes.len() - 1] {
            return f64::INFINITY;
        }

        let mut low = 0;
        let mut high = self.volumes.len() - 1;
        while high - low > 1 {
            let middle = (low + high) >> 1;
            if self.volumes[middle] <= displaced {
                low = middle;
            } else {
                high = middle;
            }
        }

        let rest = displaced - self.volumes[low];
        let area = self.areas[low];

        // The root of growth/2 · rise² + area · rise = rest, in the form that keeps its
        // precision where the area is small.
        let root = SimMath::sqrt((area * area) + (2.0 * self.growth[low] * rest));
        self.heights[low]
            + if area + root > 0.0 {
                2.0 * rest / (area + root)
            } else {
                0.0
            }
    }

    /// The area of her waterplane under a level sea at height, in m².
    pub fn waterplane(&self, height: f64) -> f64 {
        if height <= self.heights[0] || height >= self.heights[self.heights.len() - 1] {
            return 0.0;
        }

        let index = self.stretch(height);
        self.areas[index] + (self.growth[index] * (height - self.heights[index]))
    }

    /// Where the sea stands up her once she carries displaced m³ of weight as sea, seconds after it stood at sea: level where her lift is her weight; where no height of the sea holds her, lower by the speed a hull of waterplane plan sinks at whose weight past her lift is dragged through the water broadside (SeaPhysics.SinkDrag of physics), est. (SinkStepper without the attitude stage).
    pub fn settled(
        &self,
        sea: f64,
        displaced: f64,
        seconds: f64,
        plan: f64,
        physics: &SeaPhysics,
    ) -> f64 {
        if displaced <= self.whole() {
            return self.height_of(displaced);
        }

        let excess = displaced - self.volume(sea);
        sea + (SimMath::sqrt(2.0 * physics.gravity * excess / (physics.sink_drag * plan)) * seconds)
    }

    /// Everything her hull holds, in m³.
    pub fn whole(&self) -> f64 {
        self.volumes[self.volumes.len() - 1]
    }

    /// The height of her keel and of the top of everything enclosed.
    pub fn bottom(&self) -> f64 {
        self.heights[0]
    }

    pub fn top(&self) -> f64 {
        self.heights[self.heights.len() - 1]
    }

    /// The stretch of heights a height stands in.
    fn stretch(&self, height: f64) -> usize {
        let mut low = 0;
        let mut high = self.heights.len() - 1;
        while high - low > 1 {
            let middle = (low + high) >> 1;
            if self.heights[middle] <= height {
                low = middle;
            } else {
                high = middle;
            }
        }

        low
    }
}

/// A section's breadth as a line between each two heights of its outline's corners: the
/// height, the breadth there and how it grows, three numbers a stretch.
fn breadth_lines(section: &HullSection) -> Vec<f64> {
    let corners: Vec<f64> = section.outline.iter().map(|point| point.y).collect();
    let heights = ascending(&corners);
    let mut line = vec![0.0; heights.len() * 3];
    for index in 0..heights.len() - 1 {
        let foot = heights[index];
        let rise = heights[index + 1] - foot;
        let low = breadth(section, foot + (rise * 0.25));
        let high = breadth(section, foot + (rise * 0.75));
        let growth = (high - low) / (rise * 0.5);
        line[index * 3] = foot;
        line[(index * 3) + 1] = low - (growth * rise * 0.25);
        line[(index * 3) + 2] = growth;
    }

    let last = heights.len() - 1;
    line[last * 3] = heights[last];
    line[(last * 3) + 1] = 0.0;
    line[(last * 3) + 2] = 0.0;
    line
}

/// The breadth of a section's outline at a height: the inside between its crossings.
fn breadth(section: &HullSection, height: f64) -> f64 {
    let mut crossings = Vec::new();
    let outline = &section.outline;
    for index in 0..outline.len() {
        let a = outline[index];
        let b = outline[(index + 1) % outline.len()];
        if (a.y - height) * (b.y - height) < 0.0 {
            crossings.push(a.x + ((b.x - a.x) * (height - a.y) / (b.y - a.y)));
        }
    }

    sort_doubles(&mut crossings);
    let mut breadth = 0.0;
    for pair in 0..crossings.len() / 2 {
        breadth += crossings[(pair * 2) + 1] - crossings[pair * 2];
    }

    breadth
}

/// The heights sorted, each once.
fn ascending(heights: &[f64]) -> Vec<f64> {
    let mut sorted = heights.to_vec();
    sort_doubles(&mut sorted);
    let mut once: Vec<f64> = Vec::new();
    for height in sorted {
        if once.last() != Some(&height) {
            once.push(height);
        }
    }

    once
}
