//! The bonuses that lie in her low rooms from the start, till the water has them (ADR 0610).

use super::MatchSim;
use crate::bonus_plan::BonusPlan;
use crate::bonus_state::BonusState;
use crate::seed_streams::SeedStreams;
use crate::ship_bonus_spot::{FromStart, ShipBonusSpot};
use crate::sim_event::{EventKind, SimEvent};
use crate::sim_math::SimMath;
use crate::ticks::Ticks;
use std::sync::Arc;

impl MatchSim {
    /// Laid as the match is made, by a stream of its own: the plan's draws stay as they were.
    pub(super) fn lay_below(&mut self) {
        let Some(rules) = self.config.bonus_rules.clone() else {
            return;
        };
        if rules.below_per_seat <= 0.0 || !rules.problems(None).is_empty() {
            return;
        }

        let dry_till = self.config.countdown_ticks + Ticks::from_seconds(rules.below_dry);
        let pose_then = self.schedule.pose_at(dry_till);
        let ship = Arc::clone(&self.config.ship);
        let surfaces = self.surfaces.clone();
        let stays_dry = |spot: &ShipBonusSpot| {
            let room = &ship.rooms[spot.room as usize];
            !surfaces
                .borrow()
                .floor_wet(room.area, room.floor_height, &pose_then)
        };
        let mut open: Vec<i32> = (0..)
            .zip(&ship.bonus_spots)
            .filter(|(_, spot)| spot.from_start != FromStart::No && stays_dry(spot))
            .map(|(index, _)| index)
            .collect();
        let count = SimMath::ceil_to_int(f64::from(self.config.seats) * rules.below_per_seat);
        let total: f64 = rules.below_odds.iter().sum();
        let mut stream = SeedStreams::derive(self.config.match_seed, "bonus below");
        for _ in 0..count {
            if open.is_empty() {
                return;
            }

            let spot = open.remove(stream.randi_range(0, open.len() as i32 - 1) as usize);
            let kind = BonusPlan::kind(&rules.below_odds, stream.randf() * total);
            let mut bonus = BonusState::new(-1, kind, spot);
            bonus.pos = ship.bonus_spots[spot as usize].point;
            bonus.id = self.state.next_bonus_id();
            self.state.bonuses.push(bonus);
        }
    }

    /// Once, as play begins, while any still lies there.
    pub(super) fn tell_below(&self, tick: i32, events: &mut Vec<SimEvent>) {
        let ship = &self.config.ship;
        let mut aboard = self.state.bonuses.iter();
        if tick == self.config.countdown_ticks && aboard.any(|bonus| bonus.from_the_start(ship)) {
            events.push(SimEvent::new(EventKind::BonusesBelow, tick, -1));
        }
    }
}
