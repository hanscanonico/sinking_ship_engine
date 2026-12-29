//! How a sound reaches the ears: straight, through her rooms, or muffled by her decks.

use super::hearing::Latest;
use drawing::room_sound::{Carried, Listening, RoomSound};
use glam::{Mat4, Vec3};
use shoal_audio::Space;
use sim::match_config::MatchConfig;
use sim::ship_pose::ShipPose;
use sound::acoustics::{self, Arrival};
use sound::readings;
use std::sync::{Arc, OnceLock};

/// The ears this frame, and her pieces about them.
pub(super) struct Arriving<'a> {
    listening: Option<Listening<'a>>,
    /// The ears' piece of her.
    pub on: i32,
    pub eye: Vec3,
    /// In the space of `on`.
    ears: Vec3,
    piece: &'a dyn Fn(i32) -> Mat4,
}

impl<'a> Arriving<'a> {
    /// `rooms` is none until it is made, and then every sound comes straight.
    pub fn new(
        rooms: Option<&'a RoomSound>,
        latest: Option<&'a Latest>,
        (seat, under): (i32, i32),
        eye: Vec3,
        piece: &'a dyn Fn(i32) -> Mat4,
    ) -> Arriving<'a> {
        let on = latest.map_or(0, |latest| match seat {
            // Till the match heard has parted as the one seen has.
            ..0 if under as usize > latest.pose.pieces.len() => 0,
            ..0 => under,
            _ => readings::eye_piece(&latest.snapshot, seat, &latest.pose),
        });
        let ears = piece(on).inverse().transform_point3(eye);
        let listening = rooms.zip(latest);
        Arriving {
            listening: listening.map(|(rooms, latest)| rooms.listen(&latest.pose, ears)),
            on,
            eye,
            ears,
            piece,
        }
    }

    /// `at` in the space of `piece`, in the world.
    pub fn place(&self, at: Vec3, piece: i32) -> Vec3 {
        (self.piece)(piece).transform_point3(at)
    }

    /// `at` in the space of `piece`; from another piece of her, over open water, it comes straight.
    pub fn hear(&self, kind: sound::CueKind, at: Vec3, piece: i32) -> Arrival {
        let carried = match &self.listening {
            Some(listening) if piece == self.on => listening.hear(at),
            _ => Carried::Straight,
        };
        let on = (self.piece)(self.on);
        let source = self.place(at, piece);
        acoustics::arrive(kind, carried, self.eye, source, |p| on.transform_point3(p))
    }

    pub fn loudest<T>(&self, heard: impl Iterator<Item = (Arrival, T)>) -> Option<(Arrival, T)> {
        let far = |heard: &Arrival| self.eye.distance(heard.at) / heard.gain;
        heard.min_by(|(a, _), (b, _)| far(a).total_cmp(&far(b)))
    }

    /// 0 on deck to 1 deep in her.
    pub fn shelter(&self) -> f32 {
        self.listening
            .as_ref()
            .map_or(0.0, |listening| acoustics::shelter(listening.outside()))
    }

    /// The room about the ears; `pose` is that of their piece.
    pub fn space(&self, pose: &ShipPose, under: bool) -> Space {
        if under {
            return acoustics::UNDER;
        }
        let Some(listening) = &self.listening else {
            return acoustics::ON_DECK;
        };
        listening.room().map_or(acoustics::ON_DECK, |room| {
            acoustics::space_of(&room, listening.water(pose, self.ears))
        })
    }
}

/// Made on a thread of its own.
pub(super) fn rooms_of(config: &Arc<MatchConfig>) -> Arc<OnceLock<RoomSound>> {
    let rooms = Arc::new(OnceLock::new());
    let (made, ship) = (Arc::clone(&rooms), Arc::clone(&config.ship));
    let spawned = shoal_os::thread::Builder::new()
        .name("her rooms' sound".into())
        .spawn(move || {
            let _ = made.set(RoomSound::new(&ship));
        });
    if let Err(why) = spawned {
        log::warn!("audio: no thread for her rooms' sound: {why}");
    }
    rooms
}

/// Enough to be heard: a room's water creeps up without a command a frame.
pub(super) fn differs(a: Space, b: Space) -> bool {
    let far = |a: f32, b: f32| (a - b).abs() > 0.03 * a.abs().max(b.abs());
    far(a.level, b.level)
        || far(a.decay, b.decay)
        || far(a.damping_hz, b.damping_hz)
        || far(a.reach, b.reach)
        || far(a.size, b.size)
}
