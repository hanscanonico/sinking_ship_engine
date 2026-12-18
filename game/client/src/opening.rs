//! A match's opening (ADR 0194): through the countdown the eye comes down to the seat's own.

use std::f32::consts::{PI, TAU};

use glam::Vec3;
use shoal_render::Camera;

/// Seconds before "Go!" the eye is the seat's own: time for the light of a room to settle.
pub const SETTLED: f64 = 1.0;

/// Metres from the seat's own eye inside which its figure is left out, its arms shown.
pub const OWN_FIGURE: f32 = 1.2;

/// Radians above the seat's level the eye starts.
const RISE: f32 = 0.6;

/// How far in the eye is, 0 where it starts to 1 the seat's own; None once it has arrived.
pub fn share(seconds: f64, countdown: f64) -> Option<f32> {
    let length = countdown - SETTLED;
    (length > 0.5 && seconds < length).then(|| eased((seconds / length).max(0.0) as f32))
}

fn eased(t: f32) -> f32 {
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// Behind the seat and above it by `back` metres, looking down at where its eye is.
pub fn start(seat: &Camera, back: f32) -> Camera {
    let (sin, cos) = seat.yaw.sin_cos();
    let behind = Vec3::new(sin, 0.0, cos);
    let position = seat.position + (behind * RISE.cos() + Vec3::Y * RISE.sin()) * back;
    Camera {
        position,
        yaw: seat.yaw,
        pitch: -RISE,
        roll: 0.0,
        ..*seat
    }
}

pub fn between(from: &Camera, to: &Camera, share: f32) -> Camera {
    let turned = (to.yaw - from.yaw + PI).rem_euclid(TAU) - PI;
    Camera {
        position: from.position.lerp(to.position, share),
        yaw: from.yaw + turned * share,
        pitch: from.pitch + (to.pitch - from.pitch) * share,
        roll: to.roll * share,
        ..*to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eye_comes_in_through_the_countdown_and_is_the_seats_before_go() {
        assert_eq!(share(0.0, 3.0), Some(0.0));
        let half = share(1.0, 3.0).unwrap();
        assert!((half - 0.5).abs() < 1e-5, "{half}");
        let late = share(1.9, 3.0).unwrap();
        assert!(late > 0.99, "{late}");
        assert_eq!(share(3.0 - SETTLED, 3.0), None);
        assert_eq!(share(0.0, 0.0), None, "no countdown, no opening");
        assert_eq!(share(0.0, 1.0), None, "too short a one to come in by");
    }

    #[test]
    fn it_starts_behind_and_above_looking_the_seats_way_and_ends_as_the_seat() {
        let seat = Camera {
            position: Vec3::new(10.0, 5.0, -3.0),
            yaw: 0.7,
            pitch: 0.1,
            ..Camera::default()
        };
        let from = start(&seat, 30.0);
        assert!((from.position.distance(seat.position) - 30.0).abs() < 1e-3);
        assert!(from.position.y > seat.position.y + 15.0);
        let to_seat = (seat.position - from.position).normalize();
        assert!(to_seat.dot(from.forward()) > 0.999, "it looks at the seat");
        let flat = Vec3::new(seat.forward().x, 0.0, seat.forward().z).normalize();
        assert!((from.position - seat.position).dot(flat) < -20.0, "behind");
        let end = between(&from, &seat, 1.0);
        assert!(end.position.distance(seat.position) < 1e-4);
        assert!((end.yaw - seat.yaw).abs() < 1e-5 && (end.pitch - seat.pitch).abs() < 1e-5);
        // The player may turn while it comes in: the short way round, never the long.
        let turned = Camera {
            yaw: 0.7 - 6.0,
            ..seat
        };
        let mid = between(&from, &turned, 0.5);
        assert!(
            (mid.yaw - (0.7 + (TAU - 6.0) * 0.5)).abs() < 1e-4,
            "{}",
            mid.yaw
        );
    }
}
