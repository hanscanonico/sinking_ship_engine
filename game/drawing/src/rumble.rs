//! What a pad's two motors give of the match: the strong one's slow shake, the weak one's buzz.

use crate::burst_look::Felt;
use crate::charge_look;
use crate::cue_planner::LANDING_LOUD_TICKS;
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerAction;
use sim::sim_event::{EventKind, SimEvent};
use sim::snapshot_field::{field, Snapshot};

/// Seconds a pulse lasts: long enough for a driver told every 50 ms.
const TAP: f32 = 0.12;
const BLOW: f32 = 0.28;
const QUAKE: f32 = 0.9;

/// The share of a pulse it holds before it fades.
const HELD: f32 = 0.35;

/// The weak motor as a held shove fills, from its start to full.
const CHARGING: (f32, f32) = (0.06, 0.22);
/// And by a wall about to give way.
const STRAINS: f32 = 0.45;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Motor {
    level: f32,
    age: f32,
    lasts: f32,
}

impl Motor {
    fn now(&self) -> f32 {
        if self.age >= self.lasts {
            return 0.0;
        }
        let gone = self.age / self.lasts;
        self.level * ((1.0 - gone) / (1.0 - HELD)).min(1.0)
    }

    /// A weaker pulse never cuts a stronger one short.
    fn pulse(&mut self, level: f32, lasts: f32) {
        if level >= self.now() {
            *self = Motor {
                level,
                age: 0.0,
                lasts,
            };
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rumble {
    strong: Motor,
    weak: Motor,
    charging: f32,
    trembles: f32,
}

impl Rumble {
    /// Once a tick, for the seat the player plays.
    pub fn follow(
        &mut self,
        snapshot: &Snapshot,
        events: &[SimEvent],
        seat: usize,
        rules: &BrawlRules,
    ) {
        self.charging = 0.0;
        let seats = field(snapshot, "seats").as_records();
        let Some(own) = seats.get(seat) else {
            return;
        };
        if charge_look::action(own) == PlayerAction::Charge {
            let (least, full) = CHARGING;
            self.charging = least + (full - least) * charge_look::filled(own, rules);
        }
        let is_own = |id: i32| usize::try_from(id) == Ok(seat);
        for event in events {
            match event.kind {
                EventKind::ShoveLanded if is_own(event.target) => {
                    let by = usize::try_from(event.seat)
                        .ok()
                        .and_then(|by| seats.get(by));
                    let hard = by.map_or(0.0, |by| charge_look::filled(by, rules));
                    self.blow(0.65 + 0.35 * hard, 0.5, BLOW * (1.0 + 0.5 * hard));
                }
                EventKind::ShoveLanded if is_own(event.seat) => {
                    let hard = charge_look::filled(own, rules);
                    self.blow(0.15 + 0.45 * hard, 0.5 + 0.4 * hard, TAP * (1.0 + hard));
                }
                EventKind::Bowled | EventKind::Tackled | EventKind::KnockedDown
                    if is_own(event.seat) =>
                {
                    self.blow(1.0, 0.6, BLOW * 1.5);
                }
                EventKind::Landed if is_own(event.seat) => {
                    let hard = f64::from(event.stagger_ticks) / f64::from(LANDING_LOUD_TICKS);
                    let hard = hard.min(1.0) as f32;
                    self.blow(0.15 + 0.65 * hard, 0.2, TAP + (BLOW - TAP) * hard);
                }
                EventKind::Slammed if is_own(event.seat) => {
                    let hard = f64::from(event.stagger_ticks) / f64::from(LANDING_LOUD_TICKS);
                    let hard = hard.min(1.0) as f32;
                    self.blow(0.5 + 0.4 * hard, 0.35, TAP + (BLOW - TAP) * hard);
                }
                kind => self.ship(kind),
            }
        }
    }

    fn ship(&mut self, kind: EventKind) {
        match kind {
            EventKind::Holed | EventKind::ShipLurched | EventKind::HullParted => {
                self.blow(1.0, 0.4, QUAKE);
            }
            EventKind::PlatformCollapsed | EventKind::HullHinging => {
                self.blow(0.5, 0.25, QUAKE * 0.6);
            }
            EventKind::ShipLurching | EventKind::HullStressed | EventKind::FunnelStraining => {
                self.blow(0.25, 0.0, QUAKE * 0.6);
            }
            _ => {}
        }
    }

    /// Her rooms' pressure as the played seat feels it, each frame (ADR 0322).
    pub fn press(&mut self, felt: &Felt) {
        self.trembles = STRAINS * felt.trembles;
        if felt.blow > 0.0 {
            self.blow(felt.blow, 0.7 * felt.blow, QUAKE);
        }
    }

    fn blow(&mut self, strong: f32, weak: f32, lasts: f32) {
        self.strong.pulse(strong, lasts);
        self.weak.pulse(weak, lasts);
    }

    pub fn advance(&mut self, seconds: f32) {
        self.strong.age += seconds;
        self.weak.age += seconds;
    }

    /// The strong motor and the weak one, each 0 to 1.
    pub fn motors(&self) -> (f32, f32) {
        let weak = self.weak.now().max(self.charging).max(self.trembles);
        (self.strong.now(), weak)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::snapshot_field::SnapValue;
    use std::sync::Arc;

    fn rules() -> BrawlRules {
        BrawlRules {
            charge_threshold: 0.25,
            charge_full: 1.0,
            ..BrawlRules::default()
        }
    }

    fn match_of(charges: &[i32], action: PlayerAction) -> Snapshot {
        let seats = charges
            .iter()
            .map(|charge| {
                let mut entry = Snapshot::new();
                entry.insert("charge".into(), SnapValue::Int(*charge));
                entry.insert("action".into(), SnapValue::Int(action as i32));
                Arc::new(entry)
            })
            .collect();
        let mut snapshot = Snapshot::new();
        snapshot.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
        snapshot
    }

    fn shove(by: i32, hit: i32) -> SimEvent {
        let mut event = SimEvent::new(EventKind::ShoveLanded, 10, by);
        event.target = hit;
        event
    }

    fn after(charges: &[i32], events: &[SimEvent]) -> Rumble {
        let mut rumble = Rumble::default();
        let snapshot = match_of(charges, PlayerAction::Active);
        rumble.follow(&snapshot, events, 0, &rules());
        rumble
    }

    #[test]
    fn a_wall_straining_buzzes_and_its_burst_pounds_by_how_near_it_is() {
        let felt = |blow, trembles| {
            let mut rumble = Rumble::default();
            rumble.press(&Felt {
                blow,
                trembles,
                ..Felt::default()
            });
            rumble.motors()
        };
        assert!(felt(0.0, 1.0).1 > felt(0.0, 0.3).1 && felt(0.0, 1.0).0 == 0.0);
        assert!(felt(1.0, 0.0).0 > 0.9 && felt(0.1, 0.0).0 < 0.2);
        assert_eq!(felt(0.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn a_harder_shove_is_felt_harder_by_both_and_another_seats_not_at_all() {
        let took = |charge| after(&[0, charge], &[shove(1, 0)]).motors().0;
        assert!(took(0) > 0.5 && took(10_000) > took(0));
        let gave = |charge| after(&[charge, 0], &[shove(0, 1)]).motors();
        assert!(gave(10_000).0 > gave(0).0);
        assert!(took(0) > gave(0).0, "worse to take than to give");
        assert_eq!(after(&[0, 0, 0], &[shove(1, 2)]).motors(), (0.0, 0.0));
    }

    #[test]
    fn a_slam_into_her_is_felt_by_the_seat_slammed_alone_and_harder_the_fresher_its_stagger() {
        let slam = |seat, left| {
            let mut event = SimEvent::new(EventKind::Slammed, 10, seat);
            event.stagger_ticks = left;
            after(&[0, 0], &[event]).motors().0
        };
        assert!(slam(0, 12) > slam(0, 1) && slam(0, 1) > 0.4);
        assert_eq!(slam(1, 12), 0.0);
    }

    #[test]
    fn a_pulse_fades_and_a_weaker_one_does_not_cut_it_short() {
        let mut rumble = Rumble::default();
        rumble.ship(EventKind::Holed);
        let struck = rumble.motors().0;
        rumble.ship(EventKind::HullStressed);
        assert_eq!(rumble.motors().0, struck);
        let mut last = struck;
        for _ in 0..60 {
            rumble.advance(1.0 / 60.0);
            assert!(rumble.motors().0 <= last);
            last = rumble.motors().0;
        }
        assert_eq!(rumble.motors(), (0.0, 0.0), "still within a second");
    }

    #[test]
    fn a_shove_held_buzzes_more_as_it_fills() {
        let held = |charge| {
            let mut rumble = Rumble::default();
            let snapshot = match_of(&[charge], PlayerAction::Charge);
            rumble.follow(&snapshot, &[], 0, &rules());
            rumble.motors().1
        };
        assert!(held(0) > 0.0 && held(10_000) > held(0));
    }
}
