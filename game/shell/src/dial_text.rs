//! What the first-person HUD's dials and readouts say (the Unity game's DialText; the Godot
//! game's FirstPersonHud and WarningChips): the heel and the trim signed to a tenth of a
//! degree and the side low, the height over the sea, a swimmer's water, and the lurch's chip.

use crate::f;
use crate::language::Language;

/// A reading of under this many degrees, or metres, is level, or at the waterline.
pub const LEVEL: f64 = 0.05;

/// Degrees signed to a tenth, a level reading always "+0.0°", never "-0.0°".
pub fn degrees(lang: &Language, signed_deg: f64) -> String {
    let shown = if signed_deg.abs() < LEVEL {
        0.0
    } else {
        signed_deg
    };
    let sign = if shown >= 0.0 { "+" } else { "-" };
    lang.marked(&format!("{sign}{:.1}", shown.abs())) + "°"
}

/// Which side is low by a signed reading: the positive's or the negative's, or level.
pub fn low(lang: &Language, signed_deg: f64, positive: &str, negative: &str) -> String {
    if signed_deg.abs() < LEVEL {
        return lang.t("level");
    }
    lang.t(if signed_deg > 0.0 { positive } else { negative })
}

/// The heel's dial: "Heel +3.1°" over "starboard low".
pub fn heel(lang: &Language, heel_deg: f64) -> String {
    f!(lang, "Heel %s", degrees(lang, heel_deg))
        + "\n"
        + &low(lang, heel_deg, "starboard low", "port low")
}

/// The trim's dial: "Trim +1.2°" over "bow low".
pub fn trim(lang: &Language, trim_deg: f64) -> String {
    f!(lang, "Trim %s", degrees(lang, trim_deg))
        + "\n"
        + &low(lang, trim_deg, "bow low", "stern low")
}

/// How high the eyes' feet stand over the sea, to a tenth of a metre.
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

/// What the height readout says of a swimmer: in the sea, or in the water inside one of her rooms.
pub fn swimming(lang: &Language, in_room: bool) -> String {
    lang.t(if in_room {
        "In the water"
    } else {
        "In the sea"
    })
}

/// The chip for a lurch telegraphed to starboard (a warning over 0) or to port, with the
/// key to brace on, or the lurch alone where no press would brace.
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
