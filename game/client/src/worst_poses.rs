//! The poses clothes are worst off in: for the portraits, and for the tests of what is worn.

use sim::player_state::{PlayerAction, PlayerBody, PlayerState};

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
    Run,
}

impl Pose {
    pub const ALL: [Pose; 8] = [
        Pose::Rest,
        Pose::Reel,
        Pose::Shove,
        Pose::Brace,
        Pose::Fall,
        Pose::Hang,
        Pose::Swim,
        Pose::Run,
    ];

    /// Its entry, and the seconds it has been in it.
    pub(crate) fn entry(self) -> (PlayerState, f32) {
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
            Pose::Run => {
                state.vel = sim::Vec3::new(5.0, 0.0, 0.0);
                0.3
            }
        };
        (state, seconds)
    }
}
