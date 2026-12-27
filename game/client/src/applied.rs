//! The settings as the window applies them, pure so the tests hold the mappings.

use drawing::dusk::{self, TimeOfDay};
use drawing::graphics_quality;
use shell::GameSettings;
use shoal_render::{
    Antialias, Exposure, Grade, Highlights, IndirectQuality, IndirectSettings, Lighting,
    LocalExposure, LocalSide, WhiteBalance,
};

use crate::match_loop::PITCH_LIMIT;

/// Radians.
pub const FLY_PITCH_LIMIT: f32 = 1.5;

/// A pad's sticks as the player set them (ADR 0215).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sticks {
    /// The share of a stick's reach that counts for nothing.
    pub dead: f32,
    /// The right walks and the left looks.
    pub swapped: bool,
}

impl Sticks {
    pub fn of(settings: &GameSettings) -> Sticks {
        Sticks {
            dead: settings.stick_dead_zone,
            swapped: settings.swap_sticks,
        }
    }

    /// x right, y down, no longer than one.
    pub fn walk(&self, pad: &shoal_app::Pad) -> (f64, f64) {
        if self.swapped {
            pad.right_past(self.dead)
        } else {
            pad.left_past(self.dead)
        }
    }

    pub fn look(&self, pad: &shoal_app::Pad) -> (f64, f64) {
        if self.swapped {
            pad.left_past(self.dead)
        } else {
            pad.right_past(self.dead)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Radians a mouse count.
    pub turn: f64,
    /// Radians a second, the looking stick at its rim.
    pub stick_turn: f64,
    pub invert_y: bool,
    pub sticks: Sticks,
}

impl Default for Look {
    fn default() -> Self {
        Look::of(&GameSettings::default())
    }
}

impl Look {
    pub fn of(settings: &GameSettings) -> Look {
        Look {
            turn: settings.mouse_radians(),
            stick_turn: f64::from(settings.stick_deg_per_second).to_radians(),
            invert_y: settings.invert_y,
            sticks: Sticks::of(settings),
        }
    }

    /// `dy` counts down the screen.
    fn up(&self, dy: f64) -> f64 {
        let up = -dy * self.turn;
        if self.invert_y {
            -up
        } else {
            up
        }
    }

    /// The mouse's counts this frame, and the right stick's as counts; none while it is free.
    pub fn counts(&self, input: &shoal_app::Input, dt: f64) -> (f64, f64) {
        if !input.grabbed {
            return (0.0, 0.0);
        }
        let (x, y) = self.sticks.look(&input.pad);
        // Squared: fine near the middle, the whole rate at the rim.
        let rate = x.hypot(y) * self.stick_turn * dt / self.turn.max(1e-9);
        let (dx, dy) = input.mouse_delta;
        (dx + x * rate, dy + y * rate)
    }

    /// Mouse counts `dx` right, `dy` down; yaw round her up, kept to a turn.
    pub fn turned(&self, yaw: f64, pitch: f64, (dx, dy): (f64, f64)) -> (f64, f64) {
        (
            (yaw + dx * self.turn).rem_euclid(std::f64::consts::TAU),
            (pitch + self.up(dy)).clamp(-PITCH_LIMIT, PITCH_LIMIT),
        )
    }

    /// Shoal's yaw: round +Y from -Z.
    pub fn flown(&self, yaw: f32, pitch: f32, (dx, dy): (f64, f64)) -> (f32, f32) {
        (
            yaw - (dx * self.turn) as f32,
            (pitch + self.up(dy) as f32).clamp(-FLY_PITCH_LIMIT, FLY_PITCH_LIMIT),
        )
    }
}

/// The lens top to bottom, radians, of one `across` degrees wide (the setting's, as Unity's).
pub fn fov_y(across: f32, aspect: f32) -> f32 {
    2.0 * ((across * 0.5).to_radians().tan() / aspect.max(0.1)).atan()
}

/// Vsync and the frame cap.
pub fn pacing(settings: &GameSettings) -> (bool, Option<f64>) {
    let cap = (settings.max_fps > 0).then_some(settings.max_fps as f64);
    (settings.vsync, cap)
}

/// TAA (ADR 0037); Shoal keeps FXAA as its fallback.
pub fn antialias(settings: &GameSettings) -> Antialias {
    if graphics_quality::row(settings.preset()).antialias {
        Antialias::Taa
    } else {
        Antialias::Off
    }
}

/// The preset's screen-space indirect light (ADR 0036); GTAO stays at every preset.
pub fn indirect(settings: &GameSettings) -> IndirectSettings {
    use graphics_quality::{turns_off, Part, Preset};
    let preset = settings.preset();
    IndirectSettings {
        quality: match preset {
            Preset::Low => IndirectQuality::Low,
            Preset::Medium => IndirectQuality::Medium,
            Preset::High => IndirectQuality::High,
        },
        ao: true,
        reflections: !turns_off(preset, Part::Ssr),
        bounce: !turns_off(preset, Part::Ssgi),
        contact_shadows: !turns_off(preset, Part::ContactShadows),
        transparent_reflections: !turns_off(preset, Part::TransparentSsr),
    }
}

/// Fog as a volume (ADR 0035); without it the height fog is left (ADR 0063).
pub fn volumetrics(settings: &GameSettings) -> bool {
    use graphics_quality::{turns_off, Part};
    !turns_off(settings.preset(), Part::Volumetrics)
}

/// The 3D view's share of the window (ADR 0063); the HUD and menus stay at the window's.
pub fn render_scale(settings: &GameSettings) -> f32 {
    settings.render_scale()
}

/// The preset's cuts that live in the light, on the light as the sky made it, each frame.
pub fn cut(light: &mut Lighting, settings: &GameSettings) {
    use graphics_quality::{turns_off, Part};
    let preset = settings.preset();
    if turns_off(preset, Part::Bloom) {
        light.bloom_strength = 0.0;
    }
    if turns_off(preset, Part::VolumetricClouds) {
        light.cloud_cover = 0.0;
    }
}

/// No switch: the fog's volume keeps no history, so there is no reprojection to turn off.
#[cfg(test)]
const UNSWITCHED: [graphics_quality::Part; 1] =
    [graphics_quality::Part::ReprojectionForVolumetrics];

/// Degrees; the night's sun stands far under the horizon (`dusk::NIGHT_DEG`).
pub const SUN_LOWEST: f32 = -30.0;
pub const SUN_HIGHEST: f32 = 89.0;

/// Shoal's default over the time of day's own range; at night a hold on highlights (ADR 0095).
pub fn exposure(time: TimeOfDay, brightness: f32) -> Exposure {
    let (least, most) = match time {
        TimeOfDay::Night => dusk::NIGHT_EXPOSURE,
        TimeOfDay::Afternoon | TimeOfDay::Dusk => dusk::DAY_EXPOSURE,
    };
    // The player's stops move the limits and the hold too, or a frame at a limit would not move.
    let (least, most) = (least - brightness, most - brightness);
    match Exposure::default() {
        Exposure::Auto {
            compensation,
            speed_up,
            speed_down,
            ..
        } => Exposure::Auto {
            min_ev: least,
            max_ev: most,
            compensation: compensation + brightness,
            speed_up,
            speed_down,
            highlights: (time == TimeOfDay::Night).then_some(Highlights {
                share: dusk::NIGHT_HIGHLIGHTS.0,
                stops: dusk::NIGHT_HIGHLIGHTS.1 + brightness,
                most: dusk::NIGHT_HIGHLIGHTS.2,
            }),
        },
        Exposure::Fixed { ev100 } => Exposure::Fixed {
            ev100: ev100 - brightness,
        },
    }
}

pub fn grade(film: dusk::Film) -> Grade {
    Grade {
        slope: film.slope.into(),
        power: glam::Vec3::splat(film.power),
        saturation: film.saturation,
        ..Grade::NEUTRAL
    }
}

/// Her lamps partly taken for white, as an eye grown used to them does.
pub fn white_balance(sun_deg: f32) -> WhiteBalance {
    let (share, _, most, speed) = dusk::LAMPS_TAKEN_FOR_WHITE;
    WhiteBalance {
        share,
        spare: dusk::warmth_left(sun_deg),
        most,
        speed,
    }
}

/// ADR 0096.
pub fn local_exposure(local: Option<[(f32, f32, f32); 2]>) -> Option<LocalExposure> {
    let side = |(share, spare, most)| LocalSide { share, spare, most };
    local.map(|[lift, lower]| LocalExposure {
        lift: side(lift),
        lower: side(lower),
    })
}

/// Degrees: a shot's sun unless argued; the window's is the settings' time of day.
pub const PLAIN_SUN: f32 = 20.0;

/// The day's light until a sky is put on it (`Play::light_sky`), exposed as the day's.
pub fn plain_day(sun_deg: f32) -> Lighting {
    Lighting {
        local_exposure: local_exposure(Some(dusk::DAY_LOCAL_EXPOSURE)),
        white_balance: Some(white_balance(sun_deg)),
        ..Lighting::from_sun_elevation(sun_deg, 200.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    pub time: TimeOfDay,
    /// `--sun DEG`, over the time of day's.
    pub argued: Option<f32>,
    /// Degrees added by hand (`[` and `]`).
    pub nudge: f32,
}

impl Sun {
    pub fn new(time: TimeOfDay, argued: Option<f32>) -> Sun {
        Sun {
            time,
            argued,
            nudge: 0.0,
        }
    }

    /// Azimuth in degrees from her bow toward starboard; `end_tick` -1 for none.
    pub fn at(&self, tick: i32, end_tick: i32, length: Option<f64>) -> (f32, f32) {
        let sky = dusk::sky(self.time, tick, end_tick, length);
        let height = self.argued.unwrap_or(sky.sun_elevation_deg) + self.nudge;
        (height.clamp(SUN_LOWEST, SUN_HIGHEST), sky.sun_azimuth_deg)
    }

    pub fn lighting(&self, tick: i32, end_tick: i32, length: Option<f64>) -> (Lighting, f32) {
        let (height, azimuth) = self.at(tick, end_tick, length);
        let mut light = Lighting::from_sun_elevation(height, azimuth);
        let sky = dusk::sky(self.time, tick, end_tick, length);
        light.cloud_cover = sky.cloud_cover;
        if let Some(thickness) = sky.cloud_thickness {
            light.cloud_thickness = thickness;
        }
        light.purkinje = sky.purkinje;
        light.local_exposure = local_exposure(sky.local_exposure);
        light.white_balance = Some(white_balance(height));
        (light, height)
    }

    /// Kept within SUN_LOWEST..SUN_HIGHEST in all.
    pub fn nudge_by(&mut self, degrees: f32, tick: i32, end_tick: i32, length: Option<f64>) {
        let base = self.at(tick, end_tick, length).0 - self.nudge;
        self.nudge = (self.nudge + degrees).clamp(SUN_LOWEST - base, SUN_HIGHEST - base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_low_suns_gold_is_left_and_her_lamps_taken_for_white() {
        let spare = |deg| white_balance(deg).spare;
        assert_eq!(spare(dusk::HIGH_DEG), dusk::GOLD_LEFT);
        assert_eq!(spare(dusk::AFTERNOON_DEG), spare(dusk::NIGHT_DEG));
        assert!(spare(dusk::AFTERNOON_DEG) < spare(dusk::LOW_DEG));
    }

    #[test]
    fn the_players_brightness_moves_the_meter_its_limits_and_the_nights_hold_alike() {
        for time in [TimeOfDay::Afternoon, TimeOfDay::Dusk, TimeOfDay::Night] {
            assert_eq!(exposure(time, 0.0), exposure(time, -0.0), "none is none");
            let parts = |brightness| match exposure(time, brightness) {
                Exposure::Auto {
                    min_ev,
                    max_ev,
                    compensation,
                    highlights,
                    ..
                } => (min_ev, max_ev, compensation, highlights.map(|h| h.stops)),
                Exposure::Fixed { .. } => panic!("the game's exposure is metered"),
            };
            let (plain, lit) = (parts(0.0), parts(0.7));
            assert!((plain.0 - lit.0 - 0.7).abs() < 1e-6, "{time:?}: least");
            assert!((plain.1 - lit.1 - 0.7).abs() < 1e-6, "{time:?}: most");
            assert!((lit.2 - plain.2 - 0.7).abs() < 1e-6, "{time:?}: aim");
            match (plain.3, lit.3) {
                (Some(plain), Some(lit)) => assert!((lit - plain - 0.7).abs() < 1e-6),
                (None, None) => assert_ne!(time, TimeOfDay::Night),
                _ => panic!("{time:?}: the hold comes and goes with the brightness"),
            }
        }
    }

    #[test]
    fn the_sticks_walk_and_look_as_the_settings_say() {
        let mut input = shoal_app::Input::default();
        input.inject_sticks((0.3, 0.0), (0.0, -1.0));
        let plain = Sticks::of(&GameSettings::default());
        assert_eq!(plain.walk(&input.pad), input.pad.left(), "the engine's own");
        assert_eq!(plain.look(&input.pad), input.pad.right());
        assert!(plain.walk(&input.pad).0 > 0.0);
        let mine = Sticks::of(&GameSettings {
            stick_dead_zone: 0.4,
            swap_sticks: true,
            ..GameSettings::default()
        });
        assert_eq!(
            mine.look(&input.pad),
            (0.0, 0.0),
            "the left, inside its dead zone"
        );
        let (x, y) = mine.walk(&input.pad);
        assert!(
            x.abs() < 1e-9 && (y + 1.0).abs() < 1e-9,
            "the right walks: {x} {y}"
        );
    }

    #[test]
    fn the_lens_is_as_wide_as_the_setting_says_whatever_the_window() {
        for (across, aspect) in [
            (90.0f32, 16.0f32 / 9.0),
            (75.0, 16.0 / 10.0),
            (110.0, 21.0 / 9.0),
        ] {
            let tall = fov_y(across, aspect);
            let seen = 2.0 * ((tall * 0.5).tan() * aspect).atan();
            assert!(
                (seen.to_degrees() - across).abs() < 1e-3,
                "{across}: {seen}"
            );
        }
        assert!((fov_y(90.0, 16.0 / 9.0).to_degrees() - 58.72).abs() < 0.01);
    }

    #[test]
    fn the_mouse_turns_the_look_as_the_settings_say() {
        let mut settings = GameSettings {
            mouse_deg_per_pixel: 0.1,
            ..GameSettings::default()
        };
        let look = Look::of(&settings);
        let (yaw, pitch) = look.turned(0.0, 0.0, (100.0, 50.0));
        assert!((yaw - 10f64.to_radians()).abs() < 1e-6, "{yaw}");
        assert!(
            (pitch + 5f64.to_radians()).abs() < 1e-6,
            "down is down: {pitch}"
        );
        let (yaw, _) = look.turned(0.0, 0.0, (-100.0, 0.0));
        assert!(
            (yaw - (360f64 - 10.0).to_radians()).abs() < 1e-6,
            "kept to a turn"
        );

        settings.invert_y = true;
        settings.mouse_deg_per_pixel = 0.4;
        let inverted = Look::of(&settings);
        let (_, pitch) = inverted.turned(0.0, 0.0, (0.0, 50.0));
        assert!(
            (pitch - 20f64.to_radians()).abs() < 1e-6,
            "down is up: {pitch}"
        );
        let (_, pitch) = inverted.turned(0.0, 0.0, (0.0, 1e6));
        assert_eq!(pitch, PITCH_LIMIT);

        let (yaw, pitch) = look.flown(0.0, 0.0, (100.0, 50.0));
        assert!((yaw + 10f32.to_radians()).abs() < 1e-6);
        assert!((pitch + 5f32.to_radians()).abs() < 1e-6);
        let (_, pitch) = inverted.flown(0.0, 0.0, (0.0, 50.0));
        assert!((pitch - 20f32.to_radians()).abs() < 1e-6);

        // The right stick at its rim for a tenth of a second; half pushed, a quarter as fast.
        let mut input = shoal_app::Input::default();
        input.pad.push((0.0, 0.0), (1.0, 0.0));
        assert_eq!(look.counts(&input, 0.1), (0.0, 0.0), "the menus' stick");
        input.grabbed = true;
        let (yaw, pitch) = look.turned(0.0, 0.0, look.counts(&input, 0.1));
        assert!((yaw - 18f64.to_radians()).abs() < 1e-6, "{yaw}");
        assert_eq!(pitch, 0.0);
        input.pad.push((0.0, 0.0), (0.6, 0.0));
        let (yaw, _) = look.turned(0.0, 0.0, look.counts(&input, 0.1));
        assert!((yaw - 4.5f64.to_radians()).abs() < 1e-6, "{yaw}");

        // The defaults turn about as the game did before the settings did (0.0022 a count).
        assert!((Look::default().turn - 0.0022).abs() < 0.0002);
    }

    #[test]
    fn vsync_and_the_cap_are_the_settings() {
        let mut settings = GameSettings::default();
        assert_eq!(pacing(&settings), (true, None));
        settings.vsync = false;
        settings.max_fps = 144;
        assert_eq!(pacing(&settings), (false, Some(144.0)));
    }

    #[test]
    fn the_frame_is_anti_aliased_at_every_preset() {
        let mut settings = GameSettings::default();
        assert_eq!(antialias(&settings), Antialias::Taa);
        for quality in 0..graphics_quality::ROWS.len() as i32 {
            settings.quality = quality;
            assert_eq!(antialias(&settings), Antialias::Taa, "preset {quality}");
        }
    }

    #[test]
    fn the_indirect_light_follows_the_preset() {
        let mut settings = GameSettings::default();
        assert_eq!(
            indirect(&settings),
            IndirectSettings::default(),
            "High is all of it"
        );
        settings.quality = 0;
        let low = indirect(&settings);
        assert_eq!(low.quality, IndirectQuality::Low);
        assert!(low.ao && !low.reflections && !low.bounce && !low.contact_shadows);
        assert!(!low.transparent_reflections);
        settings.quality = 1;
        let medium = indirect(&settings);
        assert!(medium.ao && medium.reflections && !medium.bounce && !medium.contact_shadows);
        assert!(medium.transparent_reflections);
    }

    #[test]
    fn the_low_preset_has_no_fog_volume_and_half_the_view() {
        let mut settings = GameSettings::default();
        assert!(volumetrics(&settings));
        assert_eq!(
            render_scale(&settings),
            1.0,
            "High, automatic: the window's"
        );
        settings.quality = 1;
        assert!(volumetrics(&settings));
        assert_eq!(render_scale(&settings), 1.0);
        settings.quality = 0;
        assert!(!volumetrics(&settings));
        assert_eq!(render_scale(&settings), 0.5, "Low, automatic: half");
        settings.render_scale = 0.75;
        assert_eq!(render_scale(&settings), 0.75, "the one picked");
    }

    #[test]
    fn the_low_preset_has_no_bloom_and_no_clouds() {
        let lit = Lighting {
            cloud_cover: 0.4,
            ..Lighting::default()
        };
        let mut settings = GameSettings::default();
        let mut high = lit.clone();
        cut(&mut high, &settings);
        assert_eq!(high.bloom_strength, lit.bloom_strength);
        assert_eq!(high.cloud_cover, 0.4);
        settings.quality = 1;
        let mut medium = lit.clone();
        cut(&mut medium, &settings);
        assert_eq!(
            (medium.bloom_strength, medium.cloud_cover),
            (lit.bloom_strength, 0.4)
        );
        settings.quality = 0;
        let mut low = lit;
        cut(&mut low, &settings);
        assert_eq!((low.bloom_strength, low.cloud_cover), (0.0, 0.0));
    }

    #[test]
    fn every_part_low_turns_off_is_mapped_or_said_unswitched() {
        use graphics_quality::{Part, Preset};
        let mapped = [
            Part::Ssgi,
            Part::Ssr,
            Part::ContactShadows,
            Part::Bloom,
            Part::VolumetricClouds,
            Part::Volumetrics,
            Part::TransparentSsr,
        ];
        for part in graphics_quality::row(Preset::Low).off {
            assert!(
                mapped.contains(part) != UNSWITCHED.contains(part),
                "{part:?}: mapped or unswitched, not both"
            );
        }
    }

    #[test]
    fn the_time_of_day_is_the_suns_height_and_bearing() {
        let afternoon = Sun::new(TimeOfDay::Afternoon, None);
        let (height, azimuth) = afternoon.at(0, -1, None);
        assert_eq!(height, dusk::AFTERNOON_DEG);
        assert_eq!(
            azimuth,
            dusk::azimuth_of_bearing(dusk::AFTERNOON_BEARING_DEG)
        );
        assert_eq!(
            afternoon.at(9000, 9000, Some(269.0)),
            (height, azimuth),
            "it stands"
        );

        let dusk_sun = Sun::new(TimeOfDay::Dusk, None);
        let (low, bearing) = dusk_sun.at(0, 9000, Some(100.0));
        assert_eq!(low, dusk::HIGH_DEG);
        assert_eq!(bearing, dusk::azimuth_of_bearing(dusk::BEARING_DEG));
        let (lower, _) = dusk_sun.at(9000, 9000, Some(100.0));
        assert!(
            (lower - dusk::LOW_DEG).abs() < 0.2,
            "down as she goes: {lower}"
        );
        assert_eq!(
            dusk_sun.at(5000, -1, None).0,
            dusk::HIGH_DEG,
            "no end, no gloom"
        );

        let (noon, _) = afternoon.lighting(0, -1, None);
        let (evening, _) = dusk_sun.lighting(0, 9000, None);
        assert!(noon.sun_dir.y > 0.5 && evening.sun_dir.y < 0.1);
        assert!(noon.sun_color.length() > evening.sun_color.length());
        assert!(evening.sun_color.z < evening.sun_color.x * 0.8, "warm");
        assert_eq!(noon.cloud_cover, dusk::AFTERNOON_CLOUDS);
        assert!(
            evening.cloud_cover > noon.cloud_cover,
            "the dusk's sky closes in"
        );

        // The command line's height over the time's; the nudge on top, kept to the sky's.
        let mut argued = Sun::new(TimeOfDay::Dusk, Some(20.0));
        assert_eq!(argued.at(0, 9000, None).0, 20.0);
        argued.nudge_by(5.0, 0, 9000, None);
        assert_eq!(argued.at(0, 9000, None).0, 25.0);
        argued.nudge_by(500.0, 0, 9000, None);
        assert_eq!(argued.at(0, 9000, None).0, 89.0);
        argued.nudge_by(-500.0, 0, 9000, None);
        assert_eq!(argued.at(0, 9000, None).0, SUN_LOWEST);
    }

    #[test]
    fn the_night_is_its_own_sun_clouds_and_exposure() {
        let night = Sun::new(TimeOfDay::Night, None);
        let (height, _) = night.at(4000, 9000, Some(269.0));
        assert_eq!(height, dusk::NIGHT_DEG);
        let (light, _) = night.lighting(4000, 9000, Some(269.0));
        assert_eq!(light.sun_color, glam::Vec3::ZERO, "no sun");
        assert_eq!(light.cloud_cover, dusk::NIGHT_CLOUDS);
        assert_eq!(light.cloud_thickness, dusk::NIGHT_CLOUD_THICKNESS);
        assert_eq!(light.moon_lux, 0.0, "moonless");
        assert!(light.purkinje > 0.0);
        let (day, _) = Sun::new(TimeOfDay::Afternoon, None).lighting(0, -1, None);
        assert_eq!(day.purkinje, 0.0);
        assert_eq!(day.cloud_thickness, Lighting::default().cloud_thickness);

        match exposure(TimeOfDay::Night, 0.0) {
            Exposure::Auto {
                min_ev,
                max_ev,
                highlights,
                ..
            } => {
                assert_eq!((min_ev, max_ev), dusk::NIGHT_EXPOSURE);
                // Its highlights held, by no more than two stops: the dark beside them kept.
                let held = highlights.expect("the night's highlights held");
                assert_eq!((held.share, held.stops, held.most), dusk::NIGHT_HIGHLIGHTS);
                assert!(held.most > 0.0 && held.most <= 2.0 && held.share > 0.9);
            }
            fixed => panic!("{fixed:?}"),
        }
        let day = exposure(TimeOfDay::Afternoon, 0.0);
        assert_eq!(day, exposure(TimeOfDay::Dusk, 0.0));
        assert!(
            matches!(day, Exposure::Auto { min_ev, max_ev, highlights: None, .. }
                if (min_ev, max_ev) == dusk::DAY_EXPOSURE),
            "{day:?}"
        );
    }

    #[test]
    fn the_day_and_the_dusk_expose_their_regions_apart_and_the_night_only_its_lit_ones() {
        for time in [TimeOfDay::Afternoon, TimeOfDay::Dusk] {
            let (light, _) = Sun::new(time, None).lighting(0, 9000, None);
            let local = light.local_exposure.expect("the day's local exposure");
            let [lift, lower] = dusk::DAY_LOCAL_EXPOSURE;
            assert_eq!((local.lift.share, local.lift.spare, local.lift.most), lift);
            assert_eq!(
                (local.lower.share, local.lower.spare, local.lower.most),
                lower
            );
            // A hold four stops under keeps its dark; a room nine under is brought within five.
            assert!(local.stops(-4.0) <= 1.0);
            assert!(-9.0 + local.stops(-9.0) >= -5.0 && local.stops(8.0) <= -2.0);
        }
        // The night's dark is meant: nothing is lifted, however dark; what is lit is lowered.
        let (night, _) = Sun::new(TimeOfDay::Night, None).lighting(0, 9000, None);
        let local = night.local_exposure.expect("the night's local exposure");
        assert_eq!(local.stops(-12.0), 0.0);
        assert!(local.stops(8.0) <= -2.0 && local.stops(1.5) == 0.0);
        assert_eq!(local_exposure(None), None);
    }
}
