//! A decaying turn on top of the camera's for hits and the sinking, kept small for comfort.

use glam::Vec3;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, Snapshot};

/// Degrees.
pub(crate) const LAND_DEG: f32 = 1.2;

/// Degrees.
pub(crate) const TAKE_DEG: f32 = 2.5;

/// Seconds.
pub(crate) const KICK_RISE: f32 = 0.03;
pub(crate) const KICK_SECONDS: f32 = 0.2;

/// Degrees.
pub(crate) const SHAKE_DEG: f32 = 0.8;
pub(crate) const SHAKE_SECONDS: f32 = 0.35;

/// Hertz: pitch, yaw, roll.
pub(crate) const SHAKE_HZ: Vec3 = Vec3::new(13.0, 9.0, 11.0);
pub(crate) const SHAKE_YAW_SHARE: f32 = 0.4;

pub(crate) const WARNING_SHAKE: f32 = 0.4;
pub(crate) const COLLAPSE_SHAKE: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewKick {
    comfort: f32,

    /// Pitch, yaw and roll in radians at its peak.
    kick: Vec3,
    kick_age: f32,
    shake: f32,
    shake_age: f32,
    seat: i32,
}

impl Default for ViewKick {
    fn default() -> Self {
        ViewKick::new(1.0)
    }
}

impl ViewKick {
    pub fn new(comfort: f32) -> ViewKick {
        ViewKick {
            comfort,
            kick: Vec3::ZERO,
            kick_age: f32::INFINITY,
            shake: 0.0,
            shake_age: f32::INFINITY,
            seat: -1,
        }
    }

    pub fn strength(&self) -> f32 {
        self.comfort
    }

    /// Scales a kick or shake already running too.
    pub fn set_strength(&mut self, value: f32) {
        self.comfort = value.clamp(0.0, 1.0);
    }

    /// Switching seats never kicks.
    pub fn follow(&mut self, snapshot: &Snapshot, events: &[SimEvent], seat: i32, yaw: f64) {
        for sim in events {
            self.shake_for(sim.kind);
        }

        if seat != self.seat {
            self.seat = seat;
            self.kick_age = f32::INFINITY;
            return;
        }

        if seat < 0 || !snapshot.contains_key("seats") {
            return;
        }

        let seats = field(snapshot, "seats").as_records();
        let count = seats.len() as i32;
        for sim in events {
            if sim.kind == EventKind::ShoveLanded {
                if sim.target == seat && sim.seat >= 0 && sim.seat < count {
                    let facing = field(&seats[sim.seat as usize], "shove_facing").as_f64();
                    self.take(SimMath::angle_difference(yaw, facing));
                } else if sim.seat == seat {
                    self.land();
                }
            } else if (sim.kind == EventKind::Bowled || sim.kind == EventKind::Tackled)
                && sim.seat == seat
                && sim.target >= 0
                && sim.target < count
            {
                // Sent away from what ran into it (a crate, or a seat's Slide tackle).
                let pin = field(&seats[seat as usize], "pos").as_vec3();
                let by = field(&seats[sim.target as usize], "pos").as_vec3();
                self.take(SimMath::angle_difference(
                    yaw,
                    SimMath::atan2(pin.z - by.z, pin.x - by.x),
                ));
            }
        }
    }

    /// The sinking is felt before it is seen.
    pub(crate) fn shake_for(&mut self, kind: EventKind) {
        match kind {
            EventKind::ShipLurching
            | EventKind::OpeningGaveWay
            | EventKind::HullStressed
            | EventKind::FunnelStraining
            | EventKind::HullHinging => self.shake(WARNING_SHAKE),
            EventKind::ShipLurched | EventKind::Holed => self.shake(1.0),
            EventKind::HullParted | EventKind::PlatformCollapsed | EventKind::KnockedDown => {
                self.shake(COLLAPSE_SHAKE);
            }
            _ => {}
        }
    }

    pub(crate) fn land(&mut self) {
        self.start(Vec3::new(-LAND_DEG.to_radians(), 0.0, 0.0));
    }

    /// `sent`: radians from the look toward starboard; the view tips that way.
    pub fn take(&mut self, sent: f64) {
        let tip = TAKE_DEG.to_radians();
        self.start(Vec3::new(
            -(sent.cos() as f32) * tip,
            0.0,
            -(sent.sin() as f32) * tip,
        ));
    }

    /// 0…1: a stronger shake never lasts longer.
    pub(crate) fn shake(&mut self, strength: f32) {
        self.shake = strength.clamp(0.0, 1.0);
        self.shake_age = 0.0;
    }

    pub fn advance(&mut self, seconds: f32) {
        self.kick_age += seconds;
        self.shake_age += seconds;
    }

    /// Pitch, yaw and roll in radians (`eye::Eye::kicked` applies it).
    pub fn offset(&self) -> Vec3 {
        let mut total = self.kick * envelope(self.kick_age);
        if self.shake_age < SHAKE_SECONDS {
            let fade = 1.0 - (self.shake_age / SHAKE_SECONDS);
            let turn = std::f32::consts::TAU * self.shake_age;
            let wobble = Vec3::new(
                (turn * SHAKE_HZ.x).sin(),
                ((turn * SHAKE_HZ.y) + 1.3).sin() * SHAKE_YAW_SHARE,
                ((turn * SHAKE_HZ.z) + 2.1).sin(),
            );
            total += wobble * (SHAKE_DEG.to_radians() * self.shake * fade * fade);
        }

        total * self.comfort
    }

