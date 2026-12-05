//! The openings water can pass in her, as SinkStepper reads them (§5b.1): compiled once from
//! her structure and the hit, in her openings' order then the gash's, each added to her air
//! (SinkAir) and, once it can fail, watched by her failures (SinkFailures). Ship- local metres.
//!
//! Ported from the C# `Sinking/SinkOpenings.cs`.

use crate::sim_math::SimMath;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_stepper::SinkStepper;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// The openings water can pass in her, as SinkStepper reads them (§5b.1): compiled once from her structure and the hit, in her openings' order then the gash's, each added to her air (SinkAir) and, once it can fail, watched by her failures (SinkFailures). Ship- local metres.
#[derive(Clone, Debug, Default)]
pub struct SinkOpenings {
    /// Per opening: its name and kind, its sides — each a cell or SinkStepper.Outside; a hole in a floor's first side is the one under it — whether it is a hole in a floor, its middle and its half extents along x, y and z, the area water passes through, and the seconds it takes to shut from the hit — 0 for one that stays as it is, under 0 for one shut until it fails.
    pub names: Vec<String>,
    pub kinds: Vec<i32>,
    pub first: Vec<i32>,
    pub second: Vec<i32>,
    pub in_floor: Vec<u8>,
    pub middle: Vec<f64>,
    pub half: Vec<f64>,
    pub flow_area: Vec<f64>,
    pub shut_time: Vec<f64>,
}

impl SinkOpenings {
    /// Adds an opening of a structure to the openings water can pass, and to the air — one shut until it fails, with the failures stage on — watched by the failures (null without that stage) for failing once it can fail and is shut, or is a door the ship shuts and did not jam.
    /// C# defaults: shut = false.
    pub fn add(
        &mut self,
        structure: &ShipStructure,
        opening: &ShipOpening,
        damage: &HitDamage,
        air: &mut SinkAir,
        failures: Option<&mut SinkFailures>,
        shut: bool,
    ) {
        let mut sides: Vec<i32> = opening
            .joins
            .iter()
            .map(|place| {
                if !(place == ShipOpening::SEA || place == ShipOpening::SKY) {
                    structure.cell_named(place)
                } else {
                    SinkStepper::OUTSIDE
                }
            })
            .collect();
        let floor_hole = opening.facing() == 1;
        if floor_hole {
            // The side under the hole first: a cell whose middle stands below it.
            let first_under = under(structure, sides[0], opening.centre.y);
            if !first_under {
                sides = vec![sides[1], sides[0]];
            }
        }

        for along in 0..3 {
            self.middle.push(opening.centre[along]);
            self.half.push(opening.size[along] * 0.5);
        }

        self.flow_area.push(opening.flow_area());
        self.names.push(opening.name.clone());
        self.kinds.push(opening.kind as i32);
        self.first.push(sides[0]);
        self.second.push(sides[1]);
        self.in_floor.push(u8::from(floor_hole));
        let shuts = opening.shuts_at_hit && !damage.jammed.contains(&opening.name);
        let shuts_in = if shut {
            -1.0
        } else if shuts {
            opening.shut_time
        } else {
            0.0
        };
        self.shut_time.push(shuts_in);
        let axis = opening.facing();
        let facing = if axis >= 0 {
            side(structure, &sides, axis as usize, opening)
        } else {
            0.0
        };
        air.add_opening(sides[0], sides[1], shuts_in, axis, facing);
        if let Some(failures) = failures {
            if opening.can_fail() && shuts_in != 0.0 {
                failures.watch(
                    self.names.len() as i32 - 1,
                    opening,
                    Vec2i::new(sides[0], sides[1]),
                    shuts_in,
                );
            }
        }
    }

    /// How open, 0…1, an opening is seconds after the hit: one the ship shuts in shutTime slides shut evenly, one that jammed or that is not shut — 0 — stays as it is, one shut from the start — under 0 — stays shut; and none is less open than a failure has made it, opened (FloodState.Opened). The schedule's doors and the physics' read this one answer.
    /// C# defaults: opened = 0.0.
    pub fn open_share(shut_time: f64, seconds: f64, opened: f64) -> f64 {
        if shut_time < 0.0 {
            return opened;
        }

        if shut_time == 0.0 {
            return 1.0;
        }

        SimMath::max(
            SimMath::clamp(1.0 - (seconds / shut_time), 0.0, 1.0),
            opened,
        )
    }
}

/// Which way along its axis the opening's first side lies from it: 1 past its plane, -1 short of it.
fn side(structure: &ShipStructure, sides: &[i32], axis: usize, opening: &ShipOpening) -> f64 {
    let plane = opening.centre[axis];
    if sides[0] != SinkStepper::OUTSIDE {
        let cell = &structure.cells[sides[0] as usize];
        return if (cell.low[axis] + cell.high[axis]) * 0.5 > plane {
            1.0
        } else {
            -1.0
        };
    }

    let other = &structure.cells[sides[1] as usize];
    if (other.low[axis] + other.high[axis]) * 0.5 > plane {
        -1.0
    } else {
        1.0
    }
}

/// Whether a side is a cell whose middle stands below a height.
fn under(structure: &ShipStructure, side: i32, height: f64) -> bool {
    if side == SinkStepper::OUTSIDE {
        return false;
    }

    let cell = &structure.cells[side as usize];
    (cell.low.y + cell.high.y) * 0.5 < height
}
