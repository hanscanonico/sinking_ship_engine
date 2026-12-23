//! The time of day and its sky (ADR 0042); presentation only: no sim or digest knows of it.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeOfDay {
    /// The look as it was tuned.
    #[default]
    Afternoon,
    /// The Godot game's: a low sun off her port bow.
    Dusk,
    Night,
}

/// In TimeOfDay's order, as the settings save them and --time= takes them.
pub const CODES: [&str; 3] = ["afternoon", "dusk", "night"];
pub const NAMES: [&str; 3] = ["Afternoon", "Dusk", "Night"];
const TIMES: [TimeOfDay; 3] = [TimeOfDay::Afternoon, TimeOfDay::Dusk, TimeOfDay::Night];

pub(crate) const GLOOM: f64 = 0.7;
pub(crate) const GLOOM_STEP: f64 = 1.0 / 48.0;

/// Degrees over the horizon as her sinking begins, and by its end.
pub const HIGH_DEG: f32 = 4.0;
pub const LOW_DEG: f32 = -1.5;

/// Degrees about the up, as Unity turned it: the sun off her port bow.
pub const BEARING_DEG: f32 = 140.0;

/// As SceneAuthoring set it (Unity's Euler 38°, 35°); SUN_LUX in lux.
pub const AFTERNOON_DEG: f32 = 38.0;
pub const AFTERNOON_BEARING_DEG: f32 = 35.0;
pub(crate) const SUN_LUX: f32 = 120_000.0;

/// Metres, for a ship up to HAZE_LENGTH; a longer one's is her length over HAZE_SPAN times.
pub(crate) const HAZE_METRES: f64 = 1600.0;
pub(crate) const HAZE_LENGTH: f64 = 72.0;
pub(crate) const HAZE_SPAN: f64 = 30.0;

/// SceneAuthoring's fog mean free path, in metres.
pub(crate) const AFTERNOON_HAZE: f64 = 9000.0;

/// Shoal's `Lighting::cloud_cover`, 0 clear to 1 overcast.
pub const AFTERNOON_CLOUDS: f32 = 0.4;
pub(crate) const DUSK_CLOUDS: (f32, f32) = (0.5, 0.65);

/// EV100: its top keeps her paint white in the sun, its foot opens on a room with its lamps out.
pub const DAY_EXPOSURE: (f32, f32) = (0.0, 13.6);

/// The sun at her clocks' 02:20 on 15 April 1912 (41.7° N, 49.9° W).
pub const NIGHT_DEG: f32 = -28.0;
pub(crate) const NIGHT_BEARING_DEG: f32 = 314.0;

/// EV100: the starlit sky reads blue-black, not a darkened day; her lamp-lit rooms still read.
pub const NIGHT_EXPOSURE: (f32, f32) = (-5.0, 8.0);

/// ADR 0095; stopping down more loses a seat in the dark beside a lamp-lit wall.
pub const NIGHT_HIGHLIGHTS: (f32, f32, f32) = (0.95, 3.5, 1.5);

/// ADR 0096: dark regions (a room from the deck), then bright ones (the day from a room).
pub const DAY_LOCAL_EXPOSURE: [(f32, f32, f32); 2] = [(0.75, 3.0, 5.0), (0.5, 2.0, 3.0)];

/// ADR 0097: its dark left as it is (ADR 0042), only what her lamps light lowered.
pub const NIGHT_LOCAL_EXPOSURE: [(f32, f32, f32); 2] = [(0.0, 0.0, 0.0), (0.5, 2.0, 3.0)];

/// The share of her lamps' cast an eye takes for white, the stops of warmth left, the most, 1/s.
pub const LAMPS_TAKEN_FOR_WHITE: (f32, f32, f32, f32) = (0.6, 0.7, 1.3, 1.0);
/// The stops of warmth left under a low sun, whose gold is no cast to take off.
pub const GOLD_LEFT: f32 = 1.7;

/// The stops of warmth an eye leaves, by the sun's degrees over the horizon.
pub fn warmth_left(sun_deg: f32) -> f32 {
    let high = (sun_deg - 8.0) / 12.0;
    let set = (-2.0 - sun_deg) / 6.0;
    let plain = LAMPS_TAKEN_FOR_WHITE.1;
    plain + (GOLD_LEFT - plain) * (1.0 - high.max(set).clamp(0.0, 1.0))
}

/// Few and thin (Shoal's `Lighting::cloud_thickness`, 16 by day), cutting out stars.
pub const NIGHT_CLOUDS: f32 = 0.12;
pub const NIGHT_CLOUD_THICKNESS: f32 = 5.0;

/// Shoal's `Lighting::purkinje`.
pub(crate) const NIGHT_PURKINJE: f32 = 0.5;

/// Lumens a metre of her length: the Titanic's 16 cp lamps, a tenth out through her glass.
pub const GLOW_LUMENS: f32 = 600.0;
/// Square metres of deck a metre of the Titanic carries: less floor glows less (ADR 0099).
pub const GLOW_FLOOR: f32 = 187.3;
/// Metres, about half her beam.
pub const GLOW_REACH: f32 = 8.0;