    fn start(&mut self, kick: Vec3) {
        self.kick = kick;
        self.kick_age = 0.0;
    }
}

/// 0 → 1 over KICK_RISE, then easing back to exactly 0 at KICK_SECONDS.
pub fn envelope(age: f32) -> f32 {
    if age < KICK_RISE {
        return age / KICK_RISE;
    }

    if age >= KICK_SECONDS {
        return 0.0;
    }

    let left = 1.0 - ((age - KICK_RISE) / (KICK_SECONDS - KICK_RISE));
    left * left
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::snapshot_field::SnapValue;
    use sim::vec3::Vec3 as SimVec3;
    use std::sync::Arc;

    fn snapshot(seats: &[(SimVec3, f64)]) -> Snapshot {
        let entries = seats
            .iter()
            .map(|(pos, facing)| {
                let mut entry = Snapshot::new();
                entry.insert("pos".into(), SnapValue::Vec3(*pos));
                entry.insert("shove_facing".into(), SnapValue::Double(*facing));
                Arc::new(entry)
            })
            .collect();
        let mut snapshot = Snapshot::new();
        snapshot.insert("seats".into(), SnapValue::Records(Arc::new(entries)));
        snapshot
    }

    fn shove(shover: i32, target: i32) -> SimEvent {
        let mut event = SimEvent::new(EventKind::ShoveLanded, 10, shover);
        event.target = target;
        event
    }

    fn watching(seat: i32, snapshot: &Snapshot) -> ViewKick {
        let mut kick = ViewKick::default();
        kick.follow(snapshot, &[], seat, 0.0);
        kick
    }

    const STILL: [(SimVec3, f64); 2] = [(SimVec3::ZERO, 0.0), (SimVec3::ZERO, 0.0)];

    #[test]
    fn a_landed_shove_kicks_the_view_and_it_settles() {
        let snapshot = snapshot(&STILL);
        let mut kick = watching(0, &snapshot);
        kick.follow(&snapshot, &[shove(0, 1)], 0, 0.0);
        kick.advance(KICK_RISE);
        assert!(
            (kick.offset().x + LAND_DEG.to_radians()).abs() < 1e-6,
            "a nod forward"
        );
        kick.advance(KICK_SECONDS);
        assert_eq!(kick.offset(), Vec3::ZERO, "settled to nothing");
    }

    #[test]
    fn taking_a_shove_tips_the_view_the_way_it_is_sent() {
        let snapshot0 = snapshot(&STILL);
        let mut kick = watching(0, &snapshot0);
        kick.follow(&snapshot0, &[shove(1, 0)], 0, 0.0);
        kick.advance(KICK_RISE);
        assert!((kick.offset().x + TAKE_DEG.to_radians()).abs() < 1e-6);
        assert!(kick.offset().z.abs() < 1e-6);

        // A quarter turn round from the look: rolled that way.
        let turned = snapshot(&[
            (SimVec3::ZERO, 0.0),
            (SimVec3::ZERO, std::f64::consts::FRAC_PI_2),
        ]);
        kick.follow(&turned, &[shove(1, 0)], 0, 0.0);
        kick.advance(KICK_RISE);
        assert!(kick.offset().x.abs() < 1e-6);
        assert!((kick.offset().z + TAKE_DEG.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn being_bowled_over_tips_the_view_the_way_it_is_sent() {
        // What ran into it stands aft of it: sent forward.
        let snapshot = snapshot(&[(SimVec3::new(1.0, 0.0, 0.0), 0.0), (SimVec3::ZERO, 0.0)]);
        let mut kick = watching(0, &snapshot);
        let mut bowled = SimEvent::new(EventKind::Bowled, 10, 0);
        bowled.target = 1;
        kick.follow(&snapshot, &[bowled], 0, 0.0);
        kick.advance(KICK_RISE);
        assert!((kick.offset().x + TAKE_DEG.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn view_kick_zero_turns_it_off() {
        let snapshot = snapshot(&STILL);
        let mut kick = watching(0, &snapshot);
        kick.set_strength(0.0);
        kick.follow(
            &snapshot,
            &[shove(0, 1), SimEvent::new(EventKind::Holed, 10, -1)],
            0,
            0.0,
        );
        for _ in 0..20 {
            kick.advance(1.0 / 60.0);
            assert_eq!(kick.offset(), Vec3::ZERO);
        }
    }

    #[test]
    fn a_lurch_shake_is_small_and_over_within_half_a_second() {
        let mut kick = ViewKick::default();
        kick.shake_for(EventKind::ShipLurched);
        let mut most: f32 = 0.0;
        let mut age = 0.0;
        while age < 0.5 {
            kick.advance(1.0 / 120.0);
            age += 1.0 / 120.0;
            let offset = kick.offset();
            most = most.max(offset.abs().max_element());
        }

        assert!(most > 0.0, "it shook");
        assert!(most <= SHAKE_DEG.to_radians(), "never past its strongest");
        assert_eq!(kick.offset(), Vec3::ZERO, "and is over");
    }

    #[test]
    fn switching_seats_never_kicks() {
        let snapshot = snapshot(&STILL);
        let mut kick = watching(0, &snapshot);
        kick.follow(&snapshot, &[shove(0, 1)], 1, 0.0);
        kick.advance(KICK_RISE);
        assert_eq!(kick.offset(), Vec3::ZERO);
    }
}
