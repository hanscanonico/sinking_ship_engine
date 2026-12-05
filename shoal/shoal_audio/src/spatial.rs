//! The listener, positional voices, panning and the one-pole low-pass.

use glam::Vec3;

/// The ears: where they are and which way they face, in any right-handed world frame
/// (its right is `forward × up`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    /// Where the ears are.
    pub position: Vec3,
    /// The way the face points.
    pub forward: Vec3,
    /// The top of the head.
    pub up: Vec3,
}

impl Default for Listener {
    fn default() -> Self {
        Listener {
            position: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            up: Vec3::Y,
        }
    }
}

impl Listener {
    /// The ears' right, unit length.
    pub fn right(&self) -> Vec3 {
        self.forward.cross(self.up).normalize_or(Vec3::X)
    }

    /// How far a point is, and where it lies across the head: -1 hard left, 1 hard right.
    pub fn locate(&self, at: Vec3) -> (f32, f32) {
        let to = at - self.position;
        let distance = to.length();
        if distance < 1e-4 {
            return (distance, 0.0);
        }
        (distance, (to / distance).dot(self.right()).clamp(-1.0, 1.0))
    }
}

/// A voice that sounds from a place: full within `near`, falling off as `near / distance`,
/// silent from `far` (the last eighth of the way to `far` fades linearly to silence, as
/// the Unity game's custom roll-off curve did).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spatial {
    /// Where it sounds from, in the listener's world.
    pub position: Vec3,
    /// Metres within which it plays at its level.
    pub near: f32,
    /// Metres from which it is no longer heard.
    pub far: f32,
}

impl Spatial {
    /// A source at a point carrying from `near` to `far` metres.
    pub fn new(position: Vec3, near: f32, far: f32) -> Spatial {
        Spatial {
            position,
            near,
            far,
        }
    }
}

/// The gain of a source so far off, by its near and far distances.
pub fn distance_gain(distance: f32, near: f32, far: f32) -> f32 {
    let near = near.max(1e-3);
    let far = far.max(near * 1.0001);
    if distance <= near {
        return 1.0;
    }
    if distance >= far {
        return 0.0;
    }
    let knee = near + (far - near) * 7.0 / 8.0;
    if distance <= knee {
        near / distance
    } else {
        let at_knee = near / knee;
        at_knee * (far - distance) / (far - knee)
    }
}

/// How far across the head a fully lateral source is panned: the far ear still hears some of it.
pub const SPATIAL_WIDTH: f32 = 0.85;

/// Left and right gains of a voice panned so far (-1 left … 1 right). Positional voices
/// pan by the constant-power law scaled so the centre is unity; others by the balance
/// law (centre unity, the far side falling linearly), as a 2D source in Unity.
pub fn pan_gains(pan: f32, constant_power: bool) -> (f32, f32) {
    let pan = pan.clamp(-1.0, 1.0);
    if constant_power {
        let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        (
            angle.cos() * std::f32::consts::SQRT_2,
            angle.sin() * std::f32::consts::SQRT_2,
        )
    } else {
        ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0))
    }
}

/// Cutoffs at or above this are no filter at all.
pub const OPEN_HZ: f32 = 20_000.0;

/// The coefficient of a one-pole low-pass (`y += a (x - y)`) at a cutoff: 1 passes all.
pub fn one_pole_coefficient(cutoff_hz: f32, sample_rate: u32) -> f32 {
    if cutoff_hz >= OPEN_HZ {
        return 1.0;
    }
    let cutoff = cutoff_hz.max(10.0);
    1.0 - (-std::f32::consts::TAU * cutoff / sample_rate as f32).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_falls_off_as_near_over_distance_then_to_silence() {
        assert_eq!(distance_gain(1.0, 2.0, 20.0), 1.0);
        assert!((distance_gain(4.0, 2.0, 20.0) - 0.5).abs() < 1e-6);
        assert_eq!(distance_gain(20.0, 2.0, 20.0), 0.0);
        let mut last = 1.0;
        for step in 0..200 {
            let g = distance_gain(step as f32 * 0.1, 2.0, 20.0);
            assert!(g <= last + 1e-6, "monotonic at {step}");
            last = g;
        }
    }

    #[test]
    fn the_listener_hears_right_as_right() {
        let ears = Listener::default();
        let (d, pan) = ears.locate(Vec3::new(3.0, 0.0, 0.0));
        assert_eq!(d, 3.0);
        assert_eq!(pan, 1.0);
        assert_eq!(ears.locate(Vec3::new(0.0, 0.0, -5.0)).1, 0.0);
        let turned = Listener {
            forward: Vec3::X,
            ..Listener::default()
        };
        assert!((turned.locate(Vec3::new(0.0, 0.0, 2.0)).1 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn panning_is_unity_at_the_centre() {
        let (l, r) = pan_gains(0.0, true);
        assert!((l - 1.0).abs() < 1e-6 && (r - 1.0).abs() < 1e-6);
        let (l, r) = pan_gains(1.0, true);
        assert!(l.abs() < 1e-6 && (r * r - 2.0).abs() < 1e-5);
        assert_eq!(pan_gains(-1.0, false), (1.0, 0.0));
        assert_eq!(pan_gains(0.0, false), (1.0, 1.0));
    }

    #[test]
    fn an_open_filter_passes_everything() {
        assert_eq!(one_pole_coefficient(20_000.0, 48_000), 1.0);
        let a = one_pole_coefficient(500.0, 48_000);
        assert!(a > 0.0 && a < 0.1);
    }
}
