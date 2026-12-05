//! The beds' levels and the filters from where the ears are (the Unity game's AmbienceMix):
//! how far above the sea, how fast she settles, how enclosed the space round them is, and
//! whether they are under. Pure, so the mix is testable without a device.

/// The sea at the feet, and as quiet and dull as it gets `SEA_FAR_M` above it.
pub const SEA_NEAR_DB: f64 = -3.0;
/// See [`SEA_NEAR_DB`].
pub const SEA_FAR_DB: f64 = -16.0;
/// See [`SEA_NEAR_DB`].
pub const SEA_FAR_M: f64 = 14.0;
/// See [`SEA_NEAR_DB`].
pub const SEA_NEAR_HZ: f64 = 16000.0;
/// See [`SEA_NEAR_DB`].
pub const SEA_FAR_HZ: f64 = 1500.0;

/// The wind low over the water, and at its loudest `WIND_HIGH_M` above it.
pub const WIND_LOW_DB: f64 = -22.0;
/// See [`WIND_LOW_DB`].
pub const WIND_HIGH_DB: f64 = -9.0;
/// See [`WIND_LOW_DB`].
pub const WIND_HIGH_M: f64 = 12.0;

/// The sea rushing in at its loudest once she settles this fast, m/s…
pub const RUSH_FULL_RATE: f64 = 0.15;
/// …at this level…
pub const RUSH_FULL_DB: f64 = -2.0;
/// …fading to this share of it `SEA_FAR_M` above the water.
pub const RUSH_FAR_SHARE: f64 = 0.35;

/// The water rushing into the listener's own cell at its loudest once it rises this fast, m/s…
pub const CELL_RUSH_FULL_RATE: f64 = 0.25;
/// …and this much quieter heard from under it.
pub const CELL_RUSH_UNDER_DB: f64 = -6.0;

/// The water lapping round the listener's cell: none below `LAP_FROM_M` deep, `LAP_DB` from
/// `LAP_FULL_M` to `LAP_DEEP_FROM_M`, down to `LAP_DEEP_SHARE` of that by `LAP_DEEP_M`.
pub const LAP_DB: f64 = -10.0;
/// See [`LAP_DB`].
pub const LAP_FROM_M: f64 = 0.02;
/// See [`LAP_DB`].
pub const LAP_FULL_M: f64 = 0.3;
/// See [`LAP_DB`].
pub const LAP_DEEP_FROM_M: f64 = 1.2;
/// See [`LAP_DB`].
pub const LAP_DEEP_M: f64 = 3.0;
/// See [`LAP_DB`].
pub const LAP_DEEP_SHARE: f64 = 0.25;

/// Quieter than this is off.
pub const SILENT_DB: f64 = -60.0;

/// No filter.
pub const OPEN_HZ: f64 = 20000.0;
/// Fully enclosed, the outside is heard through the hull: muffled to this…
pub const ENCLOSED_HZ: f64 = 700.0;
/// …the wind down this much…
pub const ENCLOSED_WIND_DB: f64 = -18.0;
/// …and the room's reverb up to this (not mixed yet: shoal_audio has no reverb).
pub const ENCLOSED_WET: f64 = 0.35;

/// With the ears under the sea the outside is heard through the water…
pub const UNDER_HZ: f64 = 300.0;
/// …the wind all but gone.
pub const UNDER_WIND_DB: f64 = -30.0;
/// With the ears under, every cue is heard through the water too.
pub const UNDER_CUE_HZ: f64 = 500.0;

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// 0 at the water, 1 at `far` metres above it or higher.
fn height(above_sea: f64, far: f64) -> f64 {
    clamp01(above_sea / far)
}

/// From one frequency to another evenly in octaves, as the ear hears a cutoff move.
fn sweep(from: f64, to: f64, weight: f64) -> f64 {
    from * (to / from).powf(weight)
}

