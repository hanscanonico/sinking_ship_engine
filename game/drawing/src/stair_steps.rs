//! Where a stair's treads lie: what draws them and the water that runs down them read it here.

use crate::axes;
use crate::stair_fittings::{GOING, STEP_RISE, WEB};
use glam::Vec3;
use sim::ship_ramp::{RampAxis, ShipRamp};

#[derive(Clone, Copy, Debug)]
pub struct StairSteps {
    /// Its foot's corner, where `across` begins.
    pub corner: Vec3,
    pub uphill: Vec3,
    pub across: Vec3,
    pub wide: f32,
    pub run: f32,
    pub rise: f32,
    pub count: usize,
}

impl StairSteps {
    /// `None` if it is too small to be given steps.
    pub fn of(ramp: &ShipRamp) -> Option<StairSteps> {
        let along_x = ramp.axis == RampAxis::X;
        let area = ramp.area;
        let run = (if along_x { area.size.x } else { area.size.y }) as f32;
        let wide = (if along_x { area.size.y } else { area.size.x }) as f32;
        let rise = (ramp.end_height - ramp.start_height).abs() as f32;
        if run < 0.3 || rise < 0.05 || wide < 2.0 * WEB + 0.3 {
            return None;
        }
        let climbs = ramp.end_height > ramp.start_height;
        let low = ramp.start_height.min(ramp.end_height);
        let foot = match (along_x, climbs) {
            (true, true) => area.position.x,
            (true, false) => area.end().x,
            (false, true) => area.position.y,
            (false, false) => area.end().y,
        };
        let (corner, uphill, across) = if along_x {
            (axes::point_of(foot, low, area.position.y), Vec3::X, Vec3::Z)
        } else {
            (axes::point_of(area.position.x, low, foot), Vec3::Z, Vec3::X)
        };
        let count = 2
            .max((rise / STEP_RISE as f32).ceil() as i32)
            .max((run / GOING as f32).round_ties_even() as i32);
        Some(StairSteps {
            corner,
            uphill: uphill * if climbs { 1.0 } else { -1.0 },
            across,
            wide,
            run,
            rise,
            count: count as usize,
        })
    }

    pub fn going(&self) -> f32 {
        self.run / self.count as f32
    }

    pub fn step(&self) -> f32 {
        self.rise / self.count as f32
    }

    /// Metres over its foot a tread's top lies.
    pub fn top(&self, index: usize) -> f32 {
        self.step() * (index as f32 + 0.5)
    }
}
