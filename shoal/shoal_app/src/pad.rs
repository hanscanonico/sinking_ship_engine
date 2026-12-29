/// Named by its place, as pads print different letters on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Select,
    Start,
    LeftStick,
    RightStick,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
}

impl PadButton {
    fn bit(self) -> u32 {
        1 << self as u8
    }
}

/// What its buttons are called.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PadFamily {
    #[default]
    Xbox,
    PlayStation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// Steps through a menu this frame: the d-pad or the left stick, repeated while held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

/// A stick pushed less than this stands still; past it the reach starts from nothing.
const DEAD: f32 = 0.2;
/// Past this the pad is in hand, and a menu steps; let go under `STEP_OFF`.
pub(crate) const STEP_ON: f32 = 0.5;
const STEP_OFF: f32 = 0.35;
/// Seconds.
const REPEAT_AFTER: f64 = 0.4;
const REPEAT_EVERY: f64 = 0.1;
#[derive(Clone, Debug, Default)]
pub struct Pad {
    held: u32,
    pressed: u32,
    /// Raw, x right, y down.
    left: (f32, f32),
    right: (f32, f32),
    steps: Steps,
    going: Option<Way>,
    /// Seconds to the next step while `going`.
    again_in: f64,
    lost: bool,
    pub family: PadFamily,
}

impl Pad {
    pub fn held(&self, button: PadButton) -> bool {
        self.held & button.bit() != 0
    }

    /// Since the last frame.
    pub fn pressed(&self, button: PadButton) -> bool {
        self.pressed & button.bit() != 0
    }

    /// Pulled out this frame while it was the device in hand.
    pub fn lost(&self) -> bool {
        self.lost
    }

    pub fn lose(&mut self) {
        self.let_go();
        self.lost = true;
    }

    /// x right, y down, no longer than one.
    pub fn left(&self) -> (f64, f64) {
        reach(self.left, DEAD)
    }

    pub fn right(&self) -> (f64, f64) {
        reach(self.right, DEAD)
    }

    /// As `left`, dead within `dead` of its reach in place of the engine's own share.
    pub fn left_past(&self, dead: f32) -> (f64, f64) {
        reach(self.left, dead)
    }

    pub fn right_past(&self, dead: f32) -> (f64, f64) {
        reach(self.right, dead)
    }

    pub fn steps(&self) -> Steps {
        self.steps
    }

    /// Whether it was touched this frame, past a resting stick's drift.
    pub(crate) fn in_hand(&self) -> bool {
        let far = |(x, y): (f32, f32)| x.hypot(y) >= STEP_ON;
        self.pressed != 0 || far(self.left) || far(self.right)
    }

    /// `fresh`, it went down this frame.
    pub fn hold(&mut self, button: PadButton, fresh: bool) {
        self.held |= button.bit();
        if fresh {
            self.pressed |= button.bit();
            if let Some(way) = way_of(button) {
                self.step(way);
            }
        }
    }

    pub(crate) fn release(&mut self, button: PadButton) {
        self.held &= !button.bit();
    }

    /// Neither held nor pressed, whatever it is.
    pub(crate) fn unhear(&mut self, button: PadButton) {
        self.release(button);
        self.pressed &= !button.bit();
    }

    /// x right, y down, raw.
    pub fn push(&mut self, left: (f32, f32), right: (f32, f32)) {
        self.left = left;
        self.right = right;
    }

    /// What is held counts for nothing until pressed anew.
    pub(crate) fn forget_held(&mut self) {
        self.held = 0;
    }

    pub(crate) fn let_go(&mut self) {
        *self = Pad {
            family: self.family,
            ..Pad::default()
        };
    }

    fn step(&mut self, way: Way) {
        match way {
            Way::Up => self.steps.up = true,
            Way::Down => self.steps.down = true,
            Way::Left => self.steps.left = true,
            Way::Right => self.steps.right = true,
        }
    }

    fn way(&self) -> Option<Way> {
        let dpad = [
            PadButton::DpadUp,
            PadButton::DpadDown,
            PadButton::DpadLeft,
            PadButton::DpadRight,
        ];
        if let Some(button) = dpad.into_iter().find(|b| self.held(*b)) {
            return way_of(button);
        }
        let (x, y) = self.left;
        let way = match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
            (true, true, _) => Way::Right,
            (true, false, _) => Way::Left,
            (false, _, true) => Way::Down,
            (false, _, false) => Way::Up,
        };
        let least = if self.going.is_some() {
            STEP_OFF
        } else {
            STEP_ON
        };
        (x.abs().max(y.abs()) >= least).then_some(way)
    }

    pub(crate) fn advance(&mut self, dt: f64) {
        let way = self.way();
        if way != self.going {
            self.going = way;
            self.again_in = REPEAT_AFTER;
            if let Some(way) = way {
                self.step(way);
            }
        } else if let Some(way) = way {
            self.again_in -= dt;
            if self.again_in <= 0.0 {
                self.again_in = REPEAT_EVERY;
                self.step(way);
            }
        }
    }

    pub(crate) fn end_frame(&mut self) {
        self.pressed = 0;
        self.steps = Steps::default();
        self.lost = false;
    }
}

