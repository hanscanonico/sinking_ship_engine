//! The Unity game's AmbienceMix. The sea is as quiet and dull as it gets `SEA_FAR_M` above it.

pub const SEA_NEAR_DB: f64 = -6.0;
pub const SEA_FAR_DB: f64 = -18.0;
pub const SEA_FAR_M: f64 = 14.0;
pub const SEA_NEAR_HZ: f64 = 16000.0;
pub const SEA_FAR_HZ: f64 = 1500.0;

/// The wind low over the water, and at its loudest `WIND_HIGH_M` above it.
pub const WIND_LOW_DB: f64 = -24.0;
pub const WIND_HIGH_DB: f64 = -11.0;
pub const WIND_HIGH_M: f64 = 12.0;

/// The sea rushing in at its loudest once she settles this fast, m/s…
pub const RUSH_FULL_RATE: f64 = 0.15;
/// …at this level…
pub const RUSH_FULL_DB: f64 = -5.0;
/// …fading to this share of it `SEA_FAR_M` above the water.
pub const RUSH_FAR_SHARE: f64 = 0.35;

/// The water rushing into the listener's own cell at its loudest once it rises this fast, m/s…
pub const CELL_RUSH_FULL_RATE: f64 = 0.25;
/// …and this much quieter heard from under it.
pub const CELL_RUSH_UNDER_DB: f64 = -6.0;

/// None below `LAP_FROM_M`, full to `LAP_DEEP_FROM_M`, `LAP_DEEP_SHARE` of it by `LAP_DEEP_M`.
pub const LAP_DB: f64 = -12.0;
pub const LAP_FROM_M: f64 = 0.02;
pub const LAP_FULL_M: f64 = 0.3;
pub const LAP_DEEP_FROM_M: f64 = 1.2;
pub const LAP_DEEP_M: f64 = 3.0;
pub const LAP_DEEP_SHARE: f64 = 0.25;

/// Her insides at rest, deep in her.
pub const HULL_DB: f64 = -20.0;
/// The water round the ears themselves.
pub const UNDER_DB: f64 = -12.0;

/// Quieter than this is off.
pub const SILENT_DB: f64 = -60.0;

pub const OPEN_HZ: f64 = 20000.0;
/// Fully enclosed, the outside is heard through the hull: muffled to this…
pub const ENCLOSED_HZ: f64 = 700.0;
/// …the wind down this much…
pub const ENCLOSED_WIND_DB: f64 = -18.0;
/// …and the sea this much, which her plating carries better.
pub const ENCLOSED_SEA_DB: f64 = -9.0;

/// With the ears under the sea the outside is heard through the water…
pub const UNDER_HZ: f64 = 300.0;
/// …the wind all but gone.
pub const UNDER_WIND_DB: f64 = -30.0;
pub const UNDER_CUE_HZ: f64 = 500.0;
/// All that ears a room has burst beside still hear.
pub const STUNNED_HZ: f64 = 800.0;

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn height(above_sea: f64, far: f64) -> f64 {
    clamp01(above_sea / far)
}

/// Evenly in octaves, as the ear hears a cutoff move.
fn sweep(from: f64, to: f64, weight: f64) -> f64 {
    from * (to / from).powf(weight)
}

pub fn sea_db(above_sea: f64) -> f64 {
    lerp(SEA_NEAR_DB, SEA_FAR_DB, height(above_sea, SEA_FAR_M))
}

pub fn sea_cutoff_hz(above_sea: f64) -> f64 {
    sweep(SEA_NEAR_HZ, SEA_FAR_HZ, height(above_sea, SEA_FAR_M))
}

pub fn wind_db(above_sea: f64, enclosure: f64, under: bool) -> f64 {
    let open = lerp(WIND_LOW_DB, WIND_HIGH_DB, height(above_sea, WIND_HIGH_M));
    let ducked = open + ENCLOSED_WIND_DB * clamp01(enclosure);
    if under {
        ducked + UNDER_WIND_DB
    } else {
        ducked
    }
}

/// `sink_rate` in m/s.
pub fn rush_db(sink_rate: f64, above_sea: f64) -> f64 {
    let pace = clamp01(sink_rate / RUSH_FULL_RATE);
    let near = lerp(1.0, RUSH_FAR_SHARE, height(above_sea, SEA_FAR_M));
    (RUSH_FULL_DB + linear_to_db_f64(pace * near)).max(SILENT_DB)
}

/// `rise` in m/s.
pub fn cell_rush_db(rise: f64, ears_under: bool) -> f64 {
    if rise <= 0.0 {
        return SILENT_DB;
    }
    let pace = clamp01(rise / CELL_RUSH_FULL_RATE);
    (RUSH_FULL_DB + linear_to_db_f64(pace) + if ears_under { CELL_RUSH_UNDER_DB } else { 0.0 })
        .max(SILENT_DB)
}

/// `depth`: metres of water over the floor.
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

pub fn hull_db(enclosure: f64, under: bool) -> f64 {
    if under {
        return SILENT_DB;
    }
    (HULL_DB + linear_to_db_f64(clamp01(enclosure))).max(SILENT_DB)
}

pub fn under_db(under: bool) -> f64 {
    if under {
        UNDER_DB
    } else {
        SILENT_DB
    }
}

pub fn outside_cutoff_hz(enclosure: f64, under: bool) -> f64 {
    if under {
        UNDER_HZ
    } else {
        sweep(OPEN_HZ, ENCLOSED_HZ, clamp01(enclosure))
    }
}

/// `stunned`: 0 to 1, by a blast close by.
pub fn cue_cutoff_hz(under: bool, stunned: f64) -> f64 {
    let dulled = sweep(OPEN_HZ, STUNNED_HZ, clamp01(stunned));
    if under {
        UNDER_CUE_HZ.min(dulled)
    } else {
        dulled
    }
}

fn linear_to_db_f64(gain: f64) -> f64 {
    if gain <= 0.0 {
        -1000.0
    } else {
        20.0 * gain.log10()
    }
}

/// Silence as -1000.
pub fn linear_to_db(gain: f32) -> f32 {
    linear_to_db_f64(gain as f64) as f32
}

/// MatchAudio.Linear, without the effects setting (the Sfx bus's volume here).
pub fn db_to_gain(db: f32) -> f32 {
    if db as f64 <= SILENT_DB {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}
