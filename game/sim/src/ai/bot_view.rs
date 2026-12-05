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
//! Ported from the C# `Ai/BotView.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_profile::BotProfile;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;
use indexmap::IndexMap;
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
    snapshots: Vec<Arc<Snapshot>>,
    pose: Arc<ShipPose>,
    /// The delayed snapshot as perceived, and the tick it is of.
    perceived: Arc<Snapshot>,
    perceived_tick: i32,
    /// The perceived snapshot's entries by seat, built with it.
    perceived_by_seat: IndexMap<i32, Arc<Snapshot>>,
    /// A snapshot the bot does not perceive whole as it perceives it (Perceive): a copy of it with only the seats it perceives and remembers, made into this dictionary and this list snapshot after snapshot — nothing it is handed to keeps it past the tick it is of.
    part: Arc<Snapshot>,
    part_seats: Vec<Arc<Snapshot>>,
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
        todo!()
    }

    pub fn push(&mut self, latest: &Snapshot, pose_at_latest: &Arc<ShipPose>) {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// The delayed snapshot — the oldest one held while the ring is still filling — with only the seats the bot perceives in it, and the ones it remembers, their points in the space of its piece and its frame (Pieces.SeenFrom, Faces.FramedSnapshot).
    pub fn snapshot(&mut self) -> Arc<Snapshot> {
        todo!()
    }

    /// The entry of a seat in Snapshot(), or none.
    pub fn entry(&mut self, wanted: i32) -> Option<Arc<Snapshot>> {
        todo!()
    }

    /// The pose now, its piece's, read in the frame of the delayed snapshot.
    pub fn pose(&mut self) -> Arc<ShipPose> {
        todo!()
    }

    /// What the bot stood on in the delayed snapshot: its piece and that piece's frame (BotFloors.Footing) — on a ship that never breaks, the frame (Faces.Up).
    pub fn up(&mut self) -> i32 {
        todo!()
    }

    /// How many seats are still in the match in the delayed snapshot: the HUD's "Seats left", which every player reads on screen, not a sighting.
    pub fn seats_left(&self) -> i32 {
        todo!()
    }
}
