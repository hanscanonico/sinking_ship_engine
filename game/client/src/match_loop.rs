//! The match as the client plays it (C#'s MatchLoop and LocalInputSource): the one thing that
//! steps the match, at the sim's 30 Hz, the local seat's frames made from what the window's
//! keys and mouse say and every other seat a bot thinking on the job pool. It keeps what the
//! last two ticks showed — her pose and each seat's piece, frame, feet and facing — for the
//! view to draw between them. It decides nothing of the match: a frame is a request.

use shoal_jobs::{JobPool, Task};
use sim::faces::Faces;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::player_state::PlayerBody;
use sim::ship_pose::ShipPose;
use sim::{Vec2, Vec3};
use std::sync::{Arc, Mutex};

/// How far the look may tip up or down from the horizon (LocalInputSource.PitchLimit).
pub const PITCH_LIMIT: f64 = 80.0 * std::f64::consts::PI / 180.0;

/// What the local player wants this tick: the window writes it each frame, the seat's
/// source reads it when the runner asks for a frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wish {
    /// Radians round her up axis in the frame the seat stands in; 0 looks to her bow.
    pub yaw: f64,
    /// Radians above the horizon: presentation only, never in a frame.
    pub pitch: f64,
    /// The move as a screen-relative stick: x right, y down, no longer than one.
    pub stick: Vec2,
    /// `InputFrame` button bits held.
    pub buttons: i32,
    /// While set the seat stands still: no move, no button, its look kept (a menu is up).
    pub held: bool,
}

/// The local seat's source (LocalInputSource): its frame is the wish as it stands.
pub struct LocalInputSource {
    seat: i32,
    wish: Arc<Mutex<Wish>>,
}

impl InputSource for LocalInputSource {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let wish = *self.wish.lock().unwrap_or_else(|e| e.into_inner());
        let look = InputFrame::quantize_yaw(wish.yaw);
        if wish.held {
            return Some(InputFrame::new(
                self.seat,
                tick,
                Default::default(),
                0,
                look,
            ));
        }
        Some(InputFrame::new(
            self.seat,
            tick,
            InputFrame::from_screen(wish.stick.limit_length(1.0), look),
            wish.buttons,
            look,
        ))
    }
}

/// A seat as a tick showed it.
#[derive(Debug, Clone, Copy)]
pub struct SeatSeen {
    pub piece: i32,
    /// The frame of faces it stands in (Faces.Up): its look turns with it.
    pub up: i32,
    /// Its feet, in her piece's ship space.
    pub feet: Vec3,
    pub facing: f64,
    pub body: PlayerBody,
}

/// What one tick showed: her pose and her seats.
#[derive(Clone)]
pub struct Seen {
    pub tick: i32,
    pub pose: Arc<ShipPose>,
    pub seats: Vec<SeatSeen>,
    /// The tick's snapshot, what the figures are posed from (D5).
    pub snapshot: Arc<sim::snapshot_field::Snapshot>,
}

/// The match, stepped.
pub struct MatchLoop {
    pub runner: MatchRunner,
    pub local_seat: i32,
    pub wish: Arc<Mutex<Wish>>,
    pub then: Seen,
    pub now: Seen,
}

impl MatchLoop {
    /// A match of a config with the local player at a seat and bots at the rest, made on a
    /// task of its own (her sinking baked, her bots' floors made on the pool) while the
    /// window draws her.
    pub fn begin(config: Arc<MatchConfig>, pool: Arc<JobPool>, local_seat: i32) -> Task<Self> {
        Task::spawn("match", move || {
            let wish = Arc::new(Mutex::new(Wish::default()));
            let local = LocalInputSource {
                seat: local_seat,
                wish: Arc::clone(&wish),
            };
            let runner = bots::with_seats(&config, &pool, vec![(local_seat, Box::new(local))]);
            let now = seen(&runner);
            if let Some(me) = now.seats.get(local_seat as usize) {
                wish.lock().unwrap().yaw = me.facing;
            }
            MatchLoop {
                runner,
                local_seat,
                wish,
                then: now.clone(),
                now,
            }
        })
    }

    /// One tick of the match.
    pub fn step(&mut self) {
        if self.runner.is_over() {
            return;
        }
        self.runner.step();
        self.then = std::mem::replace(&mut self.now, seen(&self.runner));
    }

    pub fn wish(&self) -> std::sync::MutexGuard<'_, Wish> {
        self.wish.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// What the runner's match shows now.
fn seen(runner: &MatchRunner) -> Seen {
    let state = &runner.sim.state;
    let seats = state
        .seats
        .iter()
        .map(|seat| SeatSeen {
            piece: seat.piece,
            up: state
                .up
                .get(seat.piece.max(0) as usize)
                .copied()
                .unwrap_or(-1)
                .max(0),
            feet: seat.pos,
            facing: seat.facing,
            body: seat.body,
        })
        .collect();
    Seen {
        tick: state.tick,
        pose: runner.sim.pose(),
        seats,
        snapshot: Arc::clone(&runner.snapshot),
    }
}

/// Where a seat facing a yaw in the frame `up` looks, in her ship space (Faces.ToShip of
/// Axes.Ahead): on her decks, flat; on a wall she has rolled onto, across her.
pub fn ahead(up: i32, yaw: f64) -> Vec3 {
    Faces::to_ship(up) * Vec3::new(yaw.cos(), 0.0, yaw.sin())
}
