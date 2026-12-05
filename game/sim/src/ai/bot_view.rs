//! What a bot perceives (D10): the snapshot from reaction_ticks ago, cut down to the bodies it
//! could have perceived from where it stood then — those its eyes see, with no wall, deck or
//! hull between (Surfaces.LineOfSight, the HUD's own question), and those within its hearing
//! through anything, as a person hears footsteps; in the dark — either of them in a cell
//! nothing lights, as the pose has it (SH31) — no farther than dark_sight_m — plus where it
//! last perceived each of the others, for as long as it remembers; and the ship's current pose,
//! the water with it. What a player sees on screen, never the schedule's future (Q16, R16). The
//! cargo and the railings' hits left (SH10) come through as the delayed snapshot has them: for
//! the MVP every crate is seen, walls or not, and only bodies are looked for, heard and
//! remembered. So do the bonuses aboard (#307): the feed has told every player each one's kind
//! and room. A bot thinks in the frame of the faces the match stood on then (Faces, SH32): the
//! snapshot it reads has its bodies' points there, and the pose reads in it — "down" is the
//! pose's. Once she has broken (SH33) it thinks on the piece of her it stood on then: its pose,
//! its frame, its floors (BotFloors.Footing), every body it perceives carried into that piece's
//! space as it stands now (Pieces.SeenFrom).
//!
//! Ported from the C# `Ai/BotView.cs`. The snapshots it is pushed are shared (`&Arc<Snapshot>`);
//! a snapshot perceived in part is a copy of its fields made afresh, where the C# refills one
//! dictionary of its own.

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
use indexmap::IndexMap;
use std::collections::VecDeque;
use std::sync::Arc;

/// What a bot perceives (D10): the snapshot from reaction_ticks ago, cut down to the bodies it could have perceived from where it stood then — those its eyes see, with no wall, deck or hull between (Surfaces.LineOfSight, the HUD's own question), and those within its hearing through anything, as a person hears footsteps; in the dark — either of them in a cell nothing lights, as the pose has it (SH31) — no farther than dark_sight_m — plus where it last perceived each of the others, for as long as it remembers; and the ship's current pose, the water with it. What a player sees on screen, never the schedule's future (Q16, R16). The cargo and the railings' hits left (SH10) come through as the delayed snapshot has them: for the MVP every crate is seen, walls or not, and only bodies are looked for, heard and remembered. So do the bonuses aboard (#307): the feed has told every player each one's kind and room. A bot thinks in the frame of the faces the match stood on then (Faces, SH32): the snapshot it reads has its bodies' points there, and the pose reads in it — "down" is the pose's. Once she has broken (SH33) it thinks on the piece of her it stood on then: its pose, its frame, its floors (BotFloors.Footing), every body it perceives carried into that piece's space as it stands now (Pieces.SeenFrom).
pub struct BotView {
    seat: i32,
    delay: i32,
    eye: f64,
    hearing: f64,
    dark_sight: f64,
    memory_ticks: i32,
    /// A body out of earshot is looked at once this many ticks — a think's worth — and between looks is where the last one saw it.
    look_every: i32,
    floors: Shared<BotFloors>,
    snapshots: VecDeque<Arc<Snapshot>>,
    pose: Option<Arc<ShipPose>>,
    /// The delayed snapshot as perceived, and the tick it is of.
    perceived: Option<Arc<Snapshot>>,
    perceived_tick: i32,
    /// The perceived snapshot's entries by seat, built with it.
    perceived_by_seat: IndexMap<i32, Arc<Snapshot>>,
    /// The piece the bot stood on in the delayed snapshot and that piece's frame, worked out from its own entry there once per push, when first asked for.
    own_piece: i32,
    own_frame: i32,
    own_stale: bool,
    /// Per seat: the tick of the snapshot the next look at it is due on.
    look_due: IndexMap<i32, i32>,
    /// Per seat: its entry when last perceived — marked Remembered once it no longer is — and the tick it was.
    memory: IndexMap<i32, Arc<Snapshot>>,
    memory_tick: IndexMap<i32, i32>,
}

impl BotView {
    /// Marks a seat's entry that is a memory: where it was last perceived, not where it is.
    pub const REMEMBERED: &str = "remembered";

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
            perceived_by_seat: IndexMap::new(),
            own_piece: 0,
            own_frame: 0,
            own_stale: true,
            look_due: IndexMap::new(),
            memory: IndexMap::new(),
            memory_tick: IndexMap::new(),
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

