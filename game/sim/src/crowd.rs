//! Crowd mode (ADR 0006): a ship played by more seats than her data takes — the Titanic by 64
//! to 128 — the showcase of an engine whose bots think side by side. Her layout is copied with
//! her seat cap lifted and her spawns spread: round each of her own spawns, ring by ring on the
//! deck it stands on, a place a body stands clear of her blockers, her deck's edges and every
//! place already taken. Nothing else of hers changes, so she sinks as she always does.
//!
//! What it makes depends on her layout alone, in a fixed order: the same crowd on every
//! machine and every thread count.

use crate::brawl_rules::BrawlRules;
use crate::match_config::MatchConfig;
use crate::ship_blocker::BlockerShape;
use crate::ship_layout::ShipLayout;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The fewest and most seats a crowd is played by.
pub const FEWEST: i32 = 64;
pub const MOST: i32 = 128;

/// How far apart two bodies are stood, centre to centre.
const SPACING: f64 = 1.25;

/// How far in from a deck's edge a body is stood.
const EDGE: f64 = 0.9;

/// How many rings round a spawn are tried before it gives up.
const RINGS: i32 = 12;

/// Her layout with room for `seats`: her seat cap lifted to them and at least that many spawns,
/// her own first. `None` when her decks have no room for so many.
pub fn crowded(layout: &ShipLayout, seats: i32, rules: &BrawlRules) -> Option<ShipLayout> {
    let mut spawns = layout.spawns.clone();
    let clear = rules.body_radius + 0.1;
    let mut ring = 1;
    while (spawns.len() as i32) < seats && ring <= RINGS {
        for own in &layout.spawns {
            for place in ring_round(*own, ring) {
                if (spawns.len() as i32) >= seats {
                    break;
                }
                if stands(layout, place, clear, rules.body_height, rules.step_height)
                    && spawns
                        .iter()
                        .all(|taken| flat(*taken - place).length() >= SPACING || taken.y != place.y)
                {
                    spawns.push(place);
                }
            }
        }
        ring += 1;
    }
    if (spawns.len() as i32) < seats {
        return None;
    }
    let mut made = layout.clone();
    made.spawns = spawns;
    made.max_seats = made.max_seats.max(seats);
    Some(made)
}

/// A config's match played by a crowd: the same match on her crowded layout, `seats` strong.
/// `None` when the seats are outside FEWEST..=MOST or she has no room for them.
pub fn crowd_config(config: &MatchConfig, seats: i32) -> Option<MatchConfig> {
    if !(FEWEST..=MOST).contains(&seats) {
        return None;
    }
    let layout = crowded(&config.ship, seats, &config.rules)?;
    let mut made = MatchConfig::new(
        &config.data_root,
        config.match_seed,
        seats,
        Arc::clone(&config.rules),
        Arc::new(layout),
        Arc::clone(&config.scenario),
        config.countdown_ticks,
    );
    made.humans = config.humans;
    made.bot_tier = config.bot_tier.clone();
    made.goal = config.goal;
    made.bonus_rules = config.bonus_rules.clone();
    Some(made)
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// The places on a square ring `ring` steps out round a spawn, on its deck's height, in a fixed
/// order: along each side in turn.
fn ring_round(own: Vec3, ring: i32) -> Vec<Vec3> {
    let mut places = Vec::new();
    for i in -ring..=ring {
        for j in -ring..=ring {
            if i.abs().max(j.abs()) != ring {
                continue;
            }
            places.push(Vec3::new(
                own.x + i as f64 * SPACING,
                own.y,
                own.z + j as f64 * SPACING,
            ));
        }
    }
    places
}

/// Whether a body stands at a place: on a deck of hers at its height, far enough in from the
/// deck's edges, and clear of every blocker that stands across its height.
fn stands(layout: &ShipLayout, place: Vec3, clear: f64, body: f64, step: f64) -> bool {
    let on_deck = layout.platforms.iter().any(|deck| {
        (deck.height - place.y).abs() < 1e-6
            && !deck.fitted
            && deck.area.grow(-EDGE).has_point(flat(place))
    });
    if !on_deck {
        return false;
    }
    layout.blockers.iter().all(|blocker| {
        if blocker.top <= place.y + step || blocker.bottom >= place.y + body {
            return true;
        }
        match blocker.shape {
            BlockerShape::Box => !blocker.area.grow(clear).has_point(flat(place)),
            BlockerShape::Cylinder => {
                (flat(place) - blocker.centre).length() >= blocker.radius + clear
            }
        }
    })
}
