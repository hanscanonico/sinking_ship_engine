//! What a bot perceives, reaction_ticks late: what a player sees, never the schedule's future.

use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_profile::BotProfile;
use crate::ai::snap;
use crate::faces::{Faces, Up};
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::ship_power::Power;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
use crate::ticks::Ticks;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::collections::VecDeque;
use std::sync::Arc;

/// Cargo, railings and bonuses come whole, as the feed tells every player (Pieces.SeenFrom).
pub struct BotView {
    seat: i32,
    delay: i32,
    eye: f64,
    hearing: f64,
    dark_sight: f64,
    memory_ticks: i32,
    /// Ticks between looks at a body out of earshot (a think's worth); between, where last seen.
    look_every: i32,
    floors: Shared<BotFloors>,
    snapshots: VecDeque<Arc<Snapshot>>,
    pose: Option<Arc<ShipPose>>,
    perceived: Option<Arc<Snapshot>>,
    perceived_tick: i32,
    /// Before its seats were turned into its frame, and that frame: for a test.
    unframed: Option<(Arc<Snapshot>, i32)>,
    perceived_by_seat: IndexMap<i32, Arc<Snapshot>>,
    /// Worked out from its own entry once per push, when first asked for.
    own_piece: i32,
    own_frame: i32,
    own_stale: bool,
    /// Per seat, the snapshot tick its next look is due on; `i32::MIN` before the first.
    look_due: Vec<i32>,
    memory: Vec<Option<(Arc<Snapshot>, i32)>>,
    /// Within one `perceive`, the share of a body's height its own eyes stand at (`sees`).
    my_share: Option<f64>,
    /// Per seat kept, its place among the snapshot's seats, or MEMORY.
    placed: Vec<i32>,
}

impl BotView {
    /// Marks an entry where a seat was last perceived, not where it is.
    pub const REMEMBERED: &str = "remembered";

    const MEMORY: i32 = -1;

    pub fn new(seat: i32, profile: Arc<BotProfile>, floors: Shared<BotFloors>) -> Self {
        let delay = profile.reaction_ticks;
        floors.borrow_mut().reads_back(delay);
        BotView {
            seat,
            delay,
            eye: profile.eye_height_m,
            hearing: profile.hearing_m,
            dark_sight: profile.dark_sight_m,
            memory_ticks: Ticks::from_seconds(profile.memory_seconds),
            look_every: profile.think_period,
            floors,
            snapshots: VecDeque::new(),
            pose: None,
            perceived: None,
            perceived_tick: -1,
            unframed: None,
            perceived_by_seat: IndexMap::new(),
            own_piece: 0,
            own_frame: 0,
            own_stale: true,
            look_due: Vec::new(),
            memory: Vec::new(),
            my_share: None,
            placed: Vec::new(),
        }
    }

