//! One seat's request for one tick (D3, `InputFrame.cs`), the only door into the sim.
//!
//! Quantized when created: `move_` is a ship-plane (x toward the bow, y to starboard)
//! whole-number vector whose length never exceeds `AXIS_MAX`, and `look_yaw` the facing the
//! seat chooses, in `YAW_STEPS` to one turn from the bow toward starboard, so an offline
//! match and the same match over a wire see identical inputs. Buttons are held state; the
//! sim derives presses from the previous tick's buttons. Pitch is never here: no rule reads
//! it (D14).

use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;

/// One seat's input for one tick (C# `InputFrame`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InputFrame {
    pub seat: i32,
    pub tick: i32,
    /// C#'s `Move` (`move` is a Rust keyword).
    pub move_: Vec2i,
    pub look_yaw: i32,
    pub buttons: i32,
}

impl InputFrame {
    /// Held; a tap or a charge is the sim's call, from how many ticks it is held.
    pub const SHOVE: i32 = 1;

    /// Held; the seat braces for as long as it is.
    pub const BRACE: i32 = 2;

    /// Held; a jump is the sim's call, on the tick it is pressed.
    pub const JUMP: i32 = 4;

    /// Held; a press takes the nearest prop in reach that can be held, or lets go of the one held.
    pub const GRAB: i32 = 8;

    pub const AXIS_MAX: i32 = 127;

    pub const YAW_STEPS: i32 = 65536;

    /// A frame (C#'s defaults: buttons 0, look yaw 0).
    pub const fn new(seat: i32, tick: i32, move_: Vec2i, buttons: i32, look_yaw: i32) -> Self {
        InputFrame {
            seat,
            tick,
            move_,
            look_yaw,
            buttons,
        }
    }

    /// A ship-plane vector of length 0…1 (longer is clamped) as whole-number axes.
    pub fn quantize(direction: Vec2) -> Vec2i {
        let unit = direction.limit_length(1.0);
        Self::clamp_axes(Vec2i::new(
            SimMath::round_to_int(unit.x * Self::AXIS_MAX as f64),
            SimMath::round_to_int(unit.y * Self::AXIS_MAX as f64),
        ))
    }

    /// Shortens a whole-number vector, one step at a time on its longer axis, until its
    /// length is at most `AXIS_MAX`: the same answer on every platform.
    pub fn clamp_axes(axes: Vec2i) -> Vec2i {
        let mut x = SimMath::clamp_i32(axes.x, -Self::AXIS_MAX, Self::AXIS_MAX);
        let mut y = SimMath::clamp_i32(axes.y, -Self::AXIS_MAX, Self::AXIS_MAX);
        while (x * x) + (y * y) > Self::AXIS_MAX * Self::AXIS_MAX {
            if SimMath::abs_i32(x) >= SimMath::abs_i32(y) {
                x -= SimMath::sign_i32(x);
            } else {
                y -= SimMath::sign_i32(y);
            }
        }

        Vec2i::new(x, y)
    }

    /// A ship-plane angle in radians (from the bow toward starboard) as a look yaw.
    pub fn quantize_yaw(angle: f64) -> i32 {
        SimMath::pos_mod(
            SimMath::round_to_int(angle / SimMath::TAU * Self::YAW_STEPS as f64),
            Self::YAW_STEPS,
        )
    }

    /// A look yaw as a ship-plane angle in radians, within -π…π.
    pub fn yaw_angle(yaw: i32) -> f64 {
        let mut steps = SimMath::pos_mod(yaw, Self::YAW_STEPS);
        if steps * 2 >= Self::YAW_STEPS {
            steps -= Self::YAW_STEPS;
        }

        steps as f64 * SimMath::TAU / Self::YAW_STEPS as f64
    }

    /// The one place a stick becomes a ship-plane move. The stick is screen-relative
    /// (x right, y down) and the yaw the look it is relative to, already quantized so
    /// both ends of a wire turn it alike: stick up walks where you look. The ship never
    /// yaws, so this rotation is the whole conversion.
    pub fn from_screen(stick: Vec2, yaw: i32) -> Vec2i {
        let ahead = Vec2::from_angle(Self::yaw_angle(yaw));
        let right = Vec2::new(-ahead.y, ahead.x);
        Self::quantize((right * stick.x) - (ahead * stick.y))
    }

    /// The move as a ship-plane vector of length 0…1.
    pub fn move_vector(&self) -> Vec2 {
        self.move_.to_vec2() / Self::AXIS_MAX as f64
    }

    pub fn is_held(&self, button: i32) -> bool {
        (self.buttons & button) != 0
    }