/// Shares of a night's sinking: the Titanic's lamps burned to about 0.98 of her 160 minutes.
pub(crate) const FAILING_FROM: f64 = 0.9;
pub(crate) const OUT_AT: f64 = 0.98;
pub(crate) const BROWNOUT: f32 = 0.5;
pub const DIP: f32 = 0.25;
pub(crate) const FLICKER_TICKS: i32 = 4;
pub(crate) const FLICKERS: f32 = 0.35;

pub fn parse(code: Option<&str>) -> Option<TimeOfDay> {
    let trimmed = code.unwrap_or("").trim();
    CODES
        .iter()
        .position(|c| c.eq_ignore_ascii_case(trimmed))
        .map(|index| TIMES[index])
}

pub fn code(time: TimeOfDay) -> &'static str {
    CODES[time as usize]
}

/// The square of the sinking's progress times GLOOM, in GLOOM_STEP steps (the Godot game's).
pub(crate) fn gloom_at(tick: i32, end_tick: i32) -> f64 {
    if end_tick <= 0 {
        return 0.0;
    }

    let progress = (tick as f64 / end_tick as f64).clamp(0.0, 1.0);
    // C#'s Math.Round: half to even.
    (GLOOM * progress * progress / GLOOM_STEP).round_ties_even() * GLOOM_STEP
}

pub(crate) fn sun_deg(gloom: f64) -> f32 {
    let share = (gloom / GLOOM).clamp(0.0, 1.0);
    (HIGH_DEG as f64 + ((LOW_DEG - HIGH_DEG) as f64 * share)) as f32
}

/// A function of the tick alone: 1 but at night, where her power fails at the end.
pub fn mains(time: TimeOfDay, tick: i32, end_tick: i32) -> f32 {
    if time != TimeOfDay::Night || end_tick <= 0 {
        return 1.0;
    }
    let progress = (tick as f64 / end_tick as f64).clamp(0.0, 1.0);
    if progress >= OUT_AT {
        return 0.0;
    }
    if progress <= FAILING_FROM {
        return 1.0;
    }
    let failing = ((progress - FAILING_FROM) / (OUT_AT - FAILING_FROM)) as f32;
    let sag = 1.0 - (1.0 - BROWNOUT) * failing * failing;
    if flicker_roll(tick.div_euclid(FLICKER_TICKS)) < FLICKERS * failing {
        sag * DIP
    } else {
        sag
    }
}

/// In [0, 1): an integer hash, the same on every machine.
fn flicker_roll(run: i32) -> f32 {
    let mut h = (run as u32).wrapping_mul(0x8da6_b343) ^ 0x2545_f491;
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

pub(crate) fn haze_for(length: f64) -> f64 {
    HAZE_METRES
        * if length <= HAZE_LENGTH {
            1.0
        } else {
            length / HAZE_SPAN
        }
}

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

/// Shoal's azimuth (from her bow, +X, toward starboard, +Z, toward the sun) of a Unity bearing.
pub fn azimuth_of_bearing(bearing_deg: f32) -> f32 {
    (bearing_deg + 180.0).rem_euclid(360.0)
}

/// Shoal's `Grade` in AgX's display space: a slope a channel, the contrast's power, saturation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Film {
    pub slope: [f32; 3],
    pub power: f32,
    pub saturation: f32,
}

/// AgX alone is a flat negative: each time of day printed on a film of its own.
pub const AFTERNOON_FILM: Film = Film {
    slope: [1.02, 1.0, 0.985],
    power: 1.16,
    saturation: 1.14,
};
pub const DUSK_FILM: Film = Film {
    slope: [1.0, 1.0, 1.0],
    power: 1.14,
    saturation: 1.08,
};
pub const NIGHT_FILM: Film = Film {
    slope: [1.06, 1.03, 1.02],
    power: 1.0,
    saturation: 1.0,
};

