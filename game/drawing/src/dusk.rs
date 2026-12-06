//! The time of day and its sky (Unity's `TimeOfDay`, `Dusk` and `SkyClock`; the Godot game's
//! SeaAndSky and dusk.gdshaderinc): which time of day a run plays in, how far its gloom has come
//! at a tick of the sinking, where the sun stands for it, and how far her haze reaches for her
//! length. The sky is physically based, so the dusk is the sun itself, low off her port bow, and
//! its gloom is that sun going down: the atmosphere reddens and dims its light, the sky and the
//! sea, and the eye opens toward the dark no further than the dusk's exposure lets it. Read off
//! the schedule's progress, presentation only (D5): no sim, snapshot or digest knows of it.
//!
//! **Client glue.** Each frame, `sky(time, tick, end_tick, her_length)` (her length from
//! `length_of(layout)`, once): build Shoal's `Lighting::from_sun_elevation(sun_elevation_deg,
//! sun_azimuth_deg)`, set its fog from `haze_metres` (HDRP's mean free path: an extinction of
//! about `1 / haze_metres` per metre) and clamp the open air's automatic exposure to
//! `exposure_ev100` (ADR 0002). The time is `chosen(--time=, capture, settings)`.

/// The light a match is played in: the afternoon's high sun, or the Godot game's dusk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeOfDay {
    /// A clear afternoon's sun, high astern of her to port: the look as it was tuned.
    #[default]
    Afternoon,
    /// The Godot game's: a low sun off her port bow, its haze, dimming as she goes down.
    Dusk,
}

/// The times of day by the names the settings save and --time= takes, and as the menus say
/// them, in TimeOfDay's order.
pub const CODES: [&str; 2] = ["afternoon", "dusk"];
pub const NAMES: [&str; 2] = ["Afternoon", "Dusk"];
const TIMES: [TimeOfDay; 2] = [TimeOfDay::Afternoon, TimeOfDay::Dusk];

/// The gloom by the sinking's end, and the steps it takes there.
pub const GLOOM: f64 = 0.7;
pub const GLOOM_STEP: f64 = 1.0 / 48.0;

/// The sun's height over the horizon as her sinking begins, and by its end, in degrees.
pub const HIGH_DEG: f32 = 4.0;
pub const LOW_DEG: f32 = -1.5;

/// The dusk sun's bearing as Unity turned it, degrees about the up: its light running aft and to
/// starboard, so it stands off her port bow.
pub const BEARING_DEG: f32 = 140.0;

/// The afternoon's sun as SceneAuthoring set it (Unity's Euler 38°, 35°) and how bright, in lux.
pub const AFTERNOON_DEG: f32 = 38.0;
pub const AFTERNOON_BEARING_DEG: f32 = 35.0;
pub const SUN_LUX: f32 = 120_000.0;

/// How far the dusk's haze takes to swallow most of what it lies over, in metres, for a ship no
/// longer than HAZE_LENGTH; a longer ship's reaches her length over HAZE_SPAN times as far.
pub const HAZE_METRES: f64 = 1600.0;
pub const HAZE_LENGTH: f64 = 72.0;
pub const HAZE_SPAN: f64 = 30.0;

/// The afternoon's haze (SceneAuthoring's fog mean free path), in metres.
pub const AFTERNOON_HAZE: f64 = 9000.0;

/// How much of the sky the clouds cover (Shoal's `Lighting::cloud_cover`, 0 clear to 1
/// overcast): the afternoon's scattered fair-weather cumulus of a cold North Atlantic sky, and
/// the dusk's more of them, closing in as the light goes.
pub const AFTERNOON_CLOUDS: f32 = 0.4;
pub const DUSK_CLOUDS: (f32, f32) = (0.5, 0.65);

/// The open air's exposure limits, EV100, in the afternoon and at dusk (SceneAuthoring's
/// volumes); and the indoors' (MatchView lays it over as far as the eye is inside her).
pub const AFTERNOON_EXPOSURE: (f32, f32) = (11.8, 13.4);
pub const DUSK_EXPOSURE: (f32, f32) = (9.0, 13.4);
pub const INDOORS_EXPOSURE: (f32, f32) = (4.4, 11.5);

/// A time of day by its code, any case, or None: --time=dusk.
pub fn parse(code: Option<&str>) -> Option<TimeOfDay> {
    let trimmed = code.unwrap_or("").trim();
    CODES
        .iter()
        .position(|c| c.eq_ignore_ascii_case(trimmed))
        .map(|index| TIMES[index])
}

