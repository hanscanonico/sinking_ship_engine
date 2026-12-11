//! The settings as the window applies them: the look, the time of day's sun, vsync and the frame
//! cap, anti-aliasing, indirect light, the preset's light cuts and fog, the render scale. Pure,
//! so the tests hold the mappings; the volumes are `audio::bus_volumes`, the keys `bindings`.

use drawing::dusk::{self, TimeOfDay};
use drawing::graphics_quality;
use shell::GameSettings;
use shoal_render::{
    Antialias, Exposure, Highlights, IndirectQuality, IndirectSettings, Lighting, LocalExposure,
    LocalSide,
};

use crate::match_loop::PITCH_LIMIT;

/// How far the free camera may look up or down, radians.
pub const FLY_PITCH_LIMIT: f32 = 1.5;

/// The mouse's look as the settings have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Radians the view turns a mouse count.
    pub turn: f64,
    /// The mouse's up is the view's down.
    pub invert_y: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look::of(&GameSettings::default())
    }
}

impl Look {
    /// The look of the settings.
    pub fn of(settings: &GameSettings) -> Look {
        Look {
            turn: settings.mouse_radians(),
            invert_y: settings.invert_y,
        }
    }

    /// How far up the view turns for the mouse moved `dy` counts down the screen.
    fn up(&self, dy: f64) -> f64 {
        let up = -dy * self.turn;
        if self.invert_y {
            -up
        } else {
            up
        }
    }

    /// The seat's look turned by the mouse moved (`dx` right, `dy` down, counts): its yaw
    /// (round her up, radians, kept to a turn) and its pitch (kept to [`PITCH_LIMIT`]).
    pub fn turned(&self, yaw: f64, pitch: f64, (dx, dy): (f64, f64)) -> (f64, f64) {
        (
            (yaw + dx * self.turn).rem_euclid(std::f64::consts::TAU),
            (pitch + self.up(dy)).clamp(-PITCH_LIMIT, PITCH_LIMIT),
        )
    }

    /// The free camera's yaw and pitch (Shoal's: yaw round +Y from -Z) turned by the mouse.
    pub fn flown(&self, yaw: f32, pitch: f32, (dx, dy): (f64, f64)) -> (f32, f32) {
        (
            yaw - (dx * self.turn) as f32,
            (pitch + self.up(dy) as f32).clamp(-FLY_PITCH_LIMIT, FLY_PITCH_LIMIT),
        )
    }
}

/// Vsync, and the frame cap (`None` for none), as the settings have them.
pub fn pacing(settings: &GameSettings) -> (bool, Option<f64>) {
    let cap = (settings.max_fps > 0).then_some(settings.max_fps as f64);
    (settings.vsync, cap)
}

/// The anti-aliasing of the settings' graphics preset: TAA (ADR 0037); Shoal keeps FXAA as
/// its fallback.
pub fn antialias(settings: &GameSettings) -> Antialias {
    if graphics_quality::row(settings.preset()).antialias {
        Antialias::Taa
    } else {
        Antialias::Off
    }
}

/// The screen-space indirect light of the settings' graphics preset (ADR 0036): its cost the
/// preset's, and the parts the preset turns off off (`Ssgi` the bounce, `Ssr` the reflections,
/// `TransparentSsr` water's, `ContactShadows` the contact shadows). GTAO stays at every preset.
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

/// Whether the fog is drawn as a volume (ADR 0035), lit by the shadowed sun, the lamps and her
/// glow: not where the preset turns `Volumetrics` off, which leaves the height fog (ADR 0063).
pub fn volumetrics(settings: &GameSettings) -> bool {
    use graphics_quality::{turns_off, Part};
    !turns_off(settings.preset(), Part::Volumetrics)
}

/// The share of the window's size the 3D view is drawn at (ADR 0063): the one picked, else the
/// preset's (Low's half). The HUD and the menus stay at the window's.
pub fn render_scale(settings: &GameSettings) -> f32 {
    settings.render_scale()
}

/// The parts of the look the settings' graphics preset turns off that live in the light:
/// `Bloom` its glow (to nothing), `VolumetricClouds` the cloud layer (a clear sky; the sky's
/// and the sea's shaders then skip it). On the light as the sky made it, each frame.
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

/// The parts a preset may turn off that the renderer has no switch for: the fog's volume keeps
/// no history, so there is no reprojection to turn off.
#[cfg(test)]
const UNSWITCHED: [graphics_quality::Part; 1] =
    [graphics_quality::Part::ReprojectionForVolumetrics];

/// The lowest and highest the sun is drawn, in degrees: the night's sun stands far under the
/// horizon (`dusk::NIGHT_DEG`).
pub const SUN_LOWEST: f32 = -30.0;
pub const SUN_HIGHEST: f32 = 89.0;

