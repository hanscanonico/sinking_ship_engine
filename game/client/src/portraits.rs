//! People sat for their portraits, with no ship and no match: `examples/portraits.rs`.

use crate::people::{People, Stand};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{Renderer, Wet};
use sim::bonus_kind::BonusKind;
use sim::brawl_rules::BrawlRules;
use sim::player_state::{PlayerAction, PlayerBody, PlayerState};
use std::sync::Arc;

/// Metres between two sitters of a row.
pub const APART: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Rest,
    /// Knocked back, the head thrown over.
    Reel,
    Shove,
    Brace,
    Fall,
    /// Hung by the hands, arms up.
    Hang,
    Swim,
}

impl Pose {
    /// Its entry, and the seconds it has been in it.
    fn entry(self) -> (PlayerState, f32) {
        let mut state = PlayerState::new(0);
        let seconds = match self {
            Pose::Rest => 1.0,
            Pose::Reel => {
                state.stagger_ticks = 20;
                0.35
            }
            Pose::Shove => {
                state.action = PlayerAction::Active;
                0.3
            }
            Pose::Brace => {
                state.bracing = true;
                1.0
            }
            Pose::Fall => {
                state.body = PlayerBody::Airborne;
                state.vel = sim::Vec3::new(0.0, -5.0, 0.0);
                1.0
            }
            Pose::Hang => {
                state.hang = 1;
                1.0
            }
            Pose::Swim => {
                state.body = PlayerBody::Swimming;
                state.vel = sim::Vec3::new(2.0, 0.0, 0.0);
                1.0
            }
        };
        (state, seconds)
    }
}

pub struct Portraits {
    people: People,
    kinds: Vec<Arc<BonusKind>>,
}

impl Portraits {
    pub fn new(r: &mut Renderer, seats: usize) -> Portraits {
        let rules = bots::config("steamer", 1, 2).bonus_rules.clone();
        Portraits {
            people: People::new(r, seats, BrawlRules::default()),
            kinds: rules.map_or(Vec::new(), |rules| rules.kinds.clone()),
        }
    }

    /// In a row along X through the origin, facing +Z turned by `turn`, one of each `held` worn.
    pub fn sit(
        &mut self,
        r: &mut Renderer,
        seats: &[usize],
        turn: f32,
        (pose, held): (Pose, usize),
        wet: Wet,
    ) {
        let middle = (seats.len() as f32 - 1.0) * 0.5;
        let mut posed = |pose: Pose| {
            let (mut state, seconds) = pose.entry();
            state.bonuses = (0..held.min(self.kinds.len()) as i32).collect();
            let entry = Arc::new(state.to_dict());
            let stands: Vec<Stand> = seats
                .iter()
                .enumerate()
                .map(|(at, &seat)| Stand {
                    seat,
                    piece: Mat4::IDENTITY,
                    feet: Vec3::new((at as f32 - middle) * APART, 0.0, 0.0),
                    stands: Quat::from_rotation_y(turn - std::f32::consts::FRAC_PI_2),
                    entry: Arc::clone(&entry),
                    sea: if pose == Pose::Swim { 1.5 } else { 0.0 },
                    inside: false,
                    up: Vec3::Y,
                    held: false,
                    swims: false,
                    own: false,
                    ring: None,
                    climbs: None,
                })
                .collect();
            let shown = (&stands[..], seconds);
            self.people.show_standing(r, shown, &self.kinds, wet);
        };
        posed(Pose::Rest);
        if pose != Pose::Rest {
            posed(pose);
        }
    }
}
