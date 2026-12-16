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
}
