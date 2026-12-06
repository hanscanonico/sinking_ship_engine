//! How much a frame of the look may cost (Unity's `GraphicsQuality` and `GraphicsLook`; the
//! Godot game's GraphicsQuality): one of three presets the settings' Graphics page offers. High
//! is the look as tuned, every part of it on, and the default; Medium and Low turn the costliest
//! parts of it off and each brings the 3D view's render scale until the player picks one beside
//! it. Neither reaches the HUD or the menus. Presentation only: no rule reads any of it.
//!
//! **Client glue.** HDRP's frame settings become Shoal's: each `Part` a preset `turns_off` is
//! switched off on the renderer where Shoal has it — `Bloom` → `Lighting::bloom_strength` 0;
//! `Ssgi`, `Ssr` and `ContactShadows` → Shoal's screen-space bounce, reflections and contact
//! shadows (ADR 0036, `applied::indirect`); `TransparentSsr` → the same reflections;
//! `Volumetrics`/`VolumetricClouds`/`ReprojectionForVolumetrics` → height fog only. The render scale (`scale`) draws the 3D view smaller and upscales it; the cap
//! (`look`'s) limits the frame rate. A capture keeps its own (`look`). The anti-aliasing
//! (`Row::antialias`, Shoal's TAA, ADR 0037; its FXAA is the fallback) is Shoal's own, not one
//! of HDRP's frame settings: it costs a fraction of a millisecond, so every preset keeps it, Low
//! most of all, whose half-resolution view would show the most jagged edges.

/// A preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Preset {
    Low,
    Medium,
    High,
}

/// A part of the look a preset may turn off (HDRP's FrameSettingsField, those governed).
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

/// The render scales the settings offer, a share of the window's pixels across and down.
pub const SCALE_MIN: f32 = 0.5;
pub const SCALE_MAX: f32 = 1.0;

/// The preset a player who has not chosen one gets.
pub const AUTOMATIC: Preset = Preset::High;

/// How often the frame-rate readout says the frame rate again, in seconds.
pub const FPS_EVERY: f32 = 0.5;

/// A preset's knobs: what the settings call it and say it changes, the parts of the look it turns
/// off, its render scale and whether its frame is anti-aliased.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    pub summary: &'static str,
    pub off: &'static [Part],
    pub render_scale: f32,
    pub antialias: bool,
}

/// Every preset's knobs, in the order of Preset.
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

/// Every part of the look any preset turns off.
pub fn governed() -> &'static [Part] {
    ROWS[Preset::Low as usize].off
}

/// A preset by its number, held to the ones there are.
pub fn of(chosen: i32) -> Preset {
    match chosen.clamp(Preset::Low as i32, Preset::High as i32) {
        0 => Preset::Low,
        1 => Preset::Medium,
        _ => Preset::High,
    }
}

/// A preset's row.
pub fn row(preset: Preset) -> &'static Row {
    &ROWS[preset as usize]
}

/// Whether a preset turns a part of the look off.
pub fn turns_off(preset: Preset, part: Part) -> bool {
    row(preset).off.contains(&part)
}

/// A render scale held to the ones offered, to the nearest 5 %.
pub fn scale(scale: f32) -> f32 {
    let held = scale.clamp(SCALE_MIN, SCALE_MAX);
    // C#'s Math.Round: half to even.
    (held * 20.0).round_ties_even() / 20.0
}

/// What is put on the eyes' camera (GraphicsLook): the preset, the render scale and the frame
/// cap (0 for none) — a capture's the look as tuned, full size, uncapped, whatever was saved.
pub fn look(capture: bool, preset: Preset, render_scale: f32, max_fps: i32) -> (Preset, f32, i32) {
    if capture {
        (Preset::High, 1.0, 0)
    } else {
        (preset, scale(render_scale), max_fps)
    }
}

/// The readout for so many frames a second (C6's `Language` translates the "%d FPS").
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
