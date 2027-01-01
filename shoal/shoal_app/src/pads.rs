//! The machine's pads, through gilrs.

use gilrs::ev::EventType;
use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Replay, Ticks};
use gilrs::{Axis, Button, GamepadId, Gilrs, GilrsBuilder};

use crate::pad::{Pad, PadButton, PadFamily, STEP_ON};

/// A trigger pulled this far is held, and let go under the second.
const TRIGGER: (f32, f32) = (0.5, 0.4);
const SONY: u16 = 0x054c;

fn named(button: Button) -> Option<PadButton> {
    Some(match button {
        Button::South => PadButton::South,
        Button::East => PadButton::East,
        Button::West => PadButton::West,
        Button::North => PadButton::North,
        Button::LeftTrigger => PadButton::LeftShoulder,
        Button::RightTrigger => PadButton::RightShoulder,
        Button::LeftTrigger2 => PadButton::LeftTrigger,
        Button::RightTrigger2 => PadButton::RightTrigger,
        Button::Select => PadButton::Select,
        Button::Start => PadButton::Start,
        Button::LeftThumb => PadButton::LeftStick,
        Button::RightThumb => PadButton::RightStick,
        Button::DPadUp => PadButton::DpadUp,
        Button::DPadDown => PadButton::DpadDown,
        Button::DPadLeft => PadButton::DpadLeft,
        Button::DPadRight => PadButton::DpadRight,
        _ => return None,
    })
}

/// A pad's two motors, each an effect that never ends, as loud as it is asked.
struct Motors {
    strong: Effect,
    weak: Effect,
    asked: (f32, f32),
}

/// A change smaller than this is not worth a word to the driver.
const FELT: f32 = 0.02;

impl Motors {
    fn of(gilrs: &mut Gilrs, id: GamepadId) -> Result<Motors, gilrs::ff::Error> {
        let mut forever = |kind| -> Result<Effect, gilrs::ff::Error> {
            let scheduling = Replay {
                play_for: Ticks::from_ms(1_000),
                ..Replay::default()
            };
            let effect = EffectBuilder::new()
                .add_effect(BaseEffect {
                    kind,
                    scheduling,
                    ..BaseEffect::default()
                })
                .gamepads(&[id])
                .gain(0.0)
                .finish(gilrs)?;
            effect.play()?;
            Ok(effect)
        };
        let magnitude = u16::MAX;
        Ok(Motors {
            strong: forever(BaseEffectType::Strong { magnitude })?,
            weak: forever(BaseEffectType::Weak { magnitude })?,
            asked: (0.0, 0.0),
        })
    }

    fn turn(&mut self, (strong, weak): (f32, f32)) -> Result<(), gilrs::ff::Error> {
        let asked = (strong.clamp(0.0, 1.0), weak.clamp(0.0, 1.0));
        if differs(asked.0, self.asked.0) {
            self.strong.set_gain(asked.0)?;
            self.asked.0 = asked.0;
        }
        if differs(asked.1, self.asked.1) {
            self.weak.set_gain(asked.1)?;
            self.asked.1 = asked.1;
        }
        Ok(())
    }
}

/// Worth telling; stopping always is.
fn differs(asked: f32, was: f32) -> bool {
    (asked - was).abs() >= FELT || (asked == 0.0 && was != 0.0)
}

/// The machine's pads; the one touched last is the player's.
pub(crate) struct Pads {
    gilrs: Option<Gilrs>,
    active: Option<GamepadId>,
    /// `None` inside for a pad that has none, or whose driver refused.
    motors: Option<(GamepadId, Option<Motors>)>,
}

impl Pads {
    pub(crate) fn none() -> Pads {
        Pads {
            gilrs: None,
            active: None,
            motors: None,
        }
    }

    /// A system with no pads to give plays on without.
    pub(crate) fn open() -> Pads {
        let gilrs = match GilrsBuilder::new()
            .set_axis_to_btn(TRIGGER.0, TRIGGER.1)
            .build()
        {
            Ok(gilrs) => Some(gilrs),
            Err(gilrs::Error::NotImplemented(gilrs)) => Some(gilrs),
            Err(why) => {
                eprintln!("shoal: no pads: {why}");
                None
            }
        };
        Pads {
            gilrs,
            active: None,
            motors: None,
        }
    }

    /// The pad in hand's; one put down falls still.
    pub(crate) fn rumble(&mut self, asked: (f32, f32)) {
        let Some(gilrs) = &mut self.gilrs else {
            return;
        };
        if self.motors.as_ref().map(|(id, _)| *id) != self.active {
            // Dropped, an effect stops.
            self.motors = None;
            let Some(id) = self.active.filter(|_| asked != (0.0, 0.0)) else {
                return;
            };
            let made = if gilrs.gamepad(id).is_ff_supported() {
                Motors::of(gilrs, id)
                    .inspect_err(|why| eprintln!("shoal: the pad will not shake: {why}"))
                    .ok()
            } else {
                None
            };
            self.motors = Some((id, made));
        }
        if let Some((_, motors)) = &mut self.motors {
            if motors.as_mut().is_some_and(|m| m.turn(asked).is_err()) {
                *motors = None;
            }
        }
    }

    /// What was done since the last call is dropped: pressed unseen, it presses nothing.
    pub(crate) fn skip(&mut self) {
        if let Some(gilrs) = &mut self.gilrs {
            while gilrs.next_event().is_some() {}
        }
    }

    /// Whether the pad it followed was pulled out.
    pub(crate) fn poll(&mut self, pad: &mut Pad, dt: f64) -> bool {
        let Some(gilrs) = &mut self.gilrs else {
            return false;
        };
        let mut gone = false;
        while let Some(event) = gilrs.next_event() {
            let touched = match event.event {
                EventType::ButtonPressed(..) => true,
                EventType::AxisChanged(_, value, _) => value.abs() >= STEP_ON,
                _ => false,
            };
            if touched && self.active != Some(event.id) {
                pad.let_go();
                self.active = Some(event.id);
                let sony = gilrs.gamepad(event.id).vendor_id() == Some(SONY);
                pad.family = if sony {
                    PadFamily::PlayStation
                } else {
                    PadFamily::Xbox
                };
            }
            if self.active != Some(event.id) {
                continue;
            }
            match event.event {
                EventType::ButtonPressed(button, _) => {
                    if let Some(button) = named(button) {
                        pad.hold(button, true);
                    }
                }
                EventType::ButtonReleased(button, _) => {
                    if let Some(button) = named(button) {
                        pad.release(button);
                    }
                }
                EventType::Disconnected => {
                    pad.let_go();
                    self.active = None;
                    gone = true;
                }
                _ => {}
            }
        }
        // Pulled out behind another window: its event went by in `skip`.
        if (self.active).is_some_and(|id| gilrs.connected_gamepad(id).is_none()) {
            pad.let_go();
            self.active = None;
            gone = true;
        }
        if let Some(id) = self.active {
            let now = gilrs.gamepad(id);
            pad.push(
                (now.value(Axis::LeftStickX), -now.value(Axis::LeftStickY)),
                (now.value(Axis::RightStickX), -now.value(Axis::RightStickY)),
            );
        }
        pad.advance(dt);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_motor_is_told_of_what_is_felt_and_always_to_stop() {
        assert!(differs(0.5, 0.4) && differs(0.0, 0.01));
        assert!(!differs(0.505, 0.5) && !differs(0.0, 0.0));
        Pads::none().rumble((1.0, 1.0));
    }
}