/// The sea's level so far above it.
pub fn sea_db(above_sea: f64) -> f64 {
    lerp(SEA_NEAR_DB, SEA_FAR_DB, height(above_sea, SEA_FAR_M))
}

/// The sea's cutoff so far above it.
pub fn sea_cutoff_hz(above_sea: f64) -> f64 {
    sweep(SEA_NEAR_HZ, SEA_FAR_HZ, height(above_sea, SEA_FAR_M))
}

/// The wind's level by height, how enclosed the ears are and whether they are under.
pub fn wind_db(above_sea: f64, enclosure: f64, under: bool) -> f64 {
    let open = lerp(WIND_LOW_DB, WIND_HIGH_DB, height(above_sea, WIND_HIGH_M));
    let ducked = open + ENCLOSED_WIND_DB * clamp01(enclosure);
    if under {
        ducked + UNDER_WIND_DB
    } else {
        ducked
    }
}

/// The sea rushing in, as fast as she settles (m/s).
pub fn rush_db(sink_rate: f64, above_sea: f64) -> f64 {
    let pace = clamp01(sink_rate / RUSH_FULL_RATE);
    let near = lerp(1.0, RUSH_FAR_SHARE, height(above_sea, SEA_FAR_M));
    (RUSH_FULL_DB + linear_to_db_f64(pace * near)).max(SILENT_DB)
}

/// The water climbing the listener's own cell (m/s); quieter with the ears under it.
pub fn cell_rush_db(rise: f64, ears_under: bool) -> f64 {
    if rise <= 0.0 {
        return SILENT_DB;
    }
    let pace = clamp01(rise / CELL_RUSH_FULL_RATE);
    (RUSH_FULL_DB + linear_to_db_f64(pace) + if ears_under { CELL_RUSH_UNDER_DB } else { 0.0 })
        .max(SILENT_DB)
}

/// The water lapping in the listener's cell, so many metres of it over the floor; silent
/// with the ears under it.
pub fn lap_level_db(depth: f64, ears_under: bool) -> f64 {
    if ears_under || depth <= LAP_FROM_M {
        return SILENT_DB;
    }
    let mut share = clamp01((depth - LAP_FROM_M) / (LAP_FULL_M - LAP_FROM_M));
    if depth > LAP_DEEP_FROM_M {
        let deep = clamp01((depth - LAP_DEEP_FROM_M) / (LAP_DEEP_M - LAP_DEEP_FROM_M));
        share = lerp(1.0, LAP_DEEP_SHARE, deep);
    }
    (LAP_DB + linear_to_db_f64(share)).max(SILENT_DB)
}

/// The cutoff of everything heard from outside, by enclosure, or under the sea.
pub fn outside_cutoff_hz(enclosure: f64, under: bool) -> f64 {
    if under {
        UNDER_HZ
    } else {
        sweep(OPEN_HZ, ENCLOSED_HZ, clamp01(enclosure))
    }
}

/// The cutoff of every cue, by whether the ears are under.
pub fn cue_cutoff_hz(under: bool) -> f64 {
    if under {
        UNDER_CUE_HZ
    } else {
        OPEN_HZ
    }
}

/// The room's reverb send by enclosure (kept for when the mixer has a reverb).
pub fn reverb_wet(enclosure: f64) -> f64 {
    ENCLOSED_WET * clamp01(enclosure)
}

fn linear_to_db_f64(gain: f64) -> f64 {
    if gain <= 0.0 {
        -1000.0
    } else {
        20.0 * gain.log10()
    }
}

/// A gain as decibels; silence as -1000.
pub fn linear_to_db(gain: f32) -> f32 {
    linear_to_db_f64(gain as f64) as f32
}

/// A level as a voice's gain: 0 at `SILENT_DB` and below (MatchAudio.Linear, without the
/// effects setting, which is the Sfx bus's volume here).
pub fn db_to_gain(db: f32) -> f32 {
    if db as f64 <= SILENT_DB {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}
