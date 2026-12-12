//! How a shove coming and a bonus worn are shown on a person, read off its seat's entry alone:
//! the hands' glow through a wind-up and charge, sparks and speed lines while a charge is held,
//! a band round the chest per bonus. `SeatCharge` draws them.

use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerAction;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;

/// The hands' glow, 0…1: held through a wind-up, throbbing over it through a charge, full as
/// the shove lands, gone FLASH_FADE after.
pub const WINDUP_GLOW: f32 = 0.8;
pub const CHARGE_GLOW: f32 = 0.2;
pub(crate) const CHARGE_PULSE: f32 = 14.0;
pub const FLASH_FADE: f32 = 0.15;

/// The share of that a seat's own hands show, under its eye: enough to feel the shove land,
/// not so much they wash out.
pub(crate) const OWN_GLOW: f32 = 0.25;

/// How much deeper a band is drawn for each copy of its kind past the first, and the most it
/// grows to (five copies): copies show stronger (ADR 0112).
pub const COPY_DEEPER: f32 = 0.5;
pub const MOST_DEEPER: f32 = 3.0;

/// A band worn round the chest: the kind of bonus it shows and how many of it the seat holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub kind: i32,
    pub copies: u32,
}

impl Band {
    /// How deep it is drawn, as a multiple of a band's own depth: deeper for each copy.
    pub fn depth(&self) -> f32 {
        (1.0 + COPY_DEEPER * self.copies.saturating_sub(1) as f32).min(MOST_DEEPER)
    }
}

/// How full a charge of so many ticks held is, 0…1, from the ticks at which a held shove
/// becomes a charge to those at which it is full.
pub fn filled_ticks(charge: f64, threshold: i32, full: i32) -> f32 {
    if full > threshold {
        (((charge - threshold as f64) / (full - threshold) as f64) as f32).clamp(0.0, 1.0)
    } else if charge >= full as f64 {
        1.0
    } else {
        0.0
    }
}

/// How full the charge of a seat's entry is, by the rules.
pub fn filled(entry: &Snapshot, rules: &BrawlRules) -> f32 {
    filled_ticks(
        field(entry, "charge").as_i32() as f64,
        Ticks::from_seconds(rules.charge_threshold),
        Ticks::from_seconds(rules.charge_full),
    )
}

/// The action a seat's entry has it in.
pub fn action(entry: &Snapshot) -> PlayerAction {
    PlayerAction::from_i32(field(entry, "action").as_i32()).unwrap_or_default()
}

/// How much the hands glow, 0…1, in an action so many seconds after it began: a wind-up's
/// steady glow, a charge's throb over it, the full flash of a shove landing, fading over
/// FLASH_FADE as it eases off; nothing else.
pub fn glow(action: PlayerAction, since: f32) -> f32 {
    match action {
        PlayerAction::Windup => WINDUP_GLOW,
        PlayerAction::Charge => {
            WINDUP_GLOW + (CHARGE_GLOW * (0.5 + (0.5 * (since * CHARGE_PULSE).sin())))
        }
        PlayerAction::Active => 1.0,
        PlayerAction::Recovery => (1.0 - (since / FLASH_FADE)).max(0.0),
        PlayerAction::Idle => 0.0,
    }
}

/// Whether sparks stream off a seat: while it holds a charge, and as the charged shove it let
/// go lands.
pub fn sparks(action: PlayerAction, charge: i32) -> bool {
    action == PlayerAction::Charge || (action == PlayerAction::Active && charge > 0)
}

/// How much of a charge's walk a seat holding one goes at, 0…1, which its speed lines show;
/// none but while it charges.
pub fn moving(action: PlayerAction, speed: f64, charge_walk: f64) -> f32 {
    if action == PlayerAction::Charge && charge_walk > 0.0 {
        ((speed / charge_walk) as f32).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The bands a seat's bonuses have it wear: one for every kind it holds, in the order it first
/// has them, each with its copies (ADR 0112: every kind, where Unity's wore three at most).
pub fn bands(held: impl IntoIterator<Item = i32>) -> Vec<Band> {
    let mut worn: Vec<Band> = Vec::new();
    for kind in held {
        match worn.iter_mut().find(|band| band.kind == kind) {
            Some(band) => band.copies += 1,
            None => worn.push(Band { kind, copies: 1 }),
        }
    }

    worn
}
