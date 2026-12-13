//! Drawn once from streams of its own, so bonuses on or off move no other draw; never snapshotted.

use crate::bonus_rules::BonusRules;
use crate::seed_streams::SeedStreams;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::sink_timeline::EventKind as PhysicsKind;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Falls from `from`, in her space, onto whatever is under it: a deck, or the water.
#[derive(Clone, Debug)]
pub struct Spill {
    pub tick: i32,
    pub kind: i32,
    pub from: Vec3,
}

/// A pure function of its bonus rules, seed and sinking.
#[derive(Clone, Debug, Default)]
pub struct BonusPlan {
    pub ticks: Vec<i32>,
    /// By index among the bonus rules' kinds.
    pub kinds: Vec<i32>,
    /// 0…1.
    pub picks: Vec<f64>,
    /// Where along her and on which side it comes afloat, 0…1, if it does.
    pub seas: Vec<f64>,
    /// In the order of their ticks.
    pub spills: Vec<Spill>,
}

impl BonusPlan {
    /// Empty for no rules, or rules with problems.
    pub fn drawn(
        rules: Option<&Arc<BonusRules>>,
        match_seed: i64,
        clock: f64,
        end_tick: i32,
    ) -> BonusPlan {
        let mut plan = BonusPlan::default();
        let Some(rules) = rules else {
            return plan;
        };
        if !rules.problems(None).is_empty() || clock <= 0.0 {
            return plan;
        }

        let mut stream = SeedStreams::derive(match_seed, "bonus");
        // A stream of its own, so the plan's own draws stay the reference's (ADR 0105).
        let mut seas = SeedStreams::derive(match_seed, "bonus sea");
        let mut total = 0.0;
        for odd in &rules.odds {
            total += odd;
        }

        let mut seconds = rules.first;
        let mut tick = Ticks::from_seconds(seconds / clock);
        while tick <= end_tick {
            plan.ticks.push(tick);
            let roll = stream.randf() * total;
            plan.kinds.push(Self::kind(&rules.odds, roll));
            plan.picks.push(stream.randf());
            plan.seas.push(seas.randf());
            seconds += rules.interval + stream.randf_range(-rules.jitter, rules.jitter);
            tick = Ticks::from_seconds(seconds / clock);
        }

        plan
    }

    /// A landing funnel, a parting hull, an opening pouring or giving way: 1 to spill_most each.
    pub fn spilled(
        mut self,
        rules: Option<&Arc<BonusRules>>,
        match_seed: i64,
        schedule: &SinkSchedule,
    ) -> BonusPlan {
        let (Some(rules), Some(timeline)) = (rules, schedule.timeline()) else {
            return self;
        };
        if !rules.problems(None).is_empty() {
            return self;
        }

        let structure = schedule.structure_of(0);
        let damage = schedule.damage();
        let opening = |name: &str| {
            let made = damage.as_ref().map(|damage| &damage.openings);
            structure
                .openings
                .iter()
                .chain(made.into_iter().flatten())
                .find(|opening| opening.name == name)
                .map(|opening| opening.centre)
        };
        let mut stream = SeedStreams::derive(match_seed, "bonus spill");
        let mut total = 0.0;
        for odd in &rules.odds {
            total += odd;
        }

        for event in &timeline.events {
            let (chance, at, along, seconds) = match event.kind {
                PhysicsKind::FunnelFalling => {
                    let Some(funnel) = structure
                        .fittings
                        .iter()
                        .rev()
                        .find(|f| f.name == event.name)
                    else {
                        continue;
                    };
                    let reach = event.along * funnel.height;
                    (
                        rules.spill_funnel,
                        funnel.base,
                        reach,
                        event.seconds + event.lasts,
                    )
                }
                PhysicsKind::Parted => {
                    let Some(cut) = Self::cut_of(schedule, event.piece, rules.parted_from) else {
                        continue;
                    };
                    (rules.spill_parted, cut, Vec2::ZERO, event.seconds)
                }
                PhysicsKind::Spilling | PhysicsKind::GaveWay => {
                    let Some(centre) = opening(&event.name) else {
                        continue;
                    };
                    let chance = if event.kind == PhysicsKind::Spilling {
                        rules.spill_pour
                    } else {
                        rules.spill_gave_way
                    };
                    (chance, centre, Vec2::ZERO, event.seconds)
                }
                _ => continue,
            };
            let tick = schedule.physics_tick(seconds);
            if tick < 0 || chance <= 0.0 || stream.randf() >= chance {
                continue;
            }

            let count = stream.randi_range(1, rules.spill_most);
            for _ in 0..count {
                let kind = Self::kind(&rules.odds, stream.randf() * total);
                let share = stream.randf_range(rules.spill_along_near, rules.spill_along_far);
                let spread = Vec2::new(
                    stream.randf_range(-rules.spill_spread, rules.spill_spread),
                    stream.randf_range(-rules.spill_spread, rules.spill_spread),
                );
                let over = Vec2::new(at.x, at.z) + (along * share) + spread;
                self.spills.push(Spill {
                    tick,
                    kind,
                    from: Vec3::new(over.x, at.y + rules.spill_lift, over.y),
                });
            }
        }

        self.spills.sort_by_key(|spill| spill.tick);
        self
    }

    /// On the line between its two children, amidships, `height` over her keel.
    fn cut_of(schedule: &SinkSchedule, piece: i32, height: f64) -> Option<Vec3> {
        let count = schedule.piece_count();
        let aft = (0..count).find(|&other| schedule.parent_of(other) == piece)?;
        let x = schedule.span_of(aft).y;
        x.is_finite().then(|| Vec3::new(x, height, 0.0))
    }

    pub fn spills_due(&self, tick: i32) -> Vec<usize> {
        let at = self.spills.partition_point(|spill| spill.tick < tick);
        (at..self.spills.len())
            .take_while(|&index| self.spills[index].tick == tick)
            .collect()
    }

    pub fn due(&self, tick: i32) -> Vec<i32> {
        let mut found = Vec::new();
        let mut at = 0;
        let mut end = self.ticks.len();
        while at < end {
            let middle = (at + end) / 2;
            if self.ticks[middle] < tick {
                at = middle + 1;
            } else {
                end = middle;
            }
        }

        while at < self.ticks.len() && self.ticks[at] == tick {
            found.push(at as i32);
            at += 1;
        }

        found
    }

    /// `open`: spots by index in her layout, never empty.
    pub fn spot_of(&self, planned: i32, open: &[i32]) -> i32 {
        let count = open.len() as i32;
        open[SimMath::min_i32(
            SimMath::floor_to_int(self.picks[planned as usize] * count as f64),
            count - 1,
        ) as usize]
    }

    /// The first whose running sum passes `roll`; the last with any for a roll of the whole sum.
    pub fn kind(odds: &[f64], roll: f64) -> i32 {
        let mut landed = -1;
        let mut reached = 0.0;
        for (index, odd) in odds.iter().enumerate() {
            if *odd <= 0.0 {
                continue;
            }

            landed = index as i32;
            reached += odd;
            if roll < reached {
                break;
            }
        }

        landed
    }
}
