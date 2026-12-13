//! A shove coming and the bonuses worn, shown on a person from its seat's entry alone.

use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerAction;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;

/// The hands' glow, 0…1; FLASH_FADE in seconds.
pub const WINDUP_GLOW: f32 = 0.8;
pub const CHARGE_GLOW: f32 = 0.2;
pub(crate) const CHARGE_PULSE: f32 = 14.0;
pub const FLASH_FADE: f32 = 0.15;

/// Enough to feel the shove land, not so much the seat's own hands wash out.
pub(crate) const OWN_GLOW: f32 = 0.25;

/// Copies show stronger, up to five (ADR 0112).
pub const COPY_DEEPER: f32 = 0.5;
pub const MOST_DEEPER: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub kind: i32,
    pub copies: u32,
}

impl Band {
    /// A multiple of a band's own depth.
    pub fn depth(&self) -> f32 {
        (1.0 + COPY_DEEPER * self.copies.saturating_sub(1) as f32).min(MOST_DEEPER)
    }
}

/// 0…1 from the ticks at which a held shove becomes a charge to those at which it is full.
pub fn filled_ticks(charge: f64, threshold: i32, full: i32) -> f32 {
    if full > threshold {
        (((charge - threshold as f64) / (full - threshold) as f64) as f32).clamp(0.0, 1.0)
    } else if charge >= full as f64 {
        1.0
    } else {
        0.0
    }
}

pub fn filled(entry: &Snapshot, rules: &BrawlRules) -> f32 {
    filled_ticks(
        field(entry, "charge").as_i32() as f64,
        Ticks::from_seconds(rules.charge_threshold),
        Ticks::from_seconds(rules.charge_full),
    )
}

pub fn action(entry: &Snapshot) -> PlayerAction {
    PlayerAction::from_i32(field(entry, "action").as_i32()).unwrap_or_default()
}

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

pub fn sparks(action: PlayerAction, charge: i32) -> bool {
    action == PlayerAction::Charge || (action == PlayerAction::Active && charge > 0)
}

/// The share of a charge's walk, 0…1, which its speed lines show.
pub fn moving(action: PlayerAction, speed: f64, charge_walk: f64) -> f32 {
    if action == PlayerAction::Charge && charge_walk > 0.0 {
        ((speed / charge_walk) as f32).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Every kind held, in first-held order (ADR 0112: Unity wore three at most).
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