fn way_of(button: PadButton) -> Option<Way> {
    match button {
        PadButton::DpadUp => Some(Way::Up),
        PadButton::DpadDown => Some(Way::Down),
        PadButton::DpadLeft => Some(Way::Left),
        PadButton::DpadRight => Some(Way::Right),
        _ => None,
    }
}

/// Dead in a circle, not a cross, so a slow push keeps its way.
fn reach((x, y): (f32, f32), dead: f32) -> (f64, f64) {
    let (x, y) = (f64::from(x), f64::from(y));
    let long = x.hypot(y);
    let dead = f64::from(dead.clamp(0.0, 0.95));
    if long <= dead {
        return (0.0, 0.0);
    }
    let reach = ((long - dead) / (1.0 - dead)).min(1.0) / long;
    (x * reach, y * reach)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn length((x, y): (f64, f64)) -> f64 {
        x.hypot(y)
    }

    #[test]
    fn a_stick_is_dead_as_far_as_it_is_asked_to_be() {
        let mut pad = Pad::default();
        pad.push((0.3, 0.0), (0.0, -0.3));
        assert!(pad.left().0 > 0.0, "past the engine's own");
        assert_eq!(
            pad.left_past(0.35),
            (0.0, 0.0),
            "a drifting stick asked for more"
        );
        assert_eq!(pad.right_past(0.35), (0.0, 0.0));
        assert!(
            pad.left_past(0.1).0 > pad.left().0,
            "a tight one reaches sooner"
        );
        pad.push((1.0, 0.0), (0.0, 0.0));
        assert!(
            (pad.left_past(0.45).0 - 1.0).abs() < 1e-9,
            "the rim is the whole"
        );
    }

    #[test]
    fn a_resting_stick_stands_still_and_a_pushed_one_reaches_from_nothing_to_one() {
        let mut pad = Pad::default();
        pad.push((0.15, -0.1), (0.0, 0.0));
        assert_eq!(pad.left(), (0.0, 0.0), "drift");
        pad.push((0.0, -0.21), (1.0, 1.0));
        assert!(pad.left().1 < 0.0 && length(pad.left()) < 0.02);
        assert!((length(pad.right()) - 1.0).abs() < 1e-9, "a corner is one");
        pad.push((0.3, 0.4), (0.0, 0.0));
        let (x, y) = pad.left();
        assert!((x / y - 0.75).abs() < 1e-6, "the way it is pushed is kept");
    }

    #[test]
    fn a_button_is_pressed_for_one_frame_and_held_until_let_go() {
        let mut pad = Pad::default();
        pad.hold(PadButton::South, true);
        assert!(pad.pressed(PadButton::South) && pad.held(PadButton::South));
        assert!(!pad.held(PadButton::East));
        pad.end_frame();
        assert!(!pad.pressed(PadButton::South) && pad.held(PadButton::South));
        pad.release(PadButton::South);
        assert!(!pad.held(PadButton::South));
    }

    #[test]
    fn a_tap_shorter_than_a_frame_still_presses() {
        let mut pad = Pad::default();
        pad.hold(PadButton::DpadDown, true);
        pad.release(PadButton::DpadDown);
        pad.advance(0.016);
        assert!(pad.pressed(PadButton::DpadDown));
        assert!(pad.steps().down);
    }

    #[test]
    fn a_stick_held_steps_once_then_again_and_again() {
        let mut pad = Pad::default();
        pad.push((0.1, 0.9), (0.0, 0.0));
        let mut steps = Vec::new();
        for frame in 0..60 {
            pad.advance(0.01);
            if pad.steps().down {
                steps.push(frame);
            }
            pad.end_frame();
        }
        assert_eq!(steps.first(), Some(&0));
        assert!((39..=42).contains(&steps[1]), "{steps:?}");
        assert!((9..=11).contains(&(steps[2] - steps[1])), "{steps:?}");

        // Wavering between the two thresholds is one push, not many.
        let mut pad = Pad::default();
        let mut count = 0;
        for at in [0.55, 0.45, 0.55, 0.45, 0.2, 0.55] {
            pad.push((at, 0.0), (0.0, 0.0));
            pad.advance(0.01);
            count += i32::from(pad.steps().right);
            pad.end_frame();
        }
        assert_eq!(count, 2);
    }

    #[test]
    fn let_go_it_holds_nothing_but_its_family() {
        let mut pad = Pad {
            family: PadFamily::PlayStation,
            ..Pad::default()
        };
        pad.hold(PadButton::RightTrigger, true);
        pad.push((1.0, 0.0), (0.0, 1.0));
        assert!(pad.in_hand());
        pad.let_go();
        assert!(!pad.in_hand() && !pad.held(PadButton::RightTrigger));
        assert_eq!(pad.left(), (0.0, 0.0));
        assert_eq!(pad.family, PadFamily::PlayStation);
    }
}