pub fn film(time: TimeOfDay) -> Film {
    match time {
        TimeOfDay::Afternoon => AFTERNOON_FILM,
        TimeOfDay::Dusk => DUSK_FILM,
        TimeOfDay::Night => NIGHT_FILM,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Degrees; the azimuth from her bow toward starboard (Shoal's).
    pub sun_elevation_deg: f32,
    pub sun_azimuth_deg: f32,
    pub sun_lux: f32,
    pub haze_metres: f64,
    pub exposure_ev100: (f32, f32),
    /// 0 clear to 1 overcast; a thickness of None is Shoal's own.
    pub cloud_cover: f32,
    pub cloud_thickness: Option<f32>,
    pub gloom: f64,
    pub purkinje: f32,
    pub local_exposure: Option<[(f32, f32, f32); 2]>,
}

/// SkyClock's; a `length` of None gives her haze as the afternoon's.
pub fn sky(time: TimeOfDay, tick: i32, end_tick: i32, length: Option<f64>) -> Sky {
    match time {
        TimeOfDay::Afternoon => Sky {
            sun_elevation_deg: AFTERNOON_DEG,
            sun_azimuth_deg: azimuth_of_bearing(AFTERNOON_BEARING_DEG),
            sun_lux: SUN_LUX,
            haze_metres: AFTERNOON_HAZE,
            exposure_ev100: DAY_EXPOSURE,
            cloud_cover: AFTERNOON_CLOUDS,
            cloud_thickness: None,
            gloom: 0.0,
            purkinje: 0.0,
            local_exposure: Some(DAY_LOCAL_EXPOSURE),
        },
        TimeOfDay::Dusk => {
            let gloom = gloom_at(tick, end_tick);
            Sky {
                sun_elevation_deg: sun_deg(gloom),
                sun_azimuth_deg: azimuth_of_bearing(BEARING_DEG),
                sun_lux: SUN_LUX,
                haze_metres: length.map_or(HAZE_METRES, haze_for),
                exposure_ev100: DAY_EXPOSURE,
                cloud_cover: DUSK_CLOUDS.0
                    + (DUSK_CLOUDS.1 - DUSK_CLOUDS.0) * (gloom / GLOOM).clamp(0.0, 1.0) as f32,
                cloud_thickness: None,
                gloom,
                purkinje: 0.0,
                local_exposure: Some(DAY_LOCAL_EXPOSURE),
            }
        }
        TimeOfDay::Night => Sky {
            sun_elevation_deg: NIGHT_DEG,
            sun_azimuth_deg: azimuth_of_bearing(NIGHT_BEARING_DEG),
            sun_lux: SUN_LUX,
            haze_metres: AFTERNOON_HAZE,
            exposure_ev100: NIGHT_EXPOSURE,
            cloud_cover: NIGHT_CLOUDS,
            cloud_thickness: Some(NIGHT_CLOUD_THICKNESS),
            gloom: 0.0,
            purkinje: NIGHT_PURKINJE,
            local_exposure: Some(NIGHT_LOCAL_EXPOSURE),
        },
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
        assert_eq!(parse(Some("night")), Some(TimeOfDay::Night));
        assert_eq!(parse(Some("midnight")), None);
        assert_eq!(parse(Some("")), None);
        assert_eq!(parse(None), None);
        for time in TIMES {
            assert_eq!(parse(Some(code(time))), Some(time));
        }
        assert_eq!(NAMES.len(), CODES.len());
    }

    #[test]
    fn the_night_is_moonless_and_dark_and_the_sun_far_under() {
        let night = sky(TimeOfDay::Night, 4500, 9000, Some(269.0));
        assert!(
            night.sun_elevation_deg < -18.0,
            "past astronomical twilight"
        );
        assert!(
            night.exposure_ev100.0 < DAY_EXPOSURE.0 - 4.0,
            "the eye opens far wider"
        );
        assert!(night.exposure_ev100.1 >= 6.4, "and her rooms still read");
        assert!(night.cloud_cover < AFTERNOON_CLOUDS, "few clouds");
        assert!(night.purkinje > 0.0);
        assert_eq!(night.gloom, 0.0);
        assert_eq!(code(TimeOfDay::Night), "night");
        assert_eq!(NAMES[TimeOfDay::Night as usize], "Night");
    }

    #[test]
    fn her_lamps_fail_at_the_end_of_a_night_and_never_by_day() {
        let end = 9000;
        for time in [TimeOfDay::Afternoon, TimeOfDay::Dusk] {
            for tick in (0..=end + 300).step_by(37) {
                assert_eq!(mains(time, tick, end), 1.0);
            }
        }
        let night = |tick| mains(TimeOfDay::Night, tick, end);
        let from = (end as f64 * FAILING_FROM) as i32;
        let out = (end as f64 * OUT_AT) as i32;
        assert_eq!(night(0), 1.0);
        assert_eq!(night(from - 1), 1.0);
        assert_eq!(night(out + 1), 0.0);
        assert_eq!(night(end + 500), 0.0, "out once she is gone");
        assert_eq!(mains(TimeOfDay::Night, 500, 0), 1.0, "no end, no failing");
        let failing: Vec<f32> = (from + 1..out).map(night).collect();
        assert!(failing.iter().all(|&m| m > 0.0 && m < 1.0));
        let dips = failing.iter().filter(|&&m| m < BROWNOUT).count();
        assert!(
            dips > 0 && dips < failing.len() / 2,
            "{dips} of {}",
            failing.len()
        );
        assert_eq!(
            failing,
            (from + 1..out).map(night).collect::<Vec<_>>(),
            "the same every run"
        );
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
            );
        };
    }

    #[test]
    fn the_haze_reaches_as_far_as_her_length_asks() {
        assert_eq!(haze_for(40.0), HAZE_METRES);
        assert_eq!(haze_for(HAZE_LENGTH), HAZE_METRES);
        assert!((haze_for(269.0) - HAZE_METRES * 269.0 / HAZE_SPAN).abs() < 1e-9);
    }

    /// Toward her bow (+X) and to port (−Z).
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
