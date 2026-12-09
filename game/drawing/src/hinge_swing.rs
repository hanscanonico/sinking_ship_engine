//! What aboard her turns on a hinge as she moves: a door's leaf on its pins, a boat on its falls
//! from the line through its davits' heads. One turn about an axis fixed in her ship space, a
//! damped pendulum: what pulls it (`her_motion`: the world's gravity less her own acceleration,
//! in her frame) turns it by its weight's lever about the axis over its own inertia; the air
//! and its pins damp the swing, its pins' friction holds it still against a pull too slight to
//! turn it, and it stops against its stops — a leaf against the wall it lies open on or as far
//! off it as it may come, a boat against her side — and comes back off them a little.
//!
//! It is stepped in fixed steps of the match's clock (STEP, `Clock`), however long a frame is,
//! so a swing is the same at any frame rate. A thing far from the eye is not swung: it is hung
//! still where its pull would bring it to rest (`Hinge::hangs`), and swung from there once the
//! eye comes near. Presentation only: nothing here is a surface of the match.

use glam::{Mat4, Quat, Vec3};

/// The step it is swung by, in seconds of the match.
pub const STEP: f32 = 1.0 / 120.0;

/// The most steps a frame takes: a longer gap (a stall, a skip) hangs what swings still
/// where its pull brings it (`Clock::advance`).
pub(crate) const MOST_STEPS: u32 = 60;

/// How slow a swing coming off a stop, or turning under a pull its friction holds, stops dead,
/// in radians a second.
pub(crate) const STILL: f32 = 0.04;

/// How a hinged thing swings: how fast the air and its pins damp a swing (per second), how hard
/// a pull its pins' friction holds still (rad/s²), and the share of its speed it comes back off a
/// stop with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub damping: f32,
    pub friction: f32,
    pub bounce: f32,
}

/// A door's leaf: stiff old pins, a dull knock against the wall.
pub const DOOR: Feel = Feel {
    damping: 0.9,
    friction: 0.35,
    bounce: 0.3,
};

/// A boat on its falls: free to swing, damped by the air alone, and a soft knock against her
/// side off its fenders.
pub const BOAT: Feel = Feel {
    damping: 0.35,
    friction: 0.01,
    bounce: 0.15,
};

/// A thing on a hinge, in her ship space: the axis it turns about, its weight's middle as it
/// was set down, how hard it is to turn, and how far either way it turns before it stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hinge {
    /// A point of its axis, and the axis's way (a unit): a turn the right-handed way about it is
    /// a positive angle.
    pub pin: Vec3,
    pub axis: Vec3,
    /// From its axis to its weight's middle, square to the axis, as it was set down.
    pub arm: Vec3,
    /// Its moment of inertia about its axis over its mass, in m².
    pub gyration: f32,
    /// How far it turns from where it was set down before it stops, in radians: low ≤ 0 ≤ high.
    pub low: f32,
    pub high: f32,
    pub feel: Feel,
}

impl Hinge {
    /// A flat leaf hung by one edge on an axis through `pin`: `across` from the pin to its far
    /// edge, square to the axis. Its weight's middle is halfway out, its gyration a third of its
    /// width squared (a plate turned about its edge).
    pub fn leaf(pin: Vec3, axis: Vec3, across: Vec3, low: f32, high: f32, feel: Feel) -> Hinge {
        Hinge {
            pin,
            axis: axis.normalize(),
            arm: across * 0.5,
            gyration: across.length_squared() / 3.0,
            low,
            high,
            feel,
        }
    }

    /// A weight hung so far out from its axis (`arm`, square to it), all of it there.
    pub(crate) fn pendulum(
        pin: Vec3,
        axis: Vec3,
        arm: Vec3,
        low: f32,
        high: f32,
        feel: Feel,
    ) -> Hinge {
        Hinge {
            pin,
            axis: axis.normalize(),
            arm,
            gyration: arm.length_squared(),
            low,
            high,
            feel,
        }
    }

    /// The turn of so many radians about its axis.
    pub fn turn(&self, angle: f32) -> Quat {
        Quat::from_axis_angle(self.axis, angle)
    }

    /// Its weight's middle turned so far, in her ship space.
    pub fn middle(&self, angle: f32) -> Vec3 {
        self.pin + self.turn(angle) * self.arm
    }