    /// The frame the sim acts on: axes clamped, the look wrapped into one turn, nothing
    /// trusted (a frame is a request).
    pub fn validated(&self, for_seat: i32, for_tick: i32) -> InputFrame {
        InputFrame::new(
            for_seat,
            for_tick,
            Self::clamp_axes(self.move_),
            self.buttons,
            SimMath::pos_mod(self.look_yaw, Self::YAW_STEPS),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::InputFrame;
    use crate::sim_math::SimMath;
    use crate::vec2::Vec2;
    use crate::vec2i::Vec2i;

    const MAX: i32 = InputFrame::AXIS_MAX;
    const STEPS: i32 = InputFrame::YAW_STEPS;

    fn angle(v: Vec2) -> f64 {
        SimMath::atan2(v.y, v.x)
    }

    fn angle_to(from: Vec2, to: Vec2) -> f64 {
        SimMath::atan2(
            (from.x * to.y) - (from.y * to.x),
            (from.x * to.x) + (from.y * to.y),
        )
    }

    #[test]
    fn move_is_clamped_to_unit_length() {
        for direction in [
            Vec2::new(3.0, 4.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(-9.0, 0.5),
        ] {
            let moved = InputFrame::quantize(direction);
            assert!(moved.length_squared() <= (MAX * MAX) as i64);
            assert!((angle(moved.to_vec2()) - angle(direction)).abs() <= 0.02);
        }

        let wild = InputFrame::new(0, 0, Vec2i::new(500, -500), 0, 0);
        assert!(wild.validated(0, 0).move_.length_squared() <= (MAX * MAX) as i64);
    }

    #[test]
    fn quantization_round_trips() {
        let mut mismatches = 0;
        for x in -MAX..=MAX {
            for y in -MAX..=MAX {
                let axes = Vec2i::new(x, y);
                if axes.length_squared() > (MAX * MAX) as i64 {
                    continue;
                }

                let frame = InputFrame::new(0, 0, axes, 0, 0);
                if InputFrame::quantize(frame.move_vector()) != axes {
                    mismatches += 1;
                }
            }
        }

        assert_eq!(mismatches, 0);
    }

    #[test]
    fn look_yaw_quantizes_one_turn_to_65536_steps() {
        let step = SimMath::TAU / STEPS as f64;
        assert_eq!(STEPS, 65536);
        assert_eq!(InputFrame::quantize_yaw(0.0), 0);
        assert_eq!(InputFrame::quantize_yaw(step), 1);
        assert_eq!(
            InputFrame::quantize_yaw(SimMath::PI * 0.5),
            STEPS / 4,
            "a quarter turn to starboard"
        );
        assert_eq!(InputFrame::quantize_yaw(SimMath::PI), STEPS / 2);
        assert_eq!(
            InputFrame::quantize_yaw(step * 0.49),
            0,
            "rounds to the nearest step"
        );
        let mut mismatches = 0;
        for yaw in 0..STEPS {
            if InputFrame::quantize_yaw(InputFrame::yaw_angle(yaw)) != yaw {
                mismatches += 1;
            }
        }

        assert_eq!(mismatches, 0, "every step is its own angle");
    }

    #[test]
    fn look_yaw_wraps_into_range() {
        let step = SimMath::TAU / STEPS as f64;
        assert_eq!(
            InputFrame::quantize_yaw(SimMath::TAU),
            0,
            "a whole turn is no turn"
        );
        assert_eq!(InputFrame::quantize_yaw(-step), STEPS - 1);
        assert_eq!(
            InputFrame::quantize_yaw((3.0 * SimMath::TAU) + SimMath::PI),
            STEPS / 2
        );
        assert_eq!(InputFrame::quantize_yaw(-SimMath::PI * 0.5), STEPS * 3 / 4);
        for wild in [STEPS, STEPS + 7, -1, -STEPS - 3, (5 * STEPS) + 100] {
            let valid = InputFrame::new(0, 0, Vec2i::ZERO, 0, wild).validated(0, 0);
            assert_eq!(valid.look_yaw, SimMath::pos_mod(wild, STEPS), "look {wild}");
            assert!((0..STEPS).contains(&valid.look_yaw));
        }

        assert!(
            (InputFrame::yaw_angle(STEPS - 1) + step).abs() <= 1e-9,
            "just short of a turn"
        );
        assert!((InputFrame::yaw_angle(STEPS / 2) + SimMath::PI).abs() <= 1e-9);
    }

    #[test]
    fn move_is_relative_to_look() {
        let quarter = STEPS / 4;
        let up = Vec2::new(0.0, -1.0);
        let down = Vec2::new(0.0, 1.0);
        let right = Vec2::new(1.0, 0.0);

        // Stick up walks where you look; stick right steps to the look's right.
        assert_eq!(
            InputFrame::from_screen(up, 0),
            Vec2i::new(MAX, 0),
            "look at the bow"
        );
        assert_eq!(
            InputFrame::from_screen(up, quarter),
            Vec2i::new(0, MAX),
            "look starboard"
        );
        assert_eq!(
            InputFrame::from_screen(right, 0),
            Vec2i::new(0, MAX),
            "bow: right is starboard"
        );
        assert_eq!(
            InputFrame::from_screen(down, quarter),
            Vec2i::new(0, -MAX),
            "back to port"
        );
        for look in [0, 1000, quarter, 40000, STEPS - 1] {
            let ahead = Vec2::from_angle(InputFrame::yaw_angle(look));
            let walked = InputFrame::from_screen(up, look).to_vec2();
            assert!(
                angle_to(walked, ahead).abs() <= 0.01,
                "stick up under look {look}"
            );
            for stick in [
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, -1.0),
                Vec2::new(0.6, 0.8),
            ] {
                let one_way = InputFrame::from_screen(stick, look);
                let turned_round = InputFrame::from_screen(stick, (look + (STEPS / 2)) % STEPS);
                assert_ne!(one_way, Vec2i::ZERO);
                assert!(angle_to(turned_round.to_vec2(), -one_way.to_vec2()).abs() <= 0.02);
            }
        }
    }

    #[test]
    fn validated_frame_keeps_the_look() {
        for look in [0, 1, 12345, STEPS / 2, STEPS - 1] {
            let frame = InputFrame::new(3, 9, Vec2i::new(10, -20), InputFrame::SHOVE, look);
            let valid = frame.validated(3, 9);
            assert_eq!(valid.look_yaw, look);
            assert_eq!(valid.move_, frame.move_);
            assert_eq!(valid.buttons, frame.buttons);
            assert!(valid.is_held(InputFrame::SHOVE));
            assert!(!valid.is_held(InputFrame::JUMP));
        }
    }
}
