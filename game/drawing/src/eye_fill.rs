//! A faint shadowless light at the eye, so a room whose lamps have failed still reads.

use glam::Vec3;
use sim::sinking::ship_power::Power;

/// Lumens at its fullest; RANGE in metres.
pub const LUMENS: f32 = 200.0;
pub const RANGE: f32 = 6.5;
/// Metres it lights evenly: a bulb's 0.5 made a jamb passing the eye flare 9 times a doorway.
pub const RADIUS: f32 = 1.5;

/// Her emergency power's dim red lamps still light the room some.
pub(crate) const EMERGENCY_SHARE: f32 = 0.5;

pub(crate) const UNDER_SHARE: f32 = 0.35;

/// Seconds a whole share takes to come up or go down.
pub const FADE: f32 = 0.8;

/// The Godot game's ArtPalette.EYE_FILL, #a9b6c8.
pub const COLOUR: Vec3 = Vec3::new(0.663, 0.714, 0.784);

pub fn share(lit: Power) -> f32 {
    match lit {
        Power::Dark => 1.0,
        Power::Emergency => EMERGENCY_SHARE,
        Power::Main => 0.0,
    }
}

/// Unity's `Mathf.MoveTowards`, a whole share taking FADE seconds.
pub fn faded(from: f32, to: f32, seconds: f32) -> f32 {
    let delta = seconds / FADE;
    if (to - from).abs() <= delta {
        to
    } else {
        from + (to - from).signum() * delta
    }
}

/// Eased (Unity's `Mathf.SmoothStep`).
pub(crate) fn lumens_at(share: f32) -> f32 {
    let t = share.clamp(0.0, 1.0);
    LUMENS * (-2.0 * t * t * t + 3.0 * t * t)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EyeFill {
    share: f32,
}

impl EyeFill {
    pub fn shown(&self) -> f32 {
        self.share
    }

    pub fn on(&self) -> bool {
        self.share > 0.0
    }

    pub fn lumens(&self) -> f32 {
        lumens_at(self.share)
    }

    pub fn show(&mut self, lit: Power, seconds: f32, under_water: bool) {
        let target = share(lit) * if under_water { UNDER_SHARE } else { 1.0 };
        if self.share != target {
            self.share = faded(self.share, target, seconds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fill_comes_up_as_the_eyes_cell_loses_its_power() {
        assert_eq!(share(Power::Main), 0.0);
        assert_eq!(share(Power::Emergency), EMERGENCY_SHARE);
        assert_eq!(share(Power::Dark), 1.0);
        const { assert!(EMERGENCY_SHARE > 0.0 && EMERGENCY_SHARE < 1.0) };
    }

    #[test]
    fn the_fill_fades_in_and_out_over_fade_seconds() {
        let mut share = 0.0;
        let mut frames = 0;
        while share < 1.0 && frames < 1000 {
            share = faded(share, 1.0, 1.0 / 60.0);
            frames += 1;
        }

        assert!((frames as f32 / 60.0 - FADE).abs() <= 1.0 / 30.0);
        assert_eq!(faded(1.0, 0.5, 10.0), 0.5);
        assert_eq!(lumens_at(0.0), 0.0);
        assert_eq!(lumens_at(1.0), LUMENS);
        assert!(lumens_at(0.1) < LUMENS * 0.1, "eased");
    }

    #[test]
    fn the_fill_is_fainter_than_the_lamps_it_stands_in_for() {
        const { assert!(LUMENS < crate::lamp_places::LUMENS * 0.25) };
        const { assert!(LUMENS * EMERGENCY_SHARE > 0.0) };
    }

    #[test]
    fn it_steps_toward_what_the_eyes_cell_lends() {
        let mut fill = EyeFill::default();
        fill.show(Power::Main, 1.0, false);
        assert!(!fill.on());
        fill.show(Power::Dark, FADE * 0.5, false);
        assert!((fill.shown() - 0.5).abs() < 1e-6);
        fill.show(Power::Dark, 10.0, true);
        assert!((fill.shown() - UNDER_SHARE).abs() < 1e-6);
    }
}
