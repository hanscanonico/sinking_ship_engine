//! The views detached from a seat's eyes: the observer camera (QA only, --observer), the free
//! camera (once the local seat is out, for a watcher, in a replay) and the ghost (`GhostWalk`)
//! wherever the free camera may fly. The client hands in its keys (`Presses`, `Flight`).

use crate::free_camera::FreeCamera;
use crate::ghost_walk::GhostWalk;
use crate::observer_camera::{Beam, ObserverCamera};
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_state::{MatchPhase, MatchState};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{field, Snapshot};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Where the eyes are and the way they look, points in the world.
#[derive(Clone, Copy, Debug)]
pub struct Looking {
    pub head: Vec3,
    pub ahead: Vec3,
}

/// This frame's presses of the views' keys, as the client reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Presses {
    pub free: bool,
    pub ghost: bool,
    pub follow: bool,
    pub wheel_notches: i32,
}

/// How the free camera is flown this frame, as the client reads the mouse, the keys and the
/// pad: its look turned (right, up, in radians), its move (right and back positive, as a stick)
/// and its rise (up positive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub turn: Vec2,
    pub fly_move: Vec2,
    pub rise: f64,
}

/// Where the detached view looks from: in the world on the sim's axes, its yaw from her bow
/// toward starboard and its pitch above the horizon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub eye: Vec3,
    pub yaw: f64,
    pub pitch: f64,
}

pub struct ViewCameras {
    /// The observer camera, under --observer; none otherwise.
    pub observer: Option<ObserverCamera>,
    pub free: FreeCamera,

    /// The ghost walked on her decks in place of a seat's eyes or the free camera.
    pub ghost: GhostWalk,

    /// Whether nobody plays the match: the free camera opens framing the whole ship, and is a
    /// watcher's to fly all match long.
    pub watcher: bool,

    /// Whether the free camera may be flown in the snapshot last handed to `press`.
    pub can_fly: bool,

    schedule: Arc<SinkSchedule>,
    deck: Rect2,
    observer_set: bool,
}

impl ViewCameras {
    pub fn new(
        config: &Arc<MatchConfig>,
        observer: bool,
        side: Beam,
        watcher: bool,
    ) -> ViewCameras {
        let deck = Self::deck_bounds(&config.ship);
        let schedule = config.schedule();
        let mut free = FreeCamera::default();
        free.set_bounds(
            deck,
            FreeCamera::floor_of(&config.ship, &config.sea(), Some(&config.scenario)),
        );
        if watcher {
            free.frame_ship(deck);
        }

        ViewCameras {
            observer: observer.then(|| ObserverCamera::new(side)),
            free,
            ghost: GhostWalk::new(Arc::clone(config), Arc::clone(&schedule)),
            watcher,
            can_fly: false,
            schedule,
            deck,
            observer_set: false,
        }
    }

    /// Whether the view is the ghost's now.
    pub fn walking(&self) -> bool {
        self.ghost.active
    }

    /// Whether the view is detached from every seat's eyes now: the observer's, or the free
    /// camera's.
    pub fn detached(&self) -> bool {
        self.observer.is_some() || self.free.active
    }

    /// Every platform's area of a ship, merged: her decks in the ship plane, x along her, y
    /// across.
    pub(crate) fn deck_bounds(layout: &ShipLayout) -> Rect2 {
        let mut bounds = layout.platforms[0].area;
        for platform in &layout.platforms {
            bounds = bounds.merge(platform.area);
        }

        bounds
    }

    /// Whether the free camera may be flown — and its key said — in a snapshot: the match going
    /// on and only watched, or the local seat out of it; never from the observer's.
    pub fn may_fly(snapshot: &Snapshot, local_seat: i32, observer: bool) -> bool {
        if observer
            || snapshot.is_empty()
            || MatchPhase::from_i32(field(snapshot, "phase").as_i32()) == Some(MatchPhase::Ended)
        {
            return false;
        }

        let seats = field(snapshot, "seats").as_records();
        local_seat < 0
            || (local_seat < seats.len() as i32
                && field(&seats[local_seat as usize], "out").as_bool())
    }

