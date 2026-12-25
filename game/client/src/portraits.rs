//! People sat for their portraits, with no ship and no match: `examples/portraits.rs`.

use crate::people::{People, Stand};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{Renderer, Wet};
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerState;
use std::sync::Arc;

/// Metres between two sitters of a row.
pub const APART: f32 = 0.8;

pub struct Portraits {
    people: People,
}

impl Portraits {
    pub fn new(r: &mut Renderer, seats: usize) -> Portraits {
        Portraits {
            people: People::new(r, seats, BrawlRules::default()),
        }
    }

    /// In a row along X through the origin, facing +Z turned by `turn` radians.
    pub fn sit(&mut self, r: &mut Renderer, seats: &[usize], turn: f32, wet: Wet) {
        let entry = Arc::new(PlayerState::new(0).to_dict());
        let middle = (seats.len() as f32 - 1.0) * 0.5;
        let stands: Vec<Stand> = seats
            .iter()
            .enumerate()
            .map(|(at, &seat)| Stand {
                seat,
                piece: Mat4::IDENTITY,
                feet: Vec3::new((at as f32 - middle) * APART, 0.0, 0.0),
                stands: Quat::from_rotation_y(turn - std::f32::consts::FRAC_PI_2),
                entry: Arc::clone(&entry),
                sea: 0.0,
                inside: false,
                up: Vec3::Y,
                held: false,
                swims: false,
                own: false,
                ring: None,
                climbs: None,
            })
            .collect();
        self.people.show_standing(r, &stands, wet);
    }
}