    pub fn push(&mut self, latest: &Arc<Snapshot>, pose_at_latest: &Arc<ShipPose>) {
        self.snapshots.push_back(Arc::clone(latest));
        if self.snapshots.len() as i32 > self.delay + 1 {
            self.snapshots.pop_front();
        }

        self.pose = Some(Arc::clone(pose_at_latest));
        self.own_stale = true;
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    /// The oldest held till the ring fills; only seats perceived or remembered, in its frame.
    pub fn snapshot(&mut self) -> Arc<Snapshot> {
        let delayed = Arc::clone(&self.snapshots[0]);
        let tick = snap::int(&delayed, "tick");
        if tick != self.perceived_tick || self.perceived.is_none() {
            let piece = self.piece();
            let pose = Arc::clone(self.pose.as_ref().expect("a pose pushed"));
            let seen = self.floors.borrow().seen_from(&delayed, piece, &pose);
            let perceived = self.perceive(&seen);
            let frame = self.frame();
            self.unframed = Some((Arc::clone(&perceived), frame));
            let perceived = self.framed(&seen, &perceived, frame);
            self.perceived_tick = tick;
            self.perceived_by_seat.clear();
            for entry in snap::records(&perceived, "seats").iter() {
                let seat = snap::int(entry, "seat");
                self.perceived_by_seat
                    .entry(seat)
                    .or_insert_with(|| Arc::clone(entry));
            }

            self.perceived = Some(perceived);
        }

        Arc::clone(self.perceived.as_ref().expect("perceived above"))
    }

    /// A seat still the snapshot's is framed once for every bot (SeenOnce); a memory here.
    fn framed(&self, seen: &Arc<Snapshot>, perceived: &Arc<Snapshot>, up: i32) -> Arc<Snapshot> {
        if up == Up::Deck as i32 {
            return Arc::clone(perceived);
        }

        let shared = self.floors.borrow().seen_once().framed(seen, up);
        if Arc::ptr_eq(perceived, seen) {
            return shared;
        }

        let all = snap::records(&shared, "seats");
        let mine = snap::records(perceived, "seats");
        let seats: Vec<Arc<Snapshot>> = mine
            .iter()
            .zip(&self.placed)
            .map(|(entry, &at)| match at {
                Self::MEMORY => Arc::new(Faces::framed_seat(entry, up)),
                at => Arc::clone(&all[at as usize]),
            })
            .collect();
        let mut framed = (**perceived).clone();
        framed.insert("seats".to_string(), SnapValue::Records(Arc::new(seats)));
        Arc::new(framed)
    }

    /// What a test holds `snapshot()` to, framed again seat by seat.
    #[doc(hidden)]
    pub fn unframed(&self) -> Option<(Arc<Snapshot>, i32)> {
        self.unframed.clone()
    }

    /// Read without perceiving: a seat always perceives itself, and out is for good.
    pub fn out(&self) -> bool {
        self.me(&self.snapshots[0])
            .is_none_or(|me| snap::flag(&me, "out"))
    }

    pub fn entry(&mut self, wanted: i32) -> Option<Arc<Snapshot>> {
        self.snapshot();
        self.perceived_by_seat.get(&wanted).cloned()
    }

    /// The pose now, its piece's, in the frame of the delayed snapshot.
    pub fn pose(&mut self) -> Arc<ShipPose> {
        let up = self.up();
        let pose = Arc::clone(self.pose.as_ref().expect("a pose pushed"));
        let framed = self.floors.borrow_mut().framed(&pose, up);
        framed
    }

    /// Its piece's frame in the delayed snapshot (BotFloors.Footing); on a whole ship, Faces.Up.
    pub fn up(&mut self) -> i32 {
        BotFloors::footing(self.piece(), self.frame())
    }

    fn piece(&mut self) -> i32 {
        self.settle_own();
        self.own_piece
    }

    fn frame(&mut self) -> i32 {
        self.settle_own();
        self.own_frame
    }

    fn settle_own(&mut self) {
        if !self.own_stale {
            return;
        }

        let delayed = Arc::clone(&self.snapshots[0]);
        self.own_piece = match self.me(&delayed) {
            Some(me) => snap::int(&me, "piece"),
            None => 0,
        };
        self.own_frame = snap::ints(&delayed, "up")[self.own_piece as usize];
        self.own_stale = false;
    }

    fn me(&self, snapshot_of: &Snapshot) -> Option<Arc<Snapshot>> {
        snap::records(snapshot_of, "seats")
            .iter()
            .find(|entry| snap::int(entry, "seat") == self.seat)
            .cloned()
    }

    fn perceive(&mut self, delayed: &Arc<Snapshot>) -> Arc<Snapshot> {
        let Some(me) = self.me(delayed) else {
            return Arc::clone(delayed);
        };

        let tick = snap::int(delayed, "tick");
        let all = snap::records(delayed, "seats");
        let most = all.iter().map(|entry| snap::int(entry, "seat")).max();
        let room = most.map_or(0, |most| most as usize + 1);
        if self.memory.len() < room {
            self.memory.resize(room, None);
            self.look_due.resize(room, i32::MIN);
        }

        self.my_share = None;
        let my_pos = snap::vec3(&me, "pos");
        let mut seats = Vec::with_capacity(all.len());
        let mut whole = true;
        self.placed.clear();
        for (at, entry) in all.iter().enumerate() {
            let seat = snap::int(entry, "seat");
            if seat == self.seat
                || snap::flag(entry, "out")
                || self.hears(my_pos, entry)
                || self.sees(my_pos, entry, seat, tick)
            {
                seats.push(Arc::clone(entry));
                self.placed.push(at as i32);
                self.memory[seat as usize] = Some((Arc::clone(entry), tick));
                continue;
            }

            whole = false;
            let Some((last, seen)) = &mut self.memory[seat as usize] else {
                continue;
            };
            if tick - *seen > self.memory_ticks {
                continue;
            }

            if !last.contains_key(Self::REMEMBERED) {
                let mut kept = (**last).clone();
                kept.insert(Self::REMEMBERED.to_string(), SnapValue::Bool(true));
                *last = Arc::new(kept);
            }

            seats.push(Arc::clone(last));
            self.placed.push(Self::MEMORY);
        }

        if whole {
            return Arc::clone(delayed);
        }

        let mut perceived = (**delayed).clone();
        perceived.insert("seats".to_string(), SnapValue::Records(Arc::new(seats)));
        Arc::new(perceived)
    }

    fn hears(&self, my_pos: Vec3, entry: &Snapshot) -> bool {
        my_pos.distance_to(snap::vec3(entry, "pos")) <= self.hearing
    }

    fn sees(&mut self, my_pos: Vec3, entry: &Snapshot, seat: i32, tick: i32) -> bool {
        if tick < self.look_due[seat as usize] {
            return false;
        }

        // Spread over the period, so that every bot does not look at every body at once.
        let offset = (seat + self.seat) % self.look_every;
        self.look_due[seat as usize] =
            tick + self.look_every - SimMath::pos_mod(tick - offset, self.look_every);
        let piece = self.piece();
        let frame = self.frame();
        let eye = Faces::axis(frame) * self.eye;
        let their_pos = snap::vec3(entry, "pos");
        let mut mine = my_pos + eye;
        let mut theirs = their_pos + eye;
        if frame == Up::Deck as i32 {
            let mut floors = self.floors.borrow_mut();
            let my_share = match self.my_share {
                Some(share) => share,
                None => *self.my_share.insert(floors.height_share(my_pos, piece)),
            };
            mine = my_pos + (eye * my_share);
            theirs = their_pos + (eye * floors.height_share(their_pos, piece));
        }

        let own = self.pose.as_ref().expect("a pose pushed").of_piece(piece);
        let dark =
            own.lit_at(mine) == Power::Dark as i32 || own.lit_at(theirs) == Power::Dark as i32;
        if dark && my_pos.distance_to(their_pos) > self.dark_sight {
            return false;
        }

        let surfaces = self.floors.borrow_mut().surfaces(piece);
        let seen = surfaces.borrow().line_of_sight(mine, theirs, &own);
        seen
    }
}