    /// How fast a pull at its weight's middle (m/s², her ship space) turns it, turned so far,
    /// rad/s²: the pull's lever about its axis over its inertia.
    pub fn pull(&self, angle: f32, felt: Vec3) -> f32 {
        self.axis.dot((self.turn(angle) * self.arm).cross(felt)) / self.gyration
    }

    /// Where a pull would bring it to rest: turned till its weight's middle hangs the pull's
    /// way about its axis, held by its stops; where it was set down when the pull lies along
    /// its axis.
    pub fn hangs(&self, felt: Vec3) -> f32 {
        let flat = felt - self.axis * self.axis.dot(felt);
        let out = self.arm.normalize_or_zero();
        if flat.length() < 1e-4 || out == Vec3::ZERO {
            return 0f32.clamp(self.low, self.high);
        }
        let aside = self.axis.cross(out);
        let angle = flat.dot(aside).atan2(flat.dot(out));
        if angle >= self.low && angle <= self.high {
            return angle;
        }
        // Past its stops: it rests against the one nearer the way it is pulled, round the
        // circle.
        let round = |from: f32| {
            let gap = (angle - from).rem_euclid(std::f32::consts::TAU);
            gap.min(std::f32::consts::TAU - gap)
        };
        if round(self.low) <= round(self.high) {
            self.low
        } else {
            self.high
        }
    }

    /// Its place turned so far: a place set down (her ship space) turned about its axis.
    pub fn turned(&self, angle: f32) -> Mat4 {
        if angle == 0.0 {
            return Mat4::IDENTITY;
        }
        Mat4::from_translation(self.pin)
            * Mat4::from_quat(self.turn(angle))
            * Mat4::from_translation(-self.pin)
    }
}

/// How far a hinged thing is turned from where it was set down, and how fast it turns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing {
    pub angle: f32,
    pub rate: f32,
}

impl Swing {
    /// Hung still where a pull brings it to rest.
    pub fn hanging(hinge: &Hinge, felt: Vec3) -> Swing {
        Swing {
            angle: hinge.hangs(felt),
            rate: 0.0,
        }
    }

    /// Hung still where it would rest under a pull (at its weight's middle, her ship space):
    /// where it is if its pins hold it there or it is pulled against the stop it is at, else
    /// where the pull brings it to rest. What is not swung is hung so: a slight list leaves a
    /// leaf against its wall, as swinging it would.
    pub fn settle(&mut self, hinge: &Hinge, felt: Vec3) {
        self.rate = 0.0;
        let pull = hinge.pull(self.angle, felt);
        let pinned =
            (self.angle <= hinge.low && pull <= 0.0) || (self.angle >= hinge.high && pull >= 0.0);
        if pull.abs() <= hinge.feel.friction || pinned {
            return;
        }
        self.angle = hinge.hangs(felt);
    }

    /// Whether it is still.
    pub fn still(&self) -> bool {
        self.rate == 0.0
    }

    /// One STEP under what pulls it: `felt` asked what pulls at a point of her ship space (its
    /// weight's middle).
    pub fn step(&mut self, hinge: &Hinge, felt: impl Fn(Vec3) -> Vec3) {
        let pull = hinge.pull(self.angle, felt(hinge.middle(self.angle)));
        let feel = hinge.feel;
        if self.rate == 0.0 {
            let pinned = (self.angle <= hinge.low && pull <= 0.0)
                || (self.angle >= hinge.high && pull >= 0.0);
            if pull.abs() <= feel.friction || pinned {
                return;
            }
        }

        // Its pins' friction against the way it turns, or the way it is pulled from still.
        let way = if self.rate != 0.0 {
            self.rate.signum()
        } else {
            pull.signum()
        };
        let speeding = pull - feel.damping * self.rate - way * feel.friction;
        let mut rate = self.rate + speeding * STEP;
        if self.rate != 0.0 && rate * self.rate < 0.0 {
            // Friction and the air stop a swing at its turn; the next step pulls it back.
            rate = 0.0;
        }
        let mut angle = self.angle + rate * STEP;
        if angle < hinge.low || angle > hinge.high {
            angle = angle.clamp(hinge.low, hinge.high);
            rate = -rate * feel.bounce;
            if rate.abs() < STILL {
                rate = 0.0;
            }
        } else if rate.abs() < STILL * STEP && pull.abs() <= feel.friction {
            rate = 0.0;
        }
        self.angle = angle;
        self.rate = rate;
    }
}

