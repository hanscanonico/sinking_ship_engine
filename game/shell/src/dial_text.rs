//! What the first-person HUD's dials say (the Unity game's DialText; the Godot FirstPersonHud).

use crate::f;
use crate::language::Language;

/// Degrees, or metres: under this a reading is level, or at the waterline.
pub const LEVEL: f64 = 0.05;

/// A level reading always "+0.0°", never "-0.0°".
pub fn degrees(lang: &Language, signed_deg: f64) -> String {
    let shown = if signed_deg.abs() < LEVEL {
        0.0
    } else {
        signed_deg
    };
    let sign = if shown >= 0.0 { "+" } else { "-" };
    lang.marked(&format!("{sign}{:.1}", shown.abs())) + "°"
}

pub fn low(lang: &Language, signed_deg: f64, positive: &str, negative: &str) -> String {
    if signed_deg.abs() < LEVEL {
        return lang.t("level");
    }
    lang.t(if signed_deg > 0.0 { positive } else { negative })
}

/// "Heel +3.1°" over "starboard low".
pub fn heel(lang: &Language, heel_deg: f64) -> String {
    f!(lang, "Heel %s", degrees(lang, heel_deg))
        + "\n"
        + &low(lang, heel_deg, "starboard low", "port low")
}

pub fn trim(lang: &Language, trim_deg: f64) -> String {
    f!(lang, "Trim %s", degrees(lang, trim_deg))
        + "\n"
        + &low(lang, trim_deg, "bow low", "stern low")
}

pub fn height(lang: &Language, above_sea: f64) -> String {
    if above_sea.abs() < LEVEL {
        return lang.t("At the waterline");
    }
    let metres = lang.marked(&format!("{:.1}", above_sea.abs()));
    let pattern = if above_sea < 0.0 {
        "%s m under the sea"
    } else {
        "%s m above the sea"
    };
    f!(lang, pattern, metres)
}

pub fn swimming(lang: &Language, in_room: bool) -> String {
    lang.t(if in_room {
        "In the water"
    } else {
        "In the sea"
    })
}

/// A warning over 0 is to starboard; no brace key where no press would brace.
pub fn lurch(lang: &Language, warning: f64, brace_key: &str) -> String {
    let port = warning < 0.0;
    if brace_key.is_empty() {
        return lang.t(if port {
            "LURCH TO PORT"
        } else {
            "LURCH TO STARBOARD"
        });
    }
    let pattern = if port {
        "LURCH TO PORT — BRACE (%s)"
    } else {
        "LURCH TO STARBOARD — BRACE (%s)"
    };
    f!(lang, pattern, brace_key)
}
