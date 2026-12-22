//! Her rooms bursting, as cues (ADR 0311): dust from a straining deck, plate torn, spray thrown up.

use crate::fx_cue::{FxCue, What};
use crate::fx_pieces;
use crate::gash_planner;
use crate::sinking_fx::whole;
use sim::room_burst::RoomBurst;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use std::sync::Arc;

pub const STRAIN_TICKS: i32 = 9;
pub const POUR_TICKS: i32 = gash_planner::BREACH_TICKS;

/// Metres.
const LEAST_SPOUT: f64 = 0.35;
/// Metres of white water and spray thrown as a deck bursts, at no head and at `FULL_HEAD`.
const LEAST_RISE: f64 = 1.8;
const MOST_RISE: f64 = 4.5;
const FULL_HEAD: f64 = 4.0;
const SPLINTERS: f64 = 24.0;
/// Metres.
const DUST: f64 = 2.2;
const DEBRIS: f64 = 3.0;
const PROUD: f64 = 0.02;
/// Metres of water or air under a torn deck that still throw a spout.
const SPOUTS: f64 = 0.15;

pub struct BurstPlanner {
    schedule: Arc<SinkSchedule>,
    /// Per burst, as `schedule.bursts()`.
    sites: Vec<Site>,
    atmosphere: f64,
}

struct Site {
    /// Unit, out of the side that bursts, in her axes.
    toward: Vec3,
    /// Where it comes out across her: its room's lining, else the plating inside her shell.
    face: f64,
    torn: bool,
}

impl BurstPlanner {
    pub fn new(schedule: Arc<SinkSchedule>, layout: &ShipLayout, atmosphere: f64) -> BurstPlanner {
        let walls = gash_planner::thin_walls(layout);
        let sites = schedule
            .bursts()
            .iter()
            .map(|burst| {
                let structure = &*schedule.structure_of(burst.piece);
                let opening = &burst.opening;
                let toward = burst.toward(structure);
                Site {
                    toward,
                    face: gash_planner::face(structure, opening, &walls, toward.z),
                    torn: false,
                }
            })
            .collect();
        BurstPlanner {
            schedule,
            sites,
            atmosphere,
        }
    }

    pub fn plan(&mut self, from_tick: i32, tick: i32, cues: &mut Vec<FxCue>) {
        let schedule = Arc::clone(&self.schedule);
        let gone = schedule.gone_tick();
        for (index, burst) in schedule.bursts().iter().enumerate().take(self.sites.len()) {
            if tick < burst.warned_at || (gone >= 0 && tick >= gone) {
                continue;
            }

            let pose = schedule.pose_at(tick);
            let on = if whole(&pose) {
                -1
            } else {
                fx_pieces::along(&pose.standing, &schedule, burst.opening.centre.x)
            };
            let view = if on == -1 { pose } else { pose.of_piece(on) };
            let structure = schedule.structure_of(on.max(0));
            if view.levels.len() != structure.cells.len() {
                continue;
            }

            let before = cues.len();
            if burst.strains(tick) {
                if beats(burst.warned_at, STRAIN_TICKS, from_tick, tick) {
                    self.strain(index, burst, tick, cues);
                }
            } else {
                if !std::mem::replace(&mut self.sites[index].torn, true) {
                    self.tear(index, burst, &view, cues);
                }

                if burst.at > from_tick {
                    self.burst(index, burst, tick, cues);
                }

                if beats(burst.at, POUR_TICKS, from_tick, tick) {
                    self.pour(index, burst, &view, &structure, tick, cues);
                }
            }

            for cue in &mut cues[before..] {
                cue.on = on;
            }
        }
    }

    /// Dust through a deck's seams, here, then there; a side's spurt as `BurstLook::needles`.
    fn strain(&self, index: usize, burst: &RoomBurst, tick: i32, cues: &mut Vec<FxCue>) {
        let site = &self.sites[index];
        if site.toward.y <= 0.0 {
            return;
        }
        let half = burst.opening.size * 0.5;
        let near = SimMath::clamp(
            f64::from(tick - burst.warned_at) / f64::from((burst.at - burst.warned_at).max(1)),
            0.0,
            1.0,
        );
        let turn = f64::from((tick - burst.warned_at) / STRAIN_TICKS);
        let share = |by: f64| (turn * by).fract() * 2.0 - 1.0;
        let seam = Vec3::new(
            half.x * share(0.618),
            half.y * share(0.382),
            half.z * share(0.382),
        );
        let at = site.out(burst.opening.centre + seam);
        // Never steam: puffs of it so near lie over one another as one white lump.
        let mut dust = FxCue::new(What::Dust { seat: -1 }, tick, at);
        dust.toward = site.toward;
        dust.strength = SimMath::lerp(0.25, 0.8, near);
        dust.radius = 0.1;
        dust.inside = !self.under_sky(burst);
        cues.push(dust);
    }

