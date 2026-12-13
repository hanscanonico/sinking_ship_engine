use crate::sim_math::SimMath;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_stepper::SinkStepper;
use crate::vec2i::Vec2i;

/// Compiled once from her structure and the hit: her openings' order, then the gash's.
#[derive(Clone, Debug, Default)]
pub struct SinkOpenings {
    pub names: Vec<String>,
    pub kinds: Vec<i32>,
    pub first: Vec<i32>,
    pub second: Vec<i32>,
    pub in_floor: Vec<u8>,
    pub middle: Vec<f64>,
    pub half: Vec<f64>,
    pub flow_area: Vec<f64>,
    /// 0 stays open; under 0 shut until it fails.
    pub shut_time: Vec<f64>,
}

impl SinkOpenings {
    /// `failures` is None without that stage.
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

    /// 0…1, never under `opened`; the schedule's doors and the physics both read this one answer.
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

/// 1 when the first side lies past the opening's plane, -1 short of it.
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

fn under(structure: &ShipStructure, side: i32, height: f64) -> bool {
    if side == SinkStepper::OUTSIDE {
        return false;
    }

    let cell = &structure.cells[side as usize];
    (cell.low.y + cell.high.y) * 0.5 < height
}
