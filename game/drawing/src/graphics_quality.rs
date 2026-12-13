//! The Graphics page's three presets; every one keeps the anti-aliasing (ADR 0037).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Preset {
    Low,
    Medium,
    High,
}

/// HDRP's FrameSettingsField, those a preset governs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Ssgi,
    Ssr,
    TransparentSsr,
    VolumetricClouds,
    Volumetrics,
    ReprojectionForVolumetrics,
    ContactShadows,
    Bloom,
}

/// A share of the window's pixels across and down.
pub const SCALE_MIN: f32 = 0.5;
pub const SCALE_MAX: f32 = 1.0;

pub const AUTOMATIC: Preset = Preset::High;

/// Seconds between the frame-rate readout's updates.
pub const FPS_EVERY: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    pub summary: &'static str,
    pub off: &'static [Part],
    pub render_scale: f32,
    pub antialias: bool,
}

pub const ROWS: [Row; 3] = [
    Row {
        name: "Low",
        summary: "Half the 3D resolution, and none of the light bounced between surfaces, the reflections worked out on the screen, the clouds and fog with depth, the shadows where things touch or the glow.",
        off: &[
            Part::Ssgi,
            Part::Ssr,
            Part::TransparentSsr,
            Part::VolumetricClouds,
            Part::Volumetrics,
            Part::ReprojectionForVolumetrics,
            Part::ContactShadows,
            Part::Bloom,
        ],
        render_scale: 0.5,
        antialias: true,
    },
    Row {
        name: "Medium",
        summary: "Every part of the look but the light bounced between surfaces and the shadows where things touch, at the full resolution.",
        off: &[Part::Ssgi, Part::ContactShadows],
        render_scale: 1.0,
        antialias: true,
    },
    Row {
        name: "High",
        summary: "The look as tuned, whatever it costs: light bounced between surfaces, reflections, clouds and fog with depth, shadows where things touch and glow.",
        off: &[],
        render_scale: 1.0,
        antialias: true,
    },
];

/// Low turns off every part any preset does.
pub fn governed() -> &'static [Part] {
    ROWS[Preset::Low as usize].off
}

pub fn of(chosen: i32) -> Preset {
    match chosen.clamp(Preset::Low as i32, Preset::High as i32) {
        0 => Preset::Low,
        1 => Preset::Medium,
        _ => Preset::High,
    }
}

pub fn row(preset: Preset) -> &'static Row {
    &ROWS[preset as usize]
}

pub fn turns_off(preset: Preset, part: Part) -> bool {
    row(preset).off.contains(&part)
}

/// To the nearest 5 %, half to even as C#'s Math.Round.
pub fn scale(scale: f32) -> f32 {
    let held = scale.clamp(SCALE_MIN, SCALE_MAX);
    (held * 20.0).round_ties_even() / 20.0
}

/// A frame cap of 0 is none; a capture is the look as tuned, whatever was saved (GraphicsLook).
pub fn look(capture: bool, preset: Preset, render_scale: f32, max_fps: i32) -> (Preset, f32, i32) {
    if capture {
        (Preset::High, 1.0, 0)
    } else {
        (preset, scale(render_scale), max_fps)
    }
}

pub fn fps_text(fps: f32) -> String {
    format!("{} FPS", fps.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_turns_nothing_off_and_each_lower_preset_turns_off_what_the_one_above_does() {
        assert!(row(Preset::High).off.is_empty(), "the look as tuned");
        for &part in row(Preset::Medium).off {
            assert!(turns_off(Preset::Low, part), "{part:?}");
        }

        assert_eq!(governed(), row(Preset::Low).off);
        assert_eq!(row(Preset::Low).render_scale, SCALE_MIN);
        assert_eq!(of(99), Preset::High);
        assert_eq!(of(-7), Preset::Low);
        assert_eq!(AUTOMATIC, Preset::High);
        assert!(
            ROWS.iter().all(|r| r.antialias),
            "anti-aliased at every preset"
        );
    }

    #[test]
    fn the_readout_says_the_frame_rate_whole() {
        assert_eq!(fps_text(59.6), "60 FPS");
    }

    #[test]
    fn a_scale_is_held_to_those_offered() {
        assert_eq!(scale(0.1), SCALE_MIN);
        assert_eq!(scale(0.73), 0.75);
        assert_eq!(scale(2.0), SCALE_MAX);
        assert_eq!(look(true, Preset::Low, 0.5, 60), (Preset::High, 1.0, 0));
        assert_eq!(look(false, Preset::Low, 0.5, 60), (Preset::Low, 0.5, 60));
    }
}
