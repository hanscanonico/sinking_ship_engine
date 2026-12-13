//! Crowd mode (ADR 0006): of her layout alone, in a fixed order, the same on every machine.

use crate::brawl_rules::BrawlRules;
use crate::match_config::MatchConfig;
use crate::ship_blocker::BlockerShape;
use crate::ship_layout::ShipLayout;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

pub const FEWEST: i32 = 64;
pub const MOST: i32 = 128;

/// Centre to centre.
const SPACING: f64 = 1.25;

/// In from a deck's edge.
const EDGE: f64 = 0.9;

const RINGS: i32 = 12;

/// Spawns spread ring by ring round her own, clear of blockers, edges and each other.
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
    made.bonus_rules = config.bonus_rules.clone();
    Some(made)
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// A square ring on its deck's height, along each side in turn.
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