    fn tear(&self, index: usize, burst: &RoomBurst, pose: &ShipPose, cues: &mut Vec<FxCue>) {
        let site = &self.sites[index];
        let opening = &burst.opening;
        let half = opening.size * 0.5;
        let along = Vec3::new(half.x, 0.0, 0.0);
        let blown = What::Rent { blown: true };
        let mut rent = FxCue::new(blown, burst.at, site.out(opening.centre - along));
        rent.end = site.out(opening.centre + along);
        rent.radius = half.y.max(half.z);
        rent.toward = site.toward;
        rent.inside = site.toward.y <= 0.0 || !self.under_sky(burst);
        cues.push(rent);
        let from_sea = opening.joins.iter().any(|join| join == "sea");
        if from_sea && pose.height_of(0.0, opening.centre) < opening.centre.y + half.y {
            let hull = opening.centre - site.toward * PROUD;
            let mut rent = FxCue::new(blown, burst.at, hull - along);
            rent.end = hull + along;
            rent.radius = half.y;
            rent.toward = site.toward * -1.0;
            cues.push(rent);
        }
    }

    fn burst(&self, index: usize, burst: &RoomBurst, tick: i32, cues: &mut Vec<FxCue>) {
        let site = &self.sites[index];
        let opening = &burst.opening;
        let hard = SimMath::clamp(burst.head / FULL_HEAD, 0.0, 1.0);
        let along = Vec3::new(opening.size.x * 0.5, 0.0, 0.0);
        let at = site.out(opening.centre);
        let up = site.toward.y > 0.0;
        let inside = !up || !self.under_sky(burst);
        if up {
            let rise = SimMath::lerp(LEAST_RISE, MOST_RISE, SimMath::sqrt(hard));
            let mut spray = FxCue::new(What::Spray { rise }, tick, at - along);
            spray.end = at + along;
            spray.inside = inside;
            cues.push(spray);
        }
        let cloud = if inside {
            What::Dust { seat: -1 }
        } else {
            What::Cloud
        };
        // Indoors its wood is `BurstLook::shards`: these grains are unlit, and glow in a dark room.
        let grains = [
            (cloud, DUST, 1.0),
            (What::Debris, DEBRIS, 1.0),
            (What::Splinters, 0.0, SPLINTERS),
        ];
        let kinds = if inside { 1 } else { grains.len() };
        for (what, radius, strength) in grains.into_iter().take(kinds) {
            let mut thrown = FxCue::new(what, tick, at + site.toward * 0.3);
            thrown.radius = radius;
            thrown.strength = strength;
            thrown.toward = site.toward;
            thrown.inside = inside;
            cues.push(thrown);
        }

        if up && !inside {
            let mut planks = FxCue::new(What::Planks, tick, at);
            planks.radius = DEBRIS;
            cues.push(planks);
        }
    }

    /// Up through a torn deck, air and water while they push; a side's is a `pour_body`.
    fn pour(
        &self,
        index: usize,
        burst: &RoomBurst,
        pose: &ShipPose,
        structure: &ShipStructure,
        tick: i32,
        cues: &mut Vec<FxCue>,
    ) {
        if self.sites[index].toward.y <= 0.0 {
            return;
        }
        let opening = &burst.opening;
        let cell = structure.cell_named(burst.cell());
        if cell < 0 {
            return;
        }

        let cell = cell as usize;
        let beyond = structure.cell_named(&opening.joins[1]);
        let outer = if beyond < 0 {
            0.0
        } else {
            gash_planner::pushing(pose, beyond as usize, self.atmosphere)
        };
        let deck = pose.world_height(opening.centre);
        let push = gash_planner::pushing(pose, cell, self.atmosphere) - outer.max(deck);
        if push < SPOUTS {
            return;
        }

        let rise = SimMath::clamp(push * 1.5, LEAST_SPOUT, MOST_RISE);
        let mut spout = FxCue::new(What::Spurt { rise }, tick, opening.centre);
        spout.toward = Vec3::UP;
        spout.strength = SimMath::clamp(push, 0.3, 1.0);
        spout.radius = opening.size.z * 0.5;
        spout.inside = !self.under_sky(burst);
        cues.push(spout);
    }

    fn under_sky(&self, burst: &RoomBurst) -> bool {
        burst.opening.joins.iter().any(|join| join == "sky")
    }
}

impl Site {
    /// Just clear of the face a room sees.
    fn out(&self, at: Vec3) -> Vec3 {
        let mut at = at + self.toward * PROUD;
        if self.toward.z != 0.0 {
            at.z = self.face + self.toward.z * PROUD;
        }

        at
    }
}

/// A beat of `every` ticks since `since` falls in the ticks after `from`, up to `tick`.
fn beats(since: i32, every: i32, from: i32, tick: i32) -> bool {
    since + (tick - since) / every * every > from
}