    /// This frame's presses, before the eyes are stood: into or out of the free camera (an out
    /// seat's behind and over the head watched; a watcher's where it was left), the ghost,
    /// following, back to the eyes on a switch of seat, the observer's wheel.
    pub fn press(
        &mut self,
        snapshot: &Snapshot,
        presses: Presses,
        local_seat: i32,
        viewed: i32,
        cycled: i32,
        looking: Looking,
    ) {
        let Looking { head, ahead } = looking;
        self.can_fly = Self::may_fly(snapshot, local_seat, self.observer.is_some());
        self.free.keep(self.can_fly);
        self.ghost.keep(self.can_fly);
        if presses.free && self.can_fly {
            self.ghost.leave();
            self.free.toggle(true);
            if self.free.active && !self.watcher {
                self.free.start(head, ahead);
            }
        } else if presses.ghost && self.can_fly {
            self.toggle_ghost(snapshot, local_seat, viewed, head, ahead);
        } else if presses.follow && self.free.active {
            self.free.toggle_follow(head);
        } else if cycled != 0 {
            self.ghost.leave();
            self.free.leave();
        }

        if let Some(observer) = &mut self.observer {
            if presses.wheel_notches != 0 {
                observer.zoom(presses.wheel_notches as f64);
            }
        }
    }

    /// Into the ghost (where the local seat, -1 for none, went out if that spot is still on her,
    /// else at the seat watched, looking `ahead`), or back to a seat's eyes from it. With nowhere
    /// of her to stand it on, into the free camera.
    pub fn toggle_ghost(
        &mut self,
        snapshot: &Snapshot,
        local_seat: i32,
        viewed: i32,
        head: Vec3,
        ahead: Vec3,
    ) {
        if self.ghost.active {
            self.ghost.leave();
            return;
        }

        let seats = field(snapshot, "seats").as_records();
        let tick = field(snapshot, "tick").as_i32();
        let tried: &[i32] = if local_seat >= 0 {
            &[local_seat, viewed]
        } else {
            &[viewed]
        };
        for &seat in tried {
            let Some(entry) = (seat >= 0)
                .then(|| MatchState::entry_of(seats, seat))
                .flatten()
            else {
                continue;
            };

            let piece = field(&entry, "piece").as_i32();
            let to_piece = self
                .schedule
                .pose_at(tick)
                .of_piece(piece)
                .transform
                .basis
                .transposed();
            if self.ghost.start(
                snapshot,
                field(&entry, "pos").as_vec3(),
                piece,
                to_piece * ahead,
            ) {
                self.free.active = false;
                self.free.following = false;
                return;
            }
        }

        if !self.free.active {
            self.free.toggle(true);
            if !self.watcher {
                self.free.start(head, ahead);
            }
        }
    }

    /// Walks the ghost `delta` seconds on while the view is the player's to turn (`turning`),
    /// else it stands. Walked off her, the view goes to the free camera behind and over `eye`,
    /// looking along `ahead` (in the world), and this is false.
    pub fn walk(
        &mut self,
        snapshot: &Snapshot,
        turning: bool,
        delta: f64,
        eye: Vec3,
        ahead: Vec3,
        next_frame: impl FnMut(i32) -> InputFrame,
    ) -> bool {
        if !turning || self.ghost.advance(snapshot, delta, next_frame) {
            return true;
        }

        self.free.toggle(true);
        self.free.start(eye, ahead);
        false
    }

    /// Where the detached view looks from this frame: the observer following the feet of the
    /// seat watched, or the free camera flown — while the view is the player's to turn — and
    /// trailing its head, so many seconds on.
    pub fn place(&mut self, feet: Vec3, head: Vec3, flight: Option<Flight>, delta: f64) -> Placed {
        if let Some(observer) = &mut self.observer {
            if !self.observer_set {
                observer.reset(feet, self.deck);
                self.observer_set = true;
            }

            observer.follow(feet, delta);
            return Placed {
                eye: observer.eye(),
                yaw: observer.yaw(),
                pitch: observer.pitch(),
            };
        }

        if let Some(flight) = flight {
            self.free.turn(flight.turn.x, flight.turn.y);
            self.free.fly(flight.fly_move, flight.rise, delta);
        }

        self.free.trail(head, delta);
        Placed {
            eye: self.free.position,
            yaw: self.free.yaw,
            pitch: self.free.pitch,
        }
    }
}
