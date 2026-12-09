//! The observer camera (Unity's `ObserverCamera`, the Godot game's ObserverCamera) — a tool,
//! not a feature (D14): an elevated rig of fixed yaw looking across her beam, never rolling with
//! the ship, so the world stays level and her deck visibly tilts. QA reaches it with
//! --observer; no menu does. Which side it watches from is its side and nothing else. It
//! follows the seat watched inside her decks' box, and the wheel brings it in and back out, no
//! farther than it opened. A hull much longer than its distance is framed whole. Its state is in
//! the world on the sim's axes — x toward her bow as she lies at rest, y up, z to starboard —,
//! and its look a yaw from her bow toward starboard and a pitch above the horizon, as a seat's.

use sim::rect2::Rect2;
use sim::vec3::Vec3;
use std::f64::consts::PI;

/// A hull longer than this many times the rig's distance is framed whole, from this share of
/// her length away.
pub(crate) const LONG_HULL: f64 = 3.0;
pub(crate) const LONG_HULL_DISTANCE: f64 = 0.8;

/// A wheel notch's zoom, as a share of the distance, and the nearest it comes, in metres.
pub(crate) const ZOOM_STEP: f64 = 0.88;
pub(crate) const NEAREST: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Beam {
    #[default]
    Starboard,
    Port,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObserverCamera {
    pub side: Beam,
    pub pitch_deg: f64,
    pub distance: f64,

    /// How quickly the rig closes on its target, per second.
    pub follow_rate: f64,

    /// Whether the rig watches the middle of her decks rather than the target it is handed.
    pub whole_ship: bool,

    /// The point the rig turns about, in the world, and how far off it the camera stands now.
    pub target: Vec3,
    pub off: f64,

    bounds: Rect2,
    opened: f64,
}

impl Default for ObserverCamera {
    fn default() -> Self {
        ObserverCamera {
            side: Beam::Starboard,
            pitch_deg: 50.0,
            distance: 24.0,
            follow_rate: 4.0,
            whole_ship: false,
            target: Vec3::ZERO,
            off: 0.0,
            bounds: Rect2::default(),
            opened: 0.0,
        }
    }
}

impl ObserverCamera {
    pub fn new(side: Beam) -> ObserverCamera {
        ObserverCamera {
            side,
            ..ObserverCamera::default()
        }
    }

    /// Its look: across her beam toward the other side, from her bow toward starboard.
    pub fn yaw(&self) -> f64 {
        match self.side {
            Beam::Starboard => -PI * 0.5,
            Beam::Port => PI * 0.5,
        }
    }

    /// Its look above the horizon: down at the deck.
    pub fn pitch(&self) -> f64 {
        -self.pitch_deg * PI / 180.0
    }

    /// Where the camera is, in the world: off the side it watches from, up and back along its look.
    pub fn eye(&self) -> Vec3 {
        let down = self.pitch_deg * PI / 180.0;
        let away = if self.side == Beam::Starboard {
            1.0
        } else {
            -1.0
        };
        self.target + Vec3::new(0.0, self.off * down.sin(), away * self.off * down.cos())
    }

    /// Snaps to a target, to be followed inside a box of her deck (ship-plane x along her, y
    /// across, the world's x and z).
    pub fn reset(&mut self, target: Vec3, bounds: Rect2) {
        self.bounds = bounds;
        let long_hull = bounds.size.x > self.distance * LONG_HULL;
        self.opened = if long_hull {
            bounds.size.x * LONG_HULL_DISTANCE
        } else {
            self.distance
        };
        self.off = self.opened;
        self.whole_ship = self.whole_ship || long_hull;
        self.target = self.aim(target);
    }

    /// Closes on a target at its follow rate over so many seconds.
    pub fn follow(&mut self, target: Vec3, delta: f64) {
        let aimed = self.aim(target);
        self.target = self
            .target
            .lerp(aimed, (self.follow_rate * delta).clamp(0.0, 1.0));
    }

    /// Brings the camera so many notches in (positive) or out, between NEAREST and where reset
    /// put it.
    pub(crate) fn zoom(&mut self, notches: f64) {
        self.off = (self.off * ZOOM_STEP.powf(notches))
            .min(self.opened)
            .max(NEAREST);
    }

    /// Which side a name says — starboard or port, any case —; none for neither.
    pub fn side_named(name: &str) -> Option<Beam> {
        match name.trim().to_lowercase().as_str() {
            "starboard" => Some(Beam::Starboard),
            "port" => Some(Beam::Port),
            _ => None,
        }
    }

    /// A target held inside the bounds; while it watches the whole ship, their middle as it
    /// opened, and nearer the target the nearer it is zoomed, on it at NEAREST.
    fn aim(&self, target: Vec3) -> Vec3 {
        let end = self.bounds.end();
        let held = Vec3::new(
            self.bounds.position.x.max(end.x.min(target.x)),
            target.y.max(0.0),
            self.bounds.position.y.max(end.y.min(target.z)),
        );
        if !self.whole_ship {
            return held;
        }

        let middle = self.bounds.get_center();
        let whole = Vec3::new(middle.x, 0.0, middle.y);
        let share = if self.opened > NEAREST {
            (self.off - NEAREST) / (self.opened - NEAREST)
        } else {
            1.0
        };
        if share >= 1.0 {
            whole
        } else {
            held.lerp(whole, share)
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const CLOSE: f64 = 1e-9;

    pub fn deck() -> Rect2 {
        Rect2::from_xywh(-20.0, -5.0, 40.0, 10.0)
    }

    #[test]
    fn the_observer_looks_across_her_beam_from_the_side_it_watches() {
        let mut starboard = ObserverCamera::default();
        starboard.reset(Vec3::new(3.0, 1.0, 2.0), deck());
        assert_eq!(
            starboard.yaw(),
            -PI * 0.5,
            "from starboard it looks to port"
        );
        assert!((starboard.pitch() + 50f64.to_radians()).abs() < CLOSE);
        let eye = starboard.eye() - starboard.target;
        assert!(eye.x.abs() < CLOSE);
        assert!((eye.y - 24.0 * 50f64.to_radians().sin()).abs() < CLOSE);
        assert!(
            (eye.z - 24.0 * 50f64.to_radians().cos()).abs() < CLOSE,
            "off her starboard side"
        );

        // The look reaches the target: the eye's offset is back along it.
        let ahead = crate::axes::ahead(starboard.yaw());
        let pitch = starboard.pitch();
        let look = Vec3::new(ahead.x * pitch.cos(), pitch.sin(), ahead.z * pitch.cos());
        assert!((eye.normalized() + look).length() < 1e-6);
        let mut port = ObserverCamera::new(Beam::Port);
        port.reset(Vec3::ZERO, deck());
        assert_eq!(port.yaw(), PI * 0.5);
        assert!(port.eye().z < 0.0, "off her port side");
    }

    #[test]
    fn the_observer_keeps_its_target_on_her_decks_and_closes_on_it() {
        let mut observer = ObserverCamera::default();
        observer.reset(Vec3::new(100.0, -3.0, -40.0), deck());
        assert_eq!(
            observer.target,
            Vec3::new(20.0, 0.0, -5.0),
            "held in her box"
        );
        observer.follow(Vec3::new(0.0, 2.0, 0.0), 0.125);
        assert!(
            (observer.target.x - 10.0).abs() < CLOSE,
            "half way at four a second"
        );
        observer.follow(Vec3::new(0.0, 2.0, 0.0), 1.0);
        assert_eq!(observer.target, Vec3::new(0.0, 2.0, 0.0));
    }

    #[test]
    fn the_wheel_brings_the_observer_in_no_nearer_than_two_metres_and_no_farther_than_it_opened() {
        let mut observer = ObserverCamera::default();
        observer.reset(Vec3::ZERO, deck());
        observer.zoom(1.0);
        assert!((observer.off - 24.0 * ZOOM_STEP).abs() < CLOSE);
        observer.zoom(-5.0);
        assert_eq!(observer.off, 24.0);
        observer.zoom(100.0);
        assert_eq!(observer.off, NEAREST);
    }

    #[test]
    fn a_long_hull_is_framed_whole_and_the_wheel_brings_it_to_the_seat() {
        let liner = Rect2::from_xywh(-130.0, -14.0, 260.0, 28.0);
        let mut observer = ObserverCamera::default();
        observer.reset(Vec3::new(60.0, 0.0, 5.0), liner);
        assert!(observer.whole_ship);
        assert!((observer.off - 260.0 * LONG_HULL_DISTANCE).abs() < CLOSE);
        assert_eq!(
            observer.target,
            Vec3::ZERO,
            "her middle while it is as far off as it opened"
        );
        observer.zoom(1000.0);
        observer.follow(Vec3::new(60.0, 0.0, 5.0), 1.0);
        assert_eq!(
            observer.target,
            Vec3::new(60.0, 0.0, 5.0),
            "on the seat at its nearest"
        );
    }

    #[test]
    fn the_observers_side_is_named_starboard_or_port() {
        assert_eq!(ObserverCamera::side_named("port"), Some(Beam::Port));
        assert_eq!(
            ObserverCamera::side_named("STARBOARD"),
            Some(Beam::Starboard)
        );
        assert_eq!(ObserverCamera::side_named("aft"), None);
    }
}