/// The code a time of day is saved and argued by.
pub fn code(time: TimeOfDay) -> &'static str {
    CODES[time as usize]
}

/// The time a run plays in: the command line's when it names one, else the afternoon for a
/// capture, else the player's setting, else the afternoon.
pub fn chosen(argued: &str, capture: bool, saved: &str) -> TimeOfDay {
    parse(Some(argued)).unwrap_or(if capture {
        TimeOfDay::Afternoon
    } else {
        parse(Some(saved)).unwrap_or(TimeOfDay::Afternoon)
    })
}

/// The gloom at a tick of a sinking that ends at end_tick: the square of its progress times
/// GLOOM, in GLOOM_STEP steps; none where the sinking has no end.
pub fn gloom_at(tick: i32, end_tick: i32) -> f64 {
    if end_tick <= 0 {
        return 0.0;
    }

    let progress = (tick as f64 / end_tick as f64).clamp(0.0, 1.0);
    // C#'s Math.Round: half to even.
    (GLOOM * progress * progress / GLOOM_STEP).round_ties_even() * GLOOM_STEP
}

/// The sun's height over the horizon at a gloom, in degrees.
pub fn sun_deg(gloom: f64) -> f32 {
    let share = (gloom / GLOOM).clamp(0.0, 1.0);
    (HIGH_DEG as f64 + ((LOW_DEG - HIGH_DEG) as f64 * share)) as f32
}

/// How far the haze reaches over a ship this long, in metres.
pub fn haze_for(length: f64) -> f64 {
    HAZE_METRES
        * if length <= HAZE_LENGTH {
            1.0
        } else {
            length / HAZE_SPAN
        }
}

/// Her length from the floors her data has: her decks' aft end to their fore end; None for none.
pub fn length_of(layout: &sim::ship_layout::ShipLayout) -> Option<f64> {
    let aft = layout
        .platforms
        .iter()
        .map(|p| p.area.position.x)
        .fold(f64::MAX, f64::min);
    let fore = layout
        .platforms
        .iter()
        .map(|p| p.area.end().x)
        .fold(f64::MIN, f64::max);
    (fore > aft).then_some(fore - aft)
}

/// Shoal's sun azimuth (degrees round from her bow, +X, toward starboard, +Z: the way toward the
/// sun) for a Unity light turned so many degrees about the up, its light running along it.
pub fn azimuth_of_bearing(bearing_deg: f32) -> f32 {
    (bearing_deg + 180.0).rem_euclid(360.0)
}

/// The sky a match is seen under at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// The sun's height over the horizon and its azimuth (Shoal's: from her bow toward
    /// starboard), in degrees; its illuminance at its height, lux.
    pub sun_elevation_deg: f32,
    pub sun_azimuth_deg: f32,
    pub sun_lux: f32,
    /// How far the haze takes to swallow most of what it lies over, metres.
    pub haze_metres: f64,
    /// The open air's automatic exposure limits, EV100.
    pub exposure_ev100: (f32, f32),
    /// How much of the sky the clouds cover, 0 clear to 1 overcast.
    pub cloud_cover: f32,
    /// The gloom (0 in the afternoon).
    pub gloom: f64,
}

