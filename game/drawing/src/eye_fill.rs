//! The little light the eye's own sight lends a room whose lamps have failed (Unity's
//! `EyeFill`; the Godot game's EyeFill): a faint, cool, shadowless lamp at the eye, so the walls,
//! the doorways, the stairs and the water of a dark room still read while it stays dark. It
//! comes up as what powers the eye's cell goes (`ShipPose::lit_at`) — EMERGENCY_SHARE of it on
//! her emergency power, all of it on nothing —, fading in and out as FADE has it, and lights
//! only what is inside her; it puts no highlight on anything and casts no shadow. Under the
//! water it lends UNDER_SHARE of it.
//!
//! **Client glue.** One Shoal `LocalLight`, a point at the eye on `LAYER_INSIDE`, no shadow,
//! range RANGE, colour COLOUR (Unity's light also had no specular: Shoal's has, so keep its
//! radius wide, ~0.5 m). Each frame `EyeFill::show(lit at the eye, seconds, under water)`, then
//! the light on while `on()` at `lumens_to_candela(lumens())`.

use glam::Vec3;
use sim::sinking::ship_power::Power;

/// How bright the fill is at its fullest, in lumens, and how far it reaches.
pub const LUMENS: f32 = 200.0;
pub const RANGE: f32 = 6.5;

/// Its share on her emergency power, whose dim red lamps still light the room some.
pub(crate) const EMERGENCY_SHARE: f32 = 0.5;

/// How much of it is lent under the water (#280).
pub(crate) const UNDER_SHARE: f32 = 0.35;

/// How many seconds a whole share takes to come up or go down.
pub const FADE: f32 = 0.8;

/// The cool grey of the fill (the Godot game's ArtPalette.EYE_FILL, #a9b6c8).
pub const COLOUR: Vec3 = Vec3::new(0.663, 0.714, 0.784);

/// How much of its light the fill lends an eye whose cell is lit so.
pub fn share(lit: Power) -> f32 {
    match lit {
        Power::Dark => 1.0,
        Power::Emergency => EMERGENCY_SHARE,
        Power::Main => 0.0,
    }
}

/// A share stepped so many seconds toward another, a whole share taking FADE seconds (Unity's
/// `Mathf.MoveTowards`).
pub fn faded(from: f32, to: f32, seconds: f32) -> f32 {
    let delta = seconds / FADE;
    if (to - from).abs() <= delta {
        to
    } else {
        from + (to - from).signum() * delta
    }
}

/// How many lumens the fill burns at a share: eased (Unity's `Mathf.SmoothStep`).
pub(crate) fn lumens_at(share: f32) -> f32 {
    let t = share.clamp(0.0, 1.0);
    LUMENS * (-2.0 * t * t * t + 3.0 * t * t)
}

/// The fill at the eye.
#[derive(Clone, Copy, Debug, Default)]
pub struct EyeFill {
    share: f32,
}

impl EyeFill {
    /// Its share now.
    pub fn shown(&self) -> f32 {
        self.share
    }

    pub fn on(&self) -> bool {
        self.share > 0.0
    }

    pub fn lumens(&self) -> f32 {
        lumens_at(self.share)
    }

    /// Steps the fill so many seconds toward what an eye in a cell lit so is lent.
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
        const { assert!(LUMENS < crate::ship_lamps::LUMENS * 0.25) };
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
