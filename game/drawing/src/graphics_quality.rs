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
pub const SCALE_MIN: f32 = 0.25;
pub const SCALE_MAX: f32 = 1.0;

/// The look as tuned, where the GPU was not timed: a scripted run, a shot, a test.
pub const UNTIMED: Preset = Preset::High;

/// `shoal_render::pass_ms` of a GPU that did not answer in time.
pub const TOO_SLOW: f32 = 10_000.0;

/// Milliseconds of the GPU's a frame may take: 60 a second.
const FRAME_MS: f32 = 1000.0 / 60.0;

/// The Titanic's frame on High at 1920x1080, in passes of `shoal_render::pass_ms` (ADR 0560).
const HIGH_PASSES: f32 = 20.0;
/// The freighter's on Medium: fewer frames on the Titanic, rather than Low's half resolution.
const MEDIUM_PASSES: f32 = 12.0;
/// A room's on Low, at its half resolution (ADR 0606).
const LOW_PASSES: f32 = 7.0;
/// Low's pixels at 1920x1080: under them a seat far off is too few to tell.
const FEWEST_DRAWN: f32 = 960.0 * 540.0;

/// The best preset a GPU holds 60 frames a second at over `pixels`, by its `pass_ms`.
pub fn suited(pass_ms: f32, pixels: u32) -> Preset {
    let share = pixels as f32 / (1920.0 * 1080.0);
    let holds = |passes: f32| pass_ms * passes * share <= FRAME_MS;
    if holds(HIGH_PASSES) {
        Preset::High
    } else if holds(MEDIUM_PASSES) {
        Preset::Medium
    } else {
        Preset::Low
    }
}

/// Low's scale where the GPU does not hold its half over `pixels`: a large window on a weak one.
pub fn low_scale(pass_ms: f32, pixels: u32) -> f32 {
    let half = row(Preset::Low).render_scale;
    let pixels = pixels.max(1) as f32;
    let frame = pass_ms * LOW_PASSES * pixels / (1920.0 * 1080.0);
    let held = half * (FRAME_MS / frame).sqrt();
    scale(held.max((FEWEST_DRAWN / pixels).sqrt()).min(half))
}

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
        summary: "At most half the 3D resolution, and none of the light bounced between surfaces, the reflections worked out on the screen, the clouds and fog with depth, the shadows where things touch or the glow.",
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

        assert_eq!(row(Preset::Low).render_scale, 0.5);
        assert_eq!(of(99), Preset::High);
        assert_eq!(of(-7), Preset::Low);
        assert_eq!(UNTIMED, Preset::High);
        assert!(
            ROWS.iter().all(|r| r.antialias),
            "anti-aliased at every preset"
        );
    }

    #[test]
    fn a_weaker_gpu_or_a_larger_window_never_gets_a_dearer_preset() {
        let full_hd = 1920 * 1080;
        assert_eq!(suited(0.5, full_hd), Preset::High, "an RTX 5070 Laptop");
        assert_eq!(suited(1.1, full_hd), Preset::Medium);
        assert_eq!(suited(9.4, full_hd), Preset::Low, "an Intel UHD");
        assert_eq!(suited(TOO_SLOW, 1280 * 720), Preset::Low);
        let every = [0.2, 0.5, 0.8, 1.0, 1.3, 2.0, 5.0, 9.4, TOO_SLOW];
        for pair in every.windows(2) {
            assert!(suited(pair[0], full_hd) >= suited(pair[1], full_hd));
            assert!(suited(pair[0], full_hd) >= suited(pair[0], 4 * full_hd));
        }
    }

    #[test]
    fn low_draws_less_of_a_window_too_large_for_the_gpu_and_never_too_little_to_see() {
        let full_hd = 1920 * 1080;
        assert_eq!(low_scale(9.4, full_hd), 0.5, "an Intel UHD, as it was");
        assert_eq!(low_scale(0.5, 4 * full_hd), 0.5, "an RTX 5070 Laptop");
        assert_eq!(low_scale(3.56, 1280 * 800), 0.5, "an M1, in a window");
        assert_eq!(low_scale(3.56, 2560 * 1600), 0.35, "an M1, its screen");
        assert_eq!(low_scale(TOO_SLOW, 4 * full_hd), 0.25);
        assert_eq!(low_scale(TOO_SLOW, 0), 0.5);
    }
}