/// The camera's exposure in a time of day: the night's own range and its hold on its
/// highlights (`dusk::NIGHT_EXPOSURE`, `NIGHT_HIGHLIGHTS`: ADR 0042, 0095), metered as the
/// default's otherwise; by day and at dusk Shoal's default.
pub fn exposure(time: TimeOfDay) -> Exposure {
    match (time, Exposure::default()) {
        (
            TimeOfDay::Night,
            Exposure::Auto {
                compensation,
                speed_up,
                speed_down,
                ..
            },
        ) => Exposure::Auto {
            min_ev: dusk::NIGHT_EXPOSURE.0,
            max_ev: dusk::NIGHT_EXPOSURE.1,
            compensation,
            speed_up,
            speed_down,
            highlights: Some(Highlights {
                share: dusk::NIGHT_HIGHLIGHTS.0,
                stops: dusk::NIGHT_HIGHLIGHTS.1,
                most: dusk::NIGHT_HIGHLIGHTS.2,
            }),
        },
        (_, default) => default,
    }
}

/// A sky's local exposure (`dusk::Sky::local_exposure`, ADR 0096) as Shoal's light takes it.
pub fn local_exposure(local: Option<[(f32, f32, f32); 2]>) -> Option<LocalExposure> {
    let side = |(share, spare, most)| LocalSide { share, spare, most };
    local.map(|[lift, lower]| LocalExposure {
        lift: side(lift),
        lower: side(lower),
    })
}

/// The sun of the time of day (`drawing::dusk::sky`), or of `--sun`; nudged by hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// The time of day the settings name.
    pub time: TimeOfDay,
    /// A height argued on the command line (`--sun DEG`), over the time of day's.
    pub argued: Option<f32>,
    /// Degrees added by hand (`[` and `]`).
    pub nudge: f32,
}

impl Sun {
    /// The sun of the time of day, or of the height argued.
    pub fn new(time: TimeOfDay, argued: Option<f32>) -> Sun {
        Sun {
            time,
            argued,
            nudge: 0.0,
        }
    }

    /// The sun's height and azimuth (Shoal's: degrees from her bow toward starboard) at a tick
    /// of a sinking that ends at `end_tick` (none: -1), for a ship so long. The dusk's sun goes
    /// down as her sinking comes on; the afternoon's stands still.
    pub fn at(&self, tick: i32, end_tick: i32, length: Option<f64>) -> (f32, f32) {
        let sky = dusk::sky(self.time, tick, end_tick, length);
        let height = self.argued.unwrap_or(sky.sun_elevation_deg) + self.nudge;
        (height.clamp(SUN_LOWEST, SUN_HIGHEST), sky.sun_azimuth_deg)
    }

    /// Shoal's light for the sun at a tick (see [`Sun::at`]) under the time of day's clouds,
    /// with the eye's rods as its dark asks, and the sun's height.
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
        (light, height)
    }

    /// Nudges the sun up (or down, for a negative) by so many degrees, kept within the
    /// heights the sky draws (SUN_LOWEST…SUN_HIGHEST in all).
    pub fn nudge_by(&mut self, degrees: f32, tick: i32, end_tick: i32, length: Option<f64>) {
        let base = self.at(tick, end_tick, length).0 - self.nudge;
        self.nudge = (self.nudge + degrees).clamp(SUN_LOWEST - base, SUN_HIGHEST - base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        // The free camera turns alike, in Shoal's frame.
        let (yaw, pitch) = look.flown(0.0, 0.0, (100.0, 50.0));
        assert!((yaw + 10f32.to_radians()).abs() < 1e-6);
        assert!((pitch + 5f32.to_radians()).abs() < 1e-6);
        let (_, pitch) = inverted.flown(0.0, 0.0, (0.0, 50.0));
        assert!((pitch - 20f32.to_radians()).abs() < 1e-6);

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

    /// Every part a preset governs is mapped (`indirect`, `cut`, `volumetrics`) or said to have
    /// no switch.
    #[test]
    fn every_governed_part_is_mapped_or_said_unswitched() {
        use graphics_quality::Part;
        let mapped = [
            Part::Ssgi,
            Part::Ssr,
            Part::ContactShadows,
            Part::Bloom,
            Part::VolumetricClouds,
            Part::Volumetrics,
            Part::TransparentSsr,
        ];
        for part in graphics_quality::governed() {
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

        // The light follows: the afternoon's sun high and bright, the dusk's low and red.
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

        match exposure(TimeOfDay::Night) {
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
        assert_eq!(exposure(TimeOfDay::Afternoon), Exposure::default());
        assert_eq!(exposure(TimeOfDay::Dusk), Exposure::default());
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
            // A lamp-lit hold four stops under grey keeps its dark; a room nine under, seen
            // from the sunlit deck, is brought within five, and the day eight over lowered.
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