/// The sky at a tick of a sinking ending at end_tick, for a ship so long (None: her haze as the
/// afternoon's) — SkyClock's: the afternoon's sun as SceneAuthoring set it, or the dusk's sun low
/// off her port bow lowering as the gloom comes.
pub fn sky(time: TimeOfDay, tick: i32, end_tick: i32, length: Option<f64>) -> Sky {
    match time {
        TimeOfDay::Afternoon => Sky {
            sun_elevation_deg: AFTERNOON_DEG,
            sun_azimuth_deg: azimuth_of_bearing(AFTERNOON_BEARING_DEG),
            sun_lux: SUN_LUX,
            haze_metres: AFTERNOON_HAZE,
            exposure_ev100: AFTERNOON_EXPOSURE,
            cloud_cover: AFTERNOON_CLOUDS,
            gloom: 0.0,
        },
        TimeOfDay::Dusk => {
            let gloom = gloom_at(tick, end_tick);
            Sky {
                sun_elevation_deg: sun_deg(gloom),
                sun_azimuth_deg: azimuth_of_bearing(BEARING_DEG),
                sun_lux: SUN_LUX,
                haze_metres: length.map_or(HAZE_METRES, haze_for),
                exposure_ev100: DUSK_EXPOSURE,
                cloud_cover: DUSK_CLOUDS.0
                    + (DUSK_CLOUDS.1 - DUSK_CLOUDS.0) * (gloom / GLOOM).clamp(0.0, 1.0) as f32,
                gloom,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_by_its_code_any_case() {
        assert_eq!(parse(Some("dusk")), Some(TimeOfDay::Dusk));
        assert_eq!(parse(Some(" Dusk ")), Some(TimeOfDay::Dusk));
        assert_eq!(parse(Some("AFTERNOON")), Some(TimeOfDay::Afternoon));
        assert_eq!(parse(Some("night")), None);
        assert_eq!(parse(Some("")), None);
        assert_eq!(parse(None), None);
        for time in TIMES {
            assert_eq!(parse(Some(code(time))), Some(time));
        }
        assert_eq!(NAMES.len(), CODES.len());
    }

    #[test]
    fn the_command_line_rules_then_a_capture_then_the_settings() {
        assert_eq!(chosen("dusk", true, "afternoon"), TimeOfDay::Dusk);
        assert_eq!(chosen("afternoon", false, "dusk"), TimeOfDay::Afternoon);
        assert_eq!(chosen("", true, "dusk"), TimeOfDay::Afternoon);
        assert_eq!(chosen("", false, "dusk"), TimeOfDay::Dusk);
        assert_eq!(chosen("noon", false, "dusk"), TimeOfDay::Dusk);
        assert_eq!(chosen("", false, "nonsense"), TimeOfDay::Afternoon);
    }

    #[test]
    fn the_gloom_is_the_godot_games_from_the_sinkings_progress() {
        assert_eq!(gloom_at(0, 9000), 0.0);
        let whole = 34.0 * GLOOM_STEP;
        assert!(
            (gloom_at(9000, 9000) - whole).abs() < 1e-12,
            "Godot snaps 33.6 steps to 34"
        );
        assert!(
            (gloom_at(20000, 9000) - whole).abs() < 1e-12,
            "held once she is gone"
        );
        assert_eq!(gloom_at(-5, 9000), 0.0);
        assert!((gloom_at(4500, 9000) - GLOOM_STEP * 8.0).abs() < 1e-12);
        assert_eq!(gloom_at(500, 0), 0.0);
        assert_eq!(gloom_at(500, -1), 0.0);
        let mut last = 0.0;
        for tick in (0..=9000).step_by(30) {
            let gloom = gloom_at(tick, 9000);
            assert!(gloom >= last, "it only deepens");
            let steps = gloom / GLOOM_STEP;
            assert!((steps - steps.round()).abs() < 1e-9, "in whole steps");
            last = gloom;
        }
    }

    #[test]
    fn the_sun_goes_down_with_the_gloom() {
        assert_eq!(sun_deg(0.0), HIGH_DEG);
        assert!((sun_deg(GLOOM) - LOW_DEG).abs() < 1e-5);
        assert!((sun_deg(5.0) - LOW_DEG).abs() < 1e-5);
        assert!((sun_deg(GLOOM * 0.5) - (HIGH_DEG + LOW_DEG) * 0.5).abs() < 1e-5);
        const { assert!(HIGH_DEG > 0.0, "she is struck in the sunset, not after it") };
        const {
            assert!(
                LOW_DEG < 0.0 && LOW_DEG > -6.0,
                "and goes down in its twilight"
            )
        };
    }

    #[test]
    fn the_haze_reaches_as_far_as_her_length_asks() {
        assert_eq!(haze_for(40.0), HAZE_METRES);
        assert_eq!(haze_for(HAZE_LENGTH), HAZE_METRES);
        assert!((haze_for(269.0) - HAZE_METRES * 269.0 / HAZE_SPAN).abs() < 1e-9);
    }

    /// The dusk's sun stands off her port bow: toward her bow (+X) and to port (−Z).
    #[test]
    fn the_dusk_sun_stands_off_her_port_bow() {
        let at = sky(TimeOfDay::Dusk, 0, 9000, Some(100.0));
        let a = at.sun_azimuth_deg.to_radians();
        assert!(a.cos() > 0.5 && a.sin() < -0.5, "{}", at.sun_azimuth_deg);
        assert_eq!(at.sun_elevation_deg, HIGH_DEG);
        assert_eq!(at.haze_metres, haze_for(100.0));
        let noon = sky(TimeOfDay::Afternoon, 4500, 9000, None);
        assert_eq!(noon.sun_elevation_deg, AFTERNOON_DEG);
        let a = noon.sun_azimuth_deg.to_radians();
        assert!(a.cos() < 0.0 && a.sin() < 0.0, "high astern of her to port");
    }
}
