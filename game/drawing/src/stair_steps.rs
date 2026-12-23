//! Where a stair's treads lie: what draws them and the water that runs down them read it here.

use crate::axes;
use crate::grand_stair::Grand;
use crate::stair_fittings::{GOING, STEP_RISE, WEB};
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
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
    /// How deep a step is, and how high.
    pub going: f32,
    pub step: f32,
    /// Where its first front is from its foot, and how high over it the first tread's top lies.
    pub first: [f32; 2],
    /// The radius its fronts are bowed to and how far across the bow's middle is; None if straight.
    pub bow: Option<[f32; 2]>,
}

/// A ramp this many metres broad, and times as broad as long, is her deck climbing (ADR 0412).
const DECK_BROAD: f64 = 4.0;

pub fn is_deck(ramp: &ShipRamp) -> bool {
    let (run, wide) = run_and_width(ramp);
    wide >= DECK_BROAD && wide >= run * DECK_BROAD
}

/// A ladder this far under a floor, metres, takes nothing from it: a body's height and its deck's.
pub(crate) const UNDER_A_FLOOR: f64 = 2.5;

/// The plan of what of a ramp lies between two heights.
pub fn plan_between(ramp: &ShipRamp, low: f64, high: f64) -> Option<Rect2> {
    let (start, end) = (ramp.start_height, ramp.end_height);
    if start.max(end) < low || start.min(end) > high {
        return None;
    }
    let mut area = ramp.area;
    if (end - start).abs() < 1e-6 {
        return Some(area);
    }
    let share = |height: f64| ((height - start) / (end - start)).clamp(0.0, 1.0);
    let (from, to) = (share(low).min(share(high)), share(low).max(share(high)));
    let (at, long) = match ramp.axis {
        RampAxis::X => (&mut area.position.x, &mut area.size.x),
        RampAxis::Z => (&mut area.position.y, &mut area.size.y),
    };
    *at += *long * from;
    *long *= to - from;
    Some(area)
}

fn run_and_width(ramp: &ShipRamp) -> (f64, f64) {
    let size = ramp.area.size;
    match ramp.axis {
        RampAxis::X => (size.x, size.y),
        RampAxis::Z => (size.y, size.x),
    }
}

impl StairSteps {
    /// `None` if it is too small to be given steps, or her deck.
    pub fn of(ramp: &ShipRamp) -> Option<StairSteps> {
        let along_x = ramp.axis == RampAxis::X;
        let area = ramp.area;
        let (run, wide) = run_and_width(ramp);
        let (run, wide) = (run as f32, wide as f32);
        let rise = (ramp.end_height - ramp.start_height).abs() as f32;
        if run < 0.3 || rise < 0.05 || wide < 2.0 * WEB + 0.3 || is_deck(ramp) {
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
        let step = rise / count as f32;
        Some(StairSteps {
            corner,
            uphill: uphill * if climbs { 1.0 } else { -1.0 },
            across,
            wide,
            run,
            rise,
            count: count as usize,
            going: run / count as f32,
            step,
            first: [0.0, step * 0.5],
            bow: None,
        })
    }

    /// Every ramp's as they are drawn, by its number.
    pub fn drawn(layout: &ShipLayout) -> Vec<Option<StairSteps>> {
        let grand = Grand::of(layout);
        (layout.ramps.iter().enumerate())
            .map(|(index, ramp)| (grand.steps(layout, index)).or_else(|| StairSteps::of(ramp)))
            .collect()
    }

    /// Metres from its foot a step's front is, so far across it.
    pub fn front(&self, index: usize, across: f32) -> f32 {
        let bowed = self.bow.map_or(0.0, |[radius, middle]| {
            (across - middle).powi(2) / (2.0 * radius)
        });
        self.first[0] + self.going * index as f32 + bowed
    }

    /// Metres over its foot a tread's top lies.
    pub fn top(&self, index: usize) -> f32 {
        self.first[1] + self.step * index as f32
    }
}