/// The match's clock as what swings is stepped by: how many STEPs of it have been taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    steps: Option<i64>,
}

/// What a clock's advance asks of what it swings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    /// Step it so many STEPs.
    Steps(u32),
    /// Hang it still where its pull brings it: the clock started, went back or skipped ahead.
    Hang,
}

impl Clock {
    pub fn new() -> Clock {
        Clock::default()
    }

    /// The step a time of the match falls in.
    pub(crate) fn step_of(seconds: f64) -> i64 {
        (seconds / STEP as f64 + 1e-6).floor() as i64
    }

    /// Brought on to a time of the match: the steps to take to it.
    pub fn advance(&mut self, seconds: f64) -> Advance {
        let to = Clock::step_of(seconds);
        let from = self.steps.replace(to);
        match from {
            Some(from) if to >= from && to - from <= MOST_STEPS as i64 => {
                Advance::Steps((to - from) as u32)
            }
            _ => Advance::Hang,
        }
    }

    /// The time of the match of a step taken, counted back from where it stands: the one before
    /// the last `back` steps.
    pub fn seconds_back(&self, back: u32) -> f64 {
        (self.steps.unwrap_or(0) - back as i64) as f64 * STEP as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: f32 = crate::maths::GRAVITY;

    /// A leaf a metre wide on an upright axis, its far edge out along +x, free to turn
    /// a quarter turn either way.
    fn door(low: f32, high: f32) -> Hinge {
        Hinge::leaf(Vec3::ZERO, Vec3::Y, Vec3::X, low, high, DOOR)
    }

    /// The world's gravity in her frame listed so far about her length (+x) and trimmed so far
    /// about her beam (+z), degrees.
    fn listed(heel: f32, trim: f32) -> Vec3 {
        let turn =
            Quat::from_rotation_z(trim.to_radians()) * Quat::from_rotation_x(heel.to_radians());
        turn.inverse() * Vec3::NEG_Y * G
    }

    fn swung(hinge: &Hinge, swing: &mut Swing, felt: Vec3, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as i32 {
            swing.step(hinge, |_| felt);
        }
    }

    #[test]
    fn a_level_ship_leaves_a_leaf_where_it_stands() {
        let hinge = door(-1.5, 1.5);
        let mut swing = Swing::hanging(&hinge, listed(0.0, 0.0));
        assert_eq!(swing.angle, 0.0);
        swung(&hinge, &mut swing, listed(0.0, 0.0), 5.0);
        assert_eq!(swing, Swing::default());
    }

    #[test]
    fn a_pendulum_settles_to_her_heel() {
        // A boat on falls 2 m long under an axis along her length.
        let hinge = Hinge::pendulum(Vec3::ZERO, Vec3::X, Vec3::NEG_Y * 2.0, -1.0, 1.0, BOAT);
        let mut swing = Swing::default();
        let felt = listed(12.0, 0.0);
        let mut most = 0f32;
        for _ in 0..(40.0 / STEP) as i32 {
            swing.step(&hinge, |_| felt);
            most = most.max(swing.angle.abs());
        }
        let plumb = hinge.hangs(felt);
        assert!(
            (plumb.abs() - 12f32.to_radians()).abs() < 1e-4,
            "plumb in the world: {plumb}"
        );
        assert!(
            (swing.angle - plumb).abs() < 0.01,
            "{} against {plumb}",
            swing.angle
        );
        assert!(most > plumb.abs() * 1.3, "swinging past it first: {most}");
        assert!(most < 1.0, "bounded");
    }

    #[test]
    fn a_swing_stays_bounded_whatever_pulls_it() {
        let hinge = door(-0.3, 0.2);
        let mut swing = Swing::default();
        for n in 0..(30.0 / STEP) as i32 {
            let shove = (n as f32 * 0.37).sin() * 40.0;
            swing.step(&hinge, |_| Vec3::new(0.0, -G, shove));
            assert!(swing.angle >= hinge.low && swing.angle <= hinge.high);
            assert!(swing.rate.is_finite() && swing.rate.abs() < 50.0);
        }
    }

    #[test]
    fn what_is_not_swung_is_hung_where_swinging_would_leave_it() {
        let hinge = door(-0.3, 0.0);
        let mut swing = Swing::default();
        swing.settle(&hinge, listed(0.5, 0.0));
        assert_eq!(
            swing,
            Swing::default(),
            "its pins hold it against a slight list"
        );
        swing.settle(&hinge, listed(6.0, 0.0));
        assert_eq!(
            swing.angle, hinge.low,
            "a list off its wall lays it on its stop"
        );
        swing.settle(&hinge, listed(0.5, 0.0));
        assert_eq!(swing.angle, hinge.low, "and leaves it there as she rights");
        swing.settle(&hinge, listed(-6.0, 0.0));
        assert_eq!(swing.angle, 0.0, "back against its wall");
    }

    #[test]
    fn a_leaf_stops_against_its_frame_with_a_little_bounce() {
        // Lying open along +x on a wall, the room to +z: a list toward the room swings it off
        // the wall, the negative way, as far as it may come.
        let hinge = door(-0.25, 0.0);
        let mut swing = Swing::default();
        let felt = listed(8.0, 0.0);
        assert!(
            hinge.pull(0.0, felt) < 0.0,
            "a list toward the room turns it off the wall"
        );
        let mut back = 0;
        let mut was = 0f32;
        for _ in 0..(6.0 / STEP) as i32 {
            swing.step(&hinge, |_| felt);
            assert!(swing.angle >= hinge.low - 1e-6);
            if was < 0.0 && swing.rate > 0.0 {
                back += 1;
            }
            was = swing.rate;
        }
        assert_eq!(swing.angle, hinge.low, "against its stop");
        assert!(swing.still(), "and still there");
        assert!(
            (1..=3).contains(&back),
            "it came back off its stop a little: {back}"
        );
        assert_eq!(hinge.hangs(felt), hinge.low);
    }

    #[test]
    fn its_pins_hold_it_against_a_slight_pull() {
        let hinge = door(-0.3, 0.3);
        let mut swing = Swing::default();
        // A list of half a degree across the leaf: too slight to turn it on its pins.
        swung(&hinge, &mut swing, listed(0.5, 0.0), 5.0);
        assert_eq!(swing, Swing::default());
        swung(&hinge, &mut swing, listed(4.0, 0.0), 5.0);
        assert!(swing.angle.abs() > 0.1, "a list of a few degrees does");
    }

    #[test]
    fn a_frame_rate_swings_it_alike() {
        let hinge = Hinge::pendulum(Vec3::ZERO, Vec3::X, Vec3::NEG_Y * 1.5, -1.0, 1.0, BOAT);
        let felt = |seconds: f64| listed(10.0 * (seconds as f32 * 0.7).sin(), 0.0);
        let mut runs = Vec::new();
        for (frames, each) in [(30, 1.0 / 30.0), (120, 1.0 / 120.0), (45, 1.0 / 45.0)] {
            let mut clock = Clock::new();
            let mut swing = Swing::default();
            clock.advance(0.0);
            for frame in 1..=frames * 3 {
                let seconds = frame as f64 * each;
                if let Advance::Steps(n) = clock.advance(seconds) {
                    for back in (0..n).rev() {
                        let at = clock.seconds_back(back);
                        swing.step(&hinge, |_| felt(at));
                    }
                }
            }
            runs.push(swing);
        }
        assert_eq!(runs[0], runs[1], "a frame of 1/30 s as four of 1/120 s");
        assert!((runs[0].angle - runs[2].angle).abs() < 1e-5, "{:?}", runs);
    }

    #[test]
    fn a_clock_gone_back_or_far_on_hangs_it_still() {
        let mut clock = Clock::new();
        assert_eq!(clock.advance(1.0), Advance::Hang, "started");
        assert_eq!(clock.advance(1.0 + 1.0 / 30.0), Advance::Steps(4));
        assert_eq!(clock.advance(0.5), Advance::Hang, "a seek");
        assert_eq!(clock.advance(10.0), Advance::Hang, "a skip");
        assert_eq!(clock.advance(10.0), Advance::Steps(0));
    }

    #[test]
    fn turned_turns_about_its_pin() {
        let hinge = Hinge::leaf(Vec3::new(2.0, 0.0, 1.0), Vec3::Y, Vec3::X, -2.0, 2.0, DOOR);
        let turned = hinge.turned(std::f32::consts::FRAC_PI_2);
        assert!((turned.transform_point3(hinge.pin) - hinge.pin).length() < 1e-5);
        let edge = turned.transform_point3(Vec3::new(3.0, 0.0, 1.0));
        assert!((edge - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5, "{edge}");
        assert_eq!(hinge.turned(0.0), Mat4::IDENTITY);
    }
}