    /// The delayed snapshot — the oldest one held while the ring is still filling — with only the seats the bot perceives in it, and the ones it remembers, their points in the space of its piece and its frame (Pieces.SeenFrom, Faces.FramedSnapshot).
    pub fn snapshot(&mut self) -> Arc<Snapshot> {
        let delayed = Arc::clone(&self.snapshots[0]);
        let tick = snap::int(&delayed, "tick");
        if tick != self.perceived_tick || self.perceived.is_none() {
            let piece = self.piece();
            let pose = Arc::clone(self.pose.as_ref().expect("a pose pushed"));
            let seen = self.floors.borrow_mut().seen_from(&delayed, piece, &pose);
            let perceived = self.perceive(&seen);
            let frame = self.frame();
            let perceived = Faces::framed_snapshot(&perceived, frame);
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

    /// The entry of a seat in Snapshot(), or none.
    pub fn entry(&mut self, wanted: i32) -> Option<Arc<Snapshot>> {
        self.snapshot();
        self.perceived_by_seat.get(&wanted).cloned()
    }

    /// The pose now, its piece's, read in the frame of the delayed snapshot.
    pub fn pose(&mut self) -> Arc<ShipPose> {
        let up = self.up();
        let pose = Arc::clone(self.pose.as_ref().expect("a pose pushed"));
        let framed = self.floors.borrow_mut().framed(&pose, up);
        framed
    }

    /// What the bot stood on in the delayed snapshot: its piece and that piece's frame (BotFloors.Footing) — on a ship that never breaks, the frame (Faces.Up).
    pub fn up(&mut self) -> i32 {
        BotFloors::footing(self.piece(), self.frame())
    }

    /// How many seats are still in the match in the delayed snapshot: the HUD's "Seats left", which every player reads on screen, not a sighting.
    pub fn seats_left(&self) -> i32 {
        snap::records(&self.snapshots[0], "seats")
            .iter()
            .filter(|entry| !snap::flag(entry, "out"))
            .count() as i32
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
        let mut seats = Vec::new();
        let mut whole = true;
        for entry in snap::records(delayed, "seats").iter() {
            let seat = snap::int(entry, "seat");
            if seat == self.seat
                || snap::flag(entry, "out")
                || self.hears(&me, entry)
                || self.sees(&me, entry, tick)
            {
                seats.push(Arc::clone(entry));
                self.memory.insert(seat, Arc::clone(entry));
                self.memory_tick.insert(seat, tick);
                continue;
            }

            whole = false;
            let recalled = self
                .memory_tick
                .get(&seat)
                .is_some_and(|&seen| tick - seen <= self.memory_ticks);
            if let (true, Some(last)) = (recalled, self.memory.get(&seat).cloned()) {
                let last = if last.contains_key(Self::REMEMBERED) {
                    last
                } else {
                    let mut kept = (*last).clone();
                    kept.insert(Self::REMEMBERED.to_string(), SnapValue::Bool(true));
                    let kept = Arc::new(kept);
                    self.memory.insert(seat, Arc::clone(&kept));
                    kept
                };
                seats.push(last);
            }
        }

        if whole {
            return Arc::clone(delayed);
        }

        // A copy of the snapshot, key for key in its order, its seats those perceived.
        let mut perceived = (**delayed).clone();
        perceived.insert("seats".to_string(), SnapValue::Records(Arc::new(seats)));
        Arc::new(perceived)
    }

    fn hears(&self, me: &Snapshot, entry: &Snapshot) -> bool {
        snap::vec3(me, "pos").distance_to(snap::vec3(entry, "pos")) <= self.hearing
    }

    fn sees(&mut self, me: &Snapshot, entry: &Snapshot, tick: i32) -> bool {
        let seat = snap::int(entry, "seat");
        if self.look_due.get(&seat).is_some_and(|&due| tick < due) {
            return false;
        }

        // Spread over the period, so that every bot does not look at every body at once.
        let offset = (seat + self.seat) % self.look_every;
        self.look_due.insert(
            seat,
            tick + self.look_every - SimMath::pos_mod(tick - offset, self.look_every),
        );
        let piece = self.piece();
        let frame = self.frame();
        let eye = Faces::axis(frame) * self.eye;
        let my_pos = snap::vec3(me, "pos");
        let their_pos = snap::vec3(entry, "pos");
        let mut mine = my_pos + eye;
        let mut theirs = their_pos + eye;
        if frame == Up::Deck as i32 {
            let mut floors = self.floors.borrow_mut();
            mine = my_pos + (eye * floors.height_share(my_pos, piece));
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
