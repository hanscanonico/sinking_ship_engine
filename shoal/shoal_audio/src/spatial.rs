//! The listener, positional voices, panning and the one-pole low-pass.

use glam::Vec3;

/// In any right-handed world frame: the ears' right is `forward × up`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub position: Vec3,
    pub forward: Vec3,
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
    pub fn right(&self) -> Vec3 {
        self.forward.cross(self.up).normalize_or(Vec3::X)
    }

    pub fn placed(&self, at: Vec3) -> Placed {
        let to = at - self.position;
        let distance = to.length();
        if distance < 1e-4 {
            return Placed::default();
        }
        let way = to / distance;
        Placed {
            distance,
            across: way.dot(self.right()).clamp(-1.0, 1.0),
            behind: (-way.dot(self.forward.normalize_or(Vec3::NEG_Z))).clamp(0.0, 1.0),
        }
    }
}

/// Where a sound stands round the head.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placed {
    pub distance: f32,
    /// -1 hard left, 1 hard right.
    pub across: f32,
    /// 1 straight behind, 0 from abreast forward.
    pub behind: f32,
}

/// Seconds a sound hard to one side takes to come round the head to the other ear.
pub const EAR_GAP: f32 = 0.000_66;
/// The same in samples, at the highest rate told apart.
pub(crate) const EAR_GAP_MOST: f32 = 200.0;
/// Hz: an ear turned full away from the sound, and both with it straight behind.
const SHADED_HZ: f32 = 2_800.0;
const BEHIND_HZ: f32 = 7_000.0;

/// What each ear, left then right, hears of a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ears {
    /// Samples behind the nearer ear.
    pub late: [f32; 2],
    /// A one-pole's coefficient: the head's shadow.
    pub open: [f32; 2],
}

impl Default for Ears {
    fn default() -> Self {
        Ears {
            late: [0.0; 2],
            open: [1.0; 2],
        }
    }
}

impl Ears {
    pub fn hearing(placed: Placed, sample_rate: u32) -> Ears {
        // Level with an ear and near, a sound is at that ear: no head to come round.
        let far = (placed.distance / 0.5).min(1.0);
        let gap = (EAR_GAP * sample_rate as f32).min(EAR_GAP_MOST) * far;
        let side = |away: f32| {
            let octaves = away * (OPEN_HZ / SHADED_HZ).log2()
                + placed.behind * far * (OPEN_HZ / BEHIND_HZ).log2();
            (
                gap * away,
                one_pole_coefficient(OPEN_HZ / octaves.exp2(), sample_rate),
            )
        };
        let left = side(placed.across.max(0.0));
        let right = side((-placed.across).max(0.0));
        Ears {
            late: [left.0, right.0],
            open: [left.1, right.1],
        }
    }
}

/// Metres over which the air takes the highs from a sound: half its band gone by then.
const AIR: f32 = 60.0;

pub fn air_hz(distance: f32) -> f32 {
    OPEN_HZ / (1.0 + distance.max(0.0) / AIR)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spatial {
    pub position: Vec3,
    /// Metres within which it plays at full level.
    pub near: f32,
    /// Metres from which it is silent.
    pub far: f32,
}

impl Spatial {
    pub fn new(position: Vec3, near: f32, far: f32) -> Spatial {
        Spatial {
            position,
            near,
            far,
        }
    }
}

/// `near / distance`, its last eighth to `far` fading linearly, as the Unity game's roll-off.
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

/// Pan of a fully lateral source: the far ear still hears some of it.
pub const SPATIAL_WIDTH: f32 = 0.85;

/// Constant power (centre unity) for positional voices, else balance law as a 2D Unity source.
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

/// `a` of `y += a (x - y)`: 1 passes all.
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
        let right = ears.placed(Vec3::new(3.0, 0.0, 0.0));
        assert_eq!((right.distance, right.across), (3.0, 1.0));
        let ahead = ears.placed(Vec3::new(0.0, 0.0, -5.0));
        assert_eq!((ahead.across, ahead.behind), (0.0, 0.0));
        assert_eq!(ears.placed(Vec3::new(0.0, 0.0, 5.0)).behind, 1.0);
        let turned = Listener {
            forward: Vec3::X,
            ..Listener::default()
        };
        assert!((turned.placed(Vec3::new(0.0, 0.0, 2.0)).across - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_far_ear_hears_late_and_dull() {
        let at = |v: Vec3| Ears::hearing(Listener::default().placed(v), 48_000);
        let right = at(Vec3::new(4.0, 0.0, 0.0));
        assert!((right.late[0] - EAR_GAP * 48_000.0).abs() < 1e-3);
        assert_eq!((right.late[1], right.open[1]), (0.0, 1.0));
        assert!(right.open[0] < 0.5);
        assert_eq!(at(Vec3::new(0.0, 0.0, -4.0)), Ears::default());
        let behind = at(Vec3::new(0.0, 0.0, 4.0));
        assert!(behind.open[0] < 1.0 && behind.open[0] == behind.open[1]);
    }

    #[test]
    fn the_air_dulls_what_is_far() {
        assert_eq!(air_hz(0.0), OPEN_HZ);
        assert!((air_hz(AIR) - OPEN_HZ / 2.0).abs() < 1.0);
        assert!(air_hz(200.0) < 5_000.0);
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
